//! Discovery, parsing, routes, redirects, navigation and output-layout safety.

use crate::config::{display_rel, LoadedConfig};
use crate::diagnostics::{codes, Diagnostic};
use crate::directives::{parse_blocks, Block};
use crate::frontmatter::{parse_document, MAX_ASSET_BYTES, MAX_DOCUMENT_BYTES};
use crate::markdown::first_h1_text;
use crate::model::{
    BuildMode, DocMeta, LinkIndex, NavEntry, NavGroup, NavLink, NavModel, NavSection,
};
use crate::slug::{fold_identity, humanize, route_output_path, slugify_route_segment};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;
use walkdir::WalkDir;

pub const RESERVED_DIRS: [&str; 3] = ["assets", "pagefind", "__docforge"];
pub const RESERVED_FILES: [&str; 5] = [
    "404.html",
    "sitemap.xml",
    "robots.txt",
    ".docforge-manifest.json",
    ".nojekyll",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetSource {
    Content,
    Public,
}

#[derive(Debug, Clone)]
pub struct AssetFile {
    pub key: String,
    pub abs_path: PathBuf,
    pub hash: String,
    pub display_path: String,
    pub source: AssetSource,
}

#[derive(Debug, Clone)]
pub struct RawDoc {
    pub source_id: String,
    pub source_rel: String,
    pub path: PathBuf,
    pub display_path: String,
    pub hash: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ParsedDoc {
    pub source_id: String,
    pub source_rel: String,
    pub display_path: String,
    pub input_hash: String,
    pub blocks: Vec<Block>,
    pub meta: DocMeta,
}

#[derive(Debug, Default)]
pub struct Discovery {
    pub docs: Vec<RawDoc>,
    pub assets: Vec<AssetFile>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone)]
pub struct RedirectDoc {
    pub route: String,
    pub target_route: String,
    pub source_id: String,
}

#[derive(Debug, Default)]
pub struct Catalog {
    pub docs: Vec<DocMeta>,
    pub active_docs: Vec<DocMeta>,
    pub assets: Vec<AssetFile>,
    pub redirects: Vec<RedirectDoc>,
    pub redirect_map: BTreeMap<String, String>,
    pub link_index: LinkIndex,
    pub nav: NavModel,
    pub diagnostics: Vec<Diagnostic>,
}

fn rel_key(rel: &Path) -> Option<String> {
    let mut parts = Vec::new();
    for comp in rel.components() {
        let s = comp.as_os_str().to_str()?;
        if s.contains('\\') || s.chars().any(|c| c.is_control()) {
            return None;
        }
        parts.push(s);
    }
    let joined = parts.join("/");
    Some(joined.nfc().collect::<String>())
}

fn display_for(root: &Path, path: &Path) -> String {
    display_rel(path, root)
}

/// Walk content and public directories. Never follows symlinks, ignores hidden
/// files in content, and rejects active HTML assets and unsupported `.mdx`.
pub fn discover(config: &LoadedConfig) -> Discovery {
    let mut out = Discovery::default();
    let root = &config.root;
    let content_dir = &config.content_dir;
    let mut asset_map: BTreeMap<String, AssetFile> = BTreeMap::new();

    if !content_dir.is_dir() {
        return out;
    }
    for entry in WalkDir::new(content_dir).follow_links(false) {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                out.diagnostics.push(Diagnostic::error(
                    codes::CONTENT_DIR,
                    format!("cannot walk content directory: {e}"),
                ));
                continue;
            }
        };
        let path = entry.path();
        let rel = path.strip_prefix(content_dir).unwrap_or(path);
        let rel_str = rel_key(rel);
        let ft = entry.file_type();
        if ft.is_symlink() {
            if rel_str
                .as_deref()
                .is_some_and(|r| !r.split('/').any(|s| s.starts_with('.')))
            {
                out.diagnostics.push(
                    Diagnostic::error(codes::SYMLINK_REJECTED, "symlinks are not allowed in documentation content")
                        .at(display_for(root, path), None, None)
                        .with_hint("replace the symlink with a regular file or folder inside the content directory"),
                );
            }
            continue;
        }
        if ft.is_dir() {
            continue;
        }
        if !ft.is_file() {
            continue;
        }
        let Some(rel_norm) = rel_str else {
            out.diagnostics.push(Diagnostic::error(
                codes::ASSET_UNSAFE,
                format!(
                    "file name is not valid UTF-8 or contains unsafe characters: {}",
                    path.display()
                ),
            ));
            continue;
        };
        if rel_norm.split('/').any(|s| s.starts_with('.')) {
            continue; // hidden files/folders in content are editor/tool junk
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext.eq_ignore_ascii_case("mdx") {
            out.diagnostics.push(
                Diagnostic::error(codes::MDX_UNSUPPORTED, "`.mdx` is not supported; docforge executes Markdown only")
                    .at(display_for(root, path), None, None)
                    .with_hint("rename to `.md`, remove JSX/imports/expressions, and use supported directives or GFM Markdown"),
            );
            continue;
        }
        if ext == "md" {
            let meta = match fs::metadata(path) {
                Ok(m) => m,
                Err(e) => {
                    out.diagnostics.push(Diagnostic::error(
                        codes::IO,
                        format!("cannot read {}: {e}", path.display()),
                    ));
                    continue;
                }
            };
            if meta.len() > MAX_DOCUMENT_BYTES {
                out.diagnostics.push(
                    Diagnostic::error(
                        codes::FILE_TOO_LARGE,
                        format!(
                            "document is {} bytes; the limit is {} bytes",
                            meta.len(),
                            MAX_DOCUMENT_BYTES
                        ),
                    )
                    .at(display_for(root, path), None, None),
                );
                continue;
            }
            let bytes = match fs::read(path) {
                Ok(b) => b,
                Err(e) => {
                    out.diagnostics.push(Diagnostic::error(
                        codes::IO,
                        format!("cannot read {}: {e}", path.display()),
                    ));
                    continue;
                }
            };
            let hash = blake3::hash(&bytes).to_hex().to_string();
            let source_rel = rel_norm.clone();
            let source_id = source_rel
                .strip_suffix(".md")
                .unwrap_or(&source_rel)
                .to_string();
            out.docs.push(RawDoc {
                source_id,
                source_rel,
                path: path.to_path_buf(),
                display_path: display_for(root, path),
                hash,
                bytes,
            });
            continue;
        }
        // Non-Markdown content file: an asset mapped at the same relative path.
        if let Some(diag) = active_html_asset_diag(ext, path, root) {
            out.diagnostics.push(diag);
            continue;
        }
        let Some(asset) = read_asset(
            path,
            rel_norm,
            AssetSource::Content,
            root,
            &mut out.diagnostics,
        ) else {
            continue;
        };
        if let Some(existing) = asset_map.get(&asset.key) {
            out.diagnostics.push(collision_diag(&asset, existing));
        } else {
            asset_map.insert(asset.key.clone(), asset);
        }
    }

    // Public files are copied verbatim to the output root; hidden directories
    // such as `.well-known` are allowed, `.git` and active HTML are not.
    let public_dir = &config.public_dir;
    if public_dir.is_dir() {
        for entry in WalkDir::new(public_dir).follow_links(false) {
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    out.diagnostics.push(Diagnostic::error(
                        codes::IO,
                        format!("cannot walk public directory: {e}"),
                    ));
                    continue;
                }
            };
            let path = entry.path();
            let rel = path.strip_prefix(public_dir).unwrap_or(path);
            let rel_norm = match rel_key(rel) {
                Some(s) => s,
                None => {
                    out.diagnostics.push(Diagnostic::error(
                        codes::ASSET_UNSAFE,
                        format!(
                            "public file name is not valid UTF-8 or contains unsafe characters: {}",
                            path.display()
                        ),
                    ));
                    continue;
                }
            };
            let ft = entry.file_type();
            if ft.is_symlink() {
                out.diagnostics.push(
                    Diagnostic::error(
                        codes::SYMLINK_REJECTED,
                        "symlinks are not allowed in public assets",
                    )
                    .at(display_for(root, path), None, None)
                    .with_hint("copy the target file into public/ as a regular file"),
                );
                continue;
            }
            if ft.is_dir() || !ft.is_file() {
                continue;
            }
            if rel_norm.split('/').any(|s| s == ".git") {
                out.diagnostics.push(
                    Diagnostic::error(
                        codes::ASSET_UNSAFE,
                        "files under `.git` may not be published as assets",
                    )
                    .at(display_for(root, path), None, None),
                );
                continue;
            }
            if rel_norm == ".DS_Store" || rel_norm.ends_with("/.DS_Store") {
                continue;
            }
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if let Some(diag) = active_html_asset_diag(ext, path, root) {
                out.diagnostics.push(diag);
                continue;
            }
            let Some(asset) = read_asset(
                path,
                rel_norm,
                AssetSource::Public,
                root,
                &mut out.diagnostics,
            ) else {
                continue;
            };
            if let Some(existing) = asset_map.get(&asset.key) {
                out.diagnostics.push(collision_diag(&asset, existing));
            } else {
                asset_map.insert(asset.key.clone(), asset);
            }
        }
    }

    out.docs.sort_by(|a, b| a.source_id.cmp(&b.source_id));
    out.assets = asset_map.into_values().collect();
    out.diagnostics.sort_by(|a, b| {
        (a.path.as_deref(), a.line, a.column, &a.code).cmp(&(
            b.path.as_deref(),
            b.line,
            b.column,
            &b.code,
        ))
    });
    out
}

