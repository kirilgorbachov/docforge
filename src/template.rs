//! Deterministic HTML templates for pages, redirects and themed 404 output.

use crate::assets::AssetBundle;
use crate::config::Config;
use crate::highlight::escape_html as esc;
use crate::model::{
    toc_from_headings, BuildMode, DocMeta, HeadingState, NavEntry, NavLink, NavModel,
};
use crate::slug::{encode_fragment, encode_path, public_url};

fn attr(value: &str) -> String {
    esc(value)
}

fn page_url(config: &Config, route: &str) -> String {
    public_url(&config.site.base_path, route)
}

/// Public helper for build-stage output (search indexing, redirects).
pub fn page_url_for_build(config: &Config, route: &str) -> String {
    page_url(config, route)
}

fn canonical(config: &Config, route: &str) -> Option<String> {
    config
        .site
        .url
        .as_ref()
        .map(|origin| format!("{origin}{}", page_url(config, route)))
}

fn edit_url(config: &Config, meta: &DocMeta) -> Option<String> {
    let template = config.site.edit_url.as_ref()?;
    if meta.source_id.starts_with("__") {
        return None;
    }
    let encoded = encode_path(&format!("/{}", meta.source_rel));
    let encoded = encoded.strip_prefix('/').unwrap_or(&encoded);
    Some(template.replace("{path}", encoded))
}

fn render_nav_link(
    link: &NavLink,
    config: &Config,
    active_route: &str,
    indent_class: &str,
) -> String {
    let active = link.route == active_route;
    format!(
        "<li class=\"nav-item\"><a class=\"nav-link{indent_class}{active_cls}\" href=\"{href}\"{current}>{label}</a></li>\n",
        indent_class = if indent_class.is_empty() { String::new() } else { format!(" {indent_class}") },
        active_cls = if active { " is-active" } else { "" },
        href = attr(&page_url(config, &link.route)),
        current = if active { " aria-current=\"page\"" } else { "" },
        label = esc(&link.title),
    )
}

fn entries_contain(entries: &[NavEntry], route: &str) -> bool {
    entries.iter().any(|entry| match entry {
        NavEntry::Page(link) => link.route == route,
        NavEntry::Section(section) => entries_contain(&section.items, route),
    })
}

fn first_entry_route(entries: &[NavEntry]) -> Option<&str> {
    for entry in entries {
        match entry {
            NavEntry::Page(link) => return Some(&link.route),
            NavEntry::Section(section) => {
                if let Some(route) = first_entry_route(&section.items) {
                    return Some(route);
                }
            }
        }
    }
    None
}

fn count_entries(entries: &[NavEntry]) -> usize {
    entries
        .iter()
        .map(|entry| match entry {
            NavEntry::Page(_) => 1,
            NavEntry::Section(section) => count_entries(&section.items),
        })
        .sum()
}

/// Large sites use a focused sidebar: only the branch containing the current
/// page is expanded in full; other sections become links to their first page
/// plus a page count. Small and medium sites render the complete tree.
const SPARSE_NAV_THRESHOLD: usize = 400;

fn render_collapsed_section(
    label: &str,
    items: &[NavEntry],
    config: &Config,
    css: &str,
) -> Option<String> {
    let route = first_entry_route(items)?;
    Some(format!(
        "<li class=\"nav-item nav-item--section\"><a class=\"{css}\" href=\"{}\"><span>{}</span><span class=\"nav-count\">{}</span></a></li>\n",
        attr(&page_url(config, route)),
        esc(label),
        count_entries(items)
    ))
}

