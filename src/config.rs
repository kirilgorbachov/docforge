//! TOML configuration loading, validation, and path safety.

use crate::diagnostics::{codes, Diagnostic};
use blake3::Hasher;
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use url::Url;

pub const CONFIG_FILE_NAME: &str = "docforge.toml";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Config {
    pub site: SiteConfig,
    pub build: BuildConfig,
    pub theme: ThemeConfig,
    pub search: SearchConfig,
    pub nav: Vec<NavGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SiteConfig {
    pub title: String,
    pub description: String,
    pub url: Option<String>,
    pub base_path: String,
    pub language: String,
    pub repository: Option<String>,
    pub edit_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BuildConfig {
    pub content_dir: String,
    pub public_dir: String,
    pub out_dir: String,
    pub cache_dir: String,
    pub strict: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ThemeConfig {
    pub accent: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
    pub mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SearchConfig {
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NavGroup {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directory: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawConfig {
    site: RawSite,
    build: RawBuild,
    theme: RawTheme,
    search: RawSearch,
    nav: Vec<NavGroup>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawSite {
    title: Option<String>,
    description: Option<String>,
    url: Option<String>,
    base_path: Option<String>,
    language: Option<String>,
    repository: Option<String>,
    edit_url: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawBuild {
    content_dir: Option<String>,
    public_dir: Option<String>,
    out_dir: Option<String>,
    cache_dir: Option<String>,
    strict: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawTheme {
    accent: Option<String>,
    logo: Option<String>,
    mode: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawSearch {
    enabled: Option<bool>,
}

#[derive(Debug, Clone, Default)]
pub struct ConfigOverrides {
    /// `--out-dir`: relative paths are resolved against the process working
    /// directory, matching normal CLI expectations. Config paths remain
    /// relative to the config directory.
    pub out_dir: Option<PathBuf>,
    /// `--strict`: overrides the configured `build.strict` value.
    pub strict: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct LoadedConfig {
    pub config: Config,
    pub root: PathBuf,
    pub config_path: Option<PathBuf>,
    pub content_dir: PathBuf,
    pub public_dir: PathBuf,
    pub out_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub fingerprint: String,
    pub diagnostics: Vec<Diagnostic>,
}

impl LoadedConfig {
    /// Load configuration from `--config`, the project default, or defaults
    /// for a plain `docs/` folder. Validation errors are returned as
    /// diagnostics rather than panics.
    pub fn load(
        cwd: &Path,
        config_arg: Option<&Path>,
        overrides: &ConfigOverrides,
    ) -> Result<Self, Vec<Diagnostic>> {
        let cwd = fs::canonicalize(cwd).map_err(|e| {
            vec![Diagnostic::error(
                codes::IO,
                format!("cannot access working directory {}: {e}", cwd.display()),
            )]
        })?;

        let (config_path, root, raw_text) = match config_arg {
            Some(arg) => {
                let path = if arg.is_absolute() {
                    arg.to_path_buf()
                } else {
                    cwd.join(arg)
                };
                match fs::read_to_string(&path) {
                    Ok(text) => {
                        let canon = fs::canonicalize(&path).map_err(|e| {
                            vec![Diagnostic::error(
                                codes::CONFIG_READ,
                                format!("cannot resolve {}: {e}", path.display()),
                            )]
                        })?;
                        let root = canon
                            .parent()
                            .map(Path::to_path_buf)
                            .unwrap_or_else(|| cwd.clone());
                        (Some(canon), root, Some(text))
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                        return Err(vec![Diagnostic::error(
                            codes::CONFIG_MISSING,
                            format!("configuration file not found: {}", path.display()),
                        )
                        .with_hint(
                            "check --config, or run `docforge init` to create a project",
                        )]);
                    }
                    Err(e) => {
                        return Err(vec![Diagnostic::error(
                            codes::CONFIG_READ,
                            format!("cannot read configuration {}: {e}", path.display()),
                        )]);
                    }
                }
            }
            None => {
                let candidate = cwd.join(CONFIG_FILE_NAME);
                if candidate.is_file() {
                    match fs::read_to_string(&candidate) {
                        Ok(text) => {
                            let canon = fs::canonicalize(&candidate).unwrap_or(candidate);
                            (Some(canon), cwd.clone(), Some(text))
                        }
                        Err(e) => {
                            return Err(vec![Diagnostic::error(
                                codes::CONFIG_READ,
                                format!("cannot read {}: {e}", candidate.display()),
                            )]);
                        }
                    }
                } else {
                    (None, cwd.clone(), None)
                }
            }
        };

        let config_display = config_path
            .as_deref()
            .and_then(|p| p.strip_prefix(&root).ok())
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|| CONFIG_FILE_NAME.to_string());

        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        let raw: RawConfig = match raw_text.as_deref() {
            Some(text) => match toml::from_str::<RawConfig>(text) {
                Ok(raw) => raw,
                Err(err) => {
                    let msg = err.message().to_string();
                    let code = if msg.contains("unknown field") {
                        codes::CONFIG_UNKNOWN_KEY
                    } else {
                        codes::CONFIG_TOML
                    };
                    let (line, column) = err
                        .span()
                        .map(|span| offset_to_line_col(text, span.start))
                        .unwrap_or((None, None));
                    let mut d = Diagnostic::error(code, format!("invalid configuration: {msg}"))
                        .at(config_display.clone(), line, column);
                    if code == codes::CONFIG_UNKNOWN_KEY {
                        d = d.with_hint(
                            "unknown keys are rejected to prevent silent typos; see docs/reference/configuration.md",
                        );
                    }
                    return Err(vec![d]);
                }
            },
            None => RawConfig::default(),
        };

        let project_name = root
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Documentation".to_string());

        let site = resolve_site(raw.site, &project_name, &mut diagnostics);
        let build = resolve_build(raw.build, &root, &mut diagnostics);
        let theme = resolve_theme(raw.theme, &mut diagnostics);
        let search = SearchConfig {
            enabled: raw.search.enabled.unwrap_or(true),
        };
        let mut nav = raw.nav;
        validate_nav(&mut nav, &mut diagnostics);

        // Validate configured directories and derive absolute paths.
        let content_dir = checked_config_path(
            &root,
            &build.content_dir,
            "build.content_dir",
            &mut diagnostics,
        );
        let public_dir = checked_config_path(
            &root,
            &build.public_dir,
            "build.public_dir",
            &mut diagnostics,
        );
        let config_out_dir =
            checked_config_path(&root, &build.out_dir, "build.out_dir", &mut diagnostics);
        let cache_dir =
            checked_config_path(&root, &build.cache_dir, "build.cache_dir", &mut diagnostics);

        if !content_dir.is_dir() {
            diagnostics.push(
                Diagnostic::error(
                    codes::CONTENT_DIR,
                    format!(
                        "content directory does not exist or is not a directory: {}",
                        display_rel(&content_dir, &root)
                    ),
                )
                .at(config_display.clone(), None, None)
                .with_hint("create the content directory, or set [build] content_dir"),
            );
        }
        if public_dir.exists() && !public_dir.is_dir() {
            diagnostics.push(
                Diagnostic::error(
                    codes::CONFIG_PATHS,
                    format!(
                        "build.public_dir is not a directory: {}",
                        display_rel(&public_dir, &root)
                    ),
                )
                .at(config_display.clone(), None, None),
            );
        }
        for (label, p) in [
            ("build.out_dir", &config_out_dir),
            ("build.cache_dir", &cache_dir),
        ] {
            if p.exists() && !p.is_dir() {
                diagnostics.push(Diagnostic::error(
                    codes::CONFIG_PATHS,
                    format!(
                        "{label} exists but is not a directory: {}",
                        display_rel(p, &root)
                    ),
                ));
            }
        }

        // Resolve --out-dir relative to cwd, then verify it is safe.
        let (out_dir, out_dir_display) = match &overrides.out_dir {
            Some(arg) => {
                let absolute = if arg.is_absolute() {
                    arg.clone()
                } else {
                    cwd.join(arg)
                };
                match normalize_absolute_lexical(&absolute) {
                    Ok(p) => {
                        let p = canonicalize_maybe(&p).unwrap_or(p);
                        (p, Some(display_rel(&absolute, &root)))
                    }
                    Err(e) => {
                        diagnostics.push(Diagnostic::error(
                            codes::CONFIG_PATHS,
                            format!("invalid --out-dir: {e}"),
                        ));
                        (config_out_dir.clone(), None)
                    }
                }
            }
            None => (config_out_dir.clone(), None),
        };

        let mut seen: HashSet<PathBuf> = HashSet::new();
        for (label, p) in [
            ("content", &content_dir),
            ("public", &public_dir),
            ("out", &out_dir),
            ("cache", &cache_dir),
        ] {
            if !seen.insert(p.clone()) {
                diagnostics.push(Diagnostic::error(
                    codes::CONFIG_PATHS,
                    format!(
                        "{label} directory overlaps another configured directory: {}",
                        display_rel(p, &root)
                    ),
                ));
            }
            if p == Path::new("/") {
                diagnostics.push(Diagnostic::error(
                    codes::CONFIG_PATHS,
                    format!("{label} directory may not be the filesystem root"),
                ));
            }
            if p == &root {
                diagnostics.push(Diagnostic::error(
                    codes::CONFIG_PATHS,
                    format!("{label} directory may not be the repository root"),
                ));
            }
            if p.components()
                .any(|c| matches!(c, Component::Normal(x) if x == ".git"))
            {
                diagnostics.push(Diagnostic::error(
                    codes::CONFIG_PATHS,
                    format!("{label} directory may not be inside .git"),
                ));
            }
        }
        let dirs: [(&str, &PathBuf); 4] = [
            ("content", &content_dir),
            ("public", &public_dir),
            ("out", &out_dir),
            ("cache", &cache_dir),
        ];
        for i in 0..dirs.len() {
            for j in (i + 1)..dirs.len() {
                let (a_label, a) = dirs[i];
                let (b_label, b) = dirs[j];
                if paths_overlap(a, b) {
                    diagnostics.push(Diagnostic::error(
                        codes::CONFIG_PATHS,
                        format!(
                            "{a_label} directory ({}) overlaps {b_label} directory ({})",
                            display_rel(a, &root),
                            display_rel(b, &root)
                        ),
                    ));
                }
            }
        }
        // With --out-dir outside the project, refuse directories that contain
        // the repository (cleaning or publishing could touch unrelated data).
        if !out_dir.starts_with(&root) && root.starts_with(&out_dir) {
            diagnostics.push(Diagnostic::error(
                codes::CONFIG_PATHS,
                format!(
                    "--out-dir {} is an ancestor of the project root; choose a dedicated output directory",
                    out_dir.display()
                ),
            ));
        }
        // Ensure no configured output/cache path escapes root through symlinks.
        for (label, p) in [
            ("content", &content_dir),
            ("public", &public_dir),
            ("out", &out_dir),
            ("cache", &cache_dir),
        ] {
            if p.starts_with(&root) && p.exists() {
                if let Ok(canon) = fs::canonicalize(p) {
                    if !canon.starts_with(&root) {
                        diagnostics.push(Diagnostic::error(
                            codes::CONFIG_PATHS,
                            format!(
                                "{label} directory resolves outside the project root through a symlink: {}",
                                display_rel(p, &root)
                            ),
                        ));
                    }
                }
            }
        }

        let strict = overrides.strict.unwrap_or(build.strict);
        let mut config = Config {
            site,
            build,
            theme,
            search,
            nav,
        };
        config.build.strict = strict;
        if let Some(d) = out_dir_display {
            // Keep the effective CLI out-dir out of the config hash; state is
            // keyed by the actual output directory.
            let _ = d;
        }

        if !diagnostics.is_empty() {
            return Err(diagnostics);
        }

        let fingerprint = config_fingerprint(&config);
        Ok(Self {
            config,
            root,
            config_path,
            content_dir,
            public_dir,
            out_dir,
            cache_dir,
            fingerprint,
            diagnostics,
        })
    }

    pub fn base_path(&self) -> &str {
        &self.config.site.base_path
    }

    pub fn strict(&self) -> bool {
        self.config.build.strict
    }
}

fn resolve_site(raw: RawSite, project_name: &str, diagnostics: &mut Vec<Diagnostic>) -> SiteConfig {
    let title = raw
        .title
        .as_deref()
        .unwrap_or(project_name)
        .trim()
        .to_string();
    if title.is_empty() {
        diagnostics.push(Diagnostic::error(
            codes::CONFIG_VALUE,
            "site.title must not be empty",
        ));
    } else if title.chars().any(|c| c == '\n' || c == '\r' || c == '\t') {
        diagnostics.push(Diagnostic::error(
            codes::CONFIG_VALUE,
            "site.title must be a single line",
        ));
    }

    let description = raw.description.unwrap_or_default().trim().to_string();
    if description
        .chars()
        .any(|c| c == '\n' || c == '\r' || c == '\t')
    {
        diagnostics.push(Diagnostic::error(
            codes::CONFIG_VALUE,
            "site.description must be a single line",
        ));
    }

    let url = match raw.url {
        None => None,
        Some(raw) => match validate_origin(&raw) {
            Ok(u) => Some(u),
            Err(e) => {
                diagnostics.push(Diagnostic::error(
                    codes::CONFIG_VALUE,
                    format!("site.url is invalid: {e}"),
                ));
                None
            }
        },
    };

    let base_path = match raw.base_path {
        None => "/".to_string(),
        Some(v) => match normalize_base_path(&v) {
            Ok(p) => p,
            Err(e) => {
                diagnostics.push(Diagnostic::error(
                    codes::CONFIG_VALUE,
                    format!("site.base_path is invalid: {e}"),
                ));
                "/".to_string()
            }
        },
    };

    let language = raw.language.unwrap_or_else(|| "en".to_string());
    if language.is_empty()
        || !language
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
        || !language
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        diagnostics.push(Diagnostic::error(
            codes::CONFIG_VALUE,
            "site.language must be a BCP 47-style tag such as \"en\" or \"en-US\"",
        ));
    }

    let repository = match raw.repository {
        None => None,
        Some(raw) => match validate_http_url(&raw) {
            Ok(u) => Some(u),
            Err(e) => {
                diagnostics.push(Diagnostic::error(
                    codes::CONFIG_VALUE,
                    format!("site.repository is invalid: {e}"),
                ));
                None
            }
        },
    };

    let edit_url = match raw.edit_url {
        None => None,
        Some(raw) => {
            let count = raw.matches("{path}").count();
            if count != 1 {
                diagnostics.push(Diagnostic::error(
                    codes::CONFIG_VALUE,
                    "site.edit_url must contain the placeholder {path} exactly once",
                ));
                None
            } else {
                let probe = raw.replace("{path}", "docs/index.md");
                match validate_http_url(&probe) {
                    Ok(_) => Some(raw),
                    Err(e) => {
                        diagnostics.push(Diagnostic::error(
                            codes::CONFIG_VALUE,
                            format!("site.edit_url is invalid: {e}"),
                        ));
                        None
                    }
                }
            }
        }
    };

    SiteConfig {
        title,
        description,
        url,
        base_path,
        language,
        repository,
        edit_url,
    }
}

fn resolve_build(raw: RawBuild, root: &Path, diagnostics: &mut Vec<Diagnostic>) -> BuildConfig {
    let content_dir = raw.content_dir.unwrap_or_else(|| "docs".to_string());
    let public_dir = raw.public_dir.unwrap_or_else(|| "public".to_string());
    let out_dir = raw.out_dir.unwrap_or_else(|| "dist".to_string());
    let cache_dir = raw.cache_dir.unwrap_or_else(|| ".docforge".to_string());
    for (label, value) in [
        ("content_dir", &content_dir),
        ("public_dir", &public_dir),
        ("out_dir", &out_dir),
        ("cache_dir", &cache_dir),
    ] {
        validate_relative_config_path(value, label, diagnostics);
    }
    let _ = root;
    BuildConfig {
        content_dir,
        public_dir,
        out_dir,
        cache_dir,
        strict: raw.strict.unwrap_or(true),
    }
}

fn validate_relative_config_path(value: &str, label: &str, diagnostics: &mut Vec<Diagnostic>) {
    if value.trim().is_empty() {
        diagnostics.push(Diagnostic::error(
            codes::CONFIG_PATHS,
            format!("build.{label} must not be empty"),
        ));
        return;
    }
    if value.contains('\0') || value.contains('\\') {
        diagnostics.push(Diagnostic::error(
            codes::CONFIG_PATHS,
            format!("build.{label} must use forward-slash relative paths"),
        ));
        return;
    }
    let p = Path::new(value);
    if p.is_absolute() {
        diagnostics.push(Diagnostic::error(
            codes::CONFIG_PATHS,
            format!("build.{label} must be relative to the config directory"),
        ));
    }
    if p.components().any(|c| matches!(c, Component::ParentDir)) {
        diagnostics.push(Diagnostic::error(
            codes::CONFIG_PATHS,
            format!("build.{label} must not contain '..' segments"),
        ));
    }
}

fn resolve_theme(raw: RawTheme, diagnostics: &mut Vec<Diagnostic>) -> ThemeConfig {
    let accent = raw.accent.unwrap_or_else(|| "#6366f1".to_string());
    let accent = match normalize_accent(&accent) {
        Ok(a) => a,
        Err(e) => {
            diagnostics.push(Diagnostic::error(
                codes::CONFIG_VALUE,
                format!("theme.accent is invalid: {e}"),
            ));
            "#6366f1".to_string()
        }
    };

    let mode = raw.mode.unwrap_or_else(|| "system".to_string());
    if !matches!(mode.as_str(), "system" | "light" | "dark") {
        diagnostics.push(Diagnostic::error(
            codes::CONFIG_VALUE,
            "theme.mode must be one of \"system\", \"light\", or \"dark\"",
        ));
    }

    let logo = match raw.logo {
        None => None,
        Some(raw) => match validate_logo(&raw) {
            Ok(p) => Some(p),
            Err(e) => {
                diagnostics.push(Diagnostic::error(
                    codes::CONFIG_VALUE,
                    format!("theme.logo is invalid: {e}"),
                ));
                None
            }
        },
    };

    ThemeConfig { accent, logo, mode }
}

fn validate_nav(nav: &mut [NavGroup], diagnostics: &mut Vec<Diagnostic>) {
    for (idx, group) in nav.iter_mut().enumerate() {
        let n = idx + 2; // [[nav]] is an array of tables; report human-friendly group number
        group.label = group.label.trim().to_string();
        if group.label.is_empty() {
            diagnostics.push(Diagnostic::error(
                codes::CONFIG_NAV,
                format!("nav group {n} must have a non-empty label"),
            ));
        }
        let items = group.items.take();
        let directory = group.directory.take();
        match (items, directory) {
            (Some(_), Some(_)) => {
                diagnostics.push(Diagnostic::error(
                    codes::CONFIG_NAV,
                    format!(
                        "nav group {n} ({:?}) cannot set both `items` and `directory`",
                        group.label
                    ),
                ));
            }
            (None, None) => {
                diagnostics.push(Diagnostic::error(
                    codes::CONFIG_NAV,
                    format!(
                        "nav group {n} ({:?}) must set exactly one of `items` or `directory`",
                        group.label
                    ),
                ));
            }
            (Some(mut items), None) => {
                if items.is_empty() {
                    diagnostics.push(Diagnostic::error(
                        codes::CONFIG_NAV,
                        format!(
                            "nav group {n} ({:?}) has an empty `items` list",
                            group.label
                        ),
                    ));
                }
                for item in items.iter_mut() {
                    let original = item.clone();
                    let mut id = item.trim().trim_start_matches("./").replace('\\', "/");
                    if id.ends_with(".md") {
                        id.truncate(id.len() - 3);
                    }
                    if id.is_empty()
                        || id.starts_with('/')
                        || id.contains("//")
                        || id.split('/').any(|s| s.is_empty() || s == "." || s == "..")
                    {
                        diagnostics.push(Diagnostic::error(
                            codes::CONFIG_NAV,
                            format!(
                                "nav group {n} has an invalid item {original:?}; expected a content-relative page id such as \"guide/index\""
                            ),
                        ));
                    }
                    *item = id;
                }
                group.items = Some(items);
            }
            (None, Some(dir)) => {
                let normalized = dir
                    .trim()
                    .trim_start_matches("./")
                    .trim_end_matches('/')
                    .replace('\\', "/");
                if normalized.is_empty()
                    || normalized.starts_with('/')
                    || normalized
                        .split('/')
                        .any(|s| s.is_empty() || s == "." || s == "..")
                {
                    diagnostics.push(Diagnostic::error(
                        codes::CONFIG_NAV,
                        format!(
                            "nav group {n} ({:?}) has an invalid `directory` value {dir:?}; expected a content-relative directory such as \"guide\"",
                            group.label
                        ),
                    ));
                }
                group.directory = Some(normalized);
            }
        }
    }
}

fn checked_config_path(
    root: &Path,
    value: &str,
    label: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> PathBuf {
    if value.trim().is_empty()
        || value.contains('\0')
        || value.contains('\\')
        || Path::new(value).is_absolute()
        || Path::new(value)
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    {
        diagnostics.push(Diagnostic::error(
            codes::CONFIG_PATHS,
            format!("{label} must be a safe relative path inside the project"),
        ));
        return root.join("invalid");
    }
    let rel = clean_relative(value);
    if rel.as_os_str().is_empty() {
        diagnostics.push(Diagnostic::error(
            codes::CONFIG_PATHS,
            format!("{label} may not refer to the project root itself"),
        ));
        return root.join("invalid");
    }
    let joined = root.join(rel);
    // Resolve existing ancestors so symlink escapes are caught. Nonexistent
    // tails are kept lexical.
    match canonicalize_maybe(&joined) {
        Ok(abs) => {
            if abs.exists() {
                let real = fs::canonicalize(&abs).unwrap_or_else(|_| abs.clone());
                if !real.starts_with(root) {
                    diagnostics.push(Diagnostic::error(
                        codes::CONFIG_PATHS,
                        format!(
                            "{label} resolves outside the project root through a symlink: {}",
                            display_rel(&joined, root)
                        ),
                    ));
                }
                real
            } else {
                abs
            }
        }
        Err(_) => joined,
    }
}

fn clean_relative(value: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in Path::new(value).components() {
        match comp {
            Component::Normal(s) => out.push(s),
            Component::CurDir => {}
            _ => {}
        }
    }
    out
}

/// Normalize an absolute path lexically without requiring it to exist.
pub fn normalize_absolute_lexical(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() {
        return Err(format!("{} is not absolute", path.display()));
    }
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(p) => out.push(p.as_os_str()),
            Component::RootDir => out.push(Path::new("/")),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return Err(format!("{} escapes the filesystem root", path.display()));
                }
                if out.as_os_str().is_empty() {
                    out.push(Path::new("/"));
                }
            }
            Component::Normal(s) => out.push(s),
        }
    }
    Ok(out)
}

/// Canonicalize the longest existing prefix, appending the nonexistent tail.
pub fn canonicalize_maybe(path: &Path) -> std::io::Result<PathBuf> {
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = path.to_path_buf();
    loop {
        match fs::canonicalize(&cur) {
            Ok(mut base) => {
                for part in tail.into_iter().rev() {
                    base.push(part);
                }
                return Ok(base);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                match (
                    cur.file_name().map(std::ffi::OsStr::to_os_string),
                    cur.parent(),
                ) {
                    (Some(name), Some(parent)) => {
                        tail.push(name);
                        cur = parent.to_path_buf();
                    }
                    _ => return Err(e),
                }
            }
            Err(e) => return Err(e),
        }
    }
}

pub fn paths_overlap(a: &Path, b: &Path) -> bool {
    a == b || a.starts_with(b) || b.starts_with(a)
}

pub fn display_rel(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn config_fingerprint(config: &Config) -> String {
    let mut h = Hasher::new();
    h.update(b"docforge-config-v1\0");
    h.update(serde_json::to_string(config).unwrap_or_default().as_bytes());
    h.finalize().to_hex().to_string()
}

fn offset_to_line_col(text: &str, byte_offset: usize) -> (Option<usize>, Option<usize>) {
    let clamped = byte_offset.min(text.len());
    let before = &text[..clamped];
    let line = before.bytes().filter(|b| *b == b'\n').count() + 1;
    let col = before
        .rsplit('\n')
        .next()
        .map(|s| s.chars().count() + 1)
        .unwrap_or(1);
    (Some(line), Some(col))
}

pub fn normalize_base_path(raw: &str) -> Result<String, String> {
    if raw.is_empty() {
        return Err("must not be empty".to_string());
    }
    if raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("must not contain whitespace or control characters".to_string());
    }
    if raw.contains('\\') || raw.contains('?') || raw.contains('#') {
        return Err("must be a path prefix without query, fragment, or backslashes".to_string());
    }
    let mut p = raw.to_string();
    if !p.starts_with('/') {
        p.insert(0, '/');
    }
    if !p.ends_with('/') {
        p.push('/');
    }
    if p.contains("//") {
        return Err("must not contain empty path segments ('//')".to_string());
    }
    for segment in p.trim_matches('/').split('/') {
        if segment == "." || segment == ".." {
            return Err("must not contain '.' or '..' segments".to_string());
        }
        let bytes = segment.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let c = bytes[i] as char;
            if c == '%' {
                if i + 2 >= bytes.len()
                    || !bytes[i + 1].is_ascii_hexdigit()
                    || !bytes[i + 2].is_ascii_hexdigit()
                {
                    return Err("has an invalid percent escape".to_string());
                }
                let decoded = u8::from_str_radix(&segment[i + 1..i + 3], 16)
                    .map_err(|_| "has an invalid percent escape".to_string())?;
                if decoded == b'/' || decoded == b'\\' || decoded < 0x20 || decoded == 0x7f {
                    return Err("must not percent-encode path separators or controls".to_string());
                }
                i += 3;
            } else if c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~') {
                i += 1;
            } else {
                return Err(format!(
                    "contains unsupported character {c:?}; use URL-safe ASCII or percent-encoding"
                ));
            }
        }
        let decoded = percent_decode_str(segment)
            .decode_utf8()
            .map_err(|_| "has a non-UTF-8 percent escape".to_string())?;
        if decoded == "." || decoded == ".." {
            return Err("must not contain encoded '.' or '..' segments".to_string());
        }
    }
    Ok(p)
}

fn validate_origin(raw: &str) -> Result<String, String> {
    let url = Url::parse(raw).map_err(|e| e.to_string())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("must use http:// or https://".to_string());
    }
    if url.host_str().is_none() || url.host_str() == Some("") {
        return Err("must include a host".to_string());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("must not include credentials".to_string());
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err("must not include a query or fragment".to_string());
    }
    if url.path() != "/" && !url.path().is_empty() {
        return Err(
            "must be an origin only, without a path (use site.base_path for a subpath)".to_string(),
        );
    }
    Ok(url.origin().ascii_serialization())
}

fn validate_http_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed != raw {
        return Err("must not have leading or trailing whitespace".to_string());
    }
    if raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("must not contain whitespace or control characters".to_string());
    }
    let url = Url::parse(raw).map_err(|e| e.to_string())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("must use http:// or https://".to_string());
    }
    if url.host_str().is_none() || url.host_str() == Some("") {
        return Err("must include a host".to_string());
    }
    Ok(url.to_string())
}

