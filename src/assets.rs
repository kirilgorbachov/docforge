//! Embedded theme assets and accessible accent derivation.
//!
//! Every generated asset has a content-hashed filename. The theme stylesheet
//! is assembled from the original CSS, syntect's token CSS (dark terminal
//! surface), and WCAG-checked accent overrides for light and dark modes.

use crate::highlight::syntax_css;
use crate::VERSION;
use blake3::Hasher;

pub const THEME_CSS: &str = include_str!("../assets/theme.css");
pub const APP_JS: &str = include_str!("../assets/app.js");
pub const BOOT_JS: &str = include_str!("../assets/boot.js");
pub const FAVICON_SVG: &str = include_str!("../assets/favicon.svg");

#[derive(Debug, Clone)]
pub struct AssetBundle {
    pub theme_css: Vec<u8>,
    pub app_js: Vec<u8>,
    pub boot_js: Vec<u8>,
    pub favicon_svg: Vec<u8>,
    pub theme_path: String,
    pub app_path: String,
    pub boot_path: String,
    pub favicon_path: String,
    pub framework_hash: String,
    pub version: String,
}

impl AssetBundle {
    pub fn build(accent: &str, mode: &str) -> Self {
        let (light, dark) = accessible_accents(accent);
        let light_elevated = accent_for_bg(accent, "#ffffff");
        let dark_elevated = accent_for_bg(accent, "#1a243f");
        let overrides = format!(
            ":root{{--df-accent:{light};--df-accent-strong:{};--df-link:{light};--df-link-hover:{};--df-link-elevated:{light_elevated};--df-accent-contrast:#ffffff}}\n:root[data-theme=\"dark\"]{{--df-accent:{dark};--df-accent-strong:{};--df-link:{dark};--df-link-hover:{};--df-link-elevated:{dark_elevated};--df-accent-contrast:#091022}}\n@media (prefers-color-scheme:dark){{html:not(.js)[data-theme-default=\"system\"]{{--df-accent:{dark};--df-accent-strong:{};--df-link:{dark};--df-link-hover:{};--df-link-elevated:{dark_elevated};--df-accent-contrast:#091022}}}}\nhtml[data-theme-default=\"{mode}\"]{{}}\n",
            shade(&light, 0.12),
            shade(&light, 0.22),
            tint(&dark, 0.15),
            tint(&dark, 0.25),
            tint(&dark, 0.15),
            tint(&dark, 0.25),
        );
        let css = format!("{THEME_CSS}\n{}\n{overrides}", syntax_css());
        let theme_css = css.into_bytes();
        let app_js = APP_JS.as_bytes().to_vec();
        let boot_js = BOOT_JS.as_bytes().to_vec();
        let favicon_svg = FAVICON_SVG.as_bytes().to_vec();

        let mut framework = Hasher::new();
        for (label, bytes) in [
            ("theme-base", THEME_CSS.as_bytes()),
            ("syntax", syntax_css().as_bytes()),
            ("app", app_js.as_slice()),
            ("boot", boot_js.as_slice()),
            ("favicon", favicon_svg.as_slice()),
            ("version", VERSION.as_bytes()),
        ] {
            framework.update(label.as_bytes());
            framework.update(b"\0");
            framework.update(bytes);
            framework.update(b"\0");
        }
        let framework_hash = framework.finalize().to_hex().to_string();

        let theme_hash = short_hash(&theme_css);
        Self {
            theme_path: format!("assets/theme.{theme_hash}.css"),
            app_path: format!("assets/app.{}.js", short_hash(&app_js)),
            boot_path: format!("assets/boot.{}.js", short_hash(&boot_js)),
            favicon_path: format!("assets/favicon.{}.svg", short_hash(&favicon_svg)),
            theme_css,
            app_js,
            boot_js,
            favicon_svg,
            framework_hash,
            version: VERSION.to_string(),
        }
    }

    pub fn files(&self) -> Vec<(String, &[u8])> {
        vec![
            (self.theme_path.clone(), self.theme_css.as_slice()),
            (self.app_path.clone(), self.app_js.as_slice()),
            (self.boot_path.clone(), self.boot_js.as_slice()),
            (self.favicon_path.clone(), self.favicon_svg.as_slice()),
        ]
    }
}

