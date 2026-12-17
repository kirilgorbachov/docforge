//! Build orchestration: cache, incremental classification, coherent
//! publication, search indexing and check mode.

use crate::assets::AssetBundle;
use crate::config::{display_rel, LoadedConfig};
use crate::content::{
    anchors_for, build_catalog, discover, link_diagnostics, parse_docs, sort_diagnostics,
    validate_logo, AssetFile, Catalog, Discovery, ParsedDoc,
};
use crate::diagnostics::{codes, has_errors, Diagnostic};
use crate::highlight::HighlightService;
use crate::model::{BuildMode, DocMeta, HeadingState, RenderResult};
use crate::search::build_search_bundle_from_dir;
use crate::template;
use fs2::FileExt;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const STATE_SCHEMA: u32 = 1;
const MANIFEST_NAME: &str = ".docforge-manifest.json";
const STAGE_MARKER: &str = ".docforge-stage-owned";

#[derive(Debug, Clone, Default)]
pub struct BuildOptions {
    pub threads: Option<usize>,
    pub no_cache: bool,
    pub timings: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DocState {
    pub input_hash: String,
    pub meta: DocMeta,
    pub rendered: bool,
    #[serde(default)]
    pub headings: Vec<HeadingState>,
    #[serde(default)]
    pub audits: Vec<crate::model::LinkAudit>,
    #[serde(default)]
    pub issues: Vec<crate::model::LinkIssueRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildState {
    pub schema: u32,
    pub compiler_version: String,
    pub config_hash: String,
    pub framework_hash: String,
    pub mode: String,
    pub out_dir: String,
    pub docs: BTreeMap<String, DocState>,
    pub assets: BTreeMap<String, String>,
    pub output_files: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputManifest {
    pub schema: u32,
    pub generator: String,
    pub version: String,
    pub files: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BuildReport {
    pub command: String,
    pub ok: bool,
    pub mode: String,
    pub pages: usize,
    pub routes: usize,
    pub assets: usize,
    pub cache_hits: usize,
    pub parsed_pages: usize,
    pub rendered_pages: usize,
    pub reused_pages: usize,
    pub files_written: usize,
    pub files_reused: usize,
    pub search_rebuilt: bool,
    pub search_files: usize,
    pub invalidation: Vec<String>,
    pub timings_ms: BTreeMap<String, f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_dir: Option<String>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone)]
pub struct BuildOutcome {
    pub ok: bool,
    pub report: BuildReport,
}

impl BuildOutcome {
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.report.diagnostics
    }
}

#[derive(Debug)]
enum OutputState {
    Missing,
    Empty,
    Owned {
        manifest: OutputManifest,
        actual: BTreeSet<String>,
    },
}

struct PreparedOutcome {
    writes: BTreeMap<String, Vec<u8>>,
    desired: BTreeSet<String>,
}

fn ms(start: Instant) -> f64 {
    (start.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0
}

fn new_report(command: &str, mode: BuildMode) -> BuildReport {
    let mut timings = BTreeMap::new();
    for key in [
        "discovery",
        "compile",
        "routing",
        "render",
        "validation",
        "search",
        "verify",
        "publish",
        "total",
    ] {
        timings.insert(key.to_string(), 0.0);
    }
    BuildReport {
        command: command.to_string(),
        ok: false,
        mode: match mode {
            BuildMode::Production => "production",
            BuildMode::Dev => "dev",
            BuildMode::Check => "check",
        }
        .to_string(),
        pages: 0,
        routes: 0,
        assets: 0,
        cache_hits: 0,
        parsed_pages: 0,
        rendered_pages: 0,
        reused_pages: 0,
        files_written: 0,
        files_reused: 0,
        search_rebuilt: false,
        search_files: 0,
        invalidation: Vec::new(),
        timings_ms: timings,
        output_dir: None,
        diagnostics: Vec::new(),
    }
}

fn finish(
    mut report: BuildReport,
    mut diagnostics: Vec<Diagnostic>,
    total: Instant,
) -> BuildOutcome {
    sort_diagnostics(&mut diagnostics);
    report.timings_ms.insert("total".to_string(), ms(total));
    report.ok = !has_errors(&diagnostics);
    report.diagnostics = diagnostics;
    BuildOutcome {
        ok: report.ok,
        report,
    }
}

fn fail(mut report: BuildReport, mut diagnostics: Vec<Diagnostic>, total: Instant) -> BuildOutcome {
    report.ok = false;
    report.timings_ms.insert("total".to_string(), ms(total));
    sort_diagnostics(&mut diagnostics);
    report.diagnostics = diagnostics;
    BuildOutcome { ok: false, report }
}

pub fn dev_out_dir(loaded: &LoadedConfig) -> PathBuf {
    loaded.cache_dir.join("dev-site")
}

fn mode_name(mode: BuildMode) -> &'static str {
    match mode {
        BuildMode::Production => "production",
        BuildMode::Dev => "dev",
        BuildMode::Check => "check",
    }
}

fn cache_state_path(loaded: &LoadedConfig, mode: BuildMode, out_dir: &Path) -> PathBuf {
    let hash = blake3::hash(out_dir.to_string_lossy().as_bytes()).to_hex();
    let short: String = hash.chars().take(12).collect();
    loaded
        .cache_dir
        .join(format!("state-{}-{short}.json", mode_name(mode)))
}

fn lock_path(loaded: &LoadedConfig, mode: BuildMode) -> PathBuf {
    loaded.cache_dir.join(match mode {
        BuildMode::Dev => "dev.lock",
        _ => "build.lock",
    })
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!(
        "{}.{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("tmp"),
        std::process::id()
    ));
    {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all().ok();
    }
    fs::rename(&tmp, path).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

fn acquire_lock(loaded: &LoadedConfig, mode: BuildMode) -> Result<File, Diagnostic> {
    fs::create_dir_all(&loaded.cache_dir).map_err(|e| {
        Diagnostic::error(
            codes::IO,
            format!(
                "cannot create cache directory {}: {e}",
                loaded.cache_dir.display()
            ),
        )
    })?;
    let path = lock_path(loaded, mode);
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|e| {
            Diagnostic::error(
                codes::IO,
                format!("cannot open cache lock {}: {e}", path.display()),
            )
        })?;
    file.try_lock_exclusive().map_err(|_| {
        Diagnostic::error(
            codes::CACHE_LOCKED,
            format!(
                "another docforge process is using this cache ({} is locked)",
                path.display()
            ),
        )
        .with_hint("wait for the other build/dev process to finish, or use a different cache_dir")
    })?;
    Ok(file)
}

fn load_state(path: &Path) -> (Option<BuildState>, Vec<Diagnostic>) {
    let mut warnings = Vec::new();
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (None, warnings),
        Err(e) => {
            warnings.push(Diagnostic::warning(
                codes::CACHE_CORRUPT,
                format!(
                    "cache state {} could not be read ({e}); a full build will be performed",
                    path.display()
                ),
            ));
            return (None, warnings);
        }
    };
    match serde_json::from_slice::<BuildState>(&bytes) {
        Ok(state) if state.schema == STATE_SCHEMA => (Some(state), warnings),
        Ok(_) => {
            warnings.push(Diagnostic::warning(
                codes::CACHE_CORRUPT,
                "cache state schema is from a different docforge version; rebuilding",
            ));
            (None, warnings)
        }
        Err(e) => {
            warnings.push(Diagnostic::warning(
                codes::CACHE_CORRUPT,
                format!("cache state is corrupt or incomplete ({e}); discarding it and rebuilding"),
            ));
            (None, warnings)
        }
    }
}

fn save_state(path: &Path, state: &BuildState) -> Option<Diagnostic> {
    let bytes = match serde_json::to_vec_pretty(state) {
        Ok(b) => b,
        Err(e) => {
            return Some(Diagnostic::warning(
                codes::CACHE_CORRUPT,
                format!("could not encode cache state: {e}"),
            ));
        }
    };
    write_atomic(path, &bytes).err().map(|e| {
        Diagnostic::warning(
            codes::CACHE_CORRUPT,
            format!(
                "could not save cache state {}: {e}; the next build will be cold",
                path.display()
            ),
        )
    })
}

fn load_highlights(loaded: &LoadedConfig, enabled: bool) -> (HighlightService, Vec<Diagnostic>) {
    let mut warnings = Vec::new();
    if !enabled {
        return (HighlightService::default(), warnings);
    }
    let path = loaded.cache_dir.join("highlights.json");
    match fs::metadata(&path) {
        Ok(m) if m.len() > 64 * 1024 * 1024 => {
            warnings.push(Diagnostic::warning(
                codes::CACHE_CORRUPT,
                "highlight cache is unreasonably large; ignoring it",
            ));
            return (HighlightService::default(), warnings);
        }
        Ok(_) => {}
        Err(_) => return (HighlightService::default(), warnings),
    }
    match fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice::<HashMap<String, String>>(&b).ok())
    {
        Some(map) => (HighlightService::new(map), warnings),
        None => {
            warnings.push(Diagnostic::warning(
                codes::CACHE_CORRUPT,
                "highlight cache is corrupt or incomplete; discarding it and re-highlighting",
            ));
            (HighlightService::default(), warnings)
        }
    }
}

