//! Build-time syntax highlighting with syntect's extended syntax set.
//!
//! The compiled syntax set (two-face, fancy-regex backend) and theme are
//! loaded once per process and shared immutably. Highlighted HTML is memoised
//! by (language, source) in a process-local map that the build engine persists
//! as `.docforge/highlights.json`.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use syntect::html::{css_for_theme_with_class_style, ClassStyle, ClassedHTMLGenerator};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;
use two_face::syntax::extra_newlines;

const PREFIX: &str = "hl-";
const DARK_THEME: &str = "base16-eighties.dark";
pub const HIGHLIGHT_CACHE_VERSION: &str = "docforge-highlight-v1";
pub const MAX_HIGHLIGHT_BYTES: usize = 256 * 1024;

fn syntax_set() -> &'static SyntaxSet {
    static SET: OnceLock<SyntaxSet> = OnceLock::new();
    SET.get_or_init(extra_newlines)
}

/// Plain text fallback for unknown languages and overlarge blocks.
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + input.len() / 8);
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Normalise the info-string language token.
pub fn language_token(info: &str) -> Option<String> {
    let token = info.split_whitespace().next()?.trim();
    if token.is_empty() {
        return None;
    }
    let token = token.trim_matches(|c: char| c == '{' || c == '}' || c == '.' || c == ',');
    if token.is_empty() {
        None
    } else {
        Some(token.to_ascii_lowercase())
    }
}

fn syntax_for(lang: &str) -> Option<&'static syntect::parsing::SyntaxReference> {
    let ss = syntax_set();
    let name = match lang {
        "rust" | "rs" => "Rust",
        "typescript" | "ts" | "tsx" => "TypeScript",
        "javascript" | "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
        "python" | "py" => "Python",
        "bash" | "sh" | "shell" | "zsh" | "console" => "Bourne Again Shell (bash)",
        "json" | "jsonc" => "JSON",
        "toml" => "TOML",
        "yaml" | "yml" => "YAML",
        "html" | "htm" => "HTML",
        "css" => "CSS",
        "sql" => "SQL",
        "markdown" | "md" => "Markdown",
        "diff" | "patch" => "Diff",
        "dockerfile" | "docker" => "Dockerfile",
        "xml" => "XML",
        "go" | "golang" => "Go",
        "java" => "Java",
        "c" => "C",
        "cpp" | "c++" | "cxx" => "C++",
        "csharp" | "cs" | "c#" => "C#",
        "ruby" | "rb" => "Ruby",
        "php" => "PHP",
        "swift" => "Swift",
        "kotlin" | "kt" => "Kotlin",
        "lua" => "Lua",
        "zig" => "Zig",
        "ini" | "cfg" | "conf" => "INI",
        "nginx" => "nginx",
        "makefile" | "make" => "Makefile",
        "powershell" | "ps1" => "PowerShell",
        "scss" => "SCSS",
        "graphql" | "gql" => "GraphQL",
        "protobuf" | "proto" => "Protocol Buffer",
        "text" | "txt" | "plain" | "plaintext" => "Plain Text",
        _ => return ss.find_syntax_by_token(lang),
    };
    ss.find_syntax_by_name(name)
        .or_else(|| ss.find_syntax_by_token(lang))
        .or_else(|| ss.find_syntax_by_token(name))
}

/// Highlight one fenced code block. Unknown languages and overlarge blocks
/// render as escaped plain text. Never panics on malformed highlighter input.
pub fn highlight_code(code: &str, lang: Option<&str>) -> String {
    if code.len() > MAX_HIGHLIGHT_BYTES {
        return escape_html(code);
    }
    let Some(lang) = lang else {
        return escape_html(code);
    };
    let Some(syntax) = syntax_for(lang) else {
        return escape_html(code);
    };
    let ss = syntax_set();
    let mut generator = ClassedHTMLGenerator::new_with_class_style(
        syntax,
        ss,
        ClassStyle::SpacedPrefixed { prefix: PREFIX },
    );
    for line in LinesWithEndings::from(code) {
        if generator
            .parse_html_for_line_which_includes_newline(line)
            .is_err()
        {
            return escape_html(code);
        }
    }
    generator.finalize()
}

