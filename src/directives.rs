//! Declarative Markdown container directives.
//!
//! Grammar (full details live in `docs/guide/components.md`):
//!
//! ```text
//! opener := up-to-3-spaces ":::" name *(sp / tab / attr) nl
//! closer := up-to-3-spaces ":::" *sp nl
//! attr   := key "=" (DQUOTE / SQUOTE) value (DQUOTE / SQUOTE)
//! ```
//!
//! A closer always closes the most recently opened directive. Directives are
//! only recognised outside fenced code blocks and outside indented code
//! (4+ spaces). Prefix a literal `:::` line with a backslash (`\:::`) and
//! Markdown will display it literally. Supported names are lowercase:
//! note, tip, warning, danger, tabs/tab, steps, cards/card.

use crate::diagnostics::{codes, Diagnostic};
use crate::slug::slugify_segment;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MAX_DIRECTIVE_DEPTH: usize = 16;
const HARD_DIRECTIVE_LIMIT: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Block {
    Markdown { line: usize, text: String },
    Directive(Directive),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalloutKind {
    Note,
    Tip,
    Warning,
    Danger,
}

impl CalloutKind {
    pub fn css(self) -> &'static str {
        match self {
            CalloutKind::Note => "note",
            CalloutKind::Tip => "tip",
            CalloutKind::Warning => "warning",
            CalloutKind::Danger => "danger",
        }
    }

    pub fn default_title(self) -> &'static str {
        match self {
            CalloutKind::Note => "Note",
            CalloutKind::Tip => "Tip",
            CalloutKind::Warning => "Warning",
            CalloutKind::Danger => "Danger",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DirectiveKind {
    Callout(CalloutKind),
    Tabs,
    Tab,
    Steps,
    Cards,
    Card,
    /// Kept in the AST so malformed input still balances its closing marker;
    /// parsing fails with a diagnostic and this node is never rendered.
    Unknown(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Directive {
    pub kind: DirectiveKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    /// 1-based line of the opening marker in the original source file.
    pub line: usize,
    pub children: Vec<Block>,
}

impl Directive {
    pub fn name(&self) -> &str {
        match &self.kind {
            DirectiveKind::Callout(CalloutKind::Note) => "note",
            DirectiveKind::Callout(CalloutKind::Tip) => "tip",
            DirectiveKind::Callout(CalloutKind::Warning) => "warning",
            DirectiveKind::Callout(CalloutKind::Danger) => "danger",
            DirectiveKind::Tabs => "tabs",
            DirectiveKind::Tab => "tab",
            DirectiveKind::Steps => "steps",
            DirectiveKind::Cards => "cards",
            DirectiveKind::Card => "card",
            DirectiveKind::Unknown(s) => s,
        }
    }
}

#[derive(Debug)]
struct Frame {
    kind: DirectiveKind,
    title: Option<String>,
    href: Option<String>,
    line: usize,
    children: Vec<Block>,
    markdown: Vec<String>,
    markdown_start: Option<usize>,
}

impl Frame {
    fn root() -> Self {
        Self {
            kind: DirectiveKind::Tabs, // unused
            title: None,
            href: None,
            line: 0,
            children: Vec::new(),
            markdown: Vec::new(),
            markdown_start: None,
        }
    }

    fn new(kind: DirectiveKind, title: Option<String>, href: Option<String>, line: usize) -> Self {
        Self {
            kind,
            title,
            href,
            line,
            children: Vec::new(),
            markdown: Vec::new(),
            markdown_start: None,
        }
    }

    fn push_line(&mut self, line_no: usize, line: &str) {
        if self.markdown_start.is_none() {
            self.markdown_start = Some(line_no);
        }
        self.markdown.push(line.to_string());
    }

    fn flush(&mut self) {
        if let Some(start) = self.markdown_start.take() {
            let text = self.markdown.join("\n");
            self.markdown.clear();
            self.children.push(Block::Markdown { line: start, text });
        }
    }

    fn into_directive(mut self) -> Directive {
        self.flush();
        Directive {
            kind: self.kind,
            title: self.title,
            href: self.href,
            line: self.line,
            children: self.children,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Fence {
    ch: char,
    len: usize,
}

fn fence_open(line: &str) -> Option<Fence> {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() && i < 3 && bytes[i] == b' ' {
        i += 1;
    }
    if i >= bytes.len() {
        return None;
    }
    let ch = bytes[i] as char;
    if ch != '`' && ch != '~' {
        return None;
    }
    let mut len = 0;
    while i + len < bytes.len() && bytes[i + len] == bytes[i] {
        len += 1;
    }
    if len < 3 {
        return None;
    }
    // Info strings for backtick fences may not contain a backtick.
    if ch == '`' && line[i + len..].contains('`') {
        return None;
    }
    Some(Fence { ch, len })
}

fn fence_closes(line: &str, fence: Fence) -> bool {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() && i < 3 && bytes[i] == b' ' {
        i += 1;
    }
    let mut len = 0;
    while i + len < bytes.len() && bytes[i + len] == fence.ch as u8 {
        len += 1;
    }
    if len < fence.len {
        return false;
    }
    line[i + len..].chars().all(|c| c == ' ' || c == '\t')
}

/// Returns Some((indent, rest)) when a line starts with up to three spaces and
/// three colons. Four-space-indented lines are Markdown code, not directives.
fn directive_candidate(line: &str) -> Option<(&str, &str)> {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i] == b' ' {
        i += 1;
    }
    if i > 3 || !line[i..].starts_with(":::") {
        return None;
    }
    let rest = &line[i + 3..];
    // A backslash immediately before the colons is a literal escape and does
    // not reach this function (the line starts with '\').
    Some((&line[..i], rest))
}

fn parse_attrs(input: &str) -> Result<Vec<(String, String)>, String> {
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut out: Vec<(String, String)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    while i < bytes.len() {
        if bytes[i] == b' ' || bytes[i] == b'\t' {
            i += 1;
            continue;
        }
        let key_start = i;
        if !(bytes[i].is_ascii_alphabetic() || bytes[i] == b'_') {
            return Err(format!("expected an attribute name at column {}", i + 1));
        }
        i += 1;
        while i < bytes.len()
            && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b'_')
        {
            i += 1;
        }
        let key = input[key_start..i].to_string();
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            return Err(format!(
                "attribute `{key}` must be written as {key}=\"value\""
            ));
        }
        i += 1;
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }
        if i >= bytes.len() || (bytes[i] != b'"' && bytes[i] != b'\'') {
            return Err(format!(
                "attribute `{key}` must use a single- or double-quoted value"
            ));
        }
        let quote = bytes[i];
        i += 1;
        let mut value = String::new();
        let mut closed = false;
        while i < bytes.len() {
            let b = bytes[i];
            if b == b'\\' {
                if i + 1 >= bytes.len() {
                    return Err(format!("attribute `{key}` ends with a dangling escape"));
                }
                let escaped = bytes[i + 1];
                match escaped {
                    b'\\' => value.push('\\'),
                    b'"' => value.push('"'),
                    b'\'' => value.push('\''),
                    b'n' => value.push('\n'),
                    b't' => value.push('\t'),
                    b'r' => value.push('\r'),
                    other => {
                        return Err(format!(
                            "attribute `{key}` has unsupported escape \\{}",
                            other as char
                        ));
                    }
                }
                i += 2;
                continue;
            }
            if b == quote {
                closed = true;
                i += 1;
                break;
            }
            // The source line is UTF-8; copy a complete UTF-8 character.
            let ch = input[i..].chars().next().expect("valid UTF-8 slice");
            value.push(ch);
            i += ch.len_utf8();
        }
        if !closed {
            return Err(format!(
                "attribute `{key}` has an unterminated quoted value"
            ));
        }
        if i < bytes.len() && bytes[i] != b' ' && bytes[i] != b'\t' {
            return Err(format!(
                "expected whitespace after the value of attribute `{key}`"
            ));
        }
        if seen.contains(&key) {
            return Err(format!("attribute `{key}` is specified more than once"));
        }
        seen.insert(key.clone());
        out.push((key, value));
    }
    Ok(out)
}

fn kind_from_name(name: &str) -> Option<DirectiveKind> {
    Some(match name {
        "note" => DirectiveKind::Callout(CalloutKind::Note),
        "tip" => DirectiveKind::Callout(CalloutKind::Tip),
        "warning" => DirectiveKind::Callout(CalloutKind::Warning),
        "danger" => DirectiveKind::Callout(CalloutKind::Danger),
        "tabs" => DirectiveKind::Tabs,
        "tab" => DirectiveKind::Tab,
        "steps" => DirectiveKind::Steps,
        "cards" => DirectiveKind::Cards,
        "card" => DirectiveKind::Card,
        _ => return None,
    })
}

fn attr_diag(path: &str, line: usize, message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(codes::DIRECTIVE_ATTR, message).at(path, Some(line), Some(1)).with_hint(
        "attributes are key=\"value\" pairs; only the documented attributes for each directive are allowed",
    )
}

struct ParsedOpen {
    frame: Frame,
    diagnostics: Vec<Diagnostic>,
}

fn parse_open(name: &str, rest: &str, line_no: usize, path: &str) -> ParsedOpen {
    let mut diagnostics = Vec::new();
    let attrs = match parse_attrs(rest) {
        Ok(a) => a,
        Err(e) => {
            diagnostics.push(attr_diag(path, line_no, e));
            Vec::new()
        }
    };
    let kind = match kind_from_name(name) {
        Some(k) => k,
        None => {
            diagnostics.push(
                Diagnostic::error(
                    codes::DIRECTIVE_UNKNOWN,
                    format!("unknown directive `:::{name}`"),
                )
                .at(path, Some(line_no), Some(1))
                .with_hint("supported directives: note, tip, warning, danger, tabs, tab, steps, cards, card"),
            );
            DirectiveKind::Unknown(name.to_string())
        }
    };
    let allowed: &[&str] = match &kind {
        DirectiveKind::Callout(_) => &["title"],
        DirectiveKind::Tab => &["title"],
        DirectiveKind::Card => &["title", "href"],
        _ => &[],
    };

    let mut title = None;
    let mut href = None;
    let mut seen: HashSet<String> = HashSet::new();
    for (key, value) in attrs {
        if !seen.insert(key.clone()) {
            continue;
        }
        if !allowed.contains(&key.as_str()) {
            let allowed_text = if allowed.is_empty() {
                "this directive takes no attributes".to_string()
            } else {
                format!("allowed attributes: {}", allowed.join(", "))
            };
            diagnostics.push(attr_diag(
                path,
                line_no,
                format!("attribute `{key}` is not allowed on `:::{name}`; {allowed_text}"),
            ));
            continue;
        }
        if key == "title" {
            let v = value.trim().to_string();
            if v.is_empty() || v.chars().any(|c| c.is_control()) {
                diagnostics.push(attr_diag(
                    path,
                    line_no,
                    "attribute `title` must be a non-empty single-line string",
                ));
            } else {
                title = Some(v);
            }
        } else if key == "href" {
            let v = value.trim().to_string();
            if v.is_empty() || v.chars().any(|c| c.is_control()) {
                diagnostics.push(attr_diag(
                    path,
                    line_no,
                    "attribute `href` must be a non-empty single-line link target",
                ));
            } else {
                href = Some(v);
            }
        }
    }

    match &kind {
        DirectiveKind::Tab if title.is_none() => diagnostics.push(
            Diagnostic::error(
                codes::DIRECTIVE_REQUIRED,
                "`:::{tab}` requires a quoted `title` attribute",
            )
            .at(path, Some(line_no), Some(1)),
        ),
        DirectiveKind::Card => {
            if title.is_none() {
                diagnostics.push(
                    Diagnostic::error(
                        codes::DIRECTIVE_REQUIRED,
                        "`:::card` requires a quoted `title` attribute",
                    )
                    .at(path, Some(line_no), Some(1)),
                );
            }
            if href.is_none() {
                diagnostics.push(
                    Diagnostic::error(
                        codes::DIRECTIVE_REQUIRED,
                        "`:::card` requires a quoted `href` attribute (the card's link target)",
                    )
                    .at(path, Some(line_no), Some(1)),
                );
            }
        }
        _ => {}
    }

    ParsedOpen {
        frame: Frame::new(kind, title, href, line_no),
        diagnostics,
    }
}

fn line_col_at(line: &str, col_byte: usize) -> (usize, usize) {
    let col = line[..col_byte.min(line.len())].chars().count() + 1;
    (1, col)
}

/// Parse the body of a document into a directive-aware block tree.
///
/// On any diagnostic the whole parse returns `Err`; a build never renders a
/// malformed directive tree. Source line numbers are absolute (the caller
/// passes the first body line number from frontmatter extraction).
pub fn parse_blocks(
    body: &str,
    body_start_line: usize,
    display_path: &str,
) -> Result<Vec<Block>, Vec<Diagnostic>> {
    // split('\n') preserves a final empty line, which matters for closing
    // fences; joining the stored lines reconstitutes the Markdown exactly.
    let lines: Vec<&str> = body.split('\n').collect();
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let mut stack: Vec<Frame> = vec![Frame::root()];
    let mut fence: Option<Fence> = None;

    for (idx, &raw_line) in lines.iter().enumerate() {
        let line_no = body_start_line + idx;
        // A tab is literal inside fenced code; keep all lines verbatim.
        if let Some(f) = fence {
            stack
                .last_mut()
                .expect("root frame")
                .push_line(line_no, raw_line);
            if fence_closes(raw_line, f) {
                fence = None;
            }
            continue;
        }
        if let Some(f) = fence_open(raw_line) {
            fence = Some(f);
            stack
                .last_mut()
                .expect("root frame")
                .push_line(line_no, raw_line);
            continue;
        }

        if let Some((indent, rest)) = directive_candidate(raw_line) {
            let trimmed = rest.trim_end();
            if trimmed.is_empty() {
                // Closer: exactly three colons (plus optional trailing spaces).
                if stack.len() == 1 {
                    let (_, col) = line_col_at(raw_line, indent.len());
                    diagnostics.push(
                        Diagnostic::error(
                            codes::DIRECTIVE_UNEXPECTED_CLOSE,
                            "unexpected `:::` closing marker with no open directive",
                        )
                        .at(display_path, Some(line_no), Some(col)),
                    );
                    stack
                        .last_mut()
                        .expect("root frame")
                        .push_line(line_no, raw_line);
                    continue;
                }
                let frame = stack.pop().expect("non-root frame");
                let directive = frame.into_directive();
                let parent = stack.last_mut().expect("root frame");
                parent.flush();
                parent.children.push(Block::Directive(directive));
                continue;
            }
            if !rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
                let (_, col) = line_col_at(raw_line, indent.len());
                diagnostics.push(
                    Diagnostic::error(
                        codes::DIRECTIVE_ATTR,
                        "malformed directive: expected a directive name after `:::`".to_string(),
                    )
                    .at(display_path, Some(line_no), Some(col))
                    .with_hint(
                        "example: `:::note title=\"Important\"`; use `\\:::` for literal text",
                    ),
                );
                stack
                    .last_mut()
                    .expect("root frame")
                    .push_line(line_no, raw_line);
                continue;
            }
            // Split name from attribute text.
            let name_end = rest
                .find(|c: char| c.is_whitespace() || c == '=' || c == ':')
                .unwrap_or(rest.len());
            let name = &rest[..name_end];
            let after = &rest[name_end..];
            if !after.is_empty() && !after.starts_with(|c: char| c.is_whitespace()) {
                diagnostics.push(
                    Diagnostic::error(
                        codes::DIRECTIVE_ATTR,
                        format!("malformed directive `:::{name}`: expected whitespace before attributes"),
                    )
                    .at(display_path, Some(line_no), Some(indent.len() + name_end + 4)),
                );
                stack
                    .last_mut()
                    .expect("root frame")
                    .push_line(line_no, raw_line);
                continue;
            }
            // A valid directive name is ASCII letters/digits/_/- and must not
            // contain separators that were swallowed by the split above.
            let valid_name = !name.is_empty()
                && name.as_bytes()[0].is_ascii_alphabetic()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            let open = if valid_name {
                parse_open(name, after, line_no, display_path)
            } else {
                let mut p = parse_open("", after, line_no, display_path);
                // parse_open will also report the unknown name; keep only one
                // unknown-directive diagnostic.
                p.diagnostics.retain(|d| d.code != codes::DIRECTIVE_UNKNOWN);
                diagnostics.push(
                    Diagnostic::error(
                        codes::DIRECTIVE_UNKNOWN,
                        format!("invalid directive name `:::{name}`"),
                    )
                    .at(display_path, Some(line_no), Some(indent.len() + 4))
                    .with_hint("directive names are lowercase ASCII letters, digits, '-' and '_'"),
                );
                p
            };
            diagnostics.extend(open.diagnostics);
            if stack.len() > HARD_DIRECTIVE_LIMIT {
                diagnostics.push(
                    Diagnostic::error(
                        codes::DIRECTIVE_DEPTH,
                        format!(
                            "directive nesting exceeds the hard limit of {HARD_DIRECTIVE_LIMIT}"
                        ),
                    )
                    .at(display_path, Some(line_no), Some(1)),
                );
                return Err(finalize_diagnostics(diagnostics));
            }
            if stack.len() > MAX_DIRECTIVE_DEPTH {
                diagnostics.push(
                    Diagnostic::error(
                        codes::DIRECTIVE_DEPTH,
                        format!(
                            "directive nesting exceeds the maximum depth of {MAX_DIRECTIVE_DEPTH}"
                        ),
                    )
                    .at(display_path, Some(line_no), Some(1))
                    .with_hint("flatten deeply nested notes/tabs; Markdown inside directives is still fully supported"),
                );
            }
            // Flush the parent's Markdown before opening the child.
            stack.last_mut().expect("root frame").flush();
            stack.push(open.frame);
            continue;
        }

        stack
            .last_mut()
            .expect("root frame")
            .push_line(line_no, raw_line);
    }

    // Unclosed directives: report every still-open marker from innermost out.
    while stack.len() > 1 {
        let frame = stack.pop().expect("non-root frame");
        diagnostics.push(
            Diagnostic::error(
                codes::DIRECTIVE_UNCLOSED,
                format!("unclosed directive `:::{name}` opened here", name = frame.kind_name()),
            )
            .at(display_path, Some(frame.line), Some(1))
            .with_hint("close it with a line containing only `:::`; closers always match the most recent open directive"),
        );
    }
    let root = stack.pop().expect("root frame");
    let mut blocks = root.into_directive().children;

    validate_structure(&blocks, None, display_path, &mut diagnostics);
    if diagnostics.is_empty() {
        // Light normalisation: drop leading/trailing purely-empty Markdown
        // chunks, but never change text or line anchors.
        blocks.retain(|b| !matches!(b, Block::Markdown { text, .. } if text.trim().is_empty()));
        Ok(blocks)
    } else {
        Err(finalize_diagnostics(diagnostics))
    }
}

impl Frame {
    fn kind_name(&self) -> &str {
        match &self.kind {
            DirectiveKind::Callout(CalloutKind::Note) => "note",
            DirectiveKind::Callout(CalloutKind::Tip) => "tip",
            DirectiveKind::Callout(CalloutKind::Warning) => "warning",
            DirectiveKind::Callout(CalloutKind::Danger) => "danger",
            DirectiveKind::Tabs => "tabs",
            DirectiveKind::Tab => "tab",
            DirectiveKind::Steps => "steps",
            DirectiveKind::Cards => "cards",
            DirectiveKind::Card => "card",
            DirectiveKind::Unknown(s) => s,
        }
    }
}

fn finalize_diagnostics(mut diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    diagnostics.sort_by(|a, b| {
        (a.path.as_deref(), a.line, a.column, &a.code).cmp(&(
            b.path.as_deref(),
            b.line,
            b.column,
            &b.code,
        ))
    });
    diagnostics.dedup_by(|a, b| a.code == b.code && a.line == b.line && a.message == b.message);
    diagnostics
}

fn validate_structure(
    blocks: &[Block],
    parent: Option<&DirectiveKind>,
    path: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for block in blocks {
        let Block::Directive(d) = block else { continue };
        match &d.kind {
            DirectiveKind::Tab => {
                if !matches!(parent, Some(DirectiveKind::Tabs)) {
                    diagnostics.push(
                        Diagnostic::error(
                            codes::DIRECTIVE_STRUCTURE,
                            "`:::tab` may only appear as a direct child of `:::tabs`",
                        )
                        .at(path, Some(d.line), Some(1)),
                    );
                }
            }
            DirectiveKind::Card => {
                if !matches!(parent, Some(DirectiveKind::Cards)) {
                    diagnostics.push(
                        Diagnostic::error(
                            codes::DIRECTIVE_STRUCTURE,
                            "`:::card` may only appear as a direct child of `:::cards`",
                        )
                        .at(path, Some(d.line), Some(1)),
                    );
                }
                if let Some((line, _)) = first_directive(&d.children) {
                    diagnostics.push(
                        Diagnostic::error(
                            codes::DIRECTIVE_STRUCTURE,
                            "directives are not allowed inside `:::card` because the whole card is already an ordinary link",
                        )
                        .at(path, Some(line), Some(1))
                        .with_hint("use Markdown text, lists, or code inside a card; put interactive components outside the card"),
                    );
                }
            }
            DirectiveKind::Tabs => validate_container(d, true, diagnostics, path),
            DirectiveKind::Cards => validate_container(d, false, diagnostics, path),
            _ => {}
        }
        validate_structure(&d.children, Some(&d.kind), path, diagnostics);
    }
}

fn first_directive(blocks: &[Block]) -> Option<(usize, &Directive)> {
    for block in blocks {
        if let Block::Directive(d) = block {
            return Some((d.line, d));
        }
    }
    None
}

fn validate_container(d: &Directive, is_tabs: bool, diagnostics: &mut Vec<Diagnostic>, path: &str) {
    let child_word = if is_tabs { "tab" } else { "card" };
    let mut count = 0usize;
    for child in &d.children {
        match child {
            Block::Directive(c) => {
                let ok = if is_tabs {
                    matches!(c.kind, DirectiveKind::Tab)
                } else {
                    matches!(c.kind, DirectiveKind::Card)
                };
                if ok {
                    count += 1;
                } else {
                    diagnostics.push(
                        Diagnostic::error(
                            codes::DIRECTIVE_STRUCTURE,
                            format!(
                                "`:::{name}` may only contain `:::{child_word}` directives as direct children",
                                name = d.name()
                            ),
                        )
                        .at(path, Some(c.line), Some(1)),
                    );
                }
            }
            Block::Markdown { text, line } if !text.trim().is_empty() => {
                let first_nonblank = text
                    .split('\n')
                    .enumerate()
                    .find(|(_, l)| !l.trim().is_empty())
                    .map(|(i, _)| line + i)
                    .unwrap_or(*line);
                diagnostics.push(
                    Diagnostic::error(
                        codes::DIRECTIVE_STRUCTURE,
                        format!(
                            "`:::{name}` may only contain `:::{child_word}` directives; found Markdown text instead",
                            name = d.name()
                        ),
                    )
                    .at(path, Some(first_nonblank), Some(1)),
                );
            }
            _ => {}
        }
    }
    if count == 0 {
        diagnostics.push(
            Diagnostic::error(
                codes::DIRECTIVE_REQUIRED,
                format!(
                    "`:::{name}` requires at least one `:::{child_word}` child",
                    name = d.name()
                ),
            )
            .at(path, Some(d.line), Some(1)),
        );
    }
    if is_tabs {
        let mut seen: HashSet<String> = HashSet::new();
        for child in &d.children {
            if let Block::Directive(c) = child {
                if c.kind == DirectiveKind::Tab {
                    let label = c.title.clone().unwrap_or_default();
                    if !label.is_empty() && !seen.insert(label.clone()) {
                        diagnostics.push(
                            Diagnostic::error(
                                codes::DIRECTIVE_STRUCTURE,
                                format!("duplicate tab title {label:?}; tab titles must be unique within a tabs block"),
                            )
                            .at(path, Some(c.line), Some(1)),
                        );
                    }
                }
            }
        }
    }
}

/// Plain-text helpers used by docs/tests and title extraction.
pub fn collect_directive_blocks(blocks: &[Block]) -> Vec<&Directive> {
    fn walk<'a>(blocks: &'a [Block], out: &mut Vec<&'a Directive>) {
        for b in blocks {
            if let Block::Directive(d) = b {
                out.push(d);
                walk(&d.children, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(blocks, &mut out);
    out
}

/// Heading helpers for TOC/steps.
pub fn heading_slug_for_step(title: &str) -> String {
    let s = slugify_segment(title);
    if s.is_empty() {
        "step".to_string()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Vec<Block>, Vec<Diagnostic>> {
        parse_blocks(text, 1, "docs/test.md")
    }

    #[test]
    fn callout_with_attributes_and_nested_markdown() {
        let blocks =
            parse(":::note title=\"Important \\\"thing\\\"\"\nHello **world**.\n:::\n").unwrap();
        assert_eq!(blocks.len(), 1);
        let Block::Directive(d) = &blocks[0] else {
            panic!()
        };
        assert_eq!(d.kind, DirectiveKind::Callout(CalloutKind::Note));
        assert_eq!(d.title.as_deref(), Some("Important \"thing\""));
        assert!(
            matches!(&d.children[0], Block::Markdown { text, .. } if text.contains("Hello **world**."))
        );
    }

    #[test]
    fn nested_tabs_and_closing_most_recent() {
        let src = ":::tabs\n:::tab title=\"macOS\"\n`brew`\n:::\n:::tab title=\"Linux\"\nInner\n:::note\nNested\n:::\n:::\n:::\n";
        let blocks = parse(src).unwrap();
        let Block::Directive(tabs) = &blocks[0] else {
            panic!()
        };
        assert_eq!(
            tabs.children
                .iter()
                .filter(|b| matches!(b, Block::Directive(d) if d.kind == DirectiveKind::Tab))
                .count(),
            2
        );
        let Block::Directive(tab2) = &tabs.children[1] else {
            panic!()
        };
        assert!(tab2.children.iter().any(|b| matches!(b, Block::Directive(d) if d.kind == DirectiveKind::Callout(CalloutKind::Note))));
    }

    #[test]
    fn fenced_and_indented_and_escaped_directives_stay_literal() {
        let src =
            "```md\n:::note\nInside fence\n:::\n```\n\n    :::note\n    indented\n\n\\:::note\n";
        let blocks = parse(src).unwrap();
        assert_eq!(blocks.len(), 1);
        assert!(
            matches!(&blocks[0], Block::Markdown { text, .. } if text.contains(":::note") && text.contains("\\:::note"))
        );
    }

    #[test]
    fn unknown_directive_and_unclosed_are_errors() {
        let err = parse(":::bogus\nx\n:::\n").unwrap_err();
        assert!(err.iter().any(|d| d.code == codes::DIRECTIVE_UNKNOWN));
        let err = parse(":::note\nx\n").unwrap_err();
        assert!(err.iter().any(|d| d.code == codes::DIRECTIVE_UNCLOSED));
        let err = parse(":::\n").unwrap_err();
        assert!(err
            .iter()
            .any(|d| d.code == codes::DIRECTIVE_UNEXPECTED_CLOSE));
    }

    #[test]
    fn attr_validation_rejects_unquoted_unknown_and_missing() {
        let err = parse(":::note title=oops\nx\n:::\n").unwrap_err();
        assert!(err.iter().any(|d| d.code == codes::DIRECTIVE_ATTR));
        let err = parse(":::note href=\"/x\"\nx\n:::\n").unwrap_err();
        assert!(err
            .iter()
            .any(|d| d.code == codes::DIRECTIVE_ATTR && d.message.contains("not allowed")));
        let err = parse(":::card title=\"No href\"\nx\n:::\n").unwrap_err();
        assert!(err.iter().any(|d| d.code == codes::DIRECTIVE_REQUIRED));
    }

    #[test]
    fn structure_rules() {
        let err = parse(":::tab title=\"x\"\nhi\n:::\n").unwrap_err();
        assert!(err.iter().any(|d| d.code == codes::DIRECTIVE_STRUCTURE));
        let err = parse(":::tabs\nstray text\n:::tab title=\"x\"\ny\n:::\n:::\n").unwrap_err();
        assert!(err.iter().any(|d| d.code == codes::DIRECTIVE_STRUCTURE));
        let err = parse(":::cards\n:::note\nx\n:::\n:::\n").unwrap_err();
        assert!(err.iter().any(|d| d.code == codes::DIRECTIVE_STRUCTURE));
        let err = parse(":::cards\n:::card title=\"x\" href=\"/x\"\n:::tabs\n:::tab title=\"a\"\na\n:::\n:::\n:::\n:::\n").unwrap_err();
        assert!(err
            .iter()
            .any(|d| d.code == codes::DIRECTIVE_STRUCTURE && d.message.contains("card")));
    }

    #[test]
    fn depth_is_bounded() {
        let mut src = String::new();
        for _ in 0..18 {
            src.push_str(":::note\n");
        }
        src.push_str("deep\n");
        for _ in 0..18 {
            src.push_str(":::\n");
        }
        let err = parse(&src).unwrap_err();
        assert!(err.iter().any(|d| d.code == codes::DIRECTIVE_DEPTH));
    }

    #[test]
    fn duplicate_tab_titles_are_rejected() {
        let err =
            parse(":::tabs\n:::tab title=\"Same\"\na\n:::\n:::tab title=\"Same\"\nb\n:::\n:::\n")
                .unwrap_err();
        assert!(err
            .iter()
            .any(|d| d.code == codes::DIRECTIVE_STRUCTURE && d.message.contains("duplicate tab")));
    }

    #[test]
    fn line_numbers_are_absolute() {
        let err = parse_blocks("ok\n:::note\nx\n", 40, "docs/x.md").unwrap_err();
        assert_eq!(err[0].line, Some(41));
        let err = parse_blocks(":::note title=x\n", 10, "docs/x.md").unwrap_err();
        assert_eq!(err[0].line, Some(10));
    }
}