fn save_highlights(loaded: &LoadedConfig, service: &HighlightService) -> Option<Diagnostic> {
    let snapshot = service.snapshot_if_dirty()?;
    let bytes = serde_json::to_vec(&snapshot).ok()?;
    write_atomic(&loaded.cache_dir.join("highlights.json"), &bytes)
        .err()
        .map(|e| {
            Diagnostic::warning(
                codes::CACHE_CORRUPT,
                format!("could not save highlight cache: {e}"),
            )
        })
}

fn valid_output_key(key: &str) -> bool {
    !key.is_empty()
        && !key.starts_with('/')
        && !key.contains('\\')
        && !key.chars().any(|c| c.is_control())
        && key
            .split('/')
            .all(|s| !s.is_empty() && s != "." && s != "..")
}

fn read_output_manifest(out_dir: &Path) -> Result<OutputManifest, String> {
    let path = out_dir.join(MANIFEST_NAME);
    let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let manifest: OutputManifest =
        serde_json::from_slice(&bytes).map_err(|e| format!("invalid manifest: {e}"))?;
    if manifest.schema != 1 || manifest.generator != "docforge" {
        return Err("manifest is not a docforge output manifest".to_string());
    }
    for key in manifest.files.keys() {
        if !valid_output_key(key) || key == MANIFEST_NAME {
            return Err(format!("manifest contains an unsafe output path: {key:?}"));
        }
    }
    Ok(manifest)
}

fn list_output_files(out_dir: &Path) -> Result<BTreeSet<String>, String> {
    let mut files = BTreeSet::new();
    for entry in walkdir::WalkDir::new(out_dir).follow_links(false) {
        let entry = entry.map_err(|e| e.to_string())?;
        let rel = entry
            .path()
            .strip_prefix(out_dir)
            .map_err(|e| e.to_string())?;
        let key = rel.to_string_lossy().replace('\\', "/");
        if key.is_empty() {
            continue;
        }
        let ft = entry.file_type();
        if ft.is_symlink() {
            return Err(format!("output contains a symlink: {key}"));
        }
        if ft.is_file() {
            files.insert(key);
        }
    }
    Ok(files)
}

fn inspect_output(out_dir: &Path) -> Result<OutputState, Diagnostic> {
    if !out_dir.exists() {
        return Ok(OutputState::Missing);
    }
    if !out_dir.is_dir() {
        return Err(Diagnostic::error(
            codes::OUTPUT_NOT_OWNED,
            format!(
                "output path {} exists but is not a directory",
                out_dir.display()
            ),
        )
        .with_hint("choose an empty --out-dir or remove the conflicting file"));
    }
    let mut entries = fs::read_dir(out_dir).map_err(|e| {
        Diagnostic::error(
            codes::OUTPUT_NOT_OWNED,
            format!("cannot inspect output directory {}: {e}", out_dir.display()),
        )
    })?;
    if entries.next().is_none() {
        return Ok(OutputState::Empty);
    }
    let manifest = match read_output_manifest(out_dir) {
        Ok(m) => m,
        Err(e) => {
            return Err(
                Diagnostic::error(
                    codes::OUTPUT_NOT_OWNED,
                    format!(
                        "refusing to replace non-empty output directory {}: it has no valid docforge manifest ({e})",
                        out_dir.display()
                    ),
                )
                .with_hint("use an empty output directory, or remove the unrelated files yourself; docforge refuses to overwrite files it does not own"),
            );
        }
    };
    let all = list_output_files(out_dir).map_err(|e| {
        Diagnostic::error(
            codes::OUTPUT_UNEXPECTED,
            format!(
                "unsafe or unreadable output directory {}: {e}",
                out_dir.display()
            ),
        )
    })?;
    let mut actual: BTreeSet<String> = all.into_iter().filter(|k| k != MANIFEST_NAME).collect();
    let extras: Vec<String> = actual
        .iter()
        .filter(|k| !manifest.files.contains_key(*k))
        .cloned()
        .collect();
    if !extras.is_empty() {
        return Err(
            Diagnostic::error(
                codes::OUTPUT_UNEXPECTED,
                format!(
                    "output directory {} contains {} unexpected file(s) not listed in the docforge manifest (for example `{}`)",
                    out_dir.display(),
                    extras.len(),
                    extras[0]
                ),
            )
            .with_hint("move unrelated files out of the output directory, or run `docforge clean` to remove verified generated files safely"),
        );
    }
    // Keep the set only of files the manifest owns; extras already rejected.
    actual.retain(|k| manifest.files.contains_key(k));
    Ok(OutputState::Owned { manifest, actual })
}

fn verify_manifest(out_dir: &Path, manifest: &OutputManifest) -> Vec<String> {
    let mut problems = Vec::new();
    for (key, expected) in &manifest.files {
        let path = out_dir.join(key);
        match fs::read(&path) {
            Ok(bytes) => {
                let actual = blake3::hash(&bytes).to_hex().to_string();
                if &actual != expected {
                    problems.push(format!("hash mismatch: {key}"));
                }
            }
            Err(e) => problems.push(format!("missing or unreadable: {key} ({e})")),
        }
    }
    problems
}

fn state_output_matches(state: &BuildState, manifest: &OutputManifest) -> bool {
    state.output_files == manifest.files
}