fn active_html_asset_diag(ext: &str, path: &Path, root: &Path) -> Option<Diagnostic> {
    if matches!(
        ext.to_ascii_lowercase().as_str(),
        "html" | "htm" | "xhtml" | "shtml" | "mhtml"
    ) {
        Some(
            Diagnostic::error(codes::ASSET_ACTIVE_HTML, "active HTML assets are rejected by default")
                .at(display_for(root, path), None, None)
                .with_hint("HTML must be authored as Markdown pages; static binary assets only. The generated 404 page is reserved."),
        )
    } else {
        None
    }
}

fn collision_diag(new: &AssetFile, old: &AssetFile) -> Diagnostic {
    Diagnostic::error(
        codes::ASSET_COLLISION,
        format!(
            "asset path `{}` is produced by both {} and {}",
            new.key, old.display_path, new.display_path
        ),
    )
    .at(new.display_path.clone(), None, None)
    .with_hint("content assets and public assets share the output namespace; rename one")
}

fn read_asset(
    path: &Path,
    key: String,
    source: AssetSource,
    root: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<AssetFile> {
    let display_path = display_for(root, path);
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) => {
            diagnostics.push(Diagnostic::error(
                codes::IO,
                format!("cannot stat asset {}: {e}", path.display()),
            ));
            return None;
        }
    };
    if meta.len() > MAX_ASSET_BYTES {
        diagnostics.push(
            Diagnostic::error(
                codes::FILE_TOO_LARGE,
                format!(
                    "asset is {} bytes; the limit is {} bytes",
                    meta.len(),
                    MAX_ASSET_BYTES
                ),
            )
            .at(display_path, None, None),
        );
        return None;
    }
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            diagnostics.push(
                Diagnostic::error(
                    codes::IO,
                    format!("cannot read asset {}: {e}", path.display()),
                )
                .at(display_path, None, None),
            );
            return None;
        }
    };
    let hash = blake3::hash(&bytes).to_hex().to_string();
    Some(AssetFile {
        key,
        abs_path: path.to_path_buf(),
        hash,
        display_path,
        source,
    })
}

