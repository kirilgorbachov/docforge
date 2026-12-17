//! Static preview server and development server with file watching and SSE.

use crate::build::{build_project, dev_out_dir, verify_published_output, BuildOptions};
use crate::config::{ConfigOverrides, LoadedConfig};
use crate::diagnostics::{codes, Diagnostic, Severity};
use crate::model::BuildMode;
use axum::body::Body;
use axum::extract::{OriginalUri, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use futures_util::StreamExt;
use notify::{recommended_watcher, Event, RecursiveMode, Watcher};
use serde::Serialize;
use serde_json::{json, Value};
use std::convert::Infallible;
use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio_stream::wrappers::BroadcastStream;

const DEV_EVENTS_PATH: &str = "__docforge/events";
const DEV_STATUS_PATH: &str = "__docforge/status";

#[derive(Debug, Clone)]
struct DevEvent {
    kind: String,
    data: String,
}

#[derive(Debug, Clone, Serialize, Default)]
struct DevStatus {
    generation: u64,
    ok: bool,
    #[serde(default)]
    errors: Vec<Diagnostic>,
}

#[derive(Clone)]
struct AppState {
    out_dir: Arc<PathBuf>,
    base_path: String,
    dev: bool,
    tx: Option<broadcast::Sender<DevEvent>>,
    generation: Arc<AtomicU64>,
    status: Arc<RwLock<DevStatus>>,
}

fn base_url_host(host: &str) -> String {
    match host {
        "0.0.0.0" | "::" | "[::]" => "127.0.0.1".to_string(),
        h if h.contains(':') && !h.starts_with('[') => format!("[{h}]"),
        h => h.to_string(),
    }
}

fn display_url(host: &str, port: u16, base: &str) -> String {
    format!("http://{}:{}{}", base_url_host(host), port, base)
}

async fn bind_listener(host: &str, port: u16) -> Result<(TcpListener, SocketAddr), Diagnostic> {
    let addr = (host, port);
    match TcpListener::bind(addr).await {
        Ok(listener) => {
            let local = listener.local_addr().map_err(|e| {
                Diagnostic::error(codes::SERVER_BIND, format!("cannot determine bound address: {e}"))
            })?;
            Ok((listener, local))
        }
        Err(e) => Err(
            Diagnostic::error(codes::SERVER_BIND, format!("cannot bind {host}:{port}: {e}"))
                .with_hint("is another process using this port? pass `--port 3001` (or `--port 0` to let the OS choose)"),
        ),
    }
}

fn mime_for(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "map" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "txt" | "md" => "text/plain; charset=utf-8",
        "xml" => "application/xml; charset=utf-8",
        "pdf" => "application/pdf",
        "wasm" => "application/wasm",
        "pagefind" => "application/octet-stream",
        "pf_fragment" | "pf_index" | "pf_meta" => "application/octet-stream",
        "csv" => "text/csv; charset=utf-8",
        "yaml" | "yml" => "application/yaml; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn cache_control_for(key: &str) -> &'static str {
    if key.starts_with("assets/theme.")
        || key.starts_with("assets/app.")
        || key.starts_with("assets/boot.")
        || key.starts_with("assets/favicon.")
    {
        "public, max-age=31536000, immutable"
    } else if key.starts_with("pagefind/") {
        "public, max-age=0, must-revalidate"
    } else if key.ends_with(".html") {
        "no-cache"
    } else {
        "public, max-age=0, must-revalidate"
    }
}

fn base_response(status: StatusCode) -> axum::http::response::Builder {
    Response::builder()
        .status(status)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::REFERRER_POLICY, "strict-origin-when-cross-origin")
        .header(header::X_FRAME_OPTIONS, "SAMEORIGIN")
}