fn render_entries(
    entries: &[NavEntry],
    config: &Config,
    active_route: &str,
    sparse: bool,
) -> String {
    let mut out = String::new();
    for entry in entries {
        match entry {
            NavEntry::Page(link) => out.push_str(&render_nav_link(link, config, active_route, "")),
            NavEntry::Section(section) => {
                if sparse && !entries_contain(&section.items, active_route) {
                    if let Some(html) = render_collapsed_section(
                        &section.label,
                        &section.items,
                        config,
                        "nav-subgroup__summary nav-subgroup__link",
                    ) {
                        out.push_str(&html);
                    }
                    continue;
                }
                let children = render_entries(&section.items, config, active_route, sparse);
                if children.trim().is_empty() {
                    continue;
                }
                out.push_str(&format!(
                    "<li class=\"nav-item nav-item--section\">\n<details class=\"nav-subgroup\" open>\n<summary class=\"nav-subgroup__summary\"><span>{}</span><span class=\"icon icon-chevron\" aria-hidden=\"true\"></span></summary>\n<ul class=\"nav-list nav-list--nested\">\n{}</ul>\n</details>\n</li>\n",
                    esc(&section.label),
                    children
                ));
            }
        }
    }
    out
}

fn render_sidebar(nav: &NavModel, config: &Config, active_route: &str) -> String {
    let sparse = nav.flat.len() > SPARSE_NAV_THRESHOLD;
    let mut out = String::new();
    if !nav.root_pages.is_empty() {
        out.push_str("<ul class=\"nav-list nav-list--root\">\n");
        for link in &nav.root_pages {
            out.push_str(&render_nav_link(link, config, active_route, ""));
        }
        out.push_str("</ul>\n");
    }
    for group in &nav.groups {
        if sparse && !entries_contain(&group.items, active_route) {
            if let Some(route) = first_entry_route(&group.items) {
                out.push_str(&format!(
                    "<div class=\"nav-group nav-group--collapsed\"><a class=\"nav-group__summary nav-group__link\" href=\"{}\"><span class=\"nav-group__label\">{}</span><span class=\"nav-count\">{}</span></a></div>\n",
                    attr(&page_url(config, route)),
                    esc(&group.label),
                    count_entries(&group.items)
                ));
                continue;
            }
        }
        let children = render_entries(&group.items, config, active_route, sparse);
        if children.trim().is_empty() {
            continue;
        }
        out.push_str(&format!(
            "<details class=\"nav-group\" open>\n<summary class=\"nav-group__summary\"><span class=\"nav-group__label\">{}</span><span class=\"icon icon-chevron\" aria-hidden=\"true\"></span></summary>\n<ul class=\"nav-list\">\n{}</ul>\n</details>\n",
            esc(&group.label),
            children
        ));
    }
    out
}

fn toc_links(toc: &[HeadingState]) -> String {
    let mut out = String::new();
    for h in toc {
        out.push_str(&format!(
            "<li class=\"toc__item toc__item--{level}\"><a class=\"toc__link\" href=\"#{id}\">{text}</a></li>\n",
            level = h.level,
            id = attr(&encode_fragment(&h.id)),
            text = esc(&h.text)
        ));
    }
    out
}

fn breadcrumbs(nav: &NavModel, meta: &DocMeta) -> (Vec<String>, String) {
    let mut trail = nav.find_group_path(&meta.route).unwrap_or_default();
    let label = meta.nav_label().to_string();
    if trail.is_empty() {
        trail.push(label.clone());
    } else {
        trail.push(label);
    }
    let data = if trail.len() > 1 {
        trail[..trail.len() - 1].join(" / ")
    } else {
        "Documentation".to_string()
    };
    (trail, data)
}

fn neighbours<'a>(nav: &'a NavModel, route: &str) -> (Option<&'a NavLink>, Option<&'a NavLink>) {
    if let Some(index) = nav.flat.iter().position(|p| p.route == route) {
        let prev = if index > 0 {
            nav.flat.get(index - 1)
        } else {
            None
        };
        let next = nav.flat.get(index + 1);
        (prev, next)
    } else {
        (None, None)
    }
}

