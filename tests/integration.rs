//! End-to-end CLI integration tests. These spawn the real docforge debug binary
//! in temporary projects; browser/server flows are covered by tests/browser.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_docforge")
}

fn run(cwd: &Path, args: &[&str]) -> Output {
    Command::new(bin())
        .current_dir(cwd)
        .args(args)
        .output()
        .expect("spawn docforge")
}

fn json_of(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout was not JSON ({e})\nstatus={:?}\nstdout={}\nstderr={}",
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn init_project(root: &Path) -> PathBuf {
    let starter = root.join("starter");
    let out = run(root, &["--json", "init", "starter"]);
    assert!(
        out.status.success(),
        "init failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    starter
}

#[test]
fn init_build_check_clean_and_refuse_collisions() {
    let tmp = tempfile::tempdir().unwrap();
    let project = init_project(tmp.path());
    assert!(project.join("docs/index.md").is_file());
    assert!(project.join("docs/guide/components.md").is_file());
    assert!(project.join(".gitignore").is_file());

    // A second init must not overwrite anything and must list the collision.
    let original_readme = fs::read_to_string(project.join("README.md")).unwrap();
    let collision = run(tmp.path(), &["--json", "init", "starter"]);
    assert_eq!(collision.status.code(), Some(1));
    let cj = json_of(&collision);
    assert_eq!(cj["ok"], false);
    assert!(cj["diagnostics"][0]["code"] == "DF9001");
    assert_eq!(
        fs::read_to_string(project.join("README.md")).unwrap(),
        original_readme
    );

    let build = run(&project, &["--json", "build", "--timings"]);
    assert!(
        build.status.success(),
        "build failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let bj = json_of(&build);
    assert_eq!(bj["ok"], true);
    assert_eq!(bj["pages"], 5);
    assert_eq!(bj["routes"], 5);
    assert_eq!(bj["search_rebuilt"], true);
    assert!(bj["timings_ms"]["total"].as_f64().unwrap() > 0.0);
    for rel in [
        "dist/index.html",
        "dist/getting-started/index.html",
        "dist/guide/components/index.html",
        "dist/404.html",
        "dist/.docforge-manifest.json",
        "dist/.nojekyll",
        "dist/pagefind/pagefind.js",
        "dist/pagefind/pagefind-worker.js",
        "dist/pagefind/pagefind-entry.json",
    ] {
        assert!(project.join(rel).is_file(), "missing output {rel}");
    }
    assert!(fs::read_dir(project.join("dist/assets"))
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with("theme.")));
    assert!(
        !project.join("dist/sitemap.xml").exists(),
        "sitemap requires site.url"
    );
    let html = fs::read_to_string(project.join("dist/getting-started/index.html")).unwrap();
    assert_eq!(html.matches("<h1").count(), 1, "exactly one generated H1");
    assert!(
        !html.contains("data-dev=\"true\""),
        "production must not contain dev hooks"
    );
    assert!(
        !html.contains("__docforge/events"),
        "production must not contain SSE client"
    );

    let check = run(&project, &["--json", "check"]);
    assert!(
        check.status.success(),
        "check failed: {}",
        String::from_utf8_lossy(&check.stderr)
    );
    let cj = json_of(&check);
    assert_eq!(cj["ok"], true);
    assert_eq!(cj["pages"], 5);
    assert_eq!(
        cj["invalidation"],
        serde_json::json!(["check only; no files written"])
    );

    let clean = run(&project, &["--json", "clean"]);
    assert!(
        clean.status.success(),
        "clean failed: {}",
        String::from_utf8_lossy(&clean.stderr)
    );
    let cj = json_of(&clean);
    assert_eq!(cj["ok"], true);
    assert_eq!(cj["output_removed"], true);
    assert!(!project.join("dist").exists());
    assert!(!project.join(".docforge").exists());

    // Preview without output must fail, not rebuild.
    let preview = run(&project, &["--json", "preview", "--port", "0"]);
    assert_eq!(preview.status.code(), Some(1));
    assert_eq!(json_of(&preview)["diagnostics"][0]["code"], "DF8002");
    assert!(!project.join("dist").exists());
}

#[test]
fn base_path_urls_sitemap_robots_redirects_and_assets() {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path();
    write(
        project,
        "docforge.toml",
        r##"[site]
title = "Base Path Test"
description = "Base path fixture"
url = "https://example.com"
base_path = "/docs/"
language = "en"

[build]
strict = true

[theme]
accent = "#6366f1"
logo = "/logo.svg"

[search]
enabled = true
"##,
    );
    write(
        project,
        "public/logo.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>\n",
    );
    write(
        project,
        "docs/index.md",
        "---\ntitle: Home\ndescription: Home page\n---\n\n## Links\n\n[Guide](/guide/) [Guide again](/docs/guide/) [Logo](/logo.svg) [Local](./guide/index.md#details)\n",
    );
    write(
        project,
        "docs/guide/index.md",
        "---\ntitle: Guide\ndescription: The guide\nredirect_from:\n  - /old-guide/\n  - /old-guide.html\n---\n\n## Details\n\nGuide content with a [home link](/).\n",
    );
    let build = run(project, &["--json", "build"]);
    assert!(
        build.status.success(),
        "build failed: {}\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
    let bj = json_of(&build);
    assert_eq!(bj["ok"], true, "{bj}");
    assert_eq!(bj["pages"], 2);

    let home = fs::read_to_string(project.join("dist/index.html")).unwrap();
    assert!(
        home.contains("href=\"/docs/guide/\""),
        "root-relative link must get base once"
    );
    assert!(
        !home.contains("/docs/docs/"),
        "base path must not be double-prefixed: {home}"
    );
    assert!(
        home.contains("href=\"/docs/logo.svg\""),
        "public asset with base"
    );
    assert!(
        home.contains("href=\"/docs/assets/theme."),
        "hashed theme asset with base"
    );
    assert!(home.contains("<link rel=\"canonical\" href=\"https://example.com/docs/\">"));
    assert!(
        home.contains("<img class=\"brand__logo\" src=\"/docs/logo.svg\""),
        "logo base handling"
    );

    let guide = fs::read_to_string(project.join("dist/guide/index.html")).unwrap();
    assert!(guide.contains("<link rel=\"canonical\" href=\"https://example.com/docs/guide/\">"));
    assert!(
        guide.contains("href=\"/docs/\""),
        "root-relative '/' maps to base root"
    );
    assert!(!guide.contains("/docs/docs/"));
    assert!(
        project.join("dist/guide/index.html").is_file(),
        "output still mount-root relative"
    );
    assert!(
        !project.join("dist/docs/guide/index.html").exists(),
        "base path must not enter output filesystem paths"
    );
    assert!(project.join("dist/logo.svg").is_file());

    let sitemap = fs::read_to_string(project.join("dist/sitemap.xml")).unwrap();
    assert!(sitemap.contains("<loc>https://example.com/docs/</loc>"));
    assert!(sitemap.contains("<loc>https://example.com/docs/guide/</loc>"));
    assert!(
        !sitemap.contains("old-guide"),
        "redirects excluded from sitemap"
    );
    let robots = fs::read_to_string(project.join("dist/robots.txt")).unwrap();
    assert!(robots.contains("Sitemap: https://example.com/docs/sitemap.xml"));

    for (rel, target) in [
        (
            "dist/old-guide/index.html",
            "https://example.com/docs/guide/",
        ),
        ("dist/old-guide.html", "https://example.com/docs/guide/"),
    ] {
        let redirect = fs::read_to_string(project.join(rel)).unwrap();
        assert!(redirect.contains("http-equiv=\"refresh\""), "{rel}");
        assert!(
            redirect.contains(&"url=/docs/guide/".to_string())
                || redirect.contains("url=https://example.com/docs/guide/"),
            "{rel}"
        );
        assert!(
            redirect.contains(&format!("rel=\"canonical\" href=\"{target}\"")),
            "{rel}: {redirect}"
        );
        assert!(redirect.contains("noindex"));
    }
    assert!(project.join("dist/404.html").is_file());
    assert!(fs::read_to_string(project.join("dist/404.html"))
        .unwrap()
        .contains("Page not found"));
}

#[test]
fn strict_failure_preserves_output_and_same_size_same_mtime_edit_is_detected() {
    let tmp = tempfile::tempdir().unwrap();
    let project = init_project(tmp.path());
    assert!(run(&project, &["build"]).status.success());
    let index = project.join("docs/index.md");
    let out = project.join("dist/index.html");

    // Body-only edit with identical byte length and reset mtime: content hash,
    // not mtime or size, must drive invalidation.
    let before_text = fs::read_to_string(&index).unwrap();
    assert!(before_text.contains("Welcome to **My Project**."));
    let before_mtime = fs::metadata(&index).unwrap().modified().unwrap();
    let replaced = before_text.replace("Welcome to **My Project**.", "Welcome to **No Project**.");
    assert_eq!(replaced.len(), before_text.len());
    fs::write(&index, &replaced).unwrap();
    let f = fs::OpenOptions::new().write(true).open(&index).unwrap();
    f.set_times(fs::FileTimes::new().set_modified(before_mtime))
        .unwrap();
    drop(f);
    let out_before = run(&project, &["--json", "build"]);
    assert!(
        out_before.status.success(),
        "incremental build failed: {}",
        String::from_utf8_lossy(&out_before.stderr)
    );
    let bj = json_of(&out_before);
    assert_eq!(bj["ok"], true);
    assert_eq!(bj["cache_hits"], 4);
    assert_eq!(bj["parsed_pages"], 1);
    assert_eq!(bj["rendered_pages"], 1);
    assert_eq!(bj["reused_pages"], 4);
    assert_eq!(
        bj["invalidation"],
        serde_json::json!(["body-only edit in 1 page(s)"])
    );
    let html_after_incremental = fs::read_to_string(&out).unwrap();
    assert!(html_after_incremental.contains("Welcome to <strong>No Project</strong>"));
    assert!(!html_after_incremental.contains("Welcome to <strong>My Project</strong>"));

    // A broken link under strict mode must fail and leave every output file
    // untouched, including the previous successful incremental generation.
    let broken = replaced.replace("## Where to go next", "A [broken link](/definitely-missing/) and [bad anchor](/guide/#nope).\n\n## Where to go next");
    fs::write(&index, broken).unwrap();
    let failed = run(&project, &["--json", "build"]);
    assert_eq!(
        failed.status.code(),
        Some(1),
        "strict broken link must fail"
    );
    let fj = json_of(&failed);
    assert_eq!(fj["ok"], false);
    let codes: Vec<&str> = fj["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|d| d["code"].as_str())
        .collect();
    assert!(
        codes.contains(&"DF4001") && codes.contains(&"DF4002"),
        "{codes:?}"
    );
    assert_eq!(
        fs::read(&out).unwrap(),
        html_after_incremental.as_bytes(),
        "failed build must not replace prior output"
    );
    assert!(project.join("dist/getting-started/index.html").is_file());

    // Non-strict production mode downgrades soft link findings to warnings and
    // can publish; unsafe schemes remain hard and are tested by unit tests.
    let cfg_path = project.join("docforge.toml");
    let cfg = fs::read_to_string(&cfg_path)
        .unwrap()
        .replace("strict = true", "strict = false");
    fs::write(&cfg_path, cfg).unwrap();
    let nonstrict = run(&project, &["--json", "build"]);
    assert!(
        nonstrict.status.success(),
        "non-strict build should succeed with warnings: {}",
        String::from_utf8_lossy(&nonstrict.stderr)
    );
    let nj = json_of(&nonstrict);
    assert_eq!(nj["ok"], true);
    assert!(nj["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .all(|d| d["severity"] == "warning"));
    assert!(nj["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["code"] == "DF4001"));
    assert!(fs::read_to_string(&out).unwrap().contains("broken link"));
    assert!(run(&project, &["--json", "clean"]).status.success());
}

#[test]
fn clean_refuses_unowned_or_extra_files() {
    // Scenario A: a non-empty directory without a manifest is not ours.
    let tmp = tempfile::tempdir().unwrap();
    let project_a = init_project(tmp.path());
    write(&project_a, "dist/user-notes.txt", "keep me\n");
    let refused = run(&project_a, &["--json", "clean"]);
    assert_eq!(refused.status.code(), Some(1));
    let j = json_of(&refused);
    assert_eq!(j["diagnostics"][0]["code"], "DF6001");
    assert_eq!(
        fs::read_to_string(project_a.join("dist/user-notes.txt")).unwrap(),
        "keep me\n"
    );
    assert!(project_a.join("docs/index.md").is_file());
    assert!(
        !project_a.join(".docforge").exists(),
        "refused clean must not create cache/locks"
    );

    // Scenario B: build in a separate project, then add an unexpected file to
    // framework output. Clean must refuse rather than delete the extra file or
    // the owned output; after removing the extra file, clean removes all owned
    // output and verified cache entries.
    let tmp_b = tempfile::tempdir().unwrap();
    let project = init_project(tmp_b.path());
    assert!(run(&project, &["build"]).status.success());
    let baseline_html = fs::read(project.join("dist/index.html")).unwrap();
    write(&project, "dist/notes-from-user.txt", "user data\n");
    let refused = run(&project, &["--json", "clean"]);
    assert_eq!(refused.status.code(), Some(1));
    assert_eq!(json_of(&refused)["diagnostics"][0]["code"], "DF6002");
    assert!(project.join("dist/index.html").is_file());
    assert_eq!(
        fs::read(project.join("dist/index.html")).unwrap(),
        baseline_html
    );
    assert!(project.join("dist/notes-from-user.txt").is_file());
    assert!(project.join(".docforge").exists());

    fs::remove_file(project.join("dist/notes-from-user.txt")).unwrap();
    let cleaned = run(&project, &["--json", "clean"]);
    assert!(
        cleaned.status.success(),
        "clean should now pass: {}",
        String::from_utf8_lossy(&cleaned.stderr)
    );
    let cj = json_of(&cleaned);
    assert_eq!(cj["output_removed"], true);
    assert!(
        !project.join("dist").exists(),
        "clean must remove the output root directory, not just its files"
    );
    assert!(
        !project.join(".docforge").exists(),
        "clean must remove cache and dev output"
    );
}

#[test]
fn raw_html_is_literal_and_mdx_is_rejected_with_guidance() {
    let tmp = tempfile::tempdir().unwrap();
    let project = init_project(tmp.path());
    write(
        &project,
        "docs/raw.md",
        "---\ntitle: Raw HTML fixture\n---\n\n## Markup\n\n<div onclick=\"alert(1)\">not active</div>\n\nInline <script>alert(1)</script> text.\n",
    );
    let build = run(&project, &["--json", "build"]);
    assert!(
        build.status.success(),
        "raw HTML should be escaped, not a build error: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let raw_html = fs::read_to_string(project.join("dist/raw/index.html")).unwrap();
    assert!(raw_html.contains("&lt;div onclick=&quot;alert(1)&quot;&gt;not active&lt;/div&gt;"));
    assert!(raw_html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(!raw_html.contains("<div onclick=\"alert(1)\">"));
    assert!(!raw_html.contains("<script>alert(1)</script>"));

    write(
        &project,
        "docs/unsupported.mdx",
        "---\ntitle: Unsupported\n---\n\n# Not executed\n",
    );
    let failed = run(&project, &["--json", "build"]);
    assert_eq!(failed.status.code(), Some(1));
    let j = json_of(&failed);
    let diag = j["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["code"] == "DF2005")
        .expect("MDX diagnostic");
    assert_eq!(diag["path"], "docs/unsupported.mdx");
    assert!(diag["hint"].as_str().unwrap().contains("rename"));
}