fn not_found_response(state: &AppState, head: bool) -> Response {
    let path = state.out_dir.join("404.html");
    let (bytes, content_type) = match fs::read(&path) {
        Ok(b) => (b, "text/html; charset=utf-8"),
        Err(_) => (b"404 Not Found\n".to_vec(), "text/plain; charset=utf-8"),
    };
    let len = bytes.len();
    let builder = base_response(StatusCode::NOT_FOUND)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CONTENT_LENGTH, len)
        .header(header::CACHE_CONTROL, "no-store");
    let body = if head {
        Body::empty()
    } else {
        Body::from(bytes)
    };
    builder
        .body(body)
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn redirect_response(location: &str, query: Option<&str>, head: bool) -> Response {
    let mut target = location.to_string();
    if let Some(q) = query.filter(|q| !q.is_empty()) {
        target.push('?');
        target.push_str(q);
    }
    let Ok(loc) = HeaderValue::from_str(&target) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let builder = base_response(StatusCode::PERMANENT_REDIRECT)
        .header(header::LOCATION, loc)
        .header(header::CACHE_CONTROL, "no-store");
    let _ = head; // redirects have an empty body for GET and HEAD
    builder
        .body(Body::empty())
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// Resolve a safe path inside the output root. Returns the filesystem path and
/// output-relative key. Rejects traversal, control characters, backslashes,
/// hidden path segments (including the manifest), and symlinks.
fn resolve_static(
    state: &AppState,
    request_path: &str,
    query: Option<&str>,
) -> Result<StaticOutcome, StatusCode> {
    let base = &state.base_path;
    let raw_path = request_path;

    if base != "/" && raw_path == "/" {
        return Ok(StaticOutcome::Redirect(base.clone()));
    }
    if base != "/" && raw_path == base.trim_end_matches('/') {
        return Ok(StaticOutcome::Redirect(base.clone()));
    }
    let rel_raw = if base == "/" {
        raw_path.strip_prefix('/').unwrap_or(raw_path)
    } else {
        match raw_path.strip_prefix(base.as_str()) {
            Some(r) => r,
            None => return Ok(StaticOutcome::NotFound),
        }
    };
    let decoded = match percent_encoding::percent_decode_str(rel_raw).decode_utf8() {
        Ok(d) => d.into_owned(),
        Err(_) => return Ok(StaticOutcome::NotFound),
    };
    if decoded.contains('\\') || decoded.chars().any(|c| c.is_control() || c == '\0') {
        return Ok(StaticOutcome::NotFound);
    }
    let trailing_slash = decoded.ends_with('/') || decoded.is_empty();
    let segments: Vec<&str> = decoded.split('/').filter(|s| !s.is_empty()).collect();
    for seg in &segments {
        if *seg == "." || *seg == ".." || seg.starts_with('.') || seg.contains('\\') {
            return Ok(StaticOutcome::NotFound);
        }
    }
    if segments.is_empty() {
        return Ok(StaticOutcome::Serve("index.html".to_string()));
    }
    let rel_no_slash = segments.join("/");
    if trailing_slash {
        let index_key = format!("{rel_no_slash}/index.html");
        return Ok(match stat_output(state, &index_key) {
            Some(meta) if meta.is_file() => StaticOutcome::Serve(index_key),
            None => StaticOutcome::NotFound,
            _ => StaticOutcome::NotFound,
        });
    }
    if stat_output(state, &rel_no_slash).is_some_and(|m| m.is_file()) {
        return Ok(StaticOutcome::Serve(rel_no_slash));
    }
    if stat_output(state, &rel_no_slash).is_some_and(|m| m.is_dir()) {
        let mut target = raw_path.to_string();
        target.push('/');
        let _ = query;
        return Ok(StaticOutcome::Redirect(target));
    }
    let index_key = format!("{rel_no_slash}/index.html");
    if stat_output(state, &index_key).is_some_and(|m| m.is_file()) {
        let mut target = raw_path.to_string();
        target.push('/');
        return Ok(StaticOutcome::Redirect(target));
    }
    Ok(StaticOutcome::NotFound)
}

enum StaticOutcome {
    Serve(String),
    Redirect(String),
    NotFound,
}

/// Returns metadata only when `key` resolves to a regular non-symlink file
/// under the output directory. A trailing slash checks for a directory.
fn stat_output(state: &AppState, key: &str) -> Option<fs::Metadata> {
    let path = state.out_dir.join(key);
    let meta = fs::symlink_metadata(&path).ok()?;
    if meta.file_type().is_symlink() {
        return None;
    }
    Some(meta)
}

fn serve_file(state: &AppState, key: &str, head: bool) -> Response {
    let path = state.out_dir.join(key);
    let meta = match fs::symlink_metadata(&path) {
        Ok(m) if m.is_file() && !m.file_type().is_symlink() => m,
        _ => return not_found_response(state, head),
    };
    let bytes = match fs::read(&path) {
        Ok(b) => b,
        Err(_) => return not_found_response(state, head),
    };
    let _ = meta;
    let len = bytes.len();
    let builder = base_response(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime_for(key))
        .header(header::CONTENT_LENGTH, len)
        .header(header::CACHE_CONTROL, cache_control_for(key))
        .header(
            "x-docforge-generation",
            state.generation.load(Ordering::Relaxed).to_string(),
        );
    let body = if head {
        Body::empty()
    } else {
        Body::from(bytes)
    };
    builder
        .body(body)
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn sse_response(state: AppState) -> Response {
    let Some(tx) = state.tx.clone() else {
        return not_found_response(&state, false);
    };
    let rx = tx.subscribe();
    let generation = state.generation.load(Ordering::Relaxed);
    let ready = DevEvent {
        kind: "ready".to_string(),
        data: json!({"generation": generation}).to_string(),
    };
    let head = futures_util::stream::once(async move { Ok::<_, Infallible>(to_sse_event(ready)) });
    let tail = BroadcastStream::new(rx).filter_map(|item| async move {
        item.ok().map(|ev| Ok::<_, Infallible>(to_sse_event(ev)))
    });
    let stream = head.chain(tail);
    Sse::new(stream)
        .keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(15))
                .text("keep-alive"),
        )
        .into_response()
}

