//! YAML frontmatter extraction and typed validation.

use crate::diagnostics::{codes, Diagnostic};
use crate::slug::normalize_frontmatter_slug;
use serde::Deserialize;

pub const MAX_DOCUMENT_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_ASSET_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Frontmatter {
    pub title: Option<String>,
    pub description: Option<String>,
    pub order: Option<i64>,
    pub sidebar_label: Option<String>,
    /// Canonical mount-relative route, leading and trailing slash included.
    pub slug: Option<String>,
    pub draft: bool,
    pub hidden: bool,
    /// Raw `redirect_from` values; normalised and collision-checked by routing.
    pub redirect_from: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawFrontmatter {
    title: Option<String>,
    description: Option<String>,
    order: Option<i64>,
    sidebar_label: Option<String>,
    slug: Option<String>,
    draft: Option<bool>,
    hidden: Option<bool>,
    redirect_from: Option<Vec<String>>,
}

#[derive(Debug)]
pub struct DocumentSource {
    pub frontmatter: Frontmatter,
    /// First line of the Markdown body in the original file (1-based).
    pub body_start_line: usize,
    pub body: String,
}

/// Normalise a source file before parsing: strip a UTF-8 BOM and convert CRLF /
/// lone CR line endings to LF without changing line numbers.
pub fn normalize_source(source: &str) -> String {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    if source.contains('\r') {
        source.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        source.to_string()
    }
}

/// Split and validate optional frontmatter. Returns the frontmatter object,
/// body (LF-normalised), and body start line.
pub fn parse_document(raw: &str, display_path: &str) -> Result<DocumentSource, Vec<Diagnostic>> {
    let source = normalize_source(raw);
    let mut lines: Vec<&str> = source.split('\n').collect();
    // A trailing newline yields a final empty element; it is real body text.
    let first = lines.first().copied().unwrap_or("");

    if first.trim_end() != "---" {
        return Ok(DocumentSource {
            frontmatter: Frontmatter::default(),
            body_start_line: 1,
            body: source,
        });
    }

    let mut closing = None;
    for (idx, line) in lines.iter().enumerate().skip(1) {
        let trimmed = line.trim_end();
        if trimmed == "---" || trimmed == "..." {
            closing = Some(idx);
            break;
        }
    }
    let Some(closing) = closing else {
        return Err(vec![Diagnostic::error(
            codes::FRONTMATTER_YAML,
            "unterminated YAML frontmatter (missing closing `---`)",
        )
        .at(display_path, Some(1), Some(1))
        .with_hint("close the frontmatter with a line containing only `---`")]);
    };

    let yaml = lines[1..closing].join("\n");
    let frontmatter = parse_yaml(&yaml, display_path)?;
    // The delimiter lines are consumed; preserve the body exactly (line endings
    // have already been normalised).
    let body = if closing + 1 < lines.len() {
        let tail = lines.split_off(closing + 1);
        tail.join("\n")
    } else {
        String::new()
    };
    Ok(DocumentSource {
        frontmatter,
        body_start_line: closing + 2,
        body,
    })
}

fn parse_yaml(yaml: &str, display_path: &str) -> Result<Frontmatter, Vec<Diagnostic>> {
    if yaml.trim().is_empty() {
        return Ok(Frontmatter::default());
    }
    let raw: RawFrontmatter = match serde_yaml_ng::from_str(yaml) {
        Ok(v) => v,
        Err(err) => {
            let msg = err.to_string();
            let location = err.location();
            let mut diag = Diagnostic::error(
                codes::FRONTMATTER_YAML,
                format!("invalid frontmatter: {msg}"),
            )
            .at(display_path, None, None);
            if let Some(loc) = location {
                // YAML locations are zero-based; the YAML block starts on file
                // line 2 (line 1 is the opening delimiter).
                diag.line = Some(loc.line() + 2);
                diag.column = Some(loc.column() + 1);
            }
            if msg.contains("unknown field") {
                diag.code = codes::FRONTMATTER_VALUE.to_string();
                diag.hint = Some(
                    "supported frontmatter keys: title, description, order, sidebar_label, slug, draft, hidden, redirect_from"
                        .to_string(),
                );
            } else if msg.contains("invalid type") || msg.contains("invalid value") {
                diag.code = codes::FRONTMATTER_VALUE.to_string();
            }
            return Err(vec![diag]);
        }
    };

    let mut diags = Vec::new();
    let clean_title = clean_optional(raw.title, "title", true, display_path, &mut diags);
    let clean_description = clean_optional(
        raw.description,
        "description",
        false,
        display_path,
        &mut diags,
    );
    let clean_sidebar = clean_optional(
        raw.sidebar_label,
        "sidebar_label",
        true,
        display_path,
        &mut diags,
    );

    let mut slug = None;
    if let Some(raw_slug) = raw.slug {
        match normalize_frontmatter_slug(&raw_slug) {
            Ok(normalized) => slug = Some(normalized),
            Err(e) => diags.push(
                Diagnostic::error(codes::FRONTMATTER_VALUE, format!("invalid slug: {e}"))
                    .at(display_path, None, None)
                    .with_hint("examples: `/setup/installation/`, `/api/authentication/`; routes are lowercase and always end with `/`"),
            ),
        }
    }

    let mut redirect_from = raw.redirect_from.unwrap_or_default();
    for value in &mut redirect_from {
        *value = value.trim().to_string();
        if value.is_empty() || !value.starts_with('/') {
            diags.push(
                Diagnostic::error(
                    codes::FRONTMATTER_VALUE,
                    format!("invalid redirect_from entry {value:?}: expected a site-relative route starting with '/'"),
                )
                .at(display_path, None, None),
            );
        }
    }

    if !diags.is_empty() {
        return Err(diags);
    }

    Ok(Frontmatter {
        title: clean_title,
        description: clean_description,
        order: raw.order,
        sidebar_label: clean_sidebar,
        slug,
        draft: raw.draft.unwrap_or(false),
        hidden: raw.hidden.unwrap_or(false),
        redirect_from,
    })
}

fn clean_optional(
    value: Option<String>,
    field: &str,
    must_be_nonempty: bool,
    display_path: &str,
    diags: &mut Vec<Diagnostic>,
) -> Option<String> {
    let value = value?;
    let trimmed = value.trim().to_string();
    if trimmed.is_empty() {
        if must_be_nonempty {
            diags.push(
                Diagnostic::error(
                    codes::META_INVALID,
                    format!("frontmatter field `{field}` must not be empty"),
                )
                .at(display_path, None, None),
            );
        }
        return None;
    }
    if trimmed.chars().any(|c| c == '\n' || c == '\r') {
        diags.push(
            Diagnostic::error(
                codes::META_INVALID,
                format!("frontmatter field `{field}` must be a single line"),
            )
            .at(display_path, None, None),
        );
        return None;
    }
    Some(trimmed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_frontmatter_and_body_line() {
        let src = "---\ntitle: Installation\ndescription: Install it.\norder: 20\nsidebar_label: Install\nslug: /setup/installation/\ndraft: false\nhidden: true\nredirect_from:\n  - /old/\n---\n\n# Installation\n\nBody\n";
        let doc = parse_document(src, "docs/install.md").unwrap();
        assert_eq!(doc.frontmatter.title.as_deref(), Some("Installation"));
        assert_eq!(doc.frontmatter.order, Some(20));
        assert_eq!(
            doc.frontmatter.slug.as_deref(),
            Some("/setup/installation/")
        );
        assert!(doc.frontmatter.hidden);
        assert_eq!(doc.frontmatter.redirect_from, vec!["/old/"]);
        assert_eq!(doc.body_start_line, 12);
        assert!(doc.body.starts_with("\n# Installation"));
    }

    #[test]
    fn no_frontmatter_is_all_body() {
        let doc = parse_document("# Hello\n", "docs/a.md").unwrap();
        assert_eq!(doc.frontmatter.title, None);
        assert_eq!(doc.body_start_line, 1);
        assert_eq!(doc.body, "# Hello\n");
    }

    #[test]
    fn unknown_keys_are_rejected() {
        let src = "---\ntitel: Typo\n---\nBody\n";
        let err = parse_document(src, "docs/a.md").unwrap_err();
        assert_eq!(err[0].code, codes::FRONTMATTER_VALUE);
        assert!(err[0].message.contains("unknown field"));
    }

    #[test]
    fn wrong_types_and_unclosed_frontmatter_are_errors() {
        let err = parse_document("---\norder: nope\n---\nBody\n", "docs/a.md").unwrap_err();
        assert_eq!(err[0].code, codes::FRONTMATTER_VALUE);
        let err = parse_document("---\ntitle: Hi\nBody\n", "docs/a.md").unwrap_err();
        assert_eq!(err[0].code, codes::FRONTMATTER_YAML);
    }

    #[test]
    fn crlf_and_bom_are_normalized_without_losing_lines() {
        let src = "\u{feff}---\r\ntitle: Hello\r\n---\r\n\r\n# Hi\r\n";
        let doc = parse_document(src, "docs/a.md").unwrap();
        assert_eq!(doc.frontmatter.title.as_deref(), Some("Hello"));
        assert_eq!(doc.body_start_line, 4);
        assert_eq!(doc.body, "\n# Hi\n");
    }

    #[test]
    fn invalid_slug_and_redirect_are_reported() {
        let err = parse_document(
            "---\nslug: /Upper/\nredirect_from: [nope]\n---\n",
            "docs/a.md",
        )
        .unwrap_err();
        assert!(err.len() >= 2);
        assert!(err.iter().any(|d| d.message.contains("lowercase")));
        assert!(err.iter().any(|d| d.message.contains("redirect_from")));
    }
}
