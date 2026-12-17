//! Shared immutable records used by the compiler, cache, renderer and server.

use crate::directives::Block;
use crate::frontmatter::Frontmatter;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildMode {
    Production,
    Dev,
    Check,
}

impl BuildMode {
    pub fn is_production(self) -> bool {
        matches!(self, BuildMode::Production | BuildMode::Check)
    }

    pub fn is_dev(self) -> bool {
        matches!(self, BuildMode::Dev)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DocMeta {
    pub source_id: String,
    /// Content-relative Markdown path, e.g. `guide/setup.md`.
    pub source_rel: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidebar_label: Option<String>,
    pub draft: bool,
    pub hidden: bool,
    /// Canonical mount-relative route, e.g. `/guide/setup/`.
    pub route: String,
    /// Raw, validated `redirect_from` values (normalised by routing).
    pub redirect_from: Vec<String>,
    /// True when there was no frontmatter title and the title came from the
    /// first H1 in the body.
    #[serde(default)]
    pub title_from_heading: bool,
}

impl DocMeta {
    pub fn nav_label(&self) -> &str {
        self.sidebar_label.as_deref().unwrap_or(&self.title)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HeadingState {
    pub id: String,
    pub text: String,
    /// Rendered HTML heading level (1 is reserved for the page title).
    pub level: u8,
    /// Whether this heading belongs in the H2–H4 table of contents.
    pub toc: bool,
}

#[derive(Debug, Clone)]
pub struct Document {
    pub source_id: String,
    pub source_rel: String,
    pub path: PathBuf,
    pub input_hash: String,
    pub fm: Frontmatter,
    pub blocks: Vec<Block>,
    pub meta: DocMeta,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LinkAudit {
    pub raw: String,
    pub target_route: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fragment: Option<String>,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LinkIssueRecord {
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    pub line: usize,
    pub column: usize,
    /// Hard issues cannot be downgraded by non-strict builds or dev mode.
    pub hard: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RenderResult {
    pub body: String,
    pub headings: Vec<HeadingState>,
    pub audits: Vec<LinkAudit>,
    pub issues: Vec<LinkIssueRecord>,
    /// Hard structural diagnostics discovered while rendering (for example a
    /// malformed steps block). Link findings are resolved later against the
    /// global anchor map.
    pub diagnostics: Vec<crate::diagnostics::Diagnostic>,
}

/// Resolved link graph used while rendering Markdown and cards.
#[derive(Debug, Clone, Default)]
pub struct LinkIndex {
    /// Active canonical routes (drafts are absent in production/check).
    pub routes: BTreeMap<String, DocMeta>,
    /// Routes that belong to drafts (production/check only; nonempty only if
    /// links should get the dedicated "targets a draft" diagnostic).
    pub draft_routes: BTreeSet<String>,
    /// Active legacy route -> canonical active route.
    pub redirects: BTreeMap<String, String>,
    /// Every parsed document by source id (including drafts).
    pub all_docs: BTreeMap<String, DocMeta>,
    /// Content-relative Markdown path -> (canonical route, is_draft).
    pub source_paths: BTreeMap<String, (String, bool)>,
    /// Content-relative non-Markdown asset keys (content and public).
    pub assets: BTreeSet<String>,
}

#[derive(Debug, Clone, Default)]
pub struct NavLink {
    pub source_id: String,
    pub title: String,
    pub route: String,
}

#[derive(Debug, Clone)]
pub enum NavEntry {
    Page(NavLink),
    Section(NavSection),
}

#[derive(Debug, Clone, Default)]
pub struct NavSection {
    pub label: String,
    pub items: Vec<NavEntry>,
    pub source_path: String,
}

#[derive(Debug, Clone, Default)]
pub struct NavGroup {
    pub label: String,
    pub items: Vec<NavEntry>,
    /// True when the group is a top-level auto-derived directory section.
    pub from_directory: bool,
}

#[derive(Debug, Clone, Default)]
pub struct NavModel {
    /// Root-level pages (automatic nav only).
    pub root_pages: Vec<NavLink>,
    pub groups: Vec<NavGroup>,
    /// Flattened visible pages in navigation order, for previous/next.
    pub flat: Vec<NavLink>,
}

impl NavModel {
    pub fn find_group_path(&self, route: &str) -> Option<Vec<String>> {
        fn walk(entries: &[NavEntry], route: &str, trail: &mut Vec<String>) -> Option<Vec<String>> {
            for e in entries {
                match e {
                    NavEntry::Page(p) => {
                        if p.route == route {
                            return Some(trail.clone());
                        }
                    }
                    NavEntry::Section(s) => {
                        trail.push(s.label.clone());
                        if let Some(found) = walk(&s.items, route, trail) {
                            return Some(found);
                        }
                        trail.pop();
                    }
                }
            }
            None
        }
        for g in &self.groups {
            let mut trail = vec![g.label.clone()];
            if let Some(found) = walk(&g.items, route, &mut trail) {
                return Some(found);
            }
        }
        None
    }
}

/// Runtime page description handed to the HTML template.
#[derive(Debug, Clone)]
pub struct PageView<'a> {
    pub meta: &'a DocMeta,
    pub heading_states: &'a [HeadingState],
    pub content_html: &'a str,
    pub draft_banner: bool,
    pub edit_url: Option<String>,
    pub prev: Option<NavLink>,
    pub next: Option<NavLink>,
    pub breadcrumbs: Vec<String>,
    pub toc: Vec<HeadingState>,
    pub is_active: bool,
}

pub fn toc_from_headings(headings: &[HeadingState]) -> Vec<HeadingState> {
    headings
        .iter()
        .filter(|h| h.toc && (2..=4).contains(&h.level))
        .cloned()
        .collect()
}