fn to_sse_event(ev: DevEvent) -> SseEvent {
    SseEvent::default().event(ev.kind).data(ev.data)
}

async fn handle_request(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    method: Method,
) -> Response {
    let head = method == Method::HEAD;
    if method != Method::GET && method != Method::HEAD {
        return base_response(StatusCode::METHOD_NOT_ALLOWED)
            .header(header::ALLOW, "GET, HEAD")
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    }
    let path = uri.path();
    if state.dev {
        let events_path = format!("{}{}", state.base_path, DEV_EVENTS_PATH);
        if path == events_path {
            return sse_response(state).await;
        }
        let status_path = format!("{}{}", state.base_path, DEV_STATUS_PATH);
        if path == status_path {
            let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
            return Json(status).into_response();
        }
    }
    match resolve_static(&state, path, uri.query()) {
        Ok(StaticOutcome::Serve(key)) => serve_file(&state, &key, head),
        Ok(StaticOutcome::Redirect(target)) => redirect_response(&target, uri.query(), head),
        Ok(StaticOutcome::NotFound) => not_found_response(&state, head),
        Err(code) => base_response(code)
            .body(Body::empty())
            .unwrap_or_else(|_| code.into_response()),
    }
}

fn make_router(state: AppState) -> Router {
    Router::new().fallback(handle_request).with_state(state)
}

fn print_diagnostics_human(diags: &[Diagnostic]) {
    let mut stderr = std::io::stderr().lock();
    use std::io::Write as _;
    for d in diags {
        let _ = write!(stderr, "{}", d.render_human());
    }
}

fn emit_json(value: Value) {
    use std::io::Write as _;
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{}", value);
    let _ = out.flush();
}

/// Serve existing production output. Never rebuilds; verifies the manifest and
/// content hashes first.
pub async fn run_preview(
    loaded: &LoadedConfig,
    host: &str,
    port: u16,
    json_output: bool,
) -> Result<(), Vec<Diagnostic>> {
    if let Err(d) = verify_published_output(loaded) {
        return Err(vec![d]);
    }
    let (listener, addr) = bind_listener(host, port).await.map_err(|d| vec![d])?;
    let url = display_url(host, addr.port(), &loaded.config.site.base_path);
    let state = AppState {
        out_dir: Arc::new(loaded.out_dir.clone()),
        base_path: loaded.config.site.base_path.clone(),
        dev: false,
        tx: None,
        generation: Arc::new(AtomicU64::new(0)),
        status: Arc::new(RwLock::new(DevStatus::default())),
    };
    if json_output {
        emit_json(
            json!({"event": "ready", "mode": "preview", "url": url, "out_dir": loaded.out_dir.to_string_lossy()}),
        );
    } else {
        eprintln!(
            "docforge preview: serving {} at {url}",
            loaded.out_dir.display()
        );
        eprintln!("  serving existing output exactly as built; no rebuilds, no dev overlay. Ctrl+C to stop.");
    }
    let app = make_router(state);
    let result = axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await;
    match result {
        Ok(()) => Ok(()),
        Err(e) => Err(vec![Diagnostic::error(
            codes::SERVER_IO,
            format!("preview server error: {e}"),
        )]),
    }
}

fn is_transient(path: &Path) -> bool {
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    name == ".DS_Store"
        || name.ends_with('~')
        || name.ends_with(".swp")
        || name.ends_with(".swx")
        || name.ends_with(".swpx")
        || name.ends_with(".tmp")
        || name.ends_with(".temp")
        || name.starts_with(".#")
        || (name.starts_with('#') && name.ends_with('#'))
}