/// Verify that production output exists, is docforge-owned, has no unexpected
/// files, and that every manifest entry matches its content hash. Used by
/// `preview`; preview never rebuilds silently.
pub fn verify_published_output(loaded: &LoadedConfig) -> Result<(), Diagnostic> {
    let out_dir = &loaded.out_dir;
    match inspect_output(out_dir)? {
        OutputState::Missing => Err(Diagnostic::error(
            codes::PREVIEW_MISSING,
            format!(
                "no production output found at {}; run `docforge build` first",
                out_dir.display()
            ),
        )),
        OutputState::Empty => Err(Diagnostic::error(
            codes::PREVIEW_MISSING,
            format!(
                "output directory {} is empty; run `docforge build` first",
                out_dir.display()
            ),
        )
        .with_hint("preview never rebuilds silently; run a build explicitly")),
        OutputState::Owned { manifest, .. } => {
            let problems = verify_manifest(out_dir, &manifest);
            if problems.is_empty() {
                Ok(())
            } else {
                Err(Diagnostic::error(
                    codes::PREVIEW_MISSING,
                    format!(
                        "production output failed verification ({} problem(s), e.g. {}); rebuild before previewing",
                        problems.len(),
                        problems[0]
                    ),
                )
                .with_hint("run `docforge build` to repair the output; preview serves output exactly as built"))
            }
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CleanReport {
    pub output: String,
    pub output_removed: bool,
    pub output_files_removed: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dev_output: Option<String>,
    pub cache: String,
    pub cache_removed: bool,
    pub cache_entries_removed: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<Diagnostic>,
}

fn cache_entry_allowed(name: &str) -> bool {
    matches!(
        name,
        "build.lock" | "dev.lock" | "highlights.json" | "dev-site" | "search-input"
    ) || (name.starts_with("state-") && name.ends_with(".json"))
        || name.ends_with(".tmp")
        || name.ends_with(".docforge-stage")
        || name.ends_with(".docforge-backup")
}

/// Remove only verified framework-owned output and cache. Refuses non-owned
/// output, unexpected files, unreadable manifests, hash mismatches, symlinks
/// and any unknown entries in the cache directory.
pub fn clean_project(loaded: &LoadedConfig) -> Result<CleanReport, Vec<Diagnostic>> {
    let out_dir = &loaded.out_dir;
    let cache_dir = &loaded.cache_dir;
    let dev_dir = dev_out_dir(loaded);
    let mut cache_existed = cache_dir.exists();
    let mut warnings: Vec<Diagnostic> = Vec::new();

    // Pre-flight validation before deleting anything.
    let out_inspect = inspect_output(out_dir).map_err(|d| vec![d])?;
    let mut out_files_removed = 0usize;
    if let OutputState::Owned { manifest, .. } = &out_inspect {
        let problems = verify_manifest(out_dir, manifest);
        if !problems.is_empty() {
            return Err(vec![
                Diagnostic::error(
                    codes::CLEAN_REFUSED,
                    format!("refusing to clean output {}: it failed verification ({} problem(s), e.g. {})", out_dir.display(), problems.len(), problems[0]),
                )
                .with_hint("run `docforge build` to repair the owned output, or inspect and remove the altered files yourself"),
            ]);
        }
        out_files_removed = manifest.files.len();
    }
    let mut dev_inspect = None;
    if dev_dir.exists() {
        let inspect = inspect_output(&dev_dir).map_err(|d| vec![d])?;
        if let OutputState::Owned { manifest, .. } = &inspect {
            let problems = verify_manifest(&dev_dir, manifest);
            if !problems.is_empty() {
                return Err(vec![
                    Diagnostic::error(
                        codes::CLEAN_REFUSED,
                        format!("refusing to clean dev output {}: it failed verification ({} problem(s), e.g. {})", dev_dir.display(), problems.len(), problems[0]),
                    )
                    .with_hint("stop dev, then run `docforge build`/`docforge dev` once to repair, or remove the dev-site directory manually"),
                ]);
            }
        }
        dev_inspect = Some(inspect);
    }
    if cache_dir.exists() {
        if !cache_dir.is_dir() {
            return Err(vec![Diagnostic::error(
                codes::CLEAN_REFUSED,
                format!("cache path {} is not a directory", cache_dir.display()),
            )]);
        }
        let entries = fs::read_dir(cache_dir).map_err(|e| {
            vec![Diagnostic::error(
                codes::CLEAN_REFUSED,
                format!(
                    "cannot inspect cache directory {}: {e}",
                    cache_dir.display()
                ),
            )]
        })?;
        let mut unknown: Vec<String> = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| {
                vec![Diagnostic::error(
                    codes::CLEAN_REFUSED,
                    format!("cannot inspect cache directory: {e}"),
                )]
            })?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let meta = fs::symlink_metadata(entry.path()).map_err(|e| {
                vec![Diagnostic::error(
                    codes::CLEAN_REFUSED,
                    format!("cannot inspect cache entry {name}: {e}"),
                )]
            })?;
            if meta.file_type().is_symlink() || !cache_entry_allowed(&name) {
                unknown.push(name);
            }
        }
        if !unknown.is_empty() {
            unknown.sort();
            return Err(vec![
                Diagnostic::error(
                    codes::CLEAN_REFUSED,
                    format!(
                        "refusing to clean cache {}: it contains entries docforge does not recognise: {}",
                        cache_dir.display(),
                        unknown.join(", ")
                    ),
                )
                .with_hint("move or remove those files yourself; clean only deletes verified docforge output and known cache files"),
            ]);
        }
    }

    // Acquire both build and dev locks; clean must not race a running builder.
    let build_lock = acquire_lock(loaded, BuildMode::Production).map_err(|d| vec![d])?;
    let dev_lock = acquire_lock(loaded, BuildMode::Dev).map_err(|d| vec![d])?;
    cache_existed = cache_existed || cache_dir.exists();

    // Remove output.
    let output_removed = match &out_inspect {
        OutputState::Missing => false,
        OutputState::Empty => {
            fs::remove_dir(out_dir).map_err(|e| {
                vec![Diagnostic::error(
                    codes::CLEAN_REFUSED,
                    format!(
                        "cannot remove empty output directory {}: {e}",
                        out_dir.display()
                    ),
                )]
            })?;
            true
        }
        OutputState::Owned { manifest, .. } => {
            for key in manifest.files.keys() {
                let path = out_dir.join(key);
                fs::remove_file(&path).map_err(|e| {
                    vec![Diagnostic::error(
                        codes::CLEAN_REFUSED,
                        format!("cannot remove owned output {}: {e}", path.display()),
                    )]
                })?;
            }
            fs::remove_file(out_dir.join(MANIFEST_NAME)).map_err(|e| {
                vec![Diagnostic::error(
                    codes::CLEAN_REFUSED,
                    format!("cannot remove output manifest: {e}"),
                )]
            })?;
            // All files were owned; remove leftover empty directories and root.
            remove_empty_dirs(out_dir).map_err(|e| {
                vec![Diagnostic::error(
                    codes::CLEAN_REFUSED,
                    format!("cannot prune output directories: {e}"),
                )]
            })?;
            fs::remove_dir(out_dir).map_err(|e| {
                vec![Diagnostic::error(
                    codes::CLEAN_REFUSED,
                    format!(
                        "cannot remove empty output directory {}: {e}",
                        out_dir.display()
                    ),
                )]
            })?;
            out_files_removed += 1; // manifest
            true
        }
    };

    // Remove dev output (verified above) and known cache entries.
    let mut cache_entries_removed = 0usize;
    let mut dev_output = None;
    if let Some(inspect) = &dev_inspect {
        match inspect {
            OutputState::Owned { manifest, .. } => {
                fs::remove_dir_all(&dev_dir).map_err(|e| {
                    vec![Diagnostic::error(
                        codes::CLEAN_REFUSED,
                        format!("cannot remove owned dev output {}: {e}", dev_dir.display()),
                    )]
                })?;
                let _ = manifest;
                cache_entries_removed += 1;
                dev_output = Some(display_rel(&dev_dir, &loaded.root));
            }
            OutputState::Empty => {
                let _ = fs::remove_dir(&dev_dir);
                dev_output = Some(display_rel(&dev_dir, &loaded.root));
            }
            OutputState::Missing => {}
        }
    }
    if cache_dir.exists() {
        let entries: Vec<_> = fs::read_dir(cache_dir)
            .map_err(|e| {
                vec![Diagnostic::error(
                    codes::CLEAN_REFUSED,
                    format!("cannot read cache directory: {e}"),
                )]
            })?
            .filter_map(Result::ok)
            .collect();
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == "build.lock" || name == "dev.lock" {
                continue;
            }
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).map_err(|e| {
                vec![Diagnostic::error(
                    codes::CLEAN_REFUSED,
                    format!("cannot inspect cache entry {name}: {e}"),
                )]
            })?;
            if meta.is_dir() && !meta.file_type().is_symlink() {
                fs::remove_dir_all(&path).map_err(|e| {
                    vec![Diagnostic::error(
                        codes::CLEAN_REFUSED,
                        format!("cannot remove cache directory {}: {e}", path.display()),
                    )]
                })?;
            } else {
                fs::remove_file(&path).map_err(|e| {
                    vec![Diagnostic::error(
                        codes::CLEAN_REFUSED,
                        format!("cannot remove cache file {}: {e}", path.display()),
                    )]
                })?;
            }
            cache_entries_removed += 1;
        }
    }
    drop(build_lock);
    drop(dev_lock);
    if cache_dir.exists() {
        for name in ["build.lock", "dev.lock"] {
            let path = cache_dir.join(name);
            if path.exists() {
                let _ = fs::remove_file(&path);
            }
        }
        if let Err(e) = fs::remove_dir(cache_dir) {
            if cache_dir.exists() {
                warnings.push(Diagnostic::warning(
                    codes::CLEAN_REFUSED,
                    format!("cache contents were removed, but the cache directory {} could not be removed: {e}", cache_dir.display()),
                ));
            }
        }
    }
    let cache_removed = !cache_dir.exists() && cache_existed;
    Ok(CleanReport {
        output: display_rel(out_dir, &loaded.root),
        output_removed,
        output_files_removed: out_files_removed,
        dev_output,
        cache: display_rel(cache_dir, &loaded.root),
        cache_removed,
        cache_entries_removed,
        warnings,
    })
}

fn remove_empty_dirs(root: &Path) -> std::io::Result<()> {
    // Post-order removal of empty directories, leaving `root` for the caller.
    fn walk(dir: &Path) -> std::io::Result<()> {
        let mut child_dirs = Vec::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                child_dirs.push(entry.path());
            }
        }
        for child in child_dirs {
            walk(&child)?;
            let _ = fs::remove_dir(&child);
        }
        Ok(())
    }
    walk(root)?;
    Ok(())
}

fn stage_path(out_dir: &Path) -> PathBuf {
    let parent = out_dir.parent().unwrap_or(Path::new("."));
    let name = out_dir
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "out".to_string());
    parent.join(format!(".{name}.docforge-stage"))
}

fn backup_path(out_dir: &Path) -> PathBuf {
    let parent = out_dir.parent().unwrap_or(Path::new("."));
    let name = out_dir
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "out".to_string());
    parent.join(format!(".{name}.docforge-backup"))
}

fn prepare_stage(out_dir: &Path) -> Result<PathBuf, Diagnostic> {
    let parent = out_dir.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(|e| {
        Diagnostic::error(
            codes::PUBLISH_IO,
            format!("cannot create output parent {}: {e}", parent.display()),
        )
    })?;
    let stage = stage_path(out_dir);
    if stage.exists() {
        let owned = stage.join(STAGE_MARKER).exists() || stage.join(MANIFEST_NAME).exists();
        if owned {
            fs::remove_dir_all(&stage).map_err(|e| {
                Diagnostic::error(
                    codes::PUBLISH_IO,
                    format!(
                        "cannot remove stale staging directory {}: {e}",
                        stage.display()
                    ),
                )
            })?;
        } else {
            return Err(Diagnostic::error(
                codes::PUBLISH_IO,
                format!(
                    "staging path {} exists and is not docforge-owned",
                    stage.display()
                ),
            )
            .with_hint("remove that path manually and retry"));
        }
    }
    fs::create_dir_all(&stage).map_err(|e| {
        Diagnostic::error(
            codes::PUBLISH_IO,
            format!("cannot create staging directory {}: {e}", stage.display()),
        )
    })?;
    fs::write(
        stage.join(STAGE_MARKER),
        b"owned by docforge; safe to delete\n",
    )
    .map_err(|e| {
        Diagnostic::error(
            codes::PUBLISH_IO,
            format!("cannot mark staging directory: {e}"),
        )
    })?;
    Ok(stage)
}