/// Render one complete documentation page.
#[allow(clippy::too_many_arguments)]
pub fn render_page(
    config: &Config,
    assets: &AssetBundle,
    nav: &NavModel,
    meta: &DocMeta,
    headings: &[HeadingState],
    content_html: &str,
    mode: BuildMode,
) -> String {
    let base = config.site.base_path.as_str();
    let dev = mode.is_dev();
    let is_404 = meta.source_id == "__not_found";
    let toc = toc_from_headings(headings);
    let has_toc = !toc.is_empty();
    let (trail, breadcrumb_meta) = breadcrumbs(nav, meta);
    let (prev, next) = neighbours(nav, &meta.route);
    let sidebar = render_sidebar(nav, config, &meta.route);
    let title_suffix = if meta.title == config.site.title {
        config.site.title.clone()
    } else {
        format!("{} · {}", meta.title, config.site.title)
    };
    let description = meta
        .description
        .as_deref()
        .unwrap_or(config.site.description.as_str());
    let canonical = if is_404 {
        None
    } else {
        canonical(config, &meta.route)
    };
    let logo = config.theme.logo.as_ref().map(|raw| {
        let path = if raw.starts_with('/') {
            public_url(base, raw)
        } else {
            format!("{base}{raw}")
        };
        format!(
            "<img class=\"brand__logo\" src=\"{}\" alt=\"\" width=\"28\" height=\"28\">",
            attr(&path)
        )
    });
    let brand_mark = if logo.is_some() {
        String::new()
    } else {
        "<span class=\"brand__mark\" aria-hidden=\"true\"></span>".to_string()
    };
    let logo_html = logo.unwrap_or_default();
    let initial_theme = match config.theme.mode.as_str() {
        "dark" => "dark",
        _ => "light",
    };
    let repo = config.site.repository.as_ref().map(|url| {
        format!(
            "<a class=\"topbar__icon-link\" href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\" aria-label=\"GitHub repository\"><span class=\"icon icon-github\" aria-hidden=\"true\"></span></a>",
            attr(url)
        )
    }).unwrap_or_default();
    let search_ui = if config.search.enabled {
        "<button class=\"search-trigger\" type=\"button\" data-search-open aria-haspopup=\"dialog\" aria-controls=\"search-dialog\" aria-label=\"Search documentation\"><span class=\"icon icon-search\" aria-hidden=\"true\"></span><span class=\"search-trigger__label\">Search documentation…</span><kbd class=\"search-trigger__key\" data-search-key>Ctrl K</kbd></button>\n<noscript><span class=\"nojs-note\">Search needs JavaScript</span></noscript>\n".to_string()
    } else {
        String::new()
    };
    let search_dialog = if config.search.enabled {
        r#"<dialog class="search-dialog" id="search-dialog" aria-label="Search documentation">
  <div class="search-dialog__panel">
    <div class="search-dialog__search">
      <span class="icon icon-search search-dialog__icon" aria-hidden="true"></span>
      <input class="search-dialog__input" id="search-input" type="search" placeholder="Search documentation…" autocomplete="off" spellcheck="false" aria-controls="search-results" aria-describedby="search-status">
      <button class="search-dialog__close" type="button" data-search-close aria-label="Close search"><kbd>Esc</kbd></button>
    </div>
    <div class="search-dialog__body">
      <p class="search-dialog__status" id="search-status" role="status" aria-live="polite"></p>
      <ul class="search-results" id="search-results" role="list" aria-label="Search results"></ul>
    </div>
    <div class="search-dialog__footer"><span><kbd>↑</kbd><kbd>↓</kbd> navigate</span><span><kbd>↵</kbd> open</span><span><kbd>Esc</kbd> close</span></div>
  </div>
</dialog>"#
    } else {
        ""
    };
    let description_meta = if description.is_empty() {
        String::new()
    } else {
        format!(
            "  <meta name=\"description\" content=\"{}\">\n",
            attr(description)
        )
    };
    let canonical_meta = canonical
        .as_ref()
        .map(|u| format!("  <link rel=\"canonical\" href=\"{}\">\n", attr(u)))
        .unwrap_or_default();
    let og = canonical
        .as_ref()
        .map(|u| format!("  <meta property=\"og:url\" content=\"{}\">\n", attr(u)))
        .unwrap_or_default();
    let robots = if meta.draft {
        "  <meta name=\"robots\" content=\"noindex\">\n"
    } else {
        ""
    };
    let draft_banner = if dev && meta.draft {
        "<div class=\"draft-banner\" role=\"status\" data-pagefind-ignore><strong>Draft</strong> This page is excluded from production builds.</div>\n"
    } else {
        ""
    };
    let toc_mobile = if has_toc {
        format!(
            "<details class=\"toc-mobile\" data-pagefind-ignore>\n<summary class=\"toc-mobile__summary\"><span>On this page</span><span class=\"icon icon-chevron\" aria-hidden=\"true\"></span></summary>\n<nav class=\"toc-mobile__nav\" aria-label=\"On this page\"><ul class=\"toc__list\">\n{}</ul></nav>\n</details>\n",
            toc_links(&toc)
        )
    } else {
        String::new()
    };
    let toc_desktop = if has_toc {
        format!(
            "<aside class=\"toc toc--desktop\" aria-label=\"On this page\" data-pagefind-ignore>\n<nav class=\"toc__nav\"><p class=\"toc__title\">On this page</p><ul class=\"toc__list\">\n{}</ul></nav>\n</aside>\n",
            toc_links(&toc)
        )
    } else {
        String::new()
    };
    let layout_class = if has_toc {
        "content-layout has-toc"
    } else {
        "content-layout content-layout--no-toc"
    };
    let page_class = if meta.route == "/" {
        "page page--home"
    } else {
        "page page--docs"
    };
    let edit = edit_url(config, meta).map(|url| {
        format!(
            "<a class=\"edit-link\" href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\"><span class=\"icon icon-edit\" aria-hidden=\"true\"></span> Edit this page</a>\n",
            attr(&url)
        )
    }).unwrap_or_default();
    let pagination = if prev.is_some() || next.is_some() {
        let prev_html = match prev {
            Some(p) => format!(
                "<a class=\"pagination__link pagination__link--prev\" href=\"{}\" rel=\"prev\"><span class=\"pagination__eyebrow\"><span class=\"icon icon-arrow-left\" aria-hidden=\"true\"></span> Previous</span><span class=\"pagination__title\">{}</span></a>",
                attr(&page_url(config, &p.route)),
                esc(&p.title)
            ),
            None => "<span class=\"pagination__spacer\" aria-hidden=\"true\"></span>".to_string(),
        };
        let next_html = match next {
            Some(n) => format!(
                "<a class=\"pagination__link pagination__link--next\" href=\"{}\" rel=\"next\"><span class=\"pagination__eyebrow\">Next <span class=\"icon icon-arrow-right\" aria-hidden=\"true\"></span></span><span class=\"pagination__title\">{}</span></a>",
                attr(&page_url(config, &n.route)),
                esc(&n.title)
            ),
            None => "<span class=\"pagination__spacer\" aria-hidden=\"true\"></span>".to_string(),
        };
        format!(
            "<nav class=\"pagination\" aria-label=\"Pagination\">{prev_html}{next_html}</nav>\n"
        )
    } else {
        String::new()
    };
    let crumbs = trail
        .iter()
        .enumerate()
        .map(|(idx, label)| {
            if idx + 1 == trail.len() {
                format!("<li class=\"breadcrumbs__item\"><span class=\"breadcrumbs__label\" aria-current=\"page\">{}</span></li>", esc(label))
            } else {
                format!("<li class=\"breadcrumbs__item\"><span class=\"breadcrumbs__label\">{}</span></li>", esc(label))
            }
        })
        .collect::<String>();
    let description_html = if description.is_empty() {
        String::new()
    } else {
        format!("<p class=\"page-description\">{}</p>\n", esc(description))
    };
    let dev_attr = if dev { "true" } else { "false" };
    let favicon_href = format!("{base}{}", assets.favicon_path);
    let theme_href = format!("{base}{}", assets.theme_path);
    let boot_href = format!("{base}{}", assets.boot_path);
    let app_href = format!("{base}{}", assets.app_path);
    let home_href = base;
    let edit_section = if edit.is_empty() && pagination.is_empty() {
        String::new()
    } else {
        format!(
            "<footer class=\"page-footer\" data-pagefind-ignore>\n{edit}{pagination}</footer>\n"
        )
    };
    let dev_overlay = if dev {
        "<div class=\"dev-overlay\" data-dev-overlay hidden role=\"alert\" aria-live=\"assertive\"></div>\n"
    } else {
        ""
    };

    format!(
        r##"<!doctype html>
<html lang="{lang}" data-theme="{initial_theme}" data-theme-default="{theme_mode}" data-theme-preference="{theme_mode}" data-base-path="{base}" data-dev="{dev_attr}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="color-scheme" content="light dark">
  <meta name="generator" content="docforge {version}">
  <title>{title_suffix}</title>
{description_meta}{canonical_meta}{og}{robots}  <meta property="og:title" content="{title_attr}">
  <meta property="og:description" content="{description_attr}">
  <meta property="og:type" content="article">
  <meta property="og:site_name" content="{site_title_attr}">
  <meta name="twitter:card" content="summary">
  <link rel="icon" href="{favicon_href}" type="image/svg+xml">
  <script src="{boot_href}"></script>
  <link rel="stylesheet" href="{theme_href}">
  <script defer src="{app_href}"></script>
</head>
<body class="{page_class}">
  <a class="skip-link" href="#main-content">Skip to content</a>
  <header class="topbar" data-topbar>
    <div class="topbar__inner">
      <button class="icon-button topbar__menu" type="button" data-nav-toggle aria-controls="sidebar" aria-expanded="false" aria-label="Open navigation"><span class="icon icon-menu" aria-hidden="true"></span></button>
      <a class="brand" href="{home_href}" aria-label="{site_title_attr} home">{logo_html}{brand_mark}<span class="brand__name">{site_title}</span></a>
      <div class="topbar__actions">
        {search_ui}{repo}<button class="icon-button theme-toggle" type="button" data-theme-toggle aria-label="Switch theme" title="Switch theme"><span class="icon icon-theme" aria-hidden="true"></span></button>
      </div>
    </div>
  </header>
  <div class="shell">
    <aside class="sidebar" id="sidebar" data-sidebar aria-label="Documentation navigation">
      <div class="sidebar__scroll">
        <nav class="sidebar__nav" aria-label="Documentation">
{sidebar}        </nav>
      </div>
    </aside>
    <div class="sidebar-backdrop" data-sidebar-backdrop hidden></div>
    <div class="main-column">
      <div class="content-container">
        <nav class="breadcrumbs" aria-label="Breadcrumb"><ol class="breadcrumbs__list">{crumbs}</ol></nav>
        <div class="{layout_class}">
          <main class="main-content" id="main-content" tabindex="-1">
            <article class="article" data-pagefind-body>
              {draft_banner}<header class="page-header">
                <h1 class="page-title" data-pagefind-meta="title, breadcrumb[data-breadcrumb]" data-breadcrumb="{breadcrumb_meta_attr}">{title}</h1>
                {description_html}              </header>
              {toc_mobile}<div class="prose" data-content>
{content_html}              </div>
              {edit_section}            </article>
          </main>
          {toc_desktop}        </div>
      </div>
    </div>
  </div>
  {search_dialog}
  {dev_overlay}  <a class="toast" data-toast role="status" aria-live="polite" hidden></a>
</body>
</html>
"##,
        lang = attr(&config.site.language),
        initial_theme = initial_theme,
        theme_mode = attr(&config.theme.mode),
        base = attr(base),
        dev_attr = dev_attr,
        version = attr(&assets.version),
        title_suffix = esc(&title_suffix),
        title_attr = attr(&meta.title),
        description_meta = description_meta,
        canonical_meta = canonical_meta,
        og = og,
        robots = robots,
        description_attr = attr(description),
        site_title_attr = attr(&config.site.title),
        favicon_href = attr(&favicon_href),
        boot_href = attr(&boot_href),
        theme_href = attr(&theme_href),
        app_href = attr(&app_href),
        home_href = attr(home_href),
        logo_html = logo_html,
        brand_mark = brand_mark,
        site_title = esc(&config.site.title),
        search_ui = search_ui,
        repo = repo,
        sidebar = sidebar,
        crumbs = crumbs,
        layout_class = layout_class,
        page_class = page_class,
        draft_banner = draft_banner,
        title = esc(&meta.title),
        breadcrumb_meta_attr = attr(&breadcrumb_meta),
        description_html = description_html,
        toc_mobile = toc_mobile,
        content_html = content_html,
        edit_section = edit_section,
        toc_desktop = toc_desktop,
        search_dialog = search_dialog,
        dev_overlay = dev_overlay,
    )
}