fn event_relevant(path: &Path, current: &LoadedConfig, config_target: &Path) -> bool {
    if path == config_target {
        return true;
    }
    if path.starts_with(&current.out_dir) || path.starts_with(&current.cache_dir) {
        return false;
    }
    if path.starts_with(&current.content_dir) || path.starts_with(&current.public_dir) {
        return !is_transient(path);
    }
    false
}

fn structural_change(old: &LoadedConfig, new: &LoadedConfig) -> Option<&'static str> {
    if old.content_dir != new.content_dir {
        return Some("build.content_dir");
    }
    if old.public_dir != new.public_dir {
        return Some("build.public_dir");
    }
    if old.cache_dir != new.cache_dir {
        return Some("build.cache_dir");
    }
    if old.config.site.base_path != new.config.site.base_path {
        return Some("site.base_path");
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub async fn run_dev(
    initial: LoadedConfig,
    cwd: PathBuf,
    config_arg: Option<PathBuf>,
    overrides: ConfigOverrides,
    host: String,
    port: u16,
    opts: BuildOptions,
    json_output: bool,
) -> Result<(), Vec<Diagnostic>> {
    let (listener, addr) = bind_listener(&host, port).await.map_err(|d| vec![d])?;
    let mut current = initial;
    let initial_outcome = build_project(&current, &opts, BuildMode::Dev).await;
    if !initial_outcome.ok {
        return Err(initial_outcome.report.diagnostics);
    }
    // Print non-fatal diagnostics from the first generation.
    let initial_warnings: Vec<Diagnostic> = initial_outcome
        .report
        .diagnostics
        .iter()
        .filter(|d| d.severity != Severity::Error)
        .cloned()
        .collect();
    if json_output {
        emit_json(
            json!({"event": "build", "ok": true, "generation": 1, "report": initial_outcome.report}),
        );
    } else {
        for w in &initial_warnings {
            eprint!("{}", w.render_human());
        }
    }
    let url = display_url(&host, addr.port(), &current.config.site.base_path);
    if json_output {
        emit_json(json!({"event": "ready", "mode": "dev", "url": url}));
    } else {
        eprintln!("docforge dev: ready at {url}");
        if !matches!(host.as_str(), "127.0.0.1" | "localhost" | "::1" | "[::1]") {
            eprintln!("  warning: bound to {host}; the preview is reachable from your network. Use 127.0.0.1 for local-only access.");
        }
        eprintln!("  watching content, public assets and configuration — Ctrl+C to stop.");
    }
    let generation = Arc::new(AtomicU64::new(1));
    let (tx, _rx0) = broadcast::channel::<DevEvent>(64);
    let status = Arc::new(RwLock::new(DevStatus {
        generation: 1,
        ok: true,
        errors: Vec::new(),
    }));
    let state = AppState {
        out_dir: Arc::new(dev_out_dir(&current)),
        base_path: current.config.site.base_path.clone(),
        dev: true,
        tx: Some(tx.clone()),
        generation: generation.clone(),
        status: status.clone(),
    };
    let app = make_router(state);
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    let server_task = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = shutdown_rx.await;
            })
            .await
    });

    // Watch the project recursively (so new folders/config files are noticed)
    // and, for a config outside the project, its parent non-recursively.
    let (notify_tx, mut notify_rx) = mpsc::unbounded_channel::<notify::Result<Event>>();
    let mut watcher = match recommended_watcher(move |res| {
        let _ = notify_tx.send(res);
    }) {
        Ok(w) => w,
        Err(e) => {
            let _ = shutdown_tx.send(());
            let _ = server_task.await;
            return Err(vec![Diagnostic::error(
                codes::WATCHER,
                format!("cannot start file watcher: {e}"),
            )]);
        }
    };
    let config_target = match &config_arg {
        Some(p) if p.is_absolute() => p.clone(),
        Some(p) => cwd.join(p),
        None => current.root.join("docforge.toml"),
    };
    if let Err(e) = watcher.watch(&current.root, RecursiveMode::Recursive) {
        let _ = shutdown_tx.send(());
        let _ = server_task.await;
        return Err(vec![Diagnostic::error(
            codes::WATCHER,
            format!(
                "cannot watch project directory {}: {e}",
                current.root.display()
            ),
        )]);
    }
    if !config_target.starts_with(&current.root) {
        if let Some(parent) = config_target.parent() {
            let _ = watcher.watch(parent, RecursiveMode::NonRecursive);
        }
    }

    let mut config_overrides = overrides;
    config_overrides.out_dir = None; // dev output is always cache/dev-site
    let mut stopping = false;
    while !stopping {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                stopping = true;
            }
            item = notify_rx.recv() => {
                let Some(Ok(event)) = item else {
                    if item.is_none() {
                        eprintln!("docforge dev: file watcher stopped unexpectedly.");
                        break;
                    }
                    continue;
                };
                let relevant = event.paths.iter().any(|p| event_relevant(p, &current, &config_target));
                if !relevant {
                    continue;
                }
                // Debounce editor save bursts: wait for 50 ms of quiet, up to 700 ms.
                let deadline = std::time::Instant::now() + Duration::from_millis(700);
                loop {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    let mut saw = false;
                    while let Ok(item) = notify_rx.try_recv() {
                        if let Ok(ev) = item {
                            if ev.paths.iter().any(|p| event_relevant(p, &current, &config_target)) {
                                saw = true;
                            }
                        }
                    }
                    if !saw || std::time::Instant::now() >= deadline {
                        break;
                    }
                }

                // Reload config; invalid edits keep the last good config/preview.
                let new_loaded = match LoadedConfig::load(&cwd, config_arg.as_deref(), &config_overrides) {
                    Ok(l) => l,
                    Err(diags) => {
                        report_dev_failure(&tx, &status, &generation, diags, json_output);
                        continue;
                    }
                };
                if let Some(field) = structural_change(&current, &new_loaded) {
                    let diags = vec![
                        Diagnostic::error(
                            codes::SERVER_IO,
                            format!("`{field}` changed while the dev server was running; restart `docforge dev` to apply this structural change"),
                        )
                        .with_hint("content_dir, public_dir, cache_dir and base_path are fixed for a running dev server; other configuration changes hot-reload"),
                    ];
                    report_dev_failure(&tx, &status, &generation, diags, json_output);
                    continue;
                }
                current = new_loaded;
                let outcome = build_project(&current, &opts, BuildMode::Dev).await;
                if outcome.ok {
                    let gen = generation.fetch_add(1, Ordering::SeqCst) + 1;
                    if let Ok(mut s) = status.write() {
                        *s = DevStatus { generation: gen, ok: true, errors: Vec::new() };
                    }
                    let warnings: Vec<Diagnostic> = outcome.report.diagnostics.iter().filter(|d| d.severity != Severity::Error).cloned().collect();
                    if json_output {
                        emit_json(json!({"event": "build", "ok": true, "generation": gen, "report": outcome.report}));
                    } else {
                        for w in &warnings {
                            eprint!("{}", w.render_human());
                        }
                        eprintln!("docforge dev: rebuilt generation {gen} ({} ms, {} rendered page(s), search {})", outcome.report.timings_ms.get("total").copied().unwrap_or_default(), outcome.report.rendered_pages, if outcome.report.search_rebuilt { "rebuilt" } else { "reused" });
                    }
                    let _ = tx.send(DevEvent { kind: "reload".to_string(), data: json!({"generation": gen}).to_string() });
                } else {
                    report_dev_failure(&tx, &status, &generation, outcome.report.diagnostics, json_output);
                }
            }
        }
    }
    let _ = shutdown_tx.send(());
    let _ = server_task.await;
    if !json_output {
        eprintln!("docforge dev: stopped.");
    }
    Ok(())
}

fn report_dev_failure(
    tx: &broadcast::Sender<DevEvent>,
    status: &Arc<RwLock<DevStatus>>,
    generation: &Arc<AtomicU64>,
    mut diagnostics: Vec<Diagnostic>,
    json_output: bool,
) {
    if diagnostics.is_empty() {
        diagnostics.push(Diagnostic::error(
            codes::INTERNAL,
            "build failed without a diagnostic",
        ));
    }
    let errors: Vec<Diagnostic> = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .cloned()
        .collect();
    let current_gen = generation.load(Ordering::Relaxed);
    if let Ok(mut s) = status.write() {
        s.ok = false;
        s.errors = errors.clone();
        s.generation = current_gen;
    }
    if json_output {
        emit_json(
            json!({"event": "diagnostics", "generation": current_gen, "diagnostics": diagnostics}),
        );
    } else {
        print_diagnostics_human(&diagnostics);
        eprintln!(
            "docforge dev: build failed; keeping the last good preview (generation {current_gen})."
        );
    }
    let _ = tx.send(DevEvent {
        kind: "diagnostics".to_string(),
        data: json!({"generation": current_gen, "errors": errors}).to_string(),
    });
}
