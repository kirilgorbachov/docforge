//! Pagefind indexing adapter.
//!
//! Pagefind's native Rust indexing API builds the search bundle in-process;
//! its browser runtime is bundled beside the static site under `/pagefind/`.
//! Only the modular JS API + worker + WASM + index/fragment data are emitted;
//! the stock Pagefind UI bundles are intentionally omitted because docforge
//! ships its own themed search dialog.

use pagefind::api::PagefindIndex;
use pagefind::options::PagefindServiceConfig;
use std::collections::BTreeMap;

/// Build a search bundle by scanning a directory of complete page HTML files.
///
/// Pagefind parses HTML in parallel (`add_directory`) and derives URLs from
/// output paths (`index.html` -> directory URL, no trailing `index.html`).
/// The build engine supplies a temporary directory containing only active
/// page HTML at their output paths, so reserved pages such as 404.html are
/// never indexed. Returns output-relative paths (prefixed with `pagefind/`).
pub async fn build_search_bundle_from_dir(
    input_dir: &std::path::Path,
    dev: bool,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let options = if dev {
        // Fewer files make repeated dev rebuilds and browser fetches snappier;
        // Pagefind still returns the same page/section semantics.
        PagefindServiceConfig::builder().max_fragments(20).build()
    } else {
        // Bundle page fragments into bounded chunks. Search semantics and
        // section links are unchanged; publication writes far fewer files and
        // first-search lazy loading fetches a bounded chunk instead of one file
        // per page. The default (one fragment per page) is not required by the
        // contract; this improves warm-edit publication at large page counts.
        PagefindServiceConfig::builder().max_fragments(128).build()
    };
    let mut index = PagefindIndex::new(Some(options))
        .map_err(|e| format!("cannot initialise Pagefind: {e}"))?;
    let count = index
        .add_directory(
            input_dir.to_string_lossy().into_owned(),
            Some("**/*.html".to_string()),
        )
        .await
        .map_err(|e| format!("Pagefind could not scan {}: {e}", input_dir.display()))?;
    if count == 0 {
        return Err("Pagefind found no HTML pages to index".to_string());
    }
    let files = index
        .get_files()
        .await
        .map_err(|e| format!("Pagefind could not build the search index: {e}"))?;

    let mut out: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for file in files {
        let rel = file.filename.to_string_lossy().replace('\\', "/");
        if !keep_file(&rel) {
            continue;
        }
        let rel = rel.trim_start_matches('/').to_string();
        out.insert(format!("pagefind/{rel}"), file.contents);
    }
    if out.is_empty() {
        return Err("Pagefind produced no usable search files".to_string());
    }
    Ok(out.into_iter().collect())
}

fn keep_file(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    if matches!(
        name,
        "pagefind.js" | "pagefind-highlight.js" | "pagefind-worker.js" | "pagefind-entry.json"
    ) {
        return true;
    }
    if name.starts_with("wasm.") && name.ends_with(".pagefind") {
        return true;
    }
    if name.ends_with(".pf_meta") || name.ends_with(".pf_fragment") || name.ends_with(".pf_index") {
        return true;
    }
    // Never ship Pagefind's own UI, playground, or unrelated component bundles.
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn builds_a_search_bundle_with_pagefind() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("guide")).unwrap();
        std::fs::create_dir_all(tmp.path().join("api")).unwrap();
        std::fs::write(
            tmp.path().join("guide/index.html"),
            r#"<html lang="en"><head><title>Guide</title></head><body><article data-pagefind-body><h1 data-pagefind-meta="title, breadcrumb[data-breadcrumb]" data-breadcrumb="Docs">Guide</h1><p>Install the CLI with <code>cargo install docforge</code>. HTTP 401 and async.</p><h2 id="details">Details</h2><p>More about async.</p></article></body></html>"#,
        )
        .unwrap();
        std::fs::write(
            tmp.path().join("api/index.html"),
            r#"<html lang="en"><head><title>API</title></head><body><article data-pagefind-body><h1 data-pagefind-meta="title">API</h1><p>HTTP 401 responses.</p></article></body></html>"#,
        )
        .unwrap();
        let files = build_search_bundle_from_dir(tmp.path(), false)
            .await
            .unwrap();
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"pagefind/pagefind.js"));
        assert!(names.contains(&"pagefind/pagefind-entry.json"));
        assert!(names.contains(&"pagefind/pagefind-worker.js"));
        assert!(names.iter().any(|n| n.starts_with("pagefind/wasm.")));
        assert!(names.iter().any(|n| n.starts_with("pagefind/fragment/")));
        assert!(!names.iter().any(|n| n.contains("pagefind-ui")));
        assert!(files
            .iter()
            .all(|(n, b)| n.starts_with("pagefind/") && !b.is_empty()));
    }
}