fn stage_write(stage: &Path, key: &str, bytes: &[u8]) -> Result<(), Diagnostic> {
    if !valid_output_key(key) {
        return Err(Diagnostic::error(
            codes::PUBLISH_IO,
            format!("refusing unsafe output path: {key:?}"),
        ));
    }
    let path = stage.join(key);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            Diagnostic::error(
                codes::PUBLISH_IO,
                format!("cannot create output directory {}: {e}", parent.display()),
            )
        })?;
    }
    fs::write(&path, bytes).map_err(|e| {
        Diagnostic::error(
            codes::PUBLISH_IO,
            format!("cannot write {}: {e}", path.display()),
        )
    })
}

fn stage_reuse(stage: &Path, prev_out: &Path, key: &str) -> Result<(), Diagnostic> {
    if !valid_output_key(key) {
        return Err(Diagnostic::error(
            codes::PUBLISH_IO,
            format!("refusing unsafe reused output path: {key:?}"),
        ));
    }
    let src = prev_out.join(key);
    let dst = stage.join(key);
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            Diagnostic::error(
                codes::PUBLISH_IO,
                format!("cannot create output directory {}: {e}", parent.display()),
            )
        })?;
    }
    match fs::hard_link(&src, &dst) {
        Ok(()) => Ok(()),
        Err(_) => fs::copy(&src, &dst).map(|_| ()).map_err(|e| {
            Diagnostic::error(
                codes::PUBLISH_IO,
                format!("cannot reuse {} -> {}: {e}", src.display(), dst.display()),
            )
        }),
    }
}

struct PublishInput<'a> {
    out_dir: &'a Path,
    prev_out: Option<&'a Path>,
    prev_manifest: Option<&'a OutputManifest>,
    desired: &'a BTreeSet<String>,
    writes: &'a BTreeMap<String, Vec<u8>>,
    version: &'a str,
}

fn publish_staged(
    input: &PublishInput<'_>,
) -> Result<(BTreeMap<String, String>, usize, usize, Vec<Diagnostic>), Diagnostic> {
    let stage = prepare_stage(input.out_dir)?;
    let result =
        (|| -> Result<(BTreeMap<String, String>, usize, usize, Vec<Diagnostic>), Diagnostic> {
            let mut files: BTreeMap<String, String> = BTreeMap::new();
            let mut reused = 0usize;
            for key in input.desired {
                if let Some(bytes) = input.writes.get(key) {
                    stage_write(&stage, key, bytes)?;
                    files.insert(key.clone(), blake3::hash(bytes).to_hex().to_string());
                } else {
                    let Some(prev_out) = input.prev_out else {
                        return Err(Diagnostic::error(
                        codes::PUBLISH_IO,
                        format!("internal build error: no bytes produced for desired output `{key}`"),
                    ));
                    };
                    let Some(manifest) = input.prev_manifest else {
                        return Err(Diagnostic::error(
                            codes::PUBLISH_IO,
                            format!(
                                "internal build error: cannot reuse `{key}` without a manifest"
                            ),
                        ));
                    };
                    let Some(hash) = manifest.files.get(key) else {
                        return Err(Diagnostic::error(
                            codes::PUBLISH_IO,
                            format!("internal build error: cannot reuse unverified `{key}`"),
                        ));
                    };
                    stage_reuse(&stage, prev_out, key)?;
                    files.insert(key.clone(), hash.clone());
                    reused += 1;
                }
            }
            let _ = fs::remove_file(stage.join(STAGE_MARKER));
            let manifest = OutputManifest {
                schema: 1,
                generator: "docforge".to_string(),
                version: input.version.to_string(),
                files: files.clone(),
            };
            let json = serde_json::to_vec_pretty(&manifest).map_err(|e| {
                Diagnostic::error(
                    codes::PUBLISH_IO,
                    format!("cannot encode output manifest: {e}"),
                )
            })?;
            fs::write(stage.join(MANIFEST_NAME), &json).map_err(|e| {
                Diagnostic::error(
                    codes::PUBLISH_IO,
                    format!("cannot write output manifest: {e}"),
                )
            })?;
            let mut warnings = Vec::new();
            // Swap with backup so a failed rename can roll back.
            let backup = backup_path(input.out_dir);
            if backup.exists() {
                let owned = backup.join(MANIFEST_NAME).exists()
                    || fs::read_dir(&backup)
                        .map(|mut d| d.next().is_none())
                        .unwrap_or(false);
                if owned {
                    fs::remove_dir_all(&backup).map_err(|e| {
                        Diagnostic::error(
                            codes::PUBLISH_IO,
                            format!("cannot clear stale backup {}: {e}", backup.display()),
                        )
                    })?;
                } else {
                    return Err(Diagnostic::error(
                        codes::PUBLISH_IO,
                        format!(
                            "backup path {} exists and is not docforge-owned",
                            backup.display()
                        ),
                    ));
                }
            }
            if input.out_dir.exists() {
                fs::rename(input.out_dir, &backup).map_err(|e| {
                    Diagnostic::error(
                        codes::PUBLISH_IO,
                        format!("cannot move previous output aside for safe replacement: {e}"),
                    )
                })?;
                if let Err(e) = fs::rename(&stage, input.out_dir) {
                    let _ = fs::rename(&backup, input.out_dir);
                    return Err(Diagnostic::error(
                        codes::PUBLISH_IO,
                        format!("cannot activate new output; previous output restored: {e}"),
                    ));
                }
                if let Err(e) = fs::remove_dir_all(&backup) {
                    warnings.push(Diagnostic::warning(
                        codes::PUBLISH_IO,
                        format!(
                            "new output is active, but the backup {} could not be removed: {e}",
                            backup.display()
                        ),
                    ));
                }
            } else {
                fs::rename(&stage, input.out_dir).map_err(|e| {
                    Diagnostic::error(
                        codes::PUBLISH_IO,
                        format!("cannot activate new output: {e}"),
                    )
                })?;
            }
            let written = input.writes.len() + 1;
            Ok((files, written, reused, warnings))
        })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&stage);
    }
    result
}

// ---------------------------------------------------------------------------
// HTML / search / special outputs

fn page_display(loaded: &LoadedConfig, meta: &DocMeta) -> String {
    format!(
        "{}/{}",
        loaded.config.build.content_dir.trim_end_matches('/'),
        meta.source_rel
    )
}

fn render_pages(
    loaded: &LoadedConfig,
    catalog: &Catalog,
    parsed: &BTreeMap<String, ParsedDoc>,
    active_ids: &BTreeSet<String>,
    highlighter: &HighlightService,
    mode: BuildMode,
    pool: &rayon::ThreadPool,
    bundle: &AssetBundle,
) -> (BTreeMap<String, RenderResult>, Vec<Diagnostic>) {
    let ctx = crate::markdown::RenderContext {
        config: &loaded.config,
        index: &catalog.link_index,
        highlighter,
        mode,
    };
    let inputs: Vec<&ParsedDoc> = active_ids
        .iter()
        .filter_map(|id| parsed.get(id))
        .filter(|p| {
            catalog
                .active_docs
                .iter()
                .any(|m| m.source_id == p.source_id)
        })
        .collect();
    let results: Vec<(String, RenderResult)> = pool.install(|| {
        inputs
            .par_iter()
            .map(|doc| {
                let display = page_display(loaded, &doc.meta);
                (
                    doc.source_id.clone(),
                    crate::markdown::render_document(&doc.meta, &doc.blocks, &display, &ctx),
                )
            })
            .collect()
    });
    let mut out = BTreeMap::new();
    let mut diagnostics = Vec::new();
    for (id, result) in results {
        diagnostics.extend(result.diagnostics.iter().cloned());
        out.insert(id, result);
    }
    let _ = (bundle, mode);
    (out, diagnostics)
}