fn normalize_accent(raw: &str) -> Result<String, String> {
    let s = raw.trim();
    let hex = s.strip_prefix('#').unwrap_or(s);
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) || !matches!(hex.len(), 3 | 6) {
        return Err("expected a 3- or 6-digit hex color such as #6366f1".to_string());
    }
    let expanded = if hex.len() == 3 {
        hex.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        hex.to_string()
    };
    Ok(format!("#{}", expanded.to_lowercase()))
}

fn validate_logo(raw: &str) -> Result<String, String> {
    let s = raw.trim();
    if !s.starts_with('/') || s.starts_with("//") {
        return Err("must be a root-relative asset path such as \"/logo.svg\"".to_string());
    }
    if s.contains('?')
        || s.contains('#')
        || s.contains('\\')
        || s.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err("must not contain whitespace, query, fragment, or backslashes".to_string());
    }
    let without = s.trim_start_matches('/');
    if without.is_empty() || without.ends_with('/') {
        return Err("must point to an asset file, not a directory".to_string());
    }
    for segment in without.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err("must not contain empty, '.' or '..' path segments".to_string());
        }
        let decoded = percent_decode_str(segment)
            .decode_utf8()
            .map_err(|_| "contains an invalid percent escape".to_string())?;
        if decoded == "." || decoded == ".." || decoded.contains('/') || decoded.contains('\\') {
            return Err("contains an unsafe encoded path segment".to_string());
        }
    }
    Ok(s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_path_normalization_and_safety() {
        assert_eq!(normalize_base_path("/").unwrap(), "/");
        assert_eq!(normalize_base_path("docs").unwrap(), "/docs/");
        assert_eq!(normalize_base_path("/docs").unwrap(), "/docs/");
        assert_eq!(normalize_base_path("/a/b/").unwrap(), "/a/b/");
        assert!(normalize_base_path("").is_err());
        assert!(normalize_base_path("/a//b/").is_err());
        assert!(normalize_base_path("/a/../b/").is_err());
        assert!(normalize_base_path("/a?x/").is_err());
        assert!(normalize_base_path("/a b/").is_err());
        assert!(normalize_base_path("/a%2fb/").is_err());
        assert_eq!(normalize_base_path("/d%C3%B6cs/").unwrap(), "/d%C3%B6cs/");
    }

    #[test]
    fn accent_and_origin_validation() {
        assert_eq!(normalize_accent("#ABC").unwrap(), "#aabbcc");
        assert_eq!(normalize_accent("6366F1").unwrap(), "#6366f1");
        assert!(normalize_accent("red").is_err());
        assert!(normalize_accent("#12").is_err());
        assert_eq!(
            validate_origin("https://example.com/").unwrap(),
            "https://example.com"
        );
        assert!(validate_origin("https://example.com/docs").is_err());
        assert!(validate_origin("ftp://example.com").is_err());
        assert!(validate_origin("https://user:pass@example.com").is_err());
    }

    #[test]
    fn logo_validation() {
        assert_eq!(validate_logo("/logo.svg").unwrap(), "/logo.svg");
        assert!(validate_logo("logo.svg").is_err());
        assert!(validate_logo("//evil.example/x.svg").is_err());
        assert!(validate_logo("/a/../b.svg").is_err());
        assert!(validate_logo("/logo.svg?x=1").is_err());
    }
}