/// Parse one raw document (frontmatter, directives, title fallback).
pub fn parse_raw_doc(raw: &RawDoc) -> Result<ParsedDoc, Vec<Diagnostic>> {
    let text = match std::str::from_utf8(&raw.bytes) {
        Ok(t) => t,
        Err(e) => {
            let valid = e.valid_up_to();
            let prefix = String::from_utf8_lossy(&raw.bytes[..valid]);
            let line = prefix.bytes().filter(|b| *b == b'\n').count() + 1;
            let col = prefix
                .rsplit('\n')
                .next()
                .map(|s| s.chars().count() + 1)
                .unwrap_or(1);
            return Err(vec![Diagnostic::error(
                codes::CONTENT_UTF8,
                format!("document is not valid UTF-8 (invalid byte at offset {valid})"),
            )
            .at(raw.display_path.clone(), Some(line), Some(col))
            .with_hint("save the file as UTF-8")]);
        }
    };
    let doc = parse_document(text, &raw.display_path)?;
    let blocks = parse_blocks(&doc.body, doc.body_start_line, &raw.display_path)?;
    let fm = doc.frontmatter;
    let (title, title_from_heading) = match fm.title.clone() {
        Some(t) => (t, false),
        None => match first_h1_text(&blocks) {
            Some(t) => (t, true),
            None => {
                let stem = raw.source_id.rsplit('/').next().unwrap_or(&raw.source_id);
                let h = humanize(stem);
                (
                    if h.trim().is_empty() {
                        "Untitled".to_string()
                    } else {
                        h
                    },
                    false,
                )
            }
        },
    };
    let route = fm
        .slug
        .clone()
        .unwrap_or_else(|| auto_route(&raw.source_id));
    let meta = DocMeta {
        source_id: raw.source_id.clone(),
        source_rel: raw.source_rel.clone(),
        title,
        description: fm.description.clone(),
        order: fm.order,
        sidebar_label: fm.sidebar_label.clone(),
        draft: fm.draft,
        hidden: fm.hidden,
        route,
        redirect_from: fm.redirect_from.clone(),
        title_from_heading,
    };
    Ok(ParsedDoc {
        source_id: raw.source_id.clone(),
        source_rel: raw.source_rel.clone(),
        display_path: raw.display_path.clone(),
        input_hash: raw.hash.clone(),
        blocks,
        meta,
    })
}

/// Parse raw documents in parallel and collect all diagnostics.
pub fn parse_docs(raw_docs: &[RawDoc]) -> (Vec<ParsedDoc>, Vec<Diagnostic>) {
    let results: Vec<Result<ParsedDoc, Vec<Diagnostic>>> =
        raw_docs.par_iter().map(parse_raw_doc).collect();
    let mut docs = Vec::new();
    let mut diagnostics = Vec::new();
    for result in results {
        match result {
            Ok(doc) => docs.push(doc),
            Err(mut errs) => diagnostics.append(&mut errs),
        }
    }
    docs.sort_by(|a, b| a.source_id.cmp(&b.source_id));
    sort_diagnostics(&mut diagnostics);
    (docs, diagnostics)
}

pub fn sort_diagnostics(diags: &mut Vec<Diagnostic>) {
    diags.sort_by(|a, b| {
        (a.path.as_deref(), a.line, a.column, &a.code, &a.message).cmp(&(
            b.path.as_deref(),
            b.line,
            b.column,
            &b.code,
            &b.message,
        ))
    });
    diags.dedup_by(|a, b| {
        a.code == b.code && a.path == b.path && a.line == b.line && a.message == b.message
    });
}

/// `theme.logo` must point at a real public/content asset. The URL emitted in
/// pages applies `base_path`; the config value itself is a root-relative asset
/// path (percent escapes and Unicode are normalized for lookup).
pub fn validate_logo(config: &LoadedConfig, assets: &[AssetFile]) -> Option<Diagnostic> {
    let raw = config.config.theme.logo.as_ref()?;
    let without = raw.trim_start_matches('/');
    let decoded = percent_encoding::percent_decode_str(without)
        .decode_utf8()
        .ok()?;
    let key: String = decoded.nfc().collect();
    if assets.iter().any(|a| a.key == key) {
        None
    } else {
        Some(
            Diagnostic::error(
                codes::ASSET_LOGO_MISSING,
                format!("theme.logo points to `{raw}`, but no matching file exists under the content or public asset roots"),
            )
            .at("docforge.toml", None, None)
            .with_hint("place the logo file at that root-relative path under public/ or the content directory, or remove theme.logo"),
        )
    }
}

pub fn auto_route(source_id: &str) -> String {
    let parts: Vec<&str> = source_id.split('/').collect();
    let Some((last, dirs)) = parts.split_last() else {
        return "/".to_string();
    };
    let mut out = String::from("/");
    for dir in dirs {
        out.push_str(&slugify_route_segment(dir));
        out.push('/');
    }
    if *last != "index" {
        out.push_str(&slugify_route_segment(last));
        out.push('/');
    }
    out
}

fn doc_display(config: &LoadedConfig, meta: &DocMeta) -> String {
    format!(
        "{}/{}",
        config.config.build.content_dir.trim_end_matches('/'),
        meta.source_rel
    )
}

fn normalize_redirect_route(raw: &str) -> Result<String, String> {
    let s = raw.trim();
    if s.is_empty() || !s.starts_with('/') {
        return Err("expected a site-relative route starting with '/'".to_string());
    }
    if s.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("must not contain whitespace or control characters".to_string());
    }
    if s.contains('\\') || s.contains('?') || s.contains('#') {
        return Err("must not contain backslashes, query strings, or fragments".to_string());
    }
    if s.contains("//") {
        return Err("must not contain empty path segments ('//')".to_string());
    }
    for segment in s.trim_matches('/').split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err("must not contain empty, '.' or '..' segments".to_string());
        }
        if segment.contains('%') {
            let bytes = segment.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'%' {
                    if i + 2 >= bytes.len()
                        || !bytes[i + 1].is_ascii_hexdigit()
                        || !bytes[i + 2].is_ascii_hexdigit()
                    {
                        return Err("contains an invalid percent escape".to_string());
                    }
                    let decoded = u8::from_str_radix(&segment[i + 1..i + 3], 16).unwrap_or(0);
                    if decoded == b'/' || decoded == b'\\' || decoded < 0x20 || decoded == 0x7f {
                        return Err(
                            "must not percent-encode path separators or controls".to_string()
                        );
                    }
                    i += 3;
                } else {
                    i += 1;
                }
            }
        }
    }
    let mut out = s.to_string();
    if !out.ends_with('/') && !out.to_ascii_lowercase().ends_with(".html") {
        out.push('/');
    }
    Ok(out)
}

fn redirect_output_path(route: &str) -> String {
    if let Some(inner) = route.strip_suffix('/') {
        let inner = inner.trim_start_matches('/');
        if inner.is_empty() {
            "index.html".to_string()
        } else {
            format!("{inner}/index.html")
        }
    } else {
        route.trim_start_matches('/').to_string()
    }
}

fn first_segment(path: &str) -> &str {
    path.split('/').next().unwrap_or("")
}

fn reserved_dir_for(path: &str) -> bool {
    RESERVED_DIRS.contains(&first_segment(path))
}