fn page_output_path(meta: &DocMeta) -> String {
    crate::slug::route_output_path(&meta.route)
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

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn sitemap_xml(config: &crate::config::Config, active_docs: &[DocMeta]) -> String {
    let origin = config.site.url.as_deref().unwrap_or("");
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
    let mut routes: Vec<&str> = active_docs.iter().map(|m| m.route.as_str()).collect();
    routes.sort_unstable();
    for route in routes {
        let loc = format!(
            "{origin}{}",
            crate::slug::public_url(&config.site.base_path, route)
        );
        out.push_str(&format!("  <url><loc>{}</loc></url>\n", xml_escape(&loc)));
    }
    out.push_str("</urlset>\n");
    out
}

fn robots_txt(config: &crate::config::Config) -> String {
    let origin = config.site.url.as_deref().unwrap_or("");
    let base = &config.site.base_path;
    let sitemap = format!("{origin}{base}sitemap.xml");
    format!("User-agent: *\nAllow: /\n\nSitemap: {sitemap}\n")
}

/// Build page HTML for all active docs, plus generated assets, 404, redirects,
/// sitemap/robots and optionally the Pagefind bundle. Returns the desired file
/// set and byte map; incremental callers pass `write_pages` for changed HTML
/// and rely on `prev_manifest` for everything else.
#[allow(clippy::too_many_arguments)]
fn prepare_outputs(
    loaded: &LoadedConfig,
    bundle: &AssetBundle,
    catalog: &Catalog,
    _state_docs: &BTreeMap<String, DocState>,
    mode: BuildMode,
    page_html: &BTreeMap<String, String>,
    changed_pages: Option<&BTreeSet<String>>,
    reindex_search: bool,
    prev_manifest: Option<&OutputManifest>,
    write_assets: &BTreeMap<String, Vec<u8>>,
) -> PreparedOutcome {
    let mut desired: BTreeSet<String> = BTreeSet::new();
    let mut writes: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let config = &loaded.config;
    let incremental = prev_manifest.is_some();

    // Active page outputs.
    for meta in &catalog.active_docs {
        let key = page_output_path(meta);
        desired.insert(key.clone());
        let should_write = match changed_pages {
            None => true,
            Some(changed) => {
                if !incremental {
                    true
                } else {
                    changed.contains(&meta.source_id)
                }
            }
        };
        if should_write {
            if let Some(html) = page_html.get(&meta.source_id) {
                writes.insert(key, html.as_bytes().to_vec());
            }
        }
    }
    // Generated assets.
    for (path, bytes) in bundle.files() {
        desired.insert(path.clone());
        writes.insert(path, bytes.to_vec());
    }
    // Theme logo is a user asset (content/public), handled with assets.
    // 404 page.
    let not_found = template::render_404(config, bundle, &catalog.nav, mode);
    desired.insert("404.html".to_string());
    writes.insert("404.html".to_string(), not_found.into_bytes());
    // Redirects.
    for redirect in &catalog.redirects {
        let Some(meta) = catalog
            .active_docs
            .iter()
            .find(|m| m.route == redirect.target_route)
        else {
            continue;
        };
        let target_href = template::page_url_for_build(config, &redirect.target_route);
        let html = template::render_redirect(config, bundle, meta, &target_href);
        let key = redirect_output_path(&redirect.route);
        desired.insert(key.clone());
        writes.insert(key, html.into_bytes());
    }
    if config.site.url.is_some() {
        desired.insert("sitemap.xml".to_string());
        writes.insert(
            "sitemap.xml".to_string(),
            sitemap_xml(config, &catalog.active_docs).into_bytes(),
        );
        desired.insert("robots.txt".to_string());
        writes.insert("robots.txt".to_string(), robots_txt(config).into_bytes());
    }
    desired.insert(".nojekyll".to_string());
    writes.insert(".nojekyll".to_string(), b"".to_vec());

    // Assets: desired always includes all current assets; unchanged assets are
    // reused from the previous output in incremental builds.
    for asset in &catalog.assets {
        desired.insert(asset.key.clone());
        if let Some(bytes) = write_assets.get(&asset.key) {
            writes.insert(asset.key.clone(), bytes.clone());
        } else if !incremental {
            // Full builds must supply every asset. This is a defensive fallback
            // (normally write_assets contains all of them).
            if let Ok(bytes) = fs::read(&asset.abs_path) {
                writes.insert(asset.key.clone(), bytes);
            }
        }
    }

    // Search bundle.
    let pagefind_prefix = "pagefind/";
    if config.search.enabled {
        if reindex_search {
            // Built asynchronously by the caller and passed via page_html's
            // sibling field; prepare_outputs gets prebuilt files through
            // write_assets? No: caller injects a reserved key convention.
            // Search files are inserted by the caller before calling publish.
        } else if incremental {
            if let Some(prev) = prev_manifest {
                for key in prev.files.keys().filter(|k| k.starts_with(pagefind_prefix)) {
                    desired.insert(key.clone());
                }
            }
        }
    }
    PreparedOutcome { writes, desired }
}

fn asset_write_map(
    _loaded: &LoadedConfig,
    assets: &[AssetFile],
    previous: Option<&BTreeMap<String, String>>,
) -> Result<BTreeMap<String, Vec<u8>>, Diagnostic> {
    let mut out = BTreeMap::new();
    for asset in assets {
        let unchanged = previous
            .and_then(|p| p.get(&asset.key))
            .is_some_and(|h| h == &asset.hash);
        if unchanged {
            continue;
        }
        let bytes = fs::read(&asset.abs_path).map_err(|e| {
            Diagnostic::error(
                codes::IO,
                format!("cannot read asset {}: {e}", asset.display_path),
            )
        })?;
        out.insert(asset.key.clone(), bytes);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Main entry point

pub async fn build_project(
    loaded: &LoadedConfig,
    opts: &BuildOptions,
    mode: BuildMode,
) -> BuildOutcome {
    let total = Instant::now();
    let mut report = new_report(if mode.is_dev() { "dev" } else { "build" }, mode);
    if mode == BuildMode::Check {
        return check_project(loaded, opts);
    }
    let out_dir = if mode.is_dev() {
        dev_out_dir(loaded)
    } else {
        loaded.out_dir.clone()
    };
    report.output_dir = Some(display_rel(&out_dir, &loaded.root));
    let out_display = display_rel(&out_dir, &loaded.root);
    let _lock = match acquire_lock(loaded, mode) {
        Ok(f) => f,
        Err(d) => return fail(report, vec![d], total),
    };
    let state_path = cache_state_path(loaded, mode, &out_dir);
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let bundle = AssetBundle::build(&loaded.config.theme.accent, &loaded.config.theme.mode);
    let out_str = out_dir.to_string_lossy().to_string();

    // Ownership / output inspection must happen before any expensive work.
    let mut output_info = match inspect_output(&out_dir) {
        Ok(i) => i,
        Err(d) => return fail(report, vec![d], total),
    };
    let (prev_manifest, mut prev_verified, _prev_actual): (
        Option<OutputManifest>,
        bool,
        BTreeSet<String>,
    ) = match &output_info {
        OutputState::Owned { manifest, actual } => (Some(manifest.clone()), false, actual.clone()),
        _ => (None, false, BTreeSet::new()),
    };
    let _ = &mut output_info;

    // Discovery.
    let t = Instant::now();
    let mut discovery = discover(loaded);
    report.timings_ms.insert("discovery".to_string(), ms(t));
    diagnostics.append(&mut discovery.diagnostics);
    if let Some(d) = validate_logo(loaded, &discovery.assets) {
        diagnostics.push(d);
    }
    if has_errors(&diagnostics) {
        return fail(report, diagnostics, total);
    }
    let raw_by_id: BTreeMap<String, crate::content::RawDoc> = discovery
        .docs
        .iter()
        .cloned()
        .map(|d| (d.source_id.clone(), d))
        .collect();
    let current_doc_hashes: BTreeMap<String, String> = discovery
        .docs
        .iter()
        .map(|d| (d.source_id.clone(), d.hash.clone()))
        .collect();
    let current_asset_hashes: BTreeMap<String, String> = discovery
        .assets
        .iter()
        .map(|a| (a.key.clone(), a.hash.clone()))
        .collect();

    // Load cache state (unless --no-cache).
    let (state, state_warnings) = if opts.no_cache {
        (None, Vec::new())
    } else {
        load_state(&state_path)
    };
    diagnostics.extend(state_warnings);

    let config_compatible = state.as_ref().is_some_and(|s| {
        s.config_hash == loaded.fingerprint
            && s.framework_hash == bundle.framework_hash
            && s.mode == mode_name(mode)
            && s.out_dir == out_str
            && s.compiler_version == crate::VERSION
    });
    let prev_state_ok = state.is_some() && config_compatible;
    let mut invalidation: Vec<String> = Vec::new();

    // Verify a previously owned output when we may reuse it.
    if let Some(manifest) = &prev_manifest {
        let t = Instant::now();
        let problems = verify_manifest(&out_dir, manifest);
        report.timings_ms.insert("verify".to_string(), ms(t));
        if problems.is_empty() {
            prev_verified = true;
        } else {
            diagnostics.push(Diagnostic::warning(
                codes::CACHE_CORRUPT,
                format!(
                    "previous output failed verification ({} problem(s), e.g. {}); rebuilding",
                    problems.len(),
                    problems[0]
                ),
            ));
        }
    }
    let can_reuse = prev_verified
        && prev_state_ok
        && state.as_ref().is_some_and(|s| {
            prev_manifest
                .as_ref()
                .is_some_and(|m| state_output_matches(s, m))
        });

    // Classification.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Class {
        Full,
        IncrementalBody,
        IncrementalAssets,
    }
    let mut class = Class::Full;
    let mut warm_noop = false;
    let mut changed_parsed: Vec<ParsedDoc> = Vec::new();
    if let Some(st) = state.as_ref().filter(|_| config_compatible) {
        let same_docs: BTreeSet<&String> = current_doc_hashes.keys().collect();
        let old_docs: BTreeSet<&String> = st.docs.keys().collect();
        let docs_same = same_docs == old_docs;
        let assets_same_set = current_asset_hashes.keys().eq(st.assets.keys());
        let assets_changed = st.assets != current_asset_hashes;
        if docs_same && assets_same_set {
            let changed_ids: Vec<String> = current_doc_hashes
                .iter()
                .filter(|(id, hash)| st.docs.get(*id).is_none_or(|d| &d.input_hash != *hash))
                .map(|(id, _)| id.clone())
                .collect();
            if changed_ids.is_empty() && !assets_changed {
                if can_reuse
                    && st.output_files
                        == prev_manifest
                            .as_ref()
                            .map(|m| m.files.clone())
                            .unwrap_or_default()
                {
                    warm_noop = true;
                } else {
                    invalidation
                        .push("previous generation could not be verified; rebuilding".to_string());
                }
            } else if changed_ids.is_empty() {
                if can_reuse {
                    class = Class::IncrementalAssets;
                    invalidation.push("asset content changed".to_string());
                } else {
                    invalidation
                        .push("previous generation could not be verified; rebuilding".to_string());
                }
            } else {
                let raws: Vec<crate::content::RawDoc> = changed_ids
                    .iter()
                    .filter_map(|id| raw_by_id.get(id).cloned())
                    .collect();
                let (parsed, parse_diags) = parse_docs(&raws);
                if has_errors(&parse_diags) || parsed.len() != raws.len() {
                    return fail(report, parse_diags, total);
                }
                let metadata_changed = parsed.iter().any(|p| {
                    st.docs
                        .get(&p.source_id)
                        .is_none_or(|old| old.meta != p.meta)
                });
                if metadata_changed {
                    invalidation.push("page metadata, route, or navigation inputs changed; rebuilding affected global state".to_string());
                } else if can_reuse {
                    changed_parsed = parsed;
                    class = Class::IncrementalBody;
                    invalidation.push(format!("body-only edit in {} page(s)", changed_ids.len()));
                    if assets_changed {
                        invalidation.push("asset content changed".to_string());
                    }
                } else {
                    invalidation
                        .push("previous generation could not be verified; rebuilding".to_string());
                }
            }
        } else {
            if !docs_same {
                invalidation
                    .push("document set changed (added, renamed, or deleted pages)".to_string());
            }
            if !assets_same_set {
                invalidation.push("asset set changed (added or removed assets)".to_string());
            }
        }
    } else if opts.no_cache {
        invalidation.push("cache disabled with --no-cache".to_string());
    } else if state.is_none() {
        invalidation.push("cold build (no reusable cache state)".to_string());
    } else {
        invalidation.push("configuration, theme, framework, or output target changed".to_string());
    }
    if let Some(st) = &state {
        if config_compatible
            && st.out_dir == out_str
            && !can_reuse
            && prev_manifest.is_some()
            && !warm_noop
            && !invalidation.iter().any(|r| r.contains("rebuilt"))
        {
            let _ = st;
        }
    }

    // Warm no-change short-circuit: inputs and artifacts verified.
    if warm_noop {
        let st = state.as_ref().expect("warm state");
        let active: Vec<&DocMeta> = st
            .docs
            .values()
            .map(|d| &d.meta)
            .filter(|m| !mode.is_production() || !m.draft)
            .collect();
        report.pages = active.len();
        report.routes = active.len();
        report.assets = st.assets.len();
        report.cache_hits = st.docs.len();
        report.reused_pages = active.len();
        report.files_reused = st.output_files.len();
        report.files_written = 0;
        report.invalidation = vec!["no changes".to_string()];
        report.timings_ms.insert("total".to_string(), ms(total));
        report.ok = !has_errors(&diagnostics);
        report.diagnostics = diagnostics;
        return BuildOutcome {
            ok: report.ok,
            report,
        };
    }
    if invalidation.is_empty() {
        invalidation.push("rebuild".to_string());
    }

    // Shared setup for full and incremental paths.
    let (highlight_cache, highlight_warnings) = load_highlights(loaded, !opts.no_cache);
    diagnostics.extend(highlight_warnings);
    let threads = opts
        .threads
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
        })
        .max(1);
    let pool = match rayon::ThreadPoolBuilder::new().num_threads(threads).build() {
        Ok(p) => p,
        Err(e) => {
            diagnostics.push(Diagnostic::error(
                codes::INTERNAL,
                format!("cannot create worker pool: {e}"),
            ));
            return fail(report, diagnostics, total);
        }
    };
    let bundle = AssetBundle::build(&loaded.config.theme.accent, &loaded.config.theme.mode);

    // Compute metadata-only catalog inputs and parsed docs for whichever path.
    let parsed_all: BTreeMap<String, ParsedDoc>;
    let mut state_docs: BTreeMap<String, DocState>;
    let mut catalog: Catalog;
    let mut changed_active_ids: BTreeSet<String> = BTreeSet::new();
    let _active_rendered: BTreeSet<String> = BTreeSet::new();
    let mut render_results: BTreeMap<String, RenderResult> = BTreeMap::new();
    let _render_diags: Vec<Diagnostic> = Vec::new();
    let mut page_html: BTreeMap<String, String> = BTreeMap::new();
    let mut metadata_changed_removed: Vec<DocMeta> = Vec::new();
    let _ = &mut metadata_changed_removed;

    match class {
        Class::Full => {
            let t = Instant::now();
            let raws: Vec<crate::content::RawDoc> = discovery.docs.clone();
            let (parsed_vec, parse_diags) = parse_docs(&raws);
            report.timings_ms.insert("compile".to_string(), ms(t));
            report.parsed_pages = raws.len();
            diagnostics.extend(parse_diags);
            if has_errors(&diagnostics) {
                return fail(report, diagnostics, total);
            }
            parsed_all = parsed_vec
                .into_iter()
                .map(|p| (p.source_id.clone(), p))
                .collect();
            let metas: Vec<DocMeta> = parsed_all.values().map(|p| p.meta.clone()).collect();
            let tr = Instant::now();
            catalog = build_catalog(loaded, &metas, &discovery.assets, mode);
            report.timings_ms.insert("routing".to_string(), ms(tr));
            diagnostics.append(&mut catalog.diagnostics);
            if has_errors(&diagnostics) {
                return fail(report, diagnostics, total);
            }
            if catalog.active_docs.is_empty() {
                diagnostics.push(Diagnostic::error(codes::NO_DOCUMENTS, "no publishable documents found (all pages are drafts or the content directory is empty)").with_hint("remove `draft: true` from at least one page, or add Markdown files under the content directory"));
                return fail(report, diagnostics, total);
            }
            // Render every active page in parallel.
            let tr = Instant::now();
            let active_ids: BTreeSet<String> = catalog
                .active_docs
                .iter()
                .map(|m| m.source_id.clone())
                .collect();
            let (rendered, mut rd) = render_pages(
                loaded,
                &catalog,
                &parsed_all,
                &active_ids,
                &highlight_cache,
                mode,
                &pool,
                &bundle,
            );
            report.timings_ms.insert("render".to_string(), ms(tr));
            diagnostics.append(&mut rd);
            if has_errors(&diagnostics) {
                return fail(report, diagnostics, total);
            }
            report.rendered_pages = rendered.len();
            report.cache_hits = 0;
            render_results = rendered;
            for meta in &catalog.active_docs {
                if let Some(rr) = render_results.get(&meta.source_id) {
                    page_html.insert(
                        meta.source_id.clone(),
                        template::render_page(
                            &loaded.config,
                            &bundle,
                            &catalog.nav,
                            meta,
                            &rr.headings,
                            &rr.body,
                            mode,
                        ),
                    );
                }
            }
            // Assemble full doc state.
            state_docs = BTreeMap::new();
            for (id, raw) in &raw_by_id {
                if let Some(p) = parsed_all.get(id) {
                    if let Some(rr) = render_results.get(id) {
                        state_docs.insert(
                            id.clone(),
                            DocState {
                                input_hash: raw.hash.clone(),
                                meta: p.meta.clone(),
                                rendered: catalog.active_docs.iter().any(|m| &m.source_id == id),
                                headings: rr.headings.clone(),
                                audits: rr.audits.clone(),
                                issues: rr.issues.clone(),
                            },
                        );
                    } else {
                        state_docs.insert(
                            id.clone(),
                            DocState {
                                input_hash: raw.hash.clone(),
                                meta: p.meta.clone(),
                                rendered: false,
                                headings: Vec::new(),
                                audits: Vec::new(),
                                issues: Vec::new(),
                            },
                        );
                    }
                }
            }
            let anchors = anchors_for(
                &catalog,
                &state_docs
                    .iter()
                    .map(|(id, d)| (id.clone(), d.headings.clone()))
                    .collect(),
            );
            let tv = Instant::now();
            for meta in &catalog.active_docs {
                if let Some(ds) = state_docs.get(&meta.source_id) {
                    link_diagnostics(
                        meta,
                        &page_display(loaded, meta),
                        &ds.audits,
                        &ds.issues,
                        &anchors,
                        mode,
                        loaded.config.build.strict,
                        &mut diagnostics,
                    );
                }
            }
            report.timings_ms.insert("validation".to_string(), ms(tv));
            if has_errors(&diagnostics) {
                return fail(report, diagnostics, total);
            }
        }
        Class::IncrementalBody => {
            let st = state.as_ref().expect("incremental state");
            // Changed parsed docs were produced during classification; they
            // live in `changed_parsed`, retained across the class enum.
            let (parsed, _parse_diags) = (changed_parsed, Vec::<Diagnostic>::new());
            parsed_all = parsed
                .into_iter()
                .map(|p| (p.source_id.clone(), p))
                .collect();
            report.parsed_pages = parsed_all.len();
            let mut metas: Vec<DocMeta> = st.docs.values().map(|d| d.meta.clone()).collect();
            // Metadata is verified equal, but use parsed copies for determinism.
            for m in metas.iter_mut() {
                if let Some(p) = parsed_all.get(&m.source_id) {
                    *m = p.meta.clone();
                }
            }
            metas.sort_by(|a, b| a.source_id.cmp(&b.source_id));
            let tr = Instant::now();
            catalog = build_catalog(loaded, &metas, &discovery.assets, mode);
            report.timings_ms.insert("routing".to_string(), ms(tr));
            diagnostics.append(&mut catalog.diagnostics);
            if has_errors(&diagnostics) {
                return fail(report, diagnostics, total);
            }
            state_docs = st.docs.clone();
            let active_ids: BTreeSet<String> = catalog
                .active_docs
                .iter()
                .map(|m| m.source_id.clone())
                .collect();
            changed_active_ids = parsed_all
                .keys()
                .filter(|id| active_ids.contains(*id))
                .cloned()
                .collect();
            let tr = Instant::now();
            let (rendered, mut rd) = render_pages(
                loaded,
                &catalog,
                &parsed_all,
                &changed_active_ids,
                &highlight_cache,
                mode,
                &pool,
                &bundle,
            );
            report.timings_ms.insert("render".to_string(), ms(tr));
            diagnostics.append(&mut rd);
            if has_errors(&diagnostics) {
                return fail(report, diagnostics, total);
            }
            render_results = rendered;
            report.rendered_pages = render_results.len();
            report.cache_hits = st.docs.len() - parsed_all.len();
            report.reused_pages = catalog
                .active_docs
                .len()
                .saturating_sub(render_results.len());
            for meta in &catalog.active_docs {
                if let Some(rr) = render_results.get(&meta.source_id) {
                    page_html.insert(
                        meta.source_id.clone(),
                        template::render_page(
                            &loaded.config,
                            &bundle,
                            &catalog.nav,
                            meta,
                            &rr.headings,
                            &rr.body,
                            mode,
                        ),
                    );
                }
            }
            // Update state for every changed doc.
            for (id, p) in &parsed_all {
                if let Some(rr) = render_results.get(id) {
                    state_docs.insert(
                        id.clone(),
                        DocState {
                            input_hash: p.input_hash.clone(),
                            meta: p.meta.clone(),
                            rendered: true,
                            headings: rr.headings.clone(),
                            audits: rr.audits.clone(),
                            issues: rr.issues.clone(),
                        },
                    );
                } else {
                    state_docs.insert(
                        id.clone(),
                        DocState {
                            input_hash: p.input_hash.clone(),
                            meta: p.meta.clone(),
                            rendered: false,
                            headings: Vec::new(),
                            audits: Vec::new(),
                            issues: Vec::new(),
                        },
                    );
                }
            }
            let anchors = anchors_for(
                &catalog,
                &state_docs
                    .iter()
                    .map(|(id, d)| (id.clone(), d.headings.clone()))
                    .collect(),
            );
            let tv = Instant::now();
            for meta in &catalog.active_docs {
                if let Some(ds) = state_docs.get(&meta.source_id) {
                    link_diagnostics(
                        meta,
                        &page_display(loaded, meta),
                        &ds.audits,
                        &ds.issues,
                        &anchors,
                        mode,
                        loaded.config.build.strict,
                        &mut diagnostics,
                    );
                }
            }
            report.timings_ms.insert("validation".to_string(), ms(tv));
            if has_errors(&diagnostics) {
                return fail(report, diagnostics, total);
            }
        }
        Class::IncrementalAssets => {
            let st = state.as_ref().expect("asset incremental state");
            let metas: Vec<DocMeta> = st.docs.values().map(|d| d.meta.clone()).collect();
            let tr = Instant::now();
            catalog = build_catalog(loaded, &metas, &discovery.assets, mode);
            report.timings_ms.insert("routing".to_string(), ms(tr));
            diagnostics.append(&mut catalog.diagnostics);
            if has_errors(&diagnostics) {
                return fail(report, diagnostics, total);
            }
            state_docs = st.docs.clone();
            report.cache_hits = st.docs.len();
            report.reused_pages = catalog.active_docs.len();
            let anchors = anchors_for(
                &catalog,
                &state_docs
                    .iter()
                    .map(|(id, d)| (id.clone(), d.headings.clone()))
                    .collect(),
            );
            let tv = Instant::now();
            for meta in &catalog.active_docs {
                if let Some(ds) = state_docs.get(&meta.source_id) {
                    link_diagnostics(
                        meta,
                        &page_display(loaded, meta),
                        &ds.audits,
                        &ds.issues,
                        &anchors,
                        mode,
                        loaded.config.build.strict,
                        &mut diagnostics,
                    );
                }
            }
            report.timings_ms.insert("validation".to_string(), ms(tv));
            if has_errors(&diagnostics) {
                return fail(report, diagnostics, total);
            }
            render_results.clear();
            page_html.clear();
        }
    }

    let incremental = matches!(class, Class::IncrementalBody | Class::IncrementalAssets);
    let reindex_search =
        !incremental || (matches!(class, Class::IncrementalBody) && !changed_active_ids.is_empty());
    // Build page HTML for Pagefind when reindexing incremental output: unchanged
    // pages come from the verified previous generation.
    if reindex_search && incremental {
        for meta in &catalog.active_docs {
            if !page_html.contains_key(&meta.source_id) {
                let key = page_output_path(meta);
                let html = fs::read_to_string(out_dir.join(&key)).map_err(|e| {
                    Diagnostic::error(
                        codes::PUBLISH_IO,
                        format!("cannot read previous page {} for search indexing: {e}", key),
                    )
                });
                match html {
                    Ok(h) => {
                        page_html.insert(meta.source_id.clone(), h);
                    }
                    Err(d) => return fail(report, vec![d], total),
                }
            }
        }
    }
    report.pages = catalog.active_docs.len();
    report.routes = catalog.link_index.routes.len();
    report.assets = catalog.assets.len();
    report.invalidation = invalidation;
    report.cache_hits = report.cache_hits.max(if reindex_search && !incremental {
        0
    } else {
        report.cache_hits
    });
    report.output_dir = Some(out_display.clone());

    // Search bundle (reindexed when HTML changed or when doing a full build).
    let mut search_write: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    if reindex_search && loaded.config.search.enabled {
        let ts = Instant::now();
        // Pagefind's directory API parses HTML in parallel and derives clean
        // directory URLs from output paths (index.html -> /). We materialise
        // only active page HTML at those paths, so reserved pages such as
        // 404.html and redirects are never indexed.
        let search_input = loaded.cache_dir.join("search-input");
        let _ = fs::remove_dir_all(&search_input);
        let prep = (|| -> Result<(), Diagnostic> {
            fs::create_dir_all(&search_input).map_err(|e| {
                Diagnostic::error(
                    codes::SEARCH_FAILED,
                    format!("cannot create search input directory: {e}"),
                )
            })?;
            for meta in &catalog.active_docs {
                if let Some(html) = page_html.get(&meta.source_id) {
                    let key = page_output_path(meta);
                    let path = search_input.join(&key);
                    if let Some(parent) = path.parent() {
                        fs::create_dir_all(parent).map_err(|e| {
                            Diagnostic::error(
                                codes::SEARCH_FAILED,
                                format!("cannot create search input directory: {e}"),
                            )
                        })?;
                    }
                    fs::write(&path, html).map_err(|e| {
                        Diagnostic::error(
                            codes::SEARCH_FAILED,
                            format!("cannot write search input {}: {e}", path.display()),
                        )
                    })?;
                }
            }
            Ok(())
        })();
        if let Err(d) = prep {
            let _ = fs::remove_dir_all(&search_input);
            return fail(report, vec![d], total);
        }
        let search_result = build_search_bundle_from_dir(&search_input, mode.is_dev()).await;
        let _ = fs::remove_dir_all(&search_input);
        match search_result {
            Ok(files) => {
                for (path, bytes) in files {
                    search_write.insert(path, bytes);
                }
            }
            Err(e) => {
                diagnostics.push(Diagnostic::error(codes::SEARCH_FAILED, format!("search indexing failed: {e}")).with_hint("no files were replaced; fix the reported content or Pagefind error and rebuild"));
                return fail(report, diagnostics, total);
            }
        }
        report.timings_ms.insert("search".to_string(), ms(ts));
        report.search_rebuilt = true;
    }

    // Determine which assets changed and need writing.
    let prev_asset_hashes: Option<&BTreeMap<String, String>> = if incremental {
        state.as_ref().map(|s| &s.assets)
    } else {
        None
    };
    let write_assets = match asset_write_map(loaded, &catalog.assets, prev_asset_hashes) {
        Ok(m) => m,
        Err(d) => return fail(report, vec![d], total),
    };
    let prev_manifest_ref = if incremental {
        prev_manifest.as_ref()
    } else {
        None
    };
    let mut prepared = prepare_outputs(
        loaded,
        &bundle,
        &catalog,
        &state_docs,
        mode,
        &page_html,
        if incremental {
            Some(&changed_active_ids)
        } else {
            None
        },
        reindex_search && loaded.config.search.enabled,
        prev_manifest_ref,
        &write_assets,
    );
    // Merge search outputs.
    if reindex_search && loaded.config.search.enabled {
        for (path, bytes) in &search_write {
            prepared.desired.insert(path.clone());
            prepared.writes.insert(path.clone(), bytes.clone());
        }
    }
    let search_file_count = prepared
        .desired
        .iter()
        .filter(|k| k.starts_with("pagefind/"))
        .count();
    // Ensure every desired path has bytes or a verified previous manifest file.
    if incremental {
        if let Some(prev) = &prev_manifest {
            for key in &prepared.desired {
                if !prepared.writes.contains_key(key) && !prev.files.contains_key(key) {
                    diagnostics.push(Diagnostic::error(codes::PUBLISH_IO, format!("internal build error: `{key}` is neither written nor reusable from the previous verified output")));
                    return fail(report, diagnostics, total);
                }
            }
        }
    }
    // All desired outputs must be produced on full builds.
    if !incremental {
        for key in &prepared.desired {
            if !prepared.writes.contains_key(key) {
                diagnostics.push(Diagnostic::error(
                    codes::PUBLISH_IO,
                    format!("internal build error: no bytes produced for `{key}`"),
                ));
                return fail(report, diagnostics, total);
            }
        }
    }
    // Publishing.
    let tp = Instant::now();
    let publish_input = PublishInput {
        out_dir: &out_dir,
        prev_out: if incremental {
            Some(out_dir.as_path())
        } else {
            None
        },
        prev_manifest: if incremental {
            prev_manifest.as_ref()
        } else {
            None
        },
        desired: &prepared.desired,
        writes: &prepared.writes,
        version: &bundle.version,
    };
    let published = match publish_staged(&publish_input) {
        Ok(v) => v,
        Err(d) => return fail(report, vec![d], total),
    };
    let (output_files, files_written, files_reused, publish_warnings) = published;
    report.timings_ms.insert("publish".to_string(), ms(tp));
    report.files_written = files_written;
    report.files_reused = files_reused;
    report.search_files = search_file_count;
    diagnostics.extend(publish_warnings);

    // Persist cache state and highlight cache (unless --no-cache).
    if !opts.no_cache {
        let mut state_out = BuildState {
            schema: STATE_SCHEMA,
            compiler_version: crate::VERSION.to_string(),
            config_hash: loaded.fingerprint.clone(),
            framework_hash: bundle.framework_hash.clone(),
            mode: mode_name(mode).to_string(),
            out_dir: out_str.clone(),
            docs: state_docs.clone(),
            assets: current_asset_hashes.clone(),
            output_files: output_files.clone(),
        };
        state_out.output_files = output_files;
        if let Some(d) = save_state(&state_path, &state_out) {
            diagnostics.push(d);
        }
        if let Some(d) = save_highlights(loaded, &highlight_cache) {
            diagnostics.push(d);
        }
    }
    finish(report, diagnostics, total)
}