/// Static redirect page: meta refresh, canonical link, readable fallback link.
pub fn render_redirect(
    config: &Config,
    assets: &AssetBundle,
    doc: &DocMeta,
    target_href: &str,
) -> String {
    let canonical = canonical(config, &doc.route);
    let canonical_meta = canonical
        .as_ref()
        .map(|u| format!("<link rel=\"canonical\" href=\"{}\">\n", attr(u)))
        .unwrap_or_default();
    let target_attr = attr(target_href);
    let lang = attr(&config.site.language);
    let theme_href = attr(&format!("{}{}", config.site.base_path, assets.theme_path));
    let no_index = "<meta name=\"robots\" content=\"noindex\">\n";
    format!(
        r##"<!doctype html>
<html lang="{lang}" data-theme="light" data-theme-default="{theme_mode}" data-theme-preference="{theme_mode}" data-base-path="{base}" data-dev="false">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="color-scheme" content="light dark">
  <title>Redirecting to {title} · {site}</title>
  <meta http-equiv="refresh" content="0; url={target_attr}">
  {canonical_meta}{no_index}<link rel="stylesheet" href="{theme_href}">
</head>
<body>
  <main class="content-container">
    <div class="prose">
      <h1>Redirecting…</h1>
      <p>This page has moved to <a href="{target_attr}">{title}</a>.</p>
    </div>
  </main>
</body>
</html>
"##,
        site = esc(&config.site.title),
        base = attr(&config.site.base_path),
        theme_mode = attr(&config.theme.mode),
        title = esc(&doc.title),
    )
}

/// Themed 404 page (served by static hosts / preview server at site mount root).
pub fn render_404(
    config: &Config,
    assets: &AssetBundle,
    nav: &NavModel,
    mode: BuildMode,
) -> String {
    let meta = DocMeta {
        source_id: "__not_found".to_string(),
        source_rel: "404.html".to_string(),
        title: "Page not found".to_string(),
        description: Some("The page you requested could not be found.".to_string()),
        order: None,
        sidebar_label: None,
        draft: false,
        hidden: true,
        route: "/404.html".to_string(),
        redirect_from: Vec::new(),
        title_from_heading: false,
    };
    let home = attr(&page_url(config, "/"));
    let content = format!(
        "<p>Sorry — we couldn’t find that page. It may have moved, or the link may be out of date.</p>\n<p><a href=\"{home}\">Back to the documentation home</a></p>\n",
    );
    render_page(config, assets, nav, &meta, &[], &content, mode)
}