fn reserved_file_for(path: &str) -> bool {
    RESERVED_FILES.contains(&path)
}

fn push_nav_page(
    seen: &mut HashSet<String>,
    items: &mut Vec<NavEntry>,
    flat: &mut Vec<NavLink>,
    meta: &DocMeta,
    _config: &LoadedConfig,
    diagnostics: &mut Vec<Diagnostic>,
    context: &str,
) {
    if meta.hidden {
        return;
    }
    if !seen.insert(meta.source_id.clone()) {
        diagnostics.push(
            Diagnostic::error(
                codes::NAV_INVALID,
                format!("{context} lists page `{}` more than once (duplicate explicit navigation entry)", meta.source_id),
            )
            .at("docforge.toml", None, None),
        );
        return;
    }
    let link = NavLink {
        source_id: meta.source_id.clone(),
        title: meta.nav_label().to_string(),
        route: meta.route.clone(),
    };
    flat.push(link.clone());
    items.push(NavEntry::Page(link));
}

fn page_sort_key(meta: &DocMeta) -> (bool, i64, String, String, String) {
    (
        meta.order.is_none(),
        meta.order.unwrap_or(0),
        meta.nav_label().to_lowercase(),
        meta.title.to_lowercase(),
        meta.source_id.clone(),
    )
}