/// Token CSS for the dark terminal surface used in both light and dark themes.
/// Generated once from syntect's bundled theme; the build engine appends it to
/// the hashed theme stylesheet.
pub fn syntax_css() -> &'static str {
    static CSS: OnceLock<String> = OnceLock::new();
    CSS.get_or_init(|| {
        let themes = syntect::highlighting::ThemeSet::load_defaults();
        let theme = themes
            .themes
            .get(DARK_THEME)
            .or_else(|| themes.themes.values().next())
            .expect("syntect ships at least one default theme");
        let mut css =
            css_for_theme_with_class_style(theme, ClassStyle::SpacedPrefixed { prefix: PREFIX })
                .unwrap_or_default();
        // Scope token colors to code blocks and keep our own surface/background
        // variables, so appending this stylesheet never changes page chrome.
        css = css
            .replace(".hl-code {", "pre code.hl-code {")
            .replace(".hl-code ", "pre code.hl-code ");
        css
    })
}

pub fn highlight_key(code: &str, lang: Option<&str>) -> String {
    let mut h = blake3::Hasher::new();
    h.update(HIGHLIGHT_CACHE_VERSION.as_bytes());
    h.update(b"\0");
    h.update(lang.unwrap_or("").as_bytes());
    h.update(b"\0");
    h.update(code.as_bytes());
    h.finalize().to_hex().to_string()
}

/// Process-local memoisation around [`highlight_code`]. Shared across rayon
/// render workers; persisted by the build engine after a successful render.
#[derive(Debug, Default)]
pub struct HighlightService {
    cache: Mutex<HashMap<String, String>>,
    dirty: std::sync::atomic::AtomicBool,
}

impl HighlightService {
    pub fn new(entries: HashMap<String, String>) -> Self {
        Self {
            cache: Mutex::new(entries),
            dirty: std::sync::atomic::AtomicBool::new(false),
        }
    }

    pub fn highlight(&self, code: &str, lang: Option<&str>) -> String {
        let key = highlight_key(code, lang);
        if let Ok(cache) = self.cache.lock() {
            if let Some(html) = cache.get(&key) {
                return html.clone();
            }
        }
        let html = highlight_code(code, lang);
        if let Ok(mut cache) = self.cache.lock() {
            if cache.len() < 20_000 {
                cache.insert(key, html.clone());
                self.dirty.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        html
    }

    pub fn snapshot_if_dirty(&self) -> Option<HashMap<String, String>> {
        if !self.dirty.load(std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        self.dirty
            .store(false, std::sync::atomic::Ordering::Relaxed);
        self.cache.lock().ok().map(|c| c.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_languages_are_recognised() {
        for lang in [
            "rust",
            "typescript",
            "javascript",
            "python",
            "bash",
            "json",
            "toml",
            "yaml",
            "html",
            "css",
            "sql",
        ] {
            assert!(syntax_for(lang).is_some(), "missing syntax for {lang}");
        }
    }

    #[test]
    fn highlights_and_escapes_safely() {
        let html = highlight_code("fn main() { println!(\"<hi>\"); }\n", Some("rust"));
        assert!(html.contains("hl-"));
        assert!(!html.contains("<hi>"));
        let html = highlight_code("<script>alert(1)</script>", Some("nonsense-lang"));
        assert_eq!(html, "&lt;script&gt;alert(1)&lt;/script&gt;");
    }

    #[test]
    fn key_changes_with_language_and_content() {
        assert_ne!(
            highlight_key("x", Some("rust")),
            highlight_key("x", Some("python"))
        );
        assert_ne!(
            highlight_key("x", Some("rust")),
            highlight_key("y", Some("rust"))
        );
    }

    #[test]
    fn css_covers_token_classes() {
        let css = syntax_css();
        assert!(css.contains("pre code.hl-code"));
        assert!(css.contains(".hl-keyword"));
    }
}
