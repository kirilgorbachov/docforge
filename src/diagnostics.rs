//! Structured diagnostics shared by every compiler stage.
//!
//! Stable codes are documented in `docs/reference/diagnostics.md`. Human
//! diagnostics are written to stderr; `--json` emits the same records on
//! stdout as part of a machine-readable report.

use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// Stable identifier, for example `DF4001`.
    pub code: String,
    pub severity: Severity,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl Diagnostic {
    pub fn error(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            severity: Severity::Error,
            message: message.into(),
            path: None,
            line: None,
            column: None,
            hint: None,
        }
    }

    pub fn warning(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            severity: Severity::Warning,
            message: message.into(),
            path: None,
            line: None,
            column: None,
            hint: None,
        }
    }

    pub fn at(
        mut self,
        path: impl Into<String>,
        line: Option<usize>,
        column: Option<usize>,
    ) -> Self {
        self.path = Some(path.into());
        self.line = line;
        self.column = column;
        self
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    /// Human representation, always ending with a newline.
    pub fn render_human(&self) -> String {
        let mut out = String::new();
        let label = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        };
        let _ = write!(out, "{label}[{}]: {}", self.code, self.message);
        if let Some(path) = &self.path {
            out.push_str("\n  --> ");
            out.push_str(path);
            if let Some(line) = self.line {
                let _ = write!(out, ":{line}");
                if let Some(col) = self.column {
                    let _ = write!(out, ":{col}");
                }
            }
        }
        if let Some(hint) = &self.hint {
            let _ = write!(out, "\n  help: {hint}");
        }
        out.push('\n');
        out
    }
}

pub fn has_errors(diagnostics: &[Diagnostic]) -> bool {
    diagnostics.iter().any(Diagnostic::is_error)
}

pub fn errors(diagnostics: &[Diagnostic]) -> Vec<Diagnostic> {
    diagnostics
        .iter()
        .filter(|d| d.is_error())
        .cloned()
        .collect()
}

pub fn warnings(diagnostics: &[Diagnostic]) -> Vec<Diagnostic> {
    diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Warning)
        .cloned()
        .collect()
}

/// Stable diagnostic code catalogue. Add new codes here and document them.
pub mod codes {
    // General / I/O
    pub const IO: &str = "DF0001";
    pub const INTERNAL: &str = "DF0002";
    pub const NO_DOCUMENTS: &str = "DF0003";

    // Configuration
    pub const CONFIG_MISSING: &str = "DF1001";
    pub const CONFIG_READ: &str = "DF1002";
    pub const CONFIG_TOML: &str = "DF1003";
    pub const CONFIG_UNKNOWN_KEY: &str = "DF1004";
    pub const CONFIG_VALUE: &str = "DF1005";
    pub const CONFIG_PATHS: &str = "DF1006";
    pub const CONFIG_NAV: &str = "DF1007";

    // Content discovery, frontmatter and routing
    pub const CONTENT_DIR: &str = "DF2001";
    pub const CONTENT_UTF8: &str = "DF2002";
    pub const FRONTMATTER_YAML: &str = "DF2003";
    pub const FRONTMATTER_VALUE: &str = "DF2004";
    pub const MDX_UNSUPPORTED: &str = "DF2005";
    pub const ROUTE_DUPLICATE: &str = "DF2006";
    pub const ROUTE_INVALID: &str = "DF2007";
    pub const FILE_TOO_LARGE: &str = "DF2008";
    pub const SYMLINK_REJECTED: &str = "DF2009";
    pub const RESERVED_COLLISION: &str = "DF2010";
    pub const META_INVALID: &str = "DF2011";
    pub const REDIRECT_INVALID: &str = "DF2012";
    pub const NAV_INVALID: &str = "DF2013";

    // Directives
    pub const DIRECTIVE_UNKNOWN: &str = "DF3001";
    pub const DIRECTIVE_ATTR: &str = "DF3002";
    pub const DIRECTIVE_UNCLOSED: &str = "DF3003";
    pub const DIRECTIVE_UNEXPECTED_CLOSE: &str = "DF3004";
    pub const DIRECTIVE_DEPTH: &str = "DF3005";
    pub const DIRECTIVE_STRUCTURE: &str = "DF3006";
    pub const DIRECTIVE_REQUIRED: &str = "DF3007";
    pub const STEPS_STRUCTURE: &str = "DF3008";

    // Links and assets
    pub const LINK_UNRESOLVED: &str = "DF4001";
    pub const LINK_ANCHOR: &str = "DF4002";
    pub const LINK_DRAFT: &str = "DF4003";
    pub const LINK_UNSAFE: &str = "DF4004";
    pub const LINK_IMAGE: &str = "DF4005";
    pub const LINK_AMBIGUOUS: &str = "DF4006";
    pub const LINK_MDX: &str = "DF4007";
    pub const ASSET_UNSAFE: &str = "DF5001";
    pub const ASSET_ACTIVE_HTML: &str = "DF5002";
    pub const ASSET_COLLISION: &str = "DF5003";
    pub const ASSET_LOGO_MISSING: &str = "DF5004";

    // Cache, output and publishing
    pub const OUTPUT_NOT_OWNED: &str = "DF6001";
    pub const OUTPUT_UNEXPECTED: &str = "DF6002";
    pub const CLEAN_REFUSED: &str = "DF6003";
    pub const PUBLISH_IO: &str = "DF6004";
    pub const CACHE_LOCKED: &str = "DF6005";
    pub const CACHE_CORRUPT: &str = "DF6006";

    // Search, server and preview
    pub const SEARCH_FAILED: &str = "DF7001";
    pub const SERVER_BIND: &str = "DF8001";
    pub const PREVIEW_MISSING: &str = "DF8002";
    pub const SERVER_IO: &str = "DF8003";
    pub const WATCHER: &str = "DF8004";

    // Scaffolding
    pub const INIT_COLLISION: &str = "DF9001";
    pub const INIT_ARGUMENT: &str = "DF9002";
}