/// Build a nested automatic navigation tree for a set of visible docs.
fn auto_entries(
    docs: &[DocMeta],
    prefix: &str,
    seen: &mut HashSet<String>,
    flat: &mut Vec<NavLink>,
    config: &LoadedConfig,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<NavEntry> {
    let mut direct_pages: Vec<&DocMeta> = Vec::new();
    let mut child_dirs: BTreeMap<String, Vec<&DocMeta>> = BTreeMap::new();
    for meta in docs {
        if meta.hidden || !seen_allowed(seen, &meta.source_id) {
            continue;
        }
        let (parent, _) = meta
            .source_id
            .rsplit_once('/')
            .unwrap_or(("", meta.source_id.as_str()));
        if parent == prefix {
            direct_pages.push(meta);
        } else if parent.starts_with(prefix) {
            let tail = parent
                .strip_prefix(prefix)
                .unwrap_or(parent)
                .trim_start_matches('/');
            if let Some(first) = tail.split('/').next() {
                child_dirs.entry(first.to_string()).or_default().push(meta);
            }
        }
    }
    let mut entries: Vec<(bool, i64, String, String, String, NavEntry)> = Vec::new();
    direct_pages.sort_by_key(|a| page_sort_key(a));
    for meta in direct_pages {
        if meta.hidden || seen.contains(&meta.source_id) {
            continue;
        }
        let link = NavLink {
            source_id: meta.source_id.clone(),
            title: meta.nav_label().to_string(),
            route: meta.route.clone(),
        };
        seen.insert(meta.source_id.clone());
        flat.push(link.clone());
        let key = page_sort_key(meta);
        entries.push((key.0, key.1, key.2, key.3, key.4, NavEntry::Page(link)));
    }
    // Subdirectories: deterministic label from visible index title else folder name.
    for (dir, descendants) in child_dirs {
        let dir_prefix = if prefix.is_empty() {
            dir.clone()
        } else {
            format!("{prefix}/{dir}")
        };
        let index_id = format!("{dir_prefix}/index");
        let label = descendants
            .iter()
            .find(|m| m.source_id == index_id && !m.hidden)
            .map(|m| m.title.clone())
            .unwrap_or_else(|| {
                let h = humanize(&dir);
                if h.is_empty() {
                    dir.clone()
                } else {
                    h
                }
            });
        let visible: Vec<DocMeta> = descendants.iter().map(|m| (*m).clone()).collect();
        // If the folder only contains hidden pages, omit it entirely.
        if !visible.iter().any(|m| !m.hidden) {
            continue;
        }
        let children = auto_entries(&visible, &dir_prefix, seen, flat, config, diagnostics);
        if children.is_empty() {
            continue;
        }
        let min_order = visible
            .iter()
            .filter(|m| !m.hidden)
            .filter_map(|m| m.order)
            .min();
        let label_key = label.to_lowercase();
        entries.push((
            min_order.is_none(),
            min_order.unwrap_or(0),
            label_key,
            label.clone(),
            dir_prefix.clone(),
            NavEntry::Section(NavSection {
                label,
                items: children,
                source_path: dir_prefix,
            }),
        ));
    }
    entries.sort_by(|a, b| (a.0, a.1, &a.2, &a.3, &a.4).cmp(&(b.0, b.1, &b.2, &b.3, &b.4)));
    entries.into_iter().map(|e| e.5).collect()
}

fn seen_allowed(seen: &HashSet<String>, source_id: &str) -> bool {
    !seen.contains(source_id)
}

fn explicit_directory_entries(
    docs: &[DocMeta],
    directory: &str,
    seen: &mut HashSet<String>,
    flat: &mut Vec<NavLink>,
    config: &LoadedConfig,
    diagnostics: &mut Vec<Diagnostic>,
    group_label: &str,
) -> Vec<NavEntry> {
    let visible: Vec<DocMeta> = docs
        .iter()
        .filter(|m| {
            !m.hidden
                && (m.source_id == directory || m.source_id.starts_with(&format!("{directory}/")))
        })
        .cloned()
        .collect();
    for meta in &visible {
        if seen.contains(&meta.source_id) {
            diagnostics.push(
                Diagnostic::error(
                    codes::NAV_INVALID,
                    format!("nav group {group_label:?} directory `{directory}` duplicates page `{}` already listed elsewhere in navigation", meta.source_id),
                )
                .at("docforge.toml", None, None)
                .with_hint("explicit navigation entries must be unique across groups and directories"),
            );
        }
    }
    if visible.is_empty() {
        diagnostics.push(
            Diagnostic::error(
                codes::NAV_INVALID,
                format!("nav group {group_label:?} references directory `{directory}`, which has no visible pages"),
            )
            .at("docforge.toml", None, None),
        );
        return Vec::new();
    }
    // Mark pages as seen while flattening in navigation order.
    let entries = auto_entries(&visible, directory, seen, flat, config, diagnostics);
    if entries.is_empty() {
        diagnostics.push(
            Diagnostic::error(
                codes::NAV_INVALID,
                format!(
                    "nav group {group_label:?} directory `{directory}` expands to no visible pages"
                ),
            )
            .at("docforge.toml", None, None),
        );
    }
    entries
}

fn build_nav(
    config: &LoadedConfig,
    all_docs: &[DocMeta],
    active_docs: &[DocMeta],
    mut diagnostics: Vec<Diagnostic>,
) -> (NavModel, Vec<Diagnostic>) {
    let visible: Vec<DocMeta> = active_docs.iter().filter(|m| !m.hidden).cloned().collect();
    let mut nav = NavModel::default();
    let mut seen: HashSet<String> = HashSet::new();
    if config.config.nav.is_empty() {
        // Automatic: root pages first, then top-level folder sections.
        let mut root_pages: Vec<&DocMeta> = visible
            .iter()
            .filter(|m| !m.source_id.contains('/'))
            .collect();
        root_pages.sort_by_key(|a| page_sort_key(a));
        for meta in root_pages {
            let link = NavLink {
                source_id: meta.source_id.clone(),
                title: meta.nav_label().to_string(),
                route: meta.route.clone(),
            };
            seen.insert(meta.source_id.clone());
            nav.flat.push(link.clone());
            nav.root_pages.push(link);
        }
        let mut dirs: BTreeSet<String> = BTreeSet::new();
        for meta in &visible {
            if let Some((parent, _)) = meta.source_id.rsplit_once('/') {
                dirs.insert(parent.split('/').next().unwrap_or(parent).to_string());
            }
        }
        // Auto groups sort by minimum explicit order (ordered pages first),
        // then section label, then normalized directory path. Root pages stay
        // at the top of the sidebar.
        let mut groups: Vec<(bool, i64, String, String, String, Vec<DocMeta>)> = Vec::new();
        for dir in dirs {
            let descendants: Vec<DocMeta> = visible
                .iter()
                .filter(|m| m.source_id.starts_with(&format!("{dir}/")))
                .cloned()
                .collect();
            let index_id = format!("{dir}/index");
            let label = descendants
                .iter()
                .find(|m| m.source_id == index_id)
                .map(|m| m.title.clone())
                .unwrap_or_else(|| humanize(&dir));
            let min_order = descendants.iter().filter_map(|m| m.order).min();
            groups.push((
                min_order.is_none(),
                min_order.unwrap_or(0),
                label.to_lowercase(),
                label,
                dir,
                descendants,
            ));
        }
        groups.sort_by(|a, b| (a.0, a.1, &a.2, &a.4).cmp(&(b.0, b.1, &b.2, &b.4)));
        for (_no_order, _order, _label_key, label, dir, descendants) in groups {
            let items = auto_entries(
                &descendants,
                &dir,
                &mut seen,
                &mut nav.flat,
                config,
                &mut diagnostics,
            );
            if items.is_empty() {
                continue;
            }
            nav.groups.push(NavGroup {
                label,
                items,
                from_directory: true,
            });
        }
        return (nav, diagnostics);
    }

    for group in &config.config.nav {
        let label = group.label.clone();
        let mut items: Vec<NavEntry> = Vec::new();
        if let Some(ref list) = group.items {
            for id in list {
                let Some(meta) = all_docs.iter().find(|m| &m.source_id == id) else {
                    diagnostics.push(
                        Diagnostic::error(codes::NAV_INVALID, format!("nav group {label:?} references unknown page `{id}`"))
                            .at("docforge.toml", None, None)
                            .with_hint("use content-relative page ids without `.md`, e.g. \"guide/index\" or \"getting-started\""),
                    );
                    continue;
                };
                if meta.hidden {
                    continue;
                }
                if !active_docs.iter().any(|m| m.source_id == meta.source_id) {
                    diagnostics.push(
                        Diagnostic::error(
                            codes::NAV_INVALID,
                            format!("nav group {label:?} references draft page `{id}`, which is excluded from production"),
                        )
                        .at("docforge.toml", None, None)
                        .with_hint("remove the entry from navigation or publish the draft (remove `draft: true`)"),
                    );
                    continue;
                }
                push_nav_page(
                    &mut seen,
                    &mut items,
                    &mut nav.flat,
                    meta,
                    config,
                    &mut diagnostics,
                    &format!("nav group {label:?}"),
                );
            }
        }
        if let Some(directory) = &group.directory {
            let dir_items = explicit_directory_entries(
                active_docs,
                directory,
                &mut seen,
                &mut nav.flat,
                config,
                &mut diagnostics,
                &label,
            );
            items.extend(dir_items);
        }
        if items.is_empty() {
            diagnostics.push(
                Diagnostic::error(
                    codes::NAV_INVALID,
                    format!("nav group {label:?} resolves to no visible pages"),
                )
                .at("docforge.toml", None, None)
                .with_hint("add known page ids, or a directory containing visible pages; hidden pages are omitted from navigation"),
            );
        } else {
            nav.groups.push(NavGroup {
                label,
                items,
                from_directory: false,
            });
        }
    }
    // Unassigned visible pages are appended deterministically under "Other".
    let remaining: Vec<DocMeta> = visible
        .iter()
        .filter(|m| !seen.contains(&m.source_id))
        .cloned()
        .collect();
    if !remaining.is_empty() {
        let mut other_flat: Vec<NavLink> = Vec::new();
        let mut other_seen: HashSet<String> = seen.clone();
        let items = auto_entries(
            &remaining,
            "",
            &mut other_seen,
            &mut other_flat,
            config,
            &mut diagnostics,
        );
        // auto_entries mutates flat in traversal order; append those pages.
        nav.flat.extend(other_flat);
        if !items.is_empty() {
            nav.groups.push(NavGroup {
                label: "Other".to_string(),
                items,
                from_directory: false,
            });
        }
    }
    (nav, diagnostics)
}

fn validate_output_layout(
    config: &LoadedConfig,
    all_docs: &[DocMeta],
    active_docs: &[DocMeta],
    redirects: &[RedirectDoc],
    assets: &[AssetFile],
    diagnostics: &mut Vec<Diagnostic>,
) {
    #[derive(Clone)]
    struct Entry {
        path: String,
        owner: String,
        code: &'static str,
    }
    let mut files: BTreeMap<String, Entry> = BTreeMap::new();
    let insert = |files: &mut BTreeMap<String, Entry>,
                  entry: Entry,
                  diags: &mut Vec<Diagnostic>| {
        let fold = fold_identity(&entry.path);
        if let Some(existing) = files.get(&fold) {
            let code = if existing.code == codes::RESERVED_COLLISION
                || entry.code == codes::RESERVED_COLLISION
            {
                codes::RESERVED_COLLISION
            } else if existing.code == codes::ASSET_COLLISION
                || entry.code == codes::ASSET_COLLISION
            {
                codes::ASSET_COLLISION
            } else {
                codes::RESERVED_COLLISION
            };
            diags.push(
                Diagnostic::error(
                    code,
                    format!("output path collision: `{}` is claimed by both {} and {}", entry.path, existing.owner, entry.owner),
                )
                .with_hint("routes, redirects, assets and reserved generated files share one output namespace; rename one"),
            );
            return;
        }
        files.insert(fold, entry);
    };
    for reserved in RESERVED_FILES {
        insert(
            &mut files,
            Entry {
                path: reserved.to_string(),
                owner: format!("reserved generated file `{reserved}`"),
                code: codes::RESERVED_COLLISION,
            },
            diagnostics,
        );
    }
    let add_source = |files: &mut BTreeMap<String, Entry>,
                      path: String,
                      owner: String,
                      kind: &'static str,
                      code: &'static str,
                      diags: &mut Vec<Diagnostic>| {
        if reserved_dir_for(&path) {
            diags.push(
                Diagnostic::error(
                    codes::RESERVED_COLLISION,
                    format!("{owner} maps to `{path}`, inside the reserved generated namespace `{}`/", first_segment(&path)),
                )
                .with_hint("source routes and assets may not use the generated /assets/, /pagefind/ or /__docforge/ namespaces"),
            );
            return;
        }
        let _ = kind;
        if reserved_file_for(&path) {
            diags.push(
                Diagnostic::error(
                    codes::RESERVED_COLLISION,
                    format!("{owner} collides with the reserved generated file `{path}`"),
                )
                .with_hint(
                    "rename the page route or asset; this output path is reserved by docforge",
                ),
            );
            return;
        }
        insert(files, Entry { path, owner, code }, diags);
    };
    // Validate every document's route/output, including drafts, so production
    // and dev agree on reserved names and collisions.
    for meta in all_docs {
        let output = route_output_path(&meta.route);
        let owner = format!("page `{}`", doc_display(config, meta));
        add_source(
            &mut files,
            output,
            owner,
            "page",
            codes::RESERVED_COLLISION,
            diagnostics,
        );
    }
    for redirect in redirects {
        let output = redirect_output_path(&redirect.route);
        let owner = format!(
            "redirect `{}` (from {})",
            redirect.route, redirect.source_id
        );
        add_source(
            &mut files,
            output,
            owner,
            "redirect",
            codes::RESERVED_COLLISION,
            diagnostics,
        );
    }
    for asset in assets {
        let owner = format!("asset `{}`", asset.display_path);
        add_source(
            &mut files,
            asset.key.clone(),
            owner,
            "asset",
            codes::ASSET_COLLISION,
            diagnostics,
        );
    }
    // Detect file-vs-directory conflicts (e.g. an asset `guide` beside a page
    // route `/guide/`, or a page route `/404.html/`).
    let keys: Vec<String> = files.keys().cloned().collect();
    for key in &keys {
        let mut search = key.as_str();
        while let Some(pos) = search.rfind('/') {
            let prefix = &search[..pos];
            if let Some(conflict) = files.get(prefix) {
                if let Some(entry) = files.get(key) {
                    diagnostics.push(
                        Diagnostic::error(
                            codes::RESERVED_COLLISION,
                            format!(
                                "output path `{}` ({}) needs directory `{}` which is already a file produced by {}",
                                entry.path, entry.owner, conflict.path, conflict.owner
                            ),
                        )
                        .with_hint("a page route and an asset/redirect cannot occupy the same path as both a file and a directory"),
                    );
                }
                break;
            }
            search = prefix;
        }
    }
    let _ = active_docs;
}

/// Resolve routes, redirects and navigation; validate output collisions.
pub fn build_catalog(
    config: &LoadedConfig,
    docs: &[DocMeta],
    assets: &[AssetFile],
    mode: BuildMode,
) -> Catalog {
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let mut sorted_docs = docs.to_vec();
    sorted_docs.sort_by(|a, b| a.source_id.cmp(&b.source_id));
    let production = mode.is_production();
    let active_docs: Vec<DocMeta> = sorted_docs
        .iter()
        .filter(|m| !production || !m.draft)
        .cloned()
        .collect();

    // Canonical route duplicates (case-folded, all docs including drafts).
    let mut route_folds: BTreeMap<String, Vec<&DocMeta>> = BTreeMap::new();
    for meta in &sorted_docs {
        if meta.route.is_empty() || !meta.route.starts_with('/') || !meta.route.ends_with('/') {
            diagnostics.push(
                Diagnostic::error(
                    codes::ROUTE_INVALID,
                    format!(
                        "invalid canonical route `{}` for `{}`",
                        meta.route, meta.source_id
                    ),
                )
                .at(doc_display(config, meta), None, None)
                .with_hint("routes must start and end with `/`"),
            );
        }
        route_folds
            .entry(fold_identity(&meta.route))
            .or_default()
            .push(meta);
    }
    for (fold, group) in &route_folds {
        if group.len() > 1 {
            let names: Vec<String> = group
                .iter()
                .map(|m| format!("`{}` ({})", m.route, doc_display(config, m)))
                .collect();
            for meta in group {
                diagnostics.push(
                    Diagnostic::error(
                        codes::ROUTE_DUPLICATE,
                        format!("duplicate route `{}`: {} collide case-fold to `{}`", meta.route, names.join(" and "), fold),
                    )
                    .at(doc_display(config, meta), None, None)
                    .with_hint("routes must be unique case-insensitively; use a distinct slug or rename the source file"),
                );
            }
        }
    }
    let canonical_folds: BTreeSet<String> = route_folds.keys().cloned().collect();
    let canonical_exact: BTreeSet<String> = sorted_docs.iter().map(|m| m.route.clone()).collect();

    // Active route index.
    let mut routes: BTreeMap<String, DocMeta> = BTreeMap::new();
    for meta in &active_docs {
        routes
            .entry(meta.route.clone())
            .or_insert_with(|| meta.clone());
    }
    let mut draft_routes: BTreeSet<String> = BTreeSet::new();
    if production {
        for meta in &sorted_docs {
            if meta.draft {
                draft_routes.insert(meta.route.clone());
            }
        }
    }

    // Redirects from active docs.
    let mut redirects: Vec<RedirectDoc> = Vec::new();
    let mut redirect_map: BTreeMap<String, String> = BTreeMap::new();
    let mut redirect_seen: BTreeMap<String, String> = BTreeMap::new();
    for meta in &active_docs {
        for raw in &meta.redirect_from {
            match normalize_redirect_route(raw) {
                Err(e) => diagnostics.push(
                    Diagnostic::error(codes::REDIRECT_INVALID, format!("invalid redirect_from value {raw:?}: {e}"))
                        .at(doc_display(config, meta), None, None)
                        .with_hint("redirect routes are site-relative, start with `/`, and end with `/` or `.html`"),
                ),
                Ok(route) => {
                    let fold = fold_identity(&route);
                    if canonical_folds.contains(&fold) {
                        diagnostics.push(
                            Diagnostic::error(
                                codes::REDIRECT_INVALID,
                                format!("redirect_from route `{route}` collides with a canonical page route"),
                            )
                            .at(doc_display(config, meta), None, None)
                            .with_hint("choose an old route that no page currently uses; redirect cycles and chains are not allowed"),
                        );
                        continue;
                    }
                    if let Some(previous) = redirect_seen.get(&fold) {
                        diagnostics.push(
                            Diagnostic::error(
                                codes::REDIRECT_INVALID,
                                format!("redirect route `{route}` is declared by more than one page (also `{previous}`)"),
                            )
                            .at(doc_display(config, meta), None, None),
                        );
                        continue;
                    }
                    redirect_seen.insert(fold, meta.source_id.clone());
                    redirect_map.insert(route.clone(), meta.route.clone());
                    redirects.push(RedirectDoc {
                        route,
                        target_route: meta.route.clone(),
                        source_id: meta.source_id.clone(),
                    });
                }
            }
        }
    }
    // Generic redirect chain/cycle check (canonical target exceptions aside).
    for redirect in &redirects {
        let mut cursor = redirect.target_route.clone();
        let mut visited: HashSet<String> = HashSet::new();
        if !visited.insert(cursor.clone()) {
            continue;
        }
        while let Some(next) = redirect_map.get(&cursor) {
            if !visited.insert(next.clone()) {
                diagnostics.push(
                    Diagnostic::error(
                        codes::REDIRECT_INVALID,
                        format!("redirect cycle detected starting at `{}`", redirect.route),
                    )
                    .with_hint(
                        "redirects must point to a canonical active page, not to another redirect",
                    ),
                );
                break;
            }
            cursor = next.clone();
        }
    }
    // The redirect target must be an active canonical route.
    for redirect in &redirects {
        if !canonical_exact.contains(&redirect.target_route)
            || !routes.contains_key(&redirect.target_route)
        {
            diagnostics.push(
                Diagnostic::error(codes::REDIRECT_INVALID, format!("redirect `{}` targets inactive route `{}`", redirect.route, redirect.target_route))
                    .with_hint("the target page must be published; drafts cannot be redirect targets in production"),
            );
        }
    }
    // Reject deprecated aliases that collide with one another through output
    // mapping (e.g. `/old.html` vs `/old/` are distinct files, which is fine).

    let mut link_index = LinkIndex {
        routes: routes.clone(),
        draft_routes,
        redirects: redirect_map.clone(),
        all_docs: sorted_docs
            .iter()
            .map(|m| (m.source_id.clone(), m.clone()))
            .collect(),
        source_paths: sorted_docs
            .iter()
            .map(|m| (m.source_rel.clone(), (m.route.clone(), m.draft)))
            .collect(),
        assets: assets.iter().map(|a| a.key.clone()).collect(),
    };
    // A draft's route must not also masquerade as an active route (already
    // caught by duplicate route checks).
    link_index.routes = routes;

    validate_output_layout(
        config,
        &sorted_docs,
        &active_docs,
        &redirects,
        assets,
        &mut diagnostics,
    );
    let (nav, mut nav_diags) = build_nav(config, &sorted_docs, &active_docs, Vec::new());
    diagnostics.append(&mut nav_diags);
    sort_diagnostics(&mut diagnostics);
    Catalog {
        docs: sorted_docs,
        active_docs,
        assets: assets.to_vec(),
        redirects,
        redirect_map,
        link_index,
        nav,
        diagnostics,
    }
}

/// Validate the rendered link audit and issue records against the global
/// anchor map. Production honors `build.strict`; dev downgrades soft issues.
pub fn link_diagnostics(
    doc: &DocMeta,
    display_path: &str,
    audits: &[crate::model::LinkAudit],
    issues: &[crate::model::LinkIssueRecord],
    anchors: &BTreeMap<String, BTreeSet<String>>,
    mode: BuildMode,
    strict: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for issue in issues {
        let severity_error = issue.hard || (strict && !mode.is_dev());
        let mut d = if severity_error {
            Diagnostic::error(&issue.code, &issue.message)
        } else {
            Diagnostic::warning(&issue.code, &issue.message)
        };
        d = d.at(display_path, Some(issue.line), Some(issue.column));
        if let Some(hint) = &issue.hint {
            d = d.with_hint(hint.clone());
        }
        diagnostics.push(d);
    }
    for audit in audits {
        let Some(fragment) = &audit.fragment else {
            continue;
        };
        let Some(ids) = anchors.get(&audit.target_route) else {
            diagnostics.push(
                Diagnostic::warning(
                    codes::LINK_ANCHOR,
                    format!("link `{}` targets a route whose anchors are unavailable; rebuild to revalidate", audit.raw),
                )
                .at(display_path, Some(audit.line), Some(audit.column)),
            );
            continue;
        };
        if ids.contains(fragment) {
            continue;
        }
        let severity_error = strict && !mode.is_dev();
        let mut d = if severity_error {
            Diagnostic::error(
                codes::LINK_ANCHOR,
                format!(
                    "heading anchor `#{fragment}` was not found in `{}` (from link `{}`)",
                    audit.target_route, audit.raw
                ),
            )
        } else {
            Diagnostic::warning(
                codes::LINK_ANCHOR,
                format!(
                    "heading anchor `#{fragment}` was not found in `{}` (from link `{}`)",
                    audit.target_route, audit.raw
                ),
            )
        };
        d = d.at(display_path, Some(audit.line), Some(audit.column)).with_hint(
            "link to an existing heading ID, or update the target document; heading IDs are lowercased slugs with numeric suffixes for duplicates",
        );
        diagnostics.push(d);
    }
    let _ = doc;
}

pub fn anchors_for(
    catalog: &Catalog,
    headings: &BTreeMap<String, Vec<crate::model::HeadingState>>,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut out = BTreeMap::new();
    for meta in &catalog.active_docs {
        let ids = headings
            .get(&meta.source_id)
            .map(|hs| hs.iter().map(|h| h.id.clone()).collect())
            .unwrap_or_default();
        out.insert(meta.route.clone(), ids);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ConfigOverrides;

    fn write(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn cfg(root: &Path) -> LoadedConfig {
        LoadedConfig::load(root, None, &ConfigOverrides::default()).unwrap()
    }

    #[test]
    fn auto_routes_cover_indexes_and_slugs() {
        assert_eq!(auto_route("index"), "/");
        assert_eq!(auto_route("getting-started"), "/getting-started/");
        assert_eq!(auto_route("guide/index"), "/guide/");
        assert_eq!(auto_route("guide/setup"), "/guide/setup/");
        assert_eq!(auto_route("My Guide/Setup Guide"), "/my-guide/setup-guide/");
        assert_eq!(auto_route("api/v1.2/index"), "/api/v1-2/");
    }

    #[test]
    fn discover_parses_pages_assets_and_rejects_mdx_and_html() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "docs/index.md", "# Home\n");
        write(tmp.path(), "docs/guide/setup.md", "# Setup\n");
        write(tmp.path(), "docs/images/a.svg", "<svg></svg>");
        write(tmp.path(), "docs/raw.html", "<p>nope</p>");
        write(tmp.path(), "docs/readme.mdx", "# mdx");
        write(tmp.path(), "public/logo.svg", "<svg></svg>");
        let cfg = cfg(tmp.path());
        let d = discover(&cfg);
        assert_eq!(d.docs.len(), 2);
        assert_eq!(d.assets.len(), 2);
        assert!(d
            .diagnostics
            .iter()
            .any(|x| x.code == codes::MDX_UNSUPPORTED));
        assert!(d
            .diagnostics
            .iter()
            .any(|x| x.code == codes::ASSET_ACTIVE_HTML));
        let (parsed, errs) = parse_docs(&d.docs);
        assert!(errs.is_empty());
        assert_eq!(parsed[0].meta.route, "/guide/setup/");
        assert_eq!(parsed[1].meta.route, "/");
    }

    #[test]
    fn duplicate_routes_detected_case_folded() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "docs/index.md", "# Home\n");
        write(
            tmp.path(),
            "docs/guide.md",
            "---\ntitle: A\nslug: /guide/\n---\n# A\n",
        );
        write(tmp.path(), "docs/other.md", "# B\n");
        let cfg = cfg(tmp.path());
        let d = discover(&cfg);
        let (parsed, _) = parse_docs(&d.docs);
        // An explicit lowercase route collides with another page's route.
        let mut docs: Vec<DocMeta> = parsed.iter().map(|p| p.meta.clone()).collect();
        let mut b = docs
            .iter()
            .find(|m| m.source_id == "other")
            .unwrap()
            .clone();
        b.route = "/guide/".to_string();
        docs.retain(|m| m.source_id != "other");
        docs.push(b);
        let cat = build_catalog(&cfg, &docs, &d.assets, BuildMode::Production);
        assert!(cat
            .diagnostics
            .iter()
            .any(|x| x.code == codes::ROUTE_DUPLICATE));
    }

    #[test]
    fn explicit_nav_and_other_group_work() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "docforge.toml", "[site]\ntitle = \"T\"\n[[nav]]\nlabel = \"Start\"\nitems = [\"index\"]\n[[nav]]\nlabel = \"Guide\"\ndirectory = \"guide\"\n");
        write(tmp.path(), "docs/index.md", "# Home\n");
        write(tmp.path(), "docs/guide/index.md", "# Guide\n");
        write(tmp.path(), "docs/guide/setup.md", "# Setup\n");
        write(tmp.path(), "docs/extra.md", "# Extra\n");
        let cfg = cfg(tmp.path());
        let d = discover(&cfg);
        let (parsed, _) = parse_docs(&d.docs);
        let docs: Vec<DocMeta> = parsed.iter().map(|p| p.meta.clone()).collect();
        let cat = build_catalog(&cfg, &docs, &d.assets, BuildMode::Production);
        assert!(cat.diagnostics.is_empty(), "{:?}", cat.diagnostics);
        assert_eq!(cat.nav.groups.len(), 3);
        assert_eq!(cat.nav.groups[0].label, "Start");
        assert_eq!(cat.nav.groups[1].label, "Guide");
        assert_eq!(cat.nav.groups[2].label, "Other");
        assert_eq!(cat.nav.flat.len(), 4);
    }

    #[test]
    fn redirects_collisions_and_output_reservations_are_errors() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            tmp.path(),
            "docs/index.md",
            "---\nredirect_from:\n  - /old-home/\n---\n# Home\n",
        );
        write(
            tmp.path(),
            "docs/assets-page.md",
            "---\ntitle: Assets\nslug: /assets/stuff/\n---\n# Assets\n",
        );
        let cfg = cfg(tmp.path());
        let d = discover(&cfg);
        let (parsed, _) = parse_docs(&d.docs);
        let docs: Vec<DocMeta> = parsed.iter().map(|p| p.meta.clone()).collect();
        let cat = build_catalog(&cfg, &docs, &d.assets, BuildMode::Production);
        assert!(
            cat.diagnostics
                .iter()
                .any(|x| x.code == codes::RESERVED_COLLISION),
            "{:?}",
            cat.diagnostics
        );
        assert_eq!(cat.redirects.len(), 1);
        assert_eq!(cat.redirects[0].route, "/old-home/");
        assert_eq!(cat.redirects[0].target_route, "/");
    }
}