// ---------------------------------------------------------------------------
// check

pub fn check_project(loaded: &LoadedConfig, opts: &BuildOptions) -> BuildOutcome {
    let total = Instant::now();
    let mut report = new_report("check", BuildMode::Check);
    report.output_dir = None;
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let start = Instant::now();
    let mut discovery = discover(loaded);
    report.timings_ms.insert("discovery".to_string(), ms(start));
    diagnostics.append(&mut discovery.diagnostics);
    if let Some(d) = validate_logo(loaded, &discovery.assets) {
        diagnostics.push(d);
    }
    if has_errors(&diagnostics) {
        return fail(report, diagnostics, total);
    }
    let highlighter = HighlightService::default();
    let threads = opts
        .threads
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
        })
        .max(1);
    let pool = match rayon::ThreadPoolBuilder::new().num_threads(threads).build() {
        Ok(p) => p,
        Err(e) => {
            diagnostics.push(Diagnostic::error(
                codes::INTERNAL,
                format!("cannot create worker pool: {e}"),
            ));
            return fail(report, diagnostics, total);
        }
    };
    let t = Instant::now();
    let (parsed, parse_diags) = parse_docs(&discovery.docs);
    report.timings_ms.insert("compile".to_string(), ms(t));
    report.parsed_pages = discovery.docs.len();
    diagnostics.extend(parse_diags);
    if has_errors(&diagnostics) {
        return fail(
            mark_check_meta(report, &discovery, &parsed),
            diagnostics,
            total,
        );
    }
    let parsed_map: BTreeMap<String, ParsedDoc> = parsed
        .iter()
        .cloned()
        .map(|p| (p.source_id.clone(), p))
        .collect();
    let metas: Vec<DocMeta> = parsed.iter().map(|p| p.meta.clone()).collect();
    let t = Instant::now();
    let catalog = build_catalog(loaded, &metas, &discovery.assets, BuildMode::Check);
    report.timings_ms.insert("routing".to_string(), ms(t));
    diagnostics.extend(catalog.diagnostics.clone());
    report.pages = catalog.active_docs.len();
    report.routes = catalog.link_index.routes.len();
    report.assets = discovery.assets.len();
    if has_errors(&diagnostics) {
        return fail(report, diagnostics, total);
    }
    if catalog.active_docs.is_empty() {
        diagnostics.push(Diagnostic::error(codes::NO_DOCUMENTS, "no publishable documents found (all pages are drafts or the content directory is empty)"));
        return fail(report, diagnostics, total);
    }
    let bundle = AssetBundle::build(&loaded.config.theme.accent, &loaded.config.theme.mode);
    let active_ids: BTreeSet<String> = catalog
        .active_docs
        .iter()
        .map(|m| m.source_id.clone())
        .collect();
    let t = Instant::now();
    let (rendered, mut render_diags) = render_pages(
        loaded,
        &catalog,
        &parsed_map,
        &active_ids,
        &highlighter,
        BuildMode::Check,
        &pool,
        &bundle,
    );
    report.timings_ms.insert("render".to_string(), ms(t));
    diagnostics.append(&mut render_diags);
    if has_errors(&diagnostics) {
        return fail(report, diagnostics, total);
    }
    report.rendered_pages = rendered.len();
    report.reused_pages = 0;
    report.cache_hits = 0;
    let mut headings: BTreeMap<String, Vec<HeadingState>> = BTreeMap::new();
    for (id, rr) in &rendered {
        headings.insert(id.clone(), rr.headings.clone());
    }
    let anchors = anchors_for(&catalog, &headings);
    let t = Instant::now();
    for meta in &catalog.active_docs {
        if let Some(rr) = rendered.get(&meta.source_id) {
            link_diagnostics(
                meta,
                &page_display(loaded, meta),
                &rr.audits,
                &rr.issues,
                &anchors,
                BuildMode::Check,
                loaded.config.build.strict,
                &mut diagnostics,
            );
        }
    }
    report.timings_ms.insert("validation".to_string(), ms(t));
    report.invalidation = vec!["check only; no files written".to_string()];
    finish(report, diagnostics, total)
}

fn mark_check_meta(
    mut report: BuildReport,
    discovery: &Discovery,
    parsed: &[ParsedDoc],
) -> BuildReport {
    report.assets = discovery.assets.len();
    report.pages = parsed.iter().filter(|p| !p.meta.draft).count();
    report
}
