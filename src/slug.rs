//! Deterministic URL and heading slug algorithms.
//!
//! Route slugs:
//! - page stems are NFKC-normalised, lowercased, and every run of characters
//!   outside Unicode alphanumerics becomes one `-`; leading/trailing `-` is
//!   trimmed. Empty segments fall back to `page`.
//! - directory names are slugified with the same algorithm.
//! - explicit frontmatter `slug` values are decoded and must already be
//!   lowercase URL-safe slugs (Unicode letters/digits plus `- _ . ~`).
//! - all canonical routes end with `/`; URLs percent-encode non-ASCII bytes.

use percent_encoding::{utf8_percent_encode, AsciiSet, CONTROLS};
use std::collections::HashSet;
use unicode_normalization::UnicodeNormalization;

const PATH_ENCODE_SET: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'`')
    .add(b'{')
    .add(b'}')
    .add(b'%');

/// Slugify one path or heading component.
pub fn slugify_segment(input: &str) -> String {
    let normalized: String = input.nfkc().collect::<String>().to_lowercase();
    let mut out = String::new();
    let mut separating = false;
    for ch in normalized.chars() {
        if ch.is_alphanumeric() {
            if separating && !out.is_empty() {
                out.push('-');
            }
            separating = false;
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
        } else {
            separating = true;
        }
    }
    out
}

pub fn slugify_route_segment(input: &str) -> String {
    let s = slugify_segment(input);
    if s.is_empty() {
        "page".to_string()
    } else {
        s
    }
}

/// Humanize a filename stem for title fallback and folder labels.
pub fn humanize(input: &str) -> String {
    let mut words = Vec::new();
    let mut current = String::new();
    for ch in input.chars() {
        if ch == '-' || ch == '_' || ch.is_whitespace() || ch == '.' {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
        .into_iter()
        .map(|word| humanize_word(&word))
        .collect::<Vec<_>>()
        .join(" ")
}

fn humanize_word(word: &str) -> String {
    let lower = word.to_lowercase();
    let acronym = match lower.as_str() {
        "api" => Some("API"),
        "cli" => Some("CLI"),
        "css" => Some("CSS"),
        "html" => Some("HTML"),
        "http" => Some("HTTP"),
        "https" => Some("HTTPS"),
        "json" => Some("JSON"),
        "sql" => Some("SQL"),
        "toml" => Some("TOML"),
        "wasm" => Some("WASM"),
        "yaml" => Some("YAML"),
        "github" => Some("GitHub"),
        "md" => Some("Markdown"),
        "ui" => Some("UI"),
        "ux" => Some("UX"),
        "seo" => Some("SEO"),
        "ssg" => Some("SSG"),
        _ => None,
    };
    if let Some(a) = acronym {
        return a.to_string();
    }
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => {
            let mut s: String = first.to_uppercase().collect();
            s.push_str(&chars.as_str().to_lowercase());
            s
        }
        None => String::new(),
    }
}

/// Heading ID generator with deterministic duplicate disambiguation.
///
/// The first heading gets the base slug; subsequent collisions get `-1`, `-2`,
/// ... skipping any suffix that is already occupied. This makes IDs stable
/// even when headings are added, removed, or reordered in tricky ways.
#[derive(Debug, Default)]
pub struct Slugger {
    used: HashSet<String>,
}

impl Slugger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn unique(&mut self, raw: &str) -> String {
        let mut base = slugify_segment(raw);
        if base.is_empty() {
            base = "section".to_string();
        }
        if self.used.insert(base.clone()) {
            return base;
        }
        let mut n = 1usize;
        loop {
            let candidate = format!("{base}-{n}");
            if self.used.insert(candidate.clone()) {
                return candidate;
            }
            n += 1;
        }
    }

    pub fn used(&self) -> &HashSet<String> {
        &self.used
    }
}

/// Normalise a frontmatter `slug` to a canonical mount-relative route.
///
/// Slugs are decoded from percent escapes into Unicode, must be lowercase
/// URL-safe segments, and always come back with a leading and trailing `/`.
pub fn normalize_frontmatter_slug(raw: &str) -> Result<String, String> {
    if raw.is_empty() {
        return Err("slug must not be empty".to_string());
    }
    if raw.trim() != raw {
        return Err("slug must not have leading or trailing whitespace".to_string());
    }
    if raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("slug must not contain whitespace or control characters".to_string());
    }
    if raw.contains('\\') || raw.contains('?') || raw.contains('#') {
        return Err("slug must not contain backslashes, query strings, or fragments".to_string());
    }
    let mut path = raw.to_string();
    if !path.starts_with('/') {
        path.insert(0, '/');
    }
    if !path.ends_with('/') {
        path.push('/');
    }
    if path.contains("//") {
        return Err("slug must not contain empty path segments ('//')".to_string());
    }
    let inner = path.trim_matches('/');
    if inner.is_empty() {
        return Ok("/".to_string());
    }
    let mut out = String::from("/");
    for segment in inner.split('/') {
        if segment.is_empty() {
            return Err("slug contains an empty segment".to_string());
        }
        if segment == "." || segment == ".." {
            return Err("slug must not contain '.' or '..' segments".to_string());
        }
        if segment.contains('%') {
            let decoded = percent_encoding::percent_decode_str(segment)
                .decode_utf8()
                .map_err(|_| "slug has an invalid UTF-8 percent escape".to_string())?
                .into_owned();
            if decoded.contains('/') || decoded.contains('\\') || decoded.is_empty() {
                return Err("slug percent escapes may not encode path separators".to_string());
            }
            validate_slug_segment(&decoded)?;
            out.push_str(&decoded);
        } else {
            validate_slug_segment(segment)?;
            out.push_str(segment);
        }
        out.push('/');
    }
    Ok(out)
}

