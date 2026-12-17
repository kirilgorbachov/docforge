//! Markdown/GFM rendering: directives, heading IDs/TOC, link rewriting and
//! validation records, build-time highlighting and GFM autolinks.

use crate::config::Config;
use crate::diagnostics::{codes, Diagnostic};
use crate::directives::{Block, CalloutKind, Directive, DirectiveKind};
use crate::highlight::{escape_html, HighlightService};
use crate::model::{
    BuildMode, DocMeta, HeadingState, LinkAudit, LinkIndex, LinkIssueRecord, RenderResult,
};
use crate::slug::{encode_fragment, public_url, slugify_segment, Slugger};
use percent_encoding::{utf8_percent_encode, AsciiSet, CONTROLS};
use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use regex::Regex;
use std::ops::Range;
use std::sync::OnceLock;

pub struct RenderContext<'a> {
    pub config: &'a Config,
    pub index: &'a LinkIndex,
    pub highlighter: &'a HighlightService,
    pub mode: BuildMode,
}

fn md_options() -> Options {
    let mut o = Options::empty();
    o.insert(Options::ENABLE_TABLES);
    o.insert(Options::ENABLE_STRIKETHROUGH);
    o.insert(Options::ENABLE_TASKLISTS);
    o.insert(Options::ENABLE_FOOTNOTES);
    o
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn title_key(s: &str) -> String {
    collapse_ws(s).to_lowercase()
}
fn escape_attr(s: &str) -> String {
    escape_html(s)
}

fn plain_text(events: &[(Event<'_>, Range<usize>)], start: usize, end: usize) -> String {
    let mut text = String::new();
    for (event, _) in &events[start..end] {
        match event {
            Event::Text(s) | Event::Code(s) => text.push_str(s),
            Event::SoftBreak | Event::HardBreak => text.push(' '),
            _ => {}
        }
    }
    collapse_ws(&text)
}

/// First H1 text in document order, including directive bodies. Used as title
/// fallback when frontmatter has no `title`.
pub fn first_h1_text(blocks: &[Block]) -> Option<String> {
    for block in blocks {
        match block {
            Block::Markdown { text, .. } => {
                let events: Vec<_> = Parser::new_ext(text, md_options())
                    .into_offset_iter()
                    .collect();
                let mut i = 0;
                while i < events.len() {
                    if matches!(
                        events[i].0,
                        Event::Start(Tag::Heading {
                            level: HeadingLevel::H1,
                            ..
                        })
                    ) {
                        let mut j = i + 1;
                        while j < events.len()
                            && !matches!(events[j].0, Event::End(TagEnd::Heading(HeadingLevel::H1)))
                        {
                            j += 1;
                        }
                        let t = plain_text(&events, i + 1, j);
                        if !t.is_empty() {
                            return Some(t);
                        }
                        i = j + 1;
                    } else {
                        i += 1;
                    }
                }
            }
            Block::Directive(d) => {
                if let Some(t) = first_h1_text(&d.children) {
                    return Some(t);
                }
            }
        }
    }
    None
}

pub fn plain_title_from_markdown(text: &str) -> Option<String> {
    first_h1_text(&[Block::Markdown {
        line: 1,
        text: text.to_string(),
    }])
}

pub fn render_document(
    meta: &DocMeta,
    blocks: &[Block],
    display_path: &str,
    ctx: &RenderContext<'_>,
) -> RenderResult {
    let mut r = Renderer {
        ctx,
        meta,
        display_path,
        out: String::new(),
        headings: Vec::new(),
        audits: Vec::new(),
        issues: Vec::new(),
        diagnostics: Vec::new(),
        slugger: Slugger::new(),
        tabs_seq: 0,
        link_depth: 0,
        flatten_links: Vec::new(),
        in_card_body: false,
        active_heading: None,
        last_footnote_end: None,
        footnote_wrapper_open: false,
        footnote_slugs: Vec::new(),
        table: None,
    };
    r.render_blocks(blocks);
    RenderResult {
        body: r.out,
        headings: r.headings,
        audits: r.audits,
        issues: r.issues,
        diagnostics: r.diagnostics,
    }
}

struct ActiveHeading {
    id: Option<String>,
    level: u8,
    text: String,
    toc: bool,
}

struct TableState {
    aligns: Vec<Alignment>,
    in_head: bool,
    cell_index: usize,
    cell_is_head: bool,
}

struct StepItem {
    title: String,
    blocks: Vec<Block>,
}

struct Renderer<'a, 'ctx> {
    ctx: &'a RenderContext<'ctx>,
    meta: &'a DocMeta,
    display_path: &'a str,
    out: String,
    headings: Vec<HeadingState>,
    audits: Vec<LinkAudit>,
    issues: Vec<LinkIssueRecord>,
    diagnostics: Vec<Diagnostic>,
    slugger: Slugger,
    tabs_seq: usize,
    link_depth: usize,
    flatten_links: Vec<bool>,
    in_card_body: bool,
    active_heading: Option<ActiveHeading>,
    last_footnote_end: Option<usize>,
    footnote_wrapper_open: bool,
    footnote_slugs: Vec<String>,
    table: Option<TableState>,
}

impl Renderer<'_, '_> {
    fn push_issue(
        &mut self,
        code: &str,
        message: String,
        hint: Option<&str>,
        line: usize,
        column: usize,
        hard: bool,
    ) {
        self.issues.push(LinkIssueRecord {
            code: code.to_string(),
            message,
            hint: hint.map(str::to_string),
            line,
            column,
            hard,
        });
    }

    fn render_blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            match block {
                Block::Markdown { line, text } => self.render_markdown(text, *line),
                Block::Directive(d) => self.render_directive(d),
            }
        }
    }

    fn render_markdown(&mut self, text: &str, base_line: usize) {
        let events: Vec<(Event<'_>, Range<usize>)> = Parser::new_ext(text, md_options())
            .into_offset_iter()
            .collect();
        self.last_footnote_end = events
            .iter()
            .rposition(|(e, _)| matches!(e, Event::End(TagEnd::FootnoteDefinition)));
        self.footnote_wrapper_open = false;
        let mut i = 0usize;
        while i < events.len() {
            let (event, range) = &events[i];
            match event {
                Event::Start(Tag::Heading { level, .. }) => {
                    let mut j = i + 1;
                    while j < events.len() {
                        if let Event::End(TagEnd::Heading(l)) = &events[j].0 {
                            if l == level {
                                break;
                            }
                        }
                        j += 1;
                    }
                    let plain = plain_text(&events, i + 1, j);
                    let original_level = *level as u8;
                    if original_level == 1 && title_key(&plain) == title_key(&self.meta.title) {
                        i = j + 1;
                        continue;
                    }
                    let rendered_level = if original_level == 1 {
                        2
                    } else {
                        original_level
                    };
                    let id = if self.in_card_body {
                        None
                    } else {
                        Some(self.slugger.unique(&plain))
                    };
                    let toc = id.is_some() && (2..=4).contains(&rendered_level);
                    if let Some(id) = &id {
                        self.out.push_str(&format!(
                            "<h{rendered_level} id=\"{}\" class=\"heading\">",
                            escape_attr(id)
                        ));
                    } else {
                        self.out
                            .push_str(&format!("<h{rendered_level} class=\"heading\">"));
                    }
                    self.active_heading = Some(ActiveHeading {
                        id,
                        level: rendered_level,
                        text: plain,
                        toc,
                    });
                    i += 1;
                    continue;
                }
                Event::End(TagEnd::Heading(_)) => {
                    if let Some(h) = self.active_heading.take() {
                        if let Some(id) = &h.id {
                            self.out.push_str(&format!(
                                "<a class=\"heading-anchor\" href=\"#{}\" aria-label=\"Copy link to {}\"><span class=\"icon icon-link\" aria-hidden=\"true\"></span></a>",
                                escape_attr(id),
                                escape_attr(&h.text)
                            ));
                            self.headings.push(HeadingState {
                                id: id.clone(),
                                text: h.text,
                                level: h.level,
                                toc: h.toc,
                            });
                        }
                        self.out.push_str(&format!("</h{}>\n", h.level));
                    }
                    i += 1;
                    continue;
                }
                Event::Start(Tag::Image {
                    dest_url, title, ..
                }) => {
                    let mut j = i + 1;
                    while j < events.len() && !matches!(events[j].0, Event::End(TagEnd::Image)) {
                        j += 1;
                    }
                    let alt = plain_text(&events, i + 1, j);
                    let (line, col) = offset_to_line_col(text, range.start, base_line);
                    let resolved = resolve_link(
                        self.ctx,
                        self.meta,
                        dest_url.as_ref(),
                        LinkKind::Image,
                        line,
                        col,
                    );
                    let href = resolved.href.clone();
                    self.record_resolution(resolved, dest_url.as_ref(), line, col);
                    let title_attr = if title.is_empty() {
                        String::new()
                    } else {
                        format!(" title=\"{}\"", escape_attr(title))
                    };
                    self.out.push_str(&format!(
                        "<img src=\"{}\" alt=\"{}\" loading=\"lazy\" decoding=\"async\"{}>\n",
                        escape_attr(&href),
                        escape_attr(&alt),
                        title_attr
                    ));
                    i = j + 1;
                    continue;
                }
                Event::Start(Tag::CodeBlock(kind)) => {
                    let mut j = i + 1;
                    let mut code = String::new();
                    while j < events.len() {
                        match &events[j].0 {
                            Event::Text(s) => code.push_str(s),
                            Event::End(TagEnd::CodeBlock) => break,
                            _ => {}
                        }
                        j += 1;
                    }
                    let info = match kind {
                        CodeBlockKind::Fenced(info) => info.as_ref().trim().to_string(),
                        CodeBlockKind::Indented => String::new(),
                    };
                    let lang = info.split_whitespace().next().unwrap_or("");
                    let lang_lower = lang.to_ascii_lowercase();
                    let highlighted = self
                        .ctx
                        .highlighter
                        .highlight(&code, if lang.is_empty() { None } else { Some(lang) });
                    let display_lang = if lang.is_empty() { "text" } else { lang };
                    let safe_class: String = lang_lower
                        .chars()
                        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                        .take(32)
                        .collect();
                    let safe_class = if safe_class.is_empty() {
                        "text".to_string()
                    } else {
                        safe_class
                    };
                    self.out.push_str(&format!(
                        "<div class=\"code-block\" data-language=\"{}\">\n<div class=\"code-block__header\" data-pagefind-ignore><span class=\"code-block__language\">{}</span><noscript><span class=\"copy-fallback\">Copy needs JavaScript</span></noscript><button class=\"copy-button\" type=\"button\" data-copy aria-label=\"Copy code\"><span class=\"icon icon-copy\" aria-hidden=\"true\"></span><span class=\"copy-button__label\">Copy</span></button></div>\n<pre class=\"code-block__pre\" tabindex=\"0\"><code class=\"code-block__code hl-code language-{}\">{}</code></pre>\n<pre class=\"code-raw\" hidden data-pagefind-ignore>{}</pre>\n</div>\n",
                        escape_attr(display_lang),
                        escape_html(display_lang),
                        safe_class,
                        highlighted,
                        escape_html(&code)
                    ));
                    i = j + 1;
                    continue;
                }
                Event::Start(Tag::Link {
                    link_type,
                    dest_url,
                    title,
                    ..
                }) => {
                    let (line, col) = offset_to_line_col(text, range.start, base_line);
                    if self.in_card_body {
                        self.flatten_links.push(true);
                        self.link_depth += 1;
                        self.out.push_str("<span class=\"card__link-text\">");
                    } else {
                        let destination = if matches!(link_type, pulldown_cmark::LinkType::Email)
                            && !dest_url.starts_with("mailto:")
                        {
                            format!("mailto:{}", dest_url.as_ref())
                        } else {
                            dest_url.to_string()
                        };
                        let resolved = resolve_link(
                            self.ctx,
                            self.meta,
                            &destination,
                            LinkKind::Link,
                            line,
                            col,
                        );
                        let href = resolved.href.clone();
                        let external = resolved.external;
                        self.record_resolution(resolved, &destination, line, col);
                        self.flatten_links.push(false);
                        self.link_depth += 1;
                        self.out
                            .push_str(&format!("<a href=\"{}\"", escape_attr(&href)));
                        if !title.is_empty() {
                            self.out
                                .push_str(&format!(" title=\"{}\"", escape_attr(title)));
                        }
                        if external {
                            self.out.push_str(" class=\"external-link\"");
                        }
                        self.out.push('>');
                    }
                    i += 1;
                    continue;
                }
                Event::End(TagEnd::Link) => {
                    let flattened = self.flatten_links.pop().unwrap_or(false);
                    self.link_depth = self.link_depth.saturating_sub(1);
                    self.out
                        .push_str(if flattened { "</span>" } else { "</a>" });
                    i += 1;
                    continue;
                }
                Event::Start(Tag::FootnoteDefinition(label)) => {
                    if !self.footnote_wrapper_open {
                        self.out.push_str(
                            "<section class=\"footnotes\" aria-label=\"Footnotes\"><ol>\n",
                        );
                        self.footnote_wrapper_open = true;
                    }
                    let slug = slug_for_label(label.as_ref());
                    self.footnote_slugs.push(slug.clone());
                    self.out.push_str(&format!(
                        "<li id=\"fn-{}\" class=\"footnote-item\">",
                        escape_attr(&slug)
                    ));
                    i += 1;
                    continue;
                }
                Event::End(TagEnd::FootnoteDefinition) => {
                    let slug = self.footnote_slugs.pop().unwrap_or_default();
                    self.out.push_str(&format!(
                        "<a class=\"footnote-backref\" href=\"#fnref-{}\" aria-label=\"Back to content\">↩</a></li>\n",
                        escape_attr(&slug)
                    ));
                    if Some(i) == self.last_footnote_end {
                        self.out.push_str("</ol></section>\n");
                        self.footnote_wrapper_open = false;
                    }
                    i += 1;
                    continue;
                }
                Event::FootnoteReference(label) => {
                    let slug = slug_for_label(label.as_ref());
                    let display = escape_html(label.as_ref());
                    if self.in_card_body {
                        self.out
                            .push_str(&format!("<sup class=\"footnote-ref\">{display}</sup>"));
                    } else {
                        self.out.push_str(&format!(
                            "<sup class=\"footnote-ref\"><a href=\"#fn-{}\" id=\"fnref-{}\" aria-label=\"Footnote {}\">{}</a></sup>",
                            escape_attr(&slug),
                            escape_attr(&slug),
                            escape_attr(label.as_ref()),
                            display
                        ));
                    }
                    i += 1;
                    continue;
                }
                Event::Start(Tag::Table(aligns)) => {
                    self.table = Some(TableState {
                        aligns: aligns.clone(),
                        in_head: false,
                        cell_index: 0,
                        cell_is_head: false,
                    });
                    self.out.push_str("<div class=\"table-wrap\" role=\"region\" aria-label=\"Table\" tabindex=\"0\"><table>");
                    i += 1;
                    continue;
                }
                Event::Start(Tag::TableHead) => {
                    if let Some(t) = self.table.as_mut() {
                        t.in_head = true;
                        t.cell_index = 0;
                    }
                    self.out.push_str("<thead><tr>");
                    i += 1;
                    continue;
                }
                Event::End(TagEnd::TableHead) => {
                    if let Some(t) = self.table.as_mut() {
                        t.in_head = false;
                        t.cell_index = 0;
                    }
                    self.out.push_str("</tr></thead><tbody>");
                    i += 1;
                    continue;
                }
                Event::Start(Tag::TableRow) => {
                    if let Some(t) = self.table.as_mut() {
                        t.cell_index = 0;
                    }
                    self.out.push_str("<tr>");
                    i += 1;
                    continue;
                }
                Event::End(TagEnd::TableRow) => {
                    self.out.push_str("</tr>");
                    i += 1;
                    continue;
                }
                Event::Start(Tag::TableCell) => {
                    let mut tag = "td";
                    let mut align_class = String::new();
                    if let Some(t) = self.table.as_mut() {
                        t.cell_is_head = t.in_head;
                        if t.in_head {
                            tag = "th";
                        }
                        if let Some(align) = t.aligns.get(t.cell_index) {
                            align_class = match align {
                                Alignment::Center => " align-center".to_string(),
                                Alignment::Right => " align-right".to_string(),
                                _ => String::new(),
                            };
                        }
                        t.cell_index += 1;
                    }
                    if tag == "th" {
                        self.out
                            .push_str(&format!("<th scope=\"col\" class=\"cell{}\">", align_class));
                    } else {
                        self.out
                            .push_str(&format!("<td class=\"cell{}\">", align_class));
                    }
                    i += 1;
                    continue;
                }
                Event::End(TagEnd::TableCell) => {
                    let closing = self
                        .table
                        .as_ref()
                        .map(|t| if t.cell_is_head { "</th>" } else { "</td>" })
                        .unwrap_or("</td>");
                    self.out.push_str(closing);
                    i += 1;
                    continue;
                }
                Event::End(TagEnd::Table) => {
                    self.table = None;
                    self.out.push_str("</tbody></table></div>\n");
                    i += 1;
                    continue;
                }
                Event::Start(Tag::BlockQuote(_)) => {
                    self.out.push_str("<blockquote>\n");
                    i += 1;
                    continue;
                }
                Event::End(TagEnd::BlockQuote(_)) => {
                    self.out.push_str("</blockquote>\n");
                    i += 1;
                    continue;
                }
                Event::Start(Tag::List(start)) => {
                    match start {
                        Some(1) => self.out.push_str("<ol>\n"),
                        Some(n) => self.out.push_str(&format!("<ol start=\"{n}\">\n")),
                        None => self.out.push_str("<ul>\n"),
                    }
                    i += 1;
                    continue;
                }
                Event::End(TagEnd::List(ordered)) => {
                    self.out
                        .push_str(if *ordered { "</ol>\n" } else { "</ul>\n" });
                    i += 1;
                    continue;
                }
                Event::Start(Tag::Item) => {
                    self.out.push_str("<li>");
                    i += 1;
                    continue;
                }
                Event::End(TagEnd::Item) => {
                    self.out.push_str("</li>\n");
                    i += 1;
                    continue;
                }
                Event::TaskListMarker(checked) => {
                    self.out.push_str(&format!(
                        "<input class=\"task-list-checkbox\" type=\"checkbox\" disabled aria-label=\"{}\"{}>",
                        if *checked { "Completed task" } else { "Incomplete task" },
                        if *checked { " checked" } else { "" }
                    ));
                    i += 1;
                    continue;
                }
                Event::Start(Tag::Paragraph) => {
                    self.out.push_str("<p>");
                    i += 1;
                    continue;
                }
                Event::End(TagEnd::Paragraph) => {
                    self.out.push_str("</p>\n");
                    i += 1;
                    continue;
                }
                Event::Start(Tag::Emphasis) => {
                    self.out.push_str("<em>");
                    i += 1;
                    continue;
                }
                Event::End(TagEnd::Emphasis) => {
                    self.out.push_str("</em>");
                    i += 1;
                    continue;
                }
                Event::Start(Tag::Strong) => {
                    self.out.push_str("<strong>");
                    i += 1;
                    continue;
                }
                Event::End(TagEnd::Strong) => {
                    self.out.push_str("</strong>");
                    i += 1;
                    continue;
                }
                Event::Start(Tag::Strikethrough) => {
                    self.out.push_str("<del>");
                    i += 1;
                    continue;
                }
                Event::End(TagEnd::Strikethrough) => {
                    self.out.push_str("</del>");
                    i += 1;
                    continue;
                }
                Event::Start(Tag::HtmlBlock) => {
                    self.out.push_str("<div class=\"raw-html\">");
                    i += 1;
                    continue;
                }
                Event::End(TagEnd::HtmlBlock) => {
                    self.out.push_str("</div>\n");
                    i += 1;
                    continue;
                }
                Event::Html(s) | Event::InlineHtml(s) => {
                    self.out.push_str(&escape_html(s));
                    i += 1;
                    continue;
                }
                Event::Text(s) => {
                    if self.link_depth == 0 && !self.in_card_body {
                        self.out.push_str(&autolink_text(s));
                    } else {
                        self.out.push_str(&escape_html(s));
                    }
                    i += 1;
                    continue;
                }
                Event::Code(s) => {
                    self.out
                        .push_str(&format!("<code>{}</code>", escape_html(s)));
                    i += 1;
                    continue;
                }
                Event::SoftBreak => {
                    self.out.push('\n');
                    i += 1;
                    continue;
                }
                Event::HardBreak => {
                    self.out.push_str("<br>\n");
                    i += 1;
                    continue;
                }
                Event::Rule => {
                    self.out.push_str("<hr>\n");
                    i += 1;
                    continue;
                }
                Event::InlineMath(s) | Event::DisplayMath(s) => {
                    self.out.push_str(&escape_html(s));
                    i += 1;
                    continue;
                }
                _ => {
                    i += 1;
                }
            }
        }
        if self.footnote_wrapper_open {
            self.out.push_str("</ol></section>\n");
            self.footnote_wrapper_open = false;
        }
    }

    fn record_resolution(&mut self, resolved: Resolved, raw: &str, line: usize, column: usize) {
        if let (Some(target_route), Some(fragment)) = (resolved.target_route, resolved.fragment) {
            self.audits.push(LinkAudit {
                raw: raw.to_string(),
                target_route,
                fragment: Some(fragment),
                line,
                column,
            });
        }
        for issue in resolved.issues {
            self.push_issue(
                &issue.code,
                issue.message,
                issue.hint.as_deref(),
                line,
                column,
                issue.hard,
            );
        }
    }

    fn render_directive(&mut self, d: &Directive) {
        match &d.kind {
            DirectiveKind::Callout(kind) => self.render_callout(*kind, d),
            DirectiveKind::Tabs => self.render_tabs(d),
            DirectiveKind::Steps => self.render_steps(d),
            DirectiveKind::Cards => self.render_cards(d),
            _ => self.render_blocks(&d.children),
        }
    }

    fn render_callout(&mut self, kind: CalloutKind, d: &Directive) {
        let css = kind.css();
        let title = d
            .title
            .clone()
            .unwrap_or_else(|| kind.default_title().to_string());
        self.out.push_str(&format!(
            "<div class=\"callout callout--{css}\" role=\"note\">\n<div class=\"callout__header\"><span class=\"callout__icon icon icon-{css}\" aria-hidden=\"true\"></span><p class=\"callout__title\">{}</p></div>\n<div class=\"callout__content\">\n",
            escape_html(&title)
        ));
        self.render_blocks(&d.children);
        self.out.push_str("</div>\n</div>\n");
    }

    fn render_tabs(&mut self, d: &Directive) {
        self.tabs_seq += 1;
        let n = self.tabs_seq;
        let tabs: Vec<&Directive> = d
            .children
            .iter()
            .filter_map(|b| match b {
                Block::Directive(c) if c.kind == DirectiveKind::Tab => Some(c),
                _ => None,
            })
            .collect();
        if tabs.is_empty() {
            return;
        }
        self.out.push_str(&format!(
            "<div class=\"tabs\" data-tabs data-tabs-id=\"tabs-{n}\">\n<div class=\"tabs__list\" role=\"tablist\" aria-label=\"Tabs\">\n"
        ));
        for (i, tab) in tabs.iter().enumerate() {
            let label = tab
                .title
                .clone()
                .unwrap_or_else(|| format!("Tab {}", i + 1));
            self.out.push_str(&format!(
                "<button class=\"tabs__tab{}\" type=\"button\" role=\"tab\" id=\"tabs-{n}-tab-{i}\" aria-controls=\"tabs-{n}-panel-{i}\" aria-selected=\"{}\" tabindex=\"{}\">{}</button>\n",
                if i == 0 { " is-active" } else { "" },
                if i == 0 { "true" } else { "false" },
                if i == 0 { "0" } else { "-1" },
                escape_html(&label)
            ));
        }
        self.out.push_str("</div>\n<div class=\"tabs__panels\">\n");
        for (i, tab) in tabs.iter().enumerate() {
            let label = tab
                .title
                .clone()
                .unwrap_or_else(|| format!("Tab {}", i + 1));
            self.out.push_str(&format!(
                "<div class=\"tabs__panel{}\" role=\"tabpanel\" id=\"tabs-{n}-panel-{i}\" aria-labelledby=\"tabs-{n}-tab-{i}\" tabindex=\"0\">\n<p class=\"tabs__panel-title\">{}</p>\n",
                if i == 0 { " is-active" } else { "" },
                escape_html(&label)
            ));
            self.render_blocks(&tab.children);
            self.out.push_str("</div>\n");
        }
        self.out.push_str("</div>\n</div>\n");
    }

    fn render_steps(&mut self, d: &Directive) {
        let steps = match split_steps(&d.children) {
            Ok(s) => s,
            Err(errs) => {
                for e in errs {
                    self.diagnostics.push(
                        Diagnostic::error(codes::STEPS_STRUCTURE, e.message)
                            .at(self.display_path, Some(e.line), Some(1))
                            .with_hint("a steps block is a sequence of `### Step title` sections containing Markdown or nested directives"),
                    );
                }
                return;
            }
        };
        self.out.push_str("<ol class=\"steps\">\n");
        for step in steps {
            let title = if step.title.is_empty() {
                "Step".to_string()
            } else {
                step.title.clone()
            };
            let id = self.slugger.unique(&title);
            self.out.push_str(&format!(
                "<li class=\"step\">\n<h3 class=\"step__title heading\" id=\"{}\">{}<a class=\"heading-anchor\" href=\"#{}\" aria-label=\"Copy link to {}\"><span class=\"icon icon-link\" aria-hidden=\"true\"></span></a></h3>\n<div class=\"step__body\">\n",
                escape_attr(&id),
                escape_html(&title),
                escape_attr(&id),
                escape_attr(&title)
            ));
            self.headings.push(HeadingState {
                id,
                text: title,
                level: 3,
                toc: false,
            });
            self.render_blocks(&step.blocks);
            self.out.push_str("</div>\n</li>\n");
        }
        self.out.push_str("</ol>\n");
    }

    fn render_cards(&mut self, d: &Directive) {
        let cards: Vec<&Directive> = d
            .children
            .iter()
            .filter_map(|b| match b {
                Block::Directive(c) if c.kind == DirectiveKind::Card => Some(c),
                _ => None,
            })
            .collect();
        self.out.push_str("<div class=\"cards\">\n");
        for card in cards {
            let title = card.title.clone().unwrap_or_default();
            let raw_href = card.href.clone().unwrap_or_else(|| "#".to_string());
            let resolved =
                resolve_link(self.ctx, self.meta, &raw_href, LinkKind::Card, card.line, 1);
            let href = resolved.href.clone();
            self.record_resolution(resolved, &raw_href, card.line, 1);
            self.out.push_str(&format!(
                "<a class=\"card\" href=\"{}\">\n<span class=\"card__title\">{}</span>\n<div class=\"card__body\">\n",
                escape_attr(&href),
                escape_html(&title)
            ));
            let previous = self.in_card_body;
            self.in_card_body = true;
            self.render_blocks(&card.children);
            self.in_card_body = previous;
            self.out.push_str("</div>\n<span class=\"card__arrow icon icon-arrow-right\" aria-hidden=\"true\"></span>\n</a>\n");
        }
        self.out.push_str("</div>\n");
    }
}

fn slug_for_label(label: &str) -> String {
    let s = slugify_segment(label);
    if s.is_empty() {
        "note".to_string()
    } else {
        s
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LinkKind {
    Link,
    Image,
    Card,
}

#[derive(Debug, Clone, Default)]
struct ResolvedIssue {
    code: String,
    message: String,
    hint: Option<String>,
    hard: bool,
}

#[derive(Debug, Clone, Default)]
struct Resolved {
    href: String,
    external: bool,
    target_route: Option<String>,
    fragment: Option<String>,
    issues: Vec<ResolvedIssue>,
}

const QUERY_ENCODE_SET: &AsciiSet = &CONTROLS.add(b' ').add(b'"').add(b'<').add(b'>').add(b'#');
fn encode_query(query: &str) -> String {
    utf8_percent_encode(query, QUERY_ENCODE_SET).to_string()
}

fn split_url(raw: &str) -> (&str, Option<&str>, Option<&str>) {
    let (before_frag, fragment) = match raw.find('#') {
        Some(i) => (&raw[..i], Some(&raw[i + 1..])),
        None => (raw, None),
    };
    let (path, query) = match before_frag.find('?') {
        Some(i) => (&before_frag[..i], Some(&before_frag[i + 1..])),
        None => (before_frag, None),
    };
    (path, query, fragment)
}

fn decode_fragment(raw: Option<&str>) -> Result<Option<String>, ()> {
    match raw {
        None | Some("") => Ok(None),
        Some(s) => percent_encoding::percent_decode_str(s)
            .decode_utf8()
            .map(|c| Some(c.into_owned()))
            .map_err(|_| ()),
    }
}

fn scheme_of(raw: &str) -> Option<&str> {
    let colon = raw.find(':')?;
    if colon == 0 {
        return None;
    }
    let scheme = &raw[..colon];
    let mut chars = scheme.chars();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic()
        || !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return None;
    }
    if let Some(boundary) = raw.find(['/', '?', '#']) {
        if boundary < colon {
            return None;
        }
    }
    Some(scheme)
}

fn append_query_fragment(
    mut href: String,
    query: Option<&str>,
    fragment_raw: Option<&str>,
    fragment_decoded: &Result<Option<String>, ()>,
) -> String {
    if let Some(q) = query {
        href.push('?');
        href.push_str(&encode_query(q));
    }
    if let Some(raw) = fragment_raw {
        if !raw.is_empty() {
            href.push('#');
            match fragment_decoded {
                Ok(Some(decoded)) => href.push_str(&encode_fragment(decoded)),
                _ => href.push_str(&encode_query(raw)),
            }
        }
    }
    href
}

fn allowed_scheme(scheme: &str, kind: LinkKind) -> bool {
    match kind {
        LinkKind::Image => matches!(scheme, "http" | "https"),
        _ => matches!(scheme, "http" | "https" | "mailto" | "tel"),
    }
}

fn resolve_link(
    ctx: &RenderContext<'_>,
    meta: &DocMeta,
    raw: &str,
    kind: LinkKind,
    line: usize,
    column: usize,
) -> Resolved {
    let raw = raw.trim();
    let mut out = Resolved::default();
    if raw.is_empty() {
        out.href = public_url(&ctx.config.site.base_path, &meta.route);
        return out;
    }
    if raw.chars().any(|c| c.is_control()) {
        out.href = "#".to_string();
        out.issues.push(ResolvedIssue {
            code: codes::LINK_UNSAFE.to_string(),
            message: format!("URL contains control characters: {raw:?}"),
            hint: Some("remove control characters from link targets".to_string()),
            hard: true,
        });
        return out;
    }
    if raw.starts_with("//") {
        out.href = "#".to_string();
        out.issues.push(ResolvedIssue {
            code: codes::LINK_UNSAFE.to_string(),
            message: format!("protocol-relative URL is not allowed: {raw:?}"),
            hint: Some("use an explicit https:// URL or a root-relative site path".to_string()),
            hard: true,
        });
        return out;
    }
    if let Some(scheme) = scheme_of(raw) {
        let scheme_lower = scheme.to_ascii_lowercase();
        if !allowed_scheme(&scheme_lower, kind) {
            out.href = "#".to_string();
            out.issues.push(ResolvedIssue {
                code: codes::LINK_UNSAFE.to_string(),
                message: format!("unsupported or unsafe URL scheme `{scheme}:`"),
                hint: Some("use https://, http://, mailto:, or tel:; javascript:, data:, file: and other schemes are rejected".to_string()),
                hard: true,
            });
            return out;
        }
        if raw.chars().any(|c| c.is_whitespace()) {
            out.href = "#".to_string();
            out.issues.push(ResolvedIssue {
                code: codes::LINK_UNSAFE.to_string(),
                message: "external URLs must not contain raw whitespace".to_string(),
                hint: Some("percent-encode spaces in URLs".to_string()),
                hard: true,
            });
            return out;
        }
        if matches!(scheme_lower.as_str(), "http" | "https") && url::Url::parse(raw).is_err() {
            out.href = "#".to_string();
            out.issues.push(ResolvedIssue {
                code: codes::LINK_UNSAFE.to_string(),
                message: format!("invalid external URL: {raw:?}"),
                hint: Some("use a complete http(s) URL with a host".to_string()),
                hard: true,
            });
            return out;
        }
        out.href = raw.to_string();
        out.external = true;
        return out;
    }

    let (path_raw, query, fragment_raw) = split_url(raw);
    let fragment_decoded = decode_fragment(fragment_raw);
    if fragment_decoded.is_err() {
        out.issues.push(ResolvedIssue {
            code: codes::LINK_ANCHOR.to_string(),
            message: format!("fragment is not valid UTF-8 percent-encoding: {raw:?}"),
            hint: Some("use a valid percent-encoded heading id".to_string()),
            hard: false,
        });
    }
    let fragment = fragment_decoded.clone().ok().flatten();
    let query = query.filter(|q| !q.is_empty());
    let fragment_raw = fragment_raw.filter(|f| !f.is_empty());

    let decoded_path = match percent_encoding::percent_decode_str(path_raw).decode_utf8() {
        Ok(s) => s.into_owned(),
        Err(_) => {
            out.href = raw.to_string();
            out.issues.push(ResolvedIssue {
                code: codes::LINK_UNRESOLVED.to_string(),
                message: format!("link path is not valid UTF-8 percent-encoding: {raw:?}"),
                hint: None,
                hard: false,
            });
            return out;
        }
    };
    if decoded_path.contains('\\') || decoded_path.chars().any(|c| c.is_control()) {
        out.href = raw.to_string();
        out.issues.push(ResolvedIssue {
            code: codes::LINK_UNRESOLVED.to_string(),
            message: format!("link path contains unsafe characters: {raw:?}"),
            hint: None,
            hard: false,
        });
        return out;
    }
    if kind == LinkKind::Image && decoded_path.is_empty() {
        out.href = raw.to_string();
        out.issues.push(ResolvedIssue {
            code: codes::LINK_IMAGE.to_string(),
            message: "image source is missing".to_string(),
            hint: Some("use an image file under public/ or the content directory".to_string()),
            hard: false,
        });
        return out;
    }

    if decoded_path.is_empty() {
        let mut href = String::new();
        if let Some(q) = query {
            href.push('?');
            href.push_str(&encode_query(q));
        }
        if let Some(raw_frag) = fragment_raw {
            href.push('#');
            match &fragment_decoded {
                Ok(Some(f)) => href.push_str(&encode_fragment(f)),
                _ => href.push_str(&encode_query(raw_frag)),
            }
        }
        if href.is_empty() {
            href = public_url(&ctx.config.site.base_path, &meta.route);
        }
        out.href = href;
        out.target_route = Some(meta.route.clone());
        out.fragment = fragment;
        return out;
    }

    let mut internal_decoded = decoded_path.clone();
    let base = ctx.config.site.base_path.as_str();
    if base != "/" && internal_decoded.starts_with('/') {
        let base_no_trailing = base.trim_end_matches('/');
        if internal_decoded == base_no_trailing {
            internal_decoded = "/".to_string();
        } else if let Some(rest) = internal_decoded.strip_prefix(base) {
            internal_decoded = format!("/{rest}");
        }
    }
    let Some(normalized) = normalize_internal_path(&meta.source_id, &internal_decoded) else {
        out.href = raw.to_string();
        out.issues.push(ResolvedIssue {
            code: codes::LINK_UNRESOLVED.to_string(),
            message: format!("link escapes the documentation root: {raw:?}"),
            hint: Some("relative links must stay inside the content directory; use a root-relative path for public assets".to_string()),
            hard: false,
        });
        return out;
    };
    let trailing = internal_decoded.ends_with('/') || decoded_path == ".";
    let mut target_route: Option<String> = None;
    let mut target_asset: Option<String> = None;
    let mut unresolved_hint: Option<String> = None;
    let mut draft = false;

    if normalized.to_ascii_lowercase().ends_with(".mdx") {
        out.href = raw.to_string();
        out.issues.push(ResolvedIssue {
            code: codes::LINK_MDX.to_string(),
            message: format!("unsupported `.mdx` link target: {raw:?}"),
            hint: Some("docforge executes Markdown only; rename the file to `.md` and use supported Markdown or directives".to_string()),
            hard: false,
        });
        return out;
    }
    let path_trim = normalized.trim_end_matches('/');
    let index = &ctx.index;
    if path_trim.to_ascii_lowercase().ends_with(".md") {
        if let Some((route, is_draft)) = index.source_paths.get(path_trim) {
            target_route = Some(route.clone());
            draft = *is_draft;
        } else if index
            .source_paths
            .keys()
            .any(|k| k.eq_ignore_ascii_case(path_trim))
        {
            unresolved_hint =
                Some("Markdown file paths are case-sensitive; check the filename".to_string());
        }
    } else {
        let route_candidate = if path_trim.ends_with(".html") {
            format!("/{path_trim}")
        } else if path_trim.is_empty() {
            "/".to_string()
        } else {
            format!("/{path_trim}/")
        };
        if let Some(target) = index.redirects.get(&route_candidate) {
            target_route = Some(target.clone());
        } else if index.routes.contains_key(&route_candidate) {
            target_route = Some(route_candidate);
        } else if index.draft_routes.contains(&route_candidate) {
            target_route = Some(route_candidate);
            draft = true;
        } else {
            let md_candidates: Vec<String> = if trailing || path_trim.is_empty() {
                if path_trim.is_empty() {
                    vec!["index.md".to_string()]
                } else {
                    vec![format!("{path_trim}/index.md")]
                }
            } else {
                vec![format!("{path_trim}.md"), format!("{path_trim}/index.md")]
            };
            for cand in md_candidates {
                if let Some((route, is_draft)) = index.source_paths.get(&cand) {
                    target_route = Some(route.clone());
                    draft = *is_draft;
                    break;
                }
            }
            if target_route.is_none() && !trailing && index.assets.contains(path_trim) {
                target_asset = Some(path_trim.to_string());
            }
        }
    }

    let _ = line;
    let _ = column;
    if let Some(asset) = target_asset {
        let href = public_url(&ctx.config.site.base_path, &format!("/{asset}"));
        out.href = append_query_fragment(href, query, fragment_raw, &fragment_decoded);
        return out;
    }
    let Some(route) = target_route else {
        out.href = raw.to_string();
        out.issues.push(ResolvedIssue {
            code: codes::LINK_UNRESOLVED.to_string(),
            message: if kind == LinkKind::Image {
                format!("unresolved image source: {raw:?}")
            } else {
                format!("unresolved local link: {raw:?}")
            },
            hint: unresolved_hint.or_else(|| {
                Some(if kind == LinkKind::Image {
                    "place the image in public/ or under the content directory and link it with a root-relative or source-relative path".to_string()
                } else {
                    "check the path and extension (.md links resolve to routes); direct links to drafts are not allowed in production".to_string()
                })
            }),
            hard: false,
        });
        return out;
    };

    if kind == LinkKind::Image {
        out.href = raw.to_string();
        out.issues.push(ResolvedIssue {
            code: codes::LINK_IMAGE.to_string(),
            message: format!("image source resolves to a page, not an image asset: {raw:?}"),
            hint: Some("use an image file under public/ or the content directory".to_string()),
            hard: false,
        });
        return out;
    }
    if draft && ctx.mode.is_production() {
        let href = public_url(&ctx.config.site.base_path, &route);
        out.href = append_query_fragment(href, query, fragment_raw, &fragment_decoded);
        out.target_route = Some(route);
        out.issues.push(ResolvedIssue {
            code: codes::LINK_DRAFT.to_string(),
            message: format!("link target is a draft page, which is excluded from production: {raw:?}"),
            hint: Some("publish the draft (remove `draft: true`) or remove the link; drafts are visible only in dev".to_string()),
            hard: true,
        });
        return out;
    }
    let href = public_url(&ctx.config.site.base_path, &route);
    out.href = append_query_fragment(href, query, fragment_raw, &fragment_decoded);
    if let Some(f) = fragment {
        out.target_route = Some(route);
        out.fragment = Some(f);
    }
    out
}

/// Normalise a content-relative or site-root path to a content-relative key.
fn normalize_internal_path(source_id: &str, decoded: &str) -> Option<String> {
    let root_relative = decoded.starts_with('/');
    let mut segments: Vec<&str> = Vec::new();
    if !root_relative {
        if let Some((dir, _)) = source_id.rsplit_once('/') {
            segments.extend(dir.split('/').filter(|s| !s.is_empty()));
        }
    }
    let trailing = decoded.ends_with('/');
    let body = decoded.trim_start_matches('/').trim_end_matches('/');
    for part in body.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            segments.pop()?;
        } else {
            segments.push(part);
        }
    }
    let mut normalized = segments.join("/");
    if trailing && !normalized.is_empty() {
        normalized.push('/');
    }
    Some(normalized)
}

fn offset_to_line_col(text: &str, offset: usize, base_line: usize) -> (usize, usize) {
    let off = offset.min(text.len());
    let prefix = &text[..off];
    let line = base_line + prefix.bytes().filter(|b| *b == b'\n').count();
    let col = prefix
        .rsplit('\n')
        .next()
        .map(|s| s.chars().count() + 1)
        .unwrap_or(1);
    (line, col)
}

#[derive(Debug)]
struct StepError {
    message: String,
    line: usize,
}

fn split_steps(children: &[Block]) -> Result<Vec<StepItem>, Vec<StepError>> {
    let mut steps: Vec<StepItem> = Vec::new();
    let mut errors: Vec<StepError> = Vec::new();
    let mut current: Option<StepItem> = None;
    for block in children {
        match block {
            Block::Directive(d) => {
                if let Some(cur) = current.as_mut() {
                    cur.blocks.push(Block::Directive(d.clone()));
                } else {
                    errors.push(StepError {
                        message: format!(
                            "`:::{name}` appears before the first `### Step title`",
                            name = d.name()
                        ),
                        line: d.line,
                    });
                }
            }
            Block::Markdown { line, text } => {
                let events: Vec<(Event<'_>, Range<usize>)> = Parser::new_ext(text, md_options())
                    .into_offset_iter()
                    .collect();
                let mut headings: Vec<(usize, usize, String)> = Vec::new();
                let mut i = 0;
                while i < events.len() {
                    if matches!(
                        events[i].0,
                        Event::Start(Tag::Heading {
                            level: HeadingLevel::H3,
                            ..
                        })
                    ) {
                        let start = events[i].1.start;
                        let mut j = i + 1;
                        while j < events.len()
                            && !matches!(events[j].0, Event::End(TagEnd::Heading(HeadingLevel::H3)))
                        {
                            j += 1;
                        }
                        let end = events.get(j).map(|(_, r)| r.end).unwrap_or(text.len());
                        headings.push((start, end, plain_text(&events, i + 1, j)));
                        i = j + 1;
                    } else {
                        i += 1;
                    }
                }
                if headings.is_empty() {
                    if let Some(cur) = current.as_mut() {
                        cur.blocks.push(Block::Markdown {
                            line: *line,
                            text: text.clone(),
                        });
                    } else if !text.trim().is_empty() {
                        let first = first_nonblank_line(text)
                            .map(|idx| line + idx)
                            .unwrap_or(*line);
                        errors.push(StepError {
                            message:
                                "steps may only contain `### Step title` sections and their content"
                                    .to_string(),
                            line: first,
                        });
                    }
                    continue;
                }
                let preamble = &text[..headings[0].0.min(text.len())];
                if !preamble.trim().is_empty() {
                    if let Some(cur) = current.as_mut() {
                        cur.blocks.push(Block::Markdown {
                            line: *line,
                            text: preamble.to_string(),
                        });
                    } else {
                        let first = first_nonblank_line(preamble)
                            .map(|idx| line + idx)
                            .unwrap_or(*line);
                        errors.push(StepError {
                            message: "text before the first `### Step title` is not allowed in a steps block".to_string(),
                            line: first,
                        });
                    }
                }
                for (h_idx, (_start, end, title)) in headings.iter().enumerate() {
                    if let Some(cur) = current.take() {
                        steps.push(cur);
                    }
                    let next_start = headings
                        .get(h_idx + 1)
                        .map(|(s, _, _)| *s)
                        .unwrap_or(text.len());
                    let content = if *end <= next_start {
                        &text[*end..next_start]
                    } else {
                        ""
                    };
                    let content_line = line + text[..*end].bytes().filter(|b| *b == b'\n').count();
                    let step = StepItem {
                        title: title.clone(),
                        blocks: if content.trim().is_empty() {
                            Vec::new()
                        } else {
                            vec![Block::Markdown {
                                line: content_line,
                                text: content.to_string(),
                            }]
                        },
                    };
                    current = Some(step);
                }
            }
        }
    }
    if let Some(cur) = current {
        steps.push(cur);
    }
    if errors.is_empty() && steps.is_empty() {
        errors.push(StepError {
            message: "steps requires at least one `### Step title` heading".to_string(),
            line: children
                .first()
                .map(|b| match b {
                    Block::Markdown { line, .. } => *line,
                    Block::Directive(d) => d.line,
                })
                .unwrap_or(1),
        });
    }
    if errors.is_empty() {
        Ok(steps)
    } else {
        Err(errors)
    }
}

fn first_nonblank_line(text: &str) -> Option<usize> {
    text.split('\n')
        .enumerate()
        .find(|(_, l)| !l.trim().is_empty())
        .map(|(i, _)| i)
}

fn autolink_text(text: &str) -> String {
    static URL_RE: OnceLock<Regex> = OnceLock::new();
    static EMAIL_RE: OnceLock<Regex> = OnceLock::new();
    let url_re = URL_RE
        .get_or_init(|| Regex::new(r#"(?i)(?:https?://|www\.)[^\s<>"']+"#).expect("URL regex"));
    let email_re = EMAIL_RE.get_or_init(|| {
        Regex::new(r#"(?i)[a-z0-9._%+\-]+@[a-z0-9\-]+(?:\.[a-z0-9\-]+)+"#).expect("email regex")
    });
    let mut url_ranges: Vec<(usize, usize)> = Vec::new();
    for m in url_re.find_iter(text) {
        let start = m.start();
        if text[..start]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '@' || c == '_')
        {
            continue;
        }
        let mut end = m.end();
        while end > start {
            let last = text[..end].chars().next_back().unwrap();
            let strip = match last {
                '.' | ',' | ':' | ';' | '!' | '?' => true,
                ')' => {
                    text[start..end].matches('(').count() < text[start..end].matches(')').count()
                }
                ']' => {
                    text[start..end].matches('[').count() < text[start..end].matches(']').count()
                }
                '}' => {
                    text[start..end].matches('{').count() < text[start..end].matches('}').count()
                }
                _ => false,
            };
            if strip {
                end -= last.len_utf8();
            } else {
                break;
            }
        }
        if end > start {
            url_ranges.push((start, end));
        }
    }
    let mut out = String::new();
    let mut cursor = 0usize;
    for (start, end) in &url_ranges {
        if *start < cursor {
            continue;
        }
        out.push_str(&escape_html(&text[cursor..*start]));
        let matched = &text[*start..*end];
        let href = if matched.to_ascii_lowercase().starts_with("www.") {
            format!("http://{matched}")
        } else {
            matched.to_string()
        };
        out.push_str(&format!(
            "<a class=\"external-link\" href=\"{}\">{}</a>",
            escape_attr(&href),
            escape_html(matched)
        ));
        cursor = *end;
    }
    let tail = &text[cursor..];
    let mut last = 0usize;
    for m in email_re.find_iter(tail) {
        let start = m.start();
        if tail[..start]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || matches!(c, '@' | '_' | '.' | '%' | '+' | '-'))
        {
            continue;
        }
        out.push_str(&escape_html(&tail[last..start]));
        let address = m.as_str();
        out.push_str(&format!(
            "<a class=\"external-link\" href=\"mailto:{}\">{}</a>",
            escape_attr(address),
            escape_html(address)
        ));
        last = m.end();
    }
    out.push_str(&escape_html(&tail[last..]));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ConfigOverrides, LoadedConfig};
    use crate::directives::parse_blocks;
    use std::collections::BTreeMap;
    use std::path::Path;

    fn config(root: &Path) -> LoadedConfig {
        LoadedConfig::load(root, None, &ConfigOverrides::default()).unwrap()
    }
    fn meta_for(source_id: &str) -> DocMeta {
        DocMeta {
            source_id: source_id.to_string(),
            source_rel: format!("{source_id}.md"),
            title: "Title".to_string(),
            description: None,
            order: None,
            sidebar_label: None,
            draft: false,
            hidden: false,
            route: if source_id.ends_with("/index") {
                format!(
                    "/{}/",
                    source_id.trim_end_matches("/index").trim_end_matches('/')
                )
            } else {
                format!("/{source_id}/")
            },
            redirect_from: vec![],
            title_from_heading: false,
        }
    }
    fn render(md: &str, meta: &DocMeta) -> RenderResult {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("docs")).unwrap();
        let loaded = config(tmp.path());
        let blocks = parse_blocks(md, 1, "docs/test.md").unwrap();
        let index = LinkIndex {
            routes: BTreeMap::from([(meta.route.clone(), meta.clone())]),
            all_docs: BTreeMap::from([(meta.source_id.clone(), meta.clone())]),
            source_paths: BTreeMap::from([(meta.source_rel.clone(), (meta.route.clone(), false))]),
            assets: Default::default(),
            redirects: Default::default(),
            draft_routes: Default::default(),
        };
        let highlighter = HighlightService::default();
        let ctx = RenderContext {
            config: &loaded.config,
            index: &index,
            highlighter: &highlighter,
            mode: BuildMode::Production,
        };
        render_document(meta, &blocks, "docs/test.md", &ctx)
    }

    #[test]
    fn headings_ids_toc_and_title_suppression() {
        let meta = meta_for("test");
        let r = render(
            "# Title\n\n## Setup\n\n### Setup\n\n## Setup-1\n\n##### Deep\n",
            &meta,
        );
        assert!(!r.body.contains("<h1"));
        let ids: Vec<_> = r
            .headings
            .iter()
            .map(|h| (h.text.as_str(), h.id.as_str(), h.level, h.toc))
            .collect();
        assert_eq!(ids[0], ("Setup", "setup", 2, true));
        assert_eq!(ids[1], ("Setup", "setup-1", 3, true));
        assert_eq!(ids[2], ("Setup-1", "setup-1-1", 2, true));
        assert_eq!(ids[3], ("Deep", "deep", 5, false));
    }

    #[test]
    fn nonmatching_h1_is_demoted() {
        let mut meta = meta_for("test");
        meta.title = "Other".to_string();
        let r = render("# Different\n\ntext\n", &meta);
        assert!(r.body.contains("<h2 id=\"different\""));
        assert!(!r.body.contains("<h1"));
    }

    #[test]
    fn gfm_tables_tasklists_strike_and_autolinks() {
        let meta = meta_for("test");
        let md = "| A | B |\n|---|:--:|\n| 1 | 2 |\n\n- [x] done\n- [ ] todo\n\n~~gone~~ and https://example.com/a?x=1. and www.example.com, and <me@example.com>.\n";
        let r = render(md, &meta);
        assert!(r.body.contains("<table>"));
        assert!(r.body.contains("<th scope=\"col\""));
        assert!(r.body.contains("class=\"task-list-checkbox\""));
        assert!(r.body.contains("<del>gone</del>"));
        assert!(r.body.contains("href=\"https://example.com/a?x=1\""));
        assert!(r.body.contains("href=\"http://www.example.com\""));
        assert!(r.body.contains("mailto:me@example.com"));
        assert!(r.body.contains("align-center"));
    }

    #[test]
    fn raw_html_is_displayed_not_executed() {
        let meta = meta_for("test");
        let r = render(
            "<div onclick=\"evil()\">hi</div>\n\ntext <script>alert(1)</script>\n",
            &meta,
        );
        assert!(r.body.contains("&lt;div onclick="));
        assert!(r.body.contains("&lt;script&gt;"));
        assert!(!r.body.contains("<script>"));
    }

    #[test]
    fn code_blocks_are_highlighted_escape_safe_and_preserve_copy_source() {
        let meta = meta_for("test");
        let md = "```rust\nfn main() { let x = \"<tag>\"; }\n```\n\n```nonsense\n<script>x</script>\n```\n";
        let r = render(md, &meta);
        assert!(r.body.contains("data-language=\"rust\""));
        assert!(r.body.contains("hl-keyword") || r.body.contains("hl-"));
        assert!(r.body.contains("&lt;script&gt;x&lt;/script&gt;"));
        assert!(r.body.contains("<pre class=\"code-raw\" hidden"));
    }

    #[test]
    fn callouts_tabs_steps_cards_render() {
        let meta = meta_for("test");
        let md = ":::note title=\"Important\"\nRequired.\n:::\n\n:::tabs\n:::tab title=\"macOS\"\n`brew`\n:::\n:::tab title=\"Linux\"\n`cargo`\n:::\n:::\n\n:::steps\n### Install\nDo it.\n### Configure\nSet it.\n:::\n\n:::cards\n:::card title=\"Quick\" href=\"#test\"\nStart here.\n:::\n:::\n";
        let r = render(md, &meta);
        assert!(r.body.contains("callout--note"));
        assert!(r.body.contains("role=\"tablist\""));
        assert!(r.body.contains("tabs-1-panel-0"));
        assert!(r.body.contains("<ol class=\"steps\">"));
        assert!(r.body.contains("step__title"));
        assert!(r.body.contains("class=\"cards\""));
        assert!(r.body.contains("class=\"card\" href="));
        assert!(r.headings.iter().any(|h| h.text == "Install" && !h.toc));
    }

    #[test]
    fn links_are_rewritten_and_audited() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("docs/guide")).unwrap();
        let loaded = config(tmp.path());
        let mut a = meta_for("guide/setup");
        a.route = "/guide/setup/".to_string();
        let mut b = meta_for("guide/index");
        b.route = "/guide/".to_string();
        let mut index = LinkIndex::default();
        index.routes.insert(a.route.clone(), a.clone());
        index.routes.insert(b.route.clone(), b.clone());
        index.all_docs.insert(a.source_id.clone(), a.clone());
        index.all_docs.insert(b.source_id.clone(), b.clone());
        index
            .source_paths
            .insert("guide/setup.md".to_string(), (a.route.clone(), false));
        index
            .source_paths
            .insert("guide/index.md".to_string(), (b.route.clone(), false));
        let blocks = parse_blocks(
            "[Up](index.md#top) [Root](/guide/) [Bad](/nope/) [External](https://example.com)\n",
            1,
            "docs/test.md",
        )
        .unwrap();
        let highlighter = HighlightService::default();
        let ctx = RenderContext {
            config: &loaded.config,
            index: &index,
            highlighter: &highlighter,
            mode: BuildMode::Production,
        };
        let r = render_document(&a, &blocks, "docs/guide/setup.md", &ctx);
        assert!(r.body.contains("href=\"/guide/#top\""));
        assert!(r.body.contains("href=\"/guide/\""));
        assert!(r.body.contains("href=\"https://example.com\""));
        assert_eq!(r.audits[0].target_route, "/guide/");
        assert_eq!(r.audits[0].fragment.as_deref(), Some("top"));
        assert!(r.issues.iter().any(|i| i.code == codes::LINK_UNRESOLVED));
    }

    #[test]
    fn unsafe_schemes_are_hard_errors() {
        let meta = meta_for("test");
        let r = render("[x](javascript:alert(1)) [y](data:text/html,x)\n", &meta);
        assert_eq!(
            r.issues
                .iter()
                .filter(|i| i.code == codes::LINK_UNSAFE)
                .count(),
            2
        );
        assert!(r.issues.iter().any(|i| i.hard));
        assert!(!r.body.contains("javascript:"));
    }

    #[test]
    fn step_structure_errors_are_reported() {
        let meta = meta_for("test");
        let r = render(":::steps\nNo heading here.\n:::\n", &meta);
        assert!(r
            .diagnostics
            .iter()
            .any(|d| d.code == codes::STEPS_STRUCTURE));
    }

    #[test]
    fn autolink_display_is_escaped() {
        let html = autolink_text("see https://example.com/?a=1&b=2 <script>");
        assert!(html.contains("href=\"https://example.com/?a=1&amp;b=2\""));
        assert!(html.contains("&lt;script&gt;"));
    }
}