fn short_hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().chars().take(16).collect()
}

fn parse_hex(hex: &str) -> (u8, u8, u8) {
    let s = hex.trim_start_matches('#');
    let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(0x63);
    let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(0x66);
    let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(0xf1);
    (r, g, b)
}

fn to_hex(rgb: (u8, u8, u8)) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb.0, rgb.1, rgb.2)
}

fn channel_lum(c: u8) -> f64 {
    let s = c as f64 / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(rgb: (u8, u8, u8)) -> f64 {
    0.2126 * channel_lum(rgb.0) + 0.7152 * channel_lum(rgb.1) + 0.0722 * channel_lum(rgb.2)
}

pub fn contrast_ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let la = luminance(a);
    let lb = luminance(b);
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn mix(a: (u8, u8, u8), b: (u8, u8, u8), t: f64) -> (u8, u8, u8) {
    let f = |x: u8, y: u8| {
        ((x as f64) * (1.0 - t) + (y as f64) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
}

/// Choose an accessible accent for links/UI on both theme backgrounds.
/// The configured accent is preserved when it already meets WCAG AA for normal
/// text; otherwise it is darkened for light mode or lightened for dark mode.
pub fn accessible_accents(accent: &str) -> (String, String) {
    (
        accent_for_bg(accent, "#f4f5fb"),
        accent_for_bg(accent, "#070b14"),
    )
}

/// Preserve the configured accent when it already reaches 4.5:1 against `bg`;
/// otherwise mix toward black (light backgrounds) or white (dark backgrounds)
/// until WCAG AA for normal text is met. Used for page links, elevated-surface
/// links (cards, pagination) and code-independent UI accents.
fn accent_for_bg(accent: &str, bg_hex: &str) -> String {
    let raw = parse_hex(accent);
    let bg = parse_hex(bg_hex);
    if contrast_ratio(raw, bg) >= 4.5 {
        return to_hex(raw);
    }
    let toward = if luminance(bg) > 0.45 {
        parse_hex("#111318")
    } else {
        parse_hex("#ffffff")
    };
    let mut candidate = raw;
    for i in 1..=20 {
        candidate = mix(raw, toward, i as f64 / 20.0);
        if contrast_ratio(candidate, bg) >= 4.5 {
            return to_hex(candidate);
        }
    }
    to_hex(candidate)
}

fn shade(hex: &str, amount: f64) -> String {
    to_hex(mix(parse_hex(hex), parse_hex("#0b0c10"), amount))
}

fn tint(hex: &str, amount: f64) -> String {
    to_hex(mix(parse_hex(hex), parse_hex("#ffffff"), amount))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accessible_accents_meet_aa() {
        for raw in [
            "#6366f1", "#ffff00", "#000000", "#ffffff", "#badc0f", "#f97316",
        ] {
            let (light, dark) = accessible_accents(raw);
            assert!(
                contrast_ratio(parse_hex(&light), parse_hex("#f4f5fb")) >= 4.5,
                "{raw} light -> {light}"
            );
            assert!(
                contrast_ratio(parse_hex(&dark), parse_hex("#070b14")) >= 4.5,
                "{raw} dark -> {dark}"
            );
        }
    }

    #[test]
    fn asset_names_are_content_hashed_and_stable() {
        let a = AssetBundle::build("#6366f1", "system");
        let b = AssetBundle::build("#6366f1", "system");
        assert_eq!(a.theme_path, b.theme_path);
        assert_eq!(a.framework_hash, b.framework_hash);
        assert!(a.theme_path.starts_with("assets/theme.") && a.theme_path.ends_with(".css"));
        let c = AssetBundle::build("#0ea5e9", "system");
        assert_ne!(a.theme_path, c.theme_path);
        assert_eq!(
            a.framework_hash, c.framework_hash,
            "accent lives in the config hash, not framework hash"
        );
        assert!(a.theme_css.windows(7).any(|w| w == b"hl-code"));
    }
}