fn validate_slug_segment(segment: &str) -> Result<(), String> {
    if segment.chars().any(|c| c.is_uppercase()) {
        return Err(format!(
            "segment {segment:?} must be lowercase; routes are case-fold checked, so use a lowercase URL-safe slug"
        ));
    }
    for ch in segment.chars() {
        if !(ch.is_alphanumeric() || matches!(ch, '-' | '_' | '.' | '~')) {
            return Err(format!(
                "segment {segment:?} contains unsupported character {ch:?}; use lowercase letters/digits and - _ . ~"
            ));
        }
    }
    Ok(())
}

/// Percent-encode a canonical route path (starts and ends with `/`).
pub fn encode_path(path: &str) -> String {
    utf8_percent_encode(path, PATH_ENCODE_SET).to_string()
}

/// Encode a URL fragment value (heading id or similar).
pub fn encode_fragment(fragment: &str) -> String {
    utf8_percent_encode(fragment, PATH_ENCODE_SET).to_string()
}

/// Build the public URL for a canonical mount-relative route.
pub fn public_url(base_path: &str, route: &str) -> String {
    let encoded = encode_path(route);
    let route_no_leading = encoded.strip_prefix('/').unwrap_or(&encoded);
    format!("{base_path}{route_no_leading}")
}

/// Map a canonical page route to its output file, relative to the output root.
pub fn route_output_path(route: &str) -> String {
    let inner = route.trim_matches('/');
    if inner.is_empty() {
        "index.html".to_string()
    } else {
        format!("{inner}/index.html")
    }
}

/// Case-fold approximation used only for collision detection. Route slugs are
/// lowercase, but explicit routes/assets can still be checked consistently.
pub fn fold_identity(value: &str) -> String {
    value.nfkc().collect::<String>().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_slugging_is_stable() {
        assert_eq!(slugify_segment("Getting Started"), "getting-started");
        assert_eq!(slugify_segment("  API_reference!! "), "api-reference");
        assert_eq!(slugify_segment("v1.2"), "v1-2");
        assert_eq!(slugify_segment("Über"), "über");
        assert_eq!(slugify_segment("---"), "");
        assert_eq!(slugify_route_segment("🚀"), "page");
    }

    #[test]
    fn humanize_handles_common_filenames() {
        assert_eq!(humanize("getting-started"), "Getting Started");
        assert_eq!(humanize("api_reference"), "API Reference");
        assert_eq!(humanize("http-guide"), "HTTP Guide");
        assert_eq!(humanize("myPage"), "Mypage");
        assert_eq!(humanize("index"), "Index");
    }

    #[test]
    fn heading_slugger_disambiguates_without_collisions() {
        let mut s = Slugger::new();
        assert_eq!(s.unique("Setup"), "setup");
        assert_eq!(s.unique("Setup"), "setup-1");
        assert_eq!(s.unique("Setup-1"), "setup-1-1");
        assert_eq!(s.unique("Setup"), "setup-2");
        assert_eq!(s.unique("+++"), "section");
        assert_eq!(s.unique("!!!"), "section-1");
    }

    #[test]
    fn frontmatter_slug_normalization() {
        assert!(normalize_frontmatter_slug("/Setup/")
            .unwrap_err()
            .contains("lowercase"));
        assert!(normalize_frontmatter_slug("setup/Configuration")
            .unwrap_err()
            .contains("lowercase"));
        assert_eq!(
            normalize_frontmatter_slug("/setup/installation/").unwrap(),
            "/setup/installation/"
        );
        assert_eq!(normalize_frontmatter_slug("/").unwrap(), "/");
        assert_eq!(normalize_frontmatter_slug("a/b").unwrap(), "/a/b/");
        assert_eq!(normalize_frontmatter_slug("/%C3%BCber/").unwrap(), "/über/");
        assert!(normalize_frontmatter_slug("/../x/").is_err());
        assert!(normalize_frontmatter_slug("/a//b/").is_err());
        assert!(normalize_frontmatter_slug("/a?x=1").is_err());
        assert!(normalize_frontmatter_slug("/a%2fb/").is_err());
        assert_eq!(normalize_frontmatter_slug("/v1.2/").unwrap(), "/v1.2/");
    }

    #[test]
    fn urls_and_output_mapping() {
        assert_eq!(public_url("/", "/guide/setup/"), "/guide/setup/");
        assert_eq!(public_url("/docs/", "/guide/setup/"), "/docs/guide/setup/");
        assert_eq!(public_url("/docs/", "/"), "/docs/");
        assert_eq!(public_url("/docs/", "/über/"), "/docs/%C3%BCber/");
        assert_eq!(route_output_path("/"), "index.html");
        assert_eq!(route_output_path("/guide/setup/"), "guide/setup/index.html");
        assert_eq!(route_output_path("/über/"), "über/index.html");
    }

    #[test]
    fn case_fold_identity() {
        assert_eq!(fold_identity("Guide"), "guide");
        assert_eq!(fold_identity("GUIDE"), "guide");
    }
}
