//! Command-line interface. Human-readable status goes to stderr; only
//! machine-readable `--json` output is written to stdout.

use crate::build::{
    build_project, check_project, clean_project, BuildOptions, BuildOutcome, CleanReport,
};
use crate::config::{ConfigOverrides, LoadedConfig};
use crate::diagnostics::{has_errors, Diagnostic, Severity};
use crate::init::init_project;
use crate::model::BuildMode;
use crate::server;
use clap::{Args, Parser, Subcommand};
use serde_json::json;
use std::io::Write;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "docforge",
    version,
    about = "Rust-native documentation framework and static compiler",
    long_about = "docforge turns Markdown in your repository into a fast, beautiful, searchable static documentation site. No Node.js build stack, no external services."
)]
struct Cli {
    /// Path to docforge.toml (defaults to ./docforge.toml when present; plain docs/ works without config)
    #[arg(long, global = true, value_name = "PATH")]
    config: Option<PathBuf>,
    /// Print extra detail: invalidations, cache statistics and stage timings
    #[arg(long, global = true)]
    verbose: bool,
    /// Suppress human-readable progress and warnings (errors are still shown)
    #[arg(long, global = true, conflicts_with = "verbose")]
    quiet: bool,
    /// Emit machine-readable JSON on stdout (human diagnostics move into the JSON report)
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Create a starter documentation project (offline; never overwrites files without --force)
    Init(InitArgs),
    /// Build production output and the search index, reusing the persistent cache
    Build(BuildArgs),
    /// Build, serve locally, watch inputs and live-reload coherent generations
    Dev(DevArgs),
    /// Serve existing production output exactly as built (never rebuilds)
    Preview(PreviewArgs),
    /// Validate config, content, routes, navigation, links and anchors without publishing
    Check(CheckArgs),
    /// Remove verified framework-owned output and cache (refuses unknown files and unsafe paths)
    Clean,
}

#[derive(Args, Debug)]
struct InitArgs {
    /// Target directory (defaults to the current directory)
    #[arg(default_value = ".")]
    path: PathBuf,
    /// Explicitly allow overwriting scaffold paths that already exist
    #[arg(long)]
    force: bool,
}

#[derive(Args, Debug)]
struct BuildArgs {
    /// Override [build] out_dir (relative to the current working directory)
    #[arg(long, value_name = "DIR")]
    out_dir: Option<PathBuf>,
    /// Worker threads for parsing/rendering (defaults to available parallelism)
    #[arg(long, value_parser = clap::value_parser!(u16).range(1..=1024), value_name = "N")]
    threads: Option<u16>,
    /// Bypass reading and writing persistent cache state (still produces complete output)
    #[arg(long)]
    no_cache: bool,
    /// Force strict validation (promote soft link/anchor findings to errors)
    #[arg(long)]
    strict: bool,
    /// Print stage timings
    #[arg(long)]
    timings: bool,
}

impl BuildArgs {
    fn options(&self) -> BuildOptions {
        BuildOptions {
            threads: self.threads.map(usize::from),
            no_cache: self.no_cache,
            timings: self.timings,
        }
    }
}

#[derive(Args, Debug)]
struct DevArgs {
    /// Interface to bind (default loopback; pass 0.0.0.0 explicitly to expose on the network)
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
    /// TCP port; 0 lets the OS choose a free port
    #[arg(long, default_value_t = 3000)]
    port: u16,
    /// Worker threads for parsing/rendering
    #[arg(long, value_parser = clap::value_parser!(u16).range(1..=1024), value_name = "N")]
    threads: Option<u16>,
    /// Bypass cache reads/writes for dev generations
    #[arg(long)]
    no_cache: bool,
    /// Print stage timings in build event output
    #[arg(long)]
    timings: bool,
}

#[derive(Args, Debug)]
struct PreviewArgs {
    /// Interface to bind (default loopback)
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
    /// TCP port; 0 lets the OS choose a free port
    #[arg(long, default_value_t = 3000)]
    port: u16,
    /// Preview an alternate output directory built with `docforge build --out-dir`
    #[arg(long, value_name = "DIR")]
    out_dir: Option<PathBuf>,
}

#[derive(Args, Debug)]
struct CheckArgs {
    /// Worker threads for parsing/rendering
    #[arg(long, value_parser = clap::value_parser!(u16).range(1..=1024), value_name = "N")]
    threads: Option<u16>,
    /// Force strict validation
    #[arg(long)]
    strict: bool,
    /// Print stage timings
    #[arg(long)]
    timings: bool,
}

fn emit_json(value: serde_json::Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(
        out,
        "{}",
        serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".to_string())
    );
    let _ = out.flush();
}

fn print_diags_human(diags: &[Diagnostic], quiet: bool) {
    let mut err = std::io::stderr().lock();
    for d in diags {
        if quiet && d.severity != Severity::Error {
            continue;
        }
        let _ = write!(err, "{}", d.render_human());
    }
}

fn fail_command(command: &str, json_output: bool, diags: Vec<Diagnostic>) -> i32 {
    if json_output {
        emit_json(json!({"command": command, "ok": false, "diagnostics": diags}));
    } else {
        print_diags_human(&diags, false);
    }
    1
}

fn print_timings(report: &crate::build::BuildReport) {
    let mut parts: Vec<String> = report
        .timings_ms
        .iter()
        .filter(|(_, v)| **v > 0.0)
        .map(|(k, v)| format!("{k}={v:.1}ms"))
        .collect();
    if parts.is_empty() {
        parts.push("no stage timings recorded".to_string());
    }
    eprintln!("timings: {}", parts.join("  "));
}

fn emit_outcome(
    outcome: &BuildOutcome,
    command_label: &str,
    timings: bool,
    verbose: bool,
    quiet: bool,
    json_output: bool,
) -> i32 {
    let report = &outcome.report;
    if json_output {
        emit_json(serde_json::to_value(report).unwrap_or_else(|_| json!({"ok": false})));
        return if outcome.ok { 0 } else { 1 };
    }
    let diags = &report.diagnostics;
    if outcome.ok {
        if !quiet {
            print_diags_human(diags, false);
            let total = report.timings_ms.get("total").copied().unwrap_or_default();
            if command_label == "check" {
                eprintln!(
                    "✓ Check passed: {} page(s), {} route(s), {} asset(s) in {:.0} ms (nothing published)",
                    report.pages, report.routes, report.assets, total
                );
            } else if command_label == "dev" {
                // Server prints its own human summary.
                if verbose {
                    eprintln!(
                        "  cache hits: {}, parsed: {}, rendered: {}, reused pages: {}",
                        report.cache_hits,
                        report.parsed_pages,
                        report.rendered_pages,
                        report.reused_pages
                    );
                }
            } else {
                let out = report.output_dir.as_deref().unwrap_or("dist");
                eprintln!(
                    "✓ Built {} page(s) → {} in {:.0} ms",
                    report.pages, out, total
                );
                eprintln!(
                    "  search: {} ({} file(s)); cache hits: {}; parsed: {}; rendered: {}; reused pages: {}; files: {} written, {} reused",
                    if report.search_rebuilt { "rebuilt" } else if report.search_files > 0 { "reused" } else { "disabled" },
                    report.search_files,
                    report.cache_hits,
                    report.parsed_pages,
                    report.rendered_pages,
                    report.reused_pages,
                    report.files_written,
                    report.files_reused,
                );
                if verbose || timings {
                    eprintln!("  invalidation: {}", report.invalidation.join("; "));
                }
            }
            if verbose || timings {
                print_timings(report);
            }
        }
        0
    } else {
        print_diags_human(diags, quiet);
        if !quiet {
            if command_label == "check" {
                eprintln!("✗ Check failed: validation errors found; nothing was published.");
            } else if command_label != "dev" {
                eprintln!("✗ Build failed: the previous output was left untouched and no success was reported.");
            }
            if timings {
                print_timings(report);
            }
        }
        1
    }
}

fn load_config(cli: &Cli, overrides: &ConfigOverrides, command: &str) -> Result<LoadedConfig, i32> {
    let cwd = std::env::current_dir().map_err(|e| {
        let d = vec![Diagnostic::error(
            crate::diagnostics::codes::IO,
            format!("cannot determine current directory: {e}"),
        )];
        fail_command(command, cli.json, d)
    })?;
    LoadedConfig::load(&cwd, cli.config.as_deref(), overrides)
        .map_err(|diags| fail_command(command, cli.json, diags))
}

pub async fn run() -> i32 {
    let cli = Cli::parse();
    match &cli.command {
        Command::Init(args) => cmd_init(&cli, args),
        Command::Build(args) => cmd_build(&cli, args).await,
        Command::Check(args) => cmd_check(&cli, args),
        Command::Preview(args) => cmd_preview(&cli, args).await,
        Command::Dev(args) => cmd_dev(&cli, args).await,
        Command::Clean => cmd_clean(&cli),
    }
}

fn cmd_init(cli: &Cli, args: &InitArgs) -> i32 {
    let cwd = match std::env::current_dir() {
        Ok(c) => c,
        Err(e) => {
            return fail_command(
                "init",
                cli.json,
                vec![Diagnostic::error(
                    crate::diagnostics::codes::IO,
                    format!("cannot determine current directory: {e}"),
                )],
            );
        }
    };
    match init_project(&args.path, args.force, &cwd) {
        Ok(report) => {
            if cli.json {
                emit_json(
                    json!({"command": "init", "ok": true, "path": report.path, "files": report.files, "overwritten": report.overwritten}),
                );
            } else if !cli.quiet {
                eprintln!("✓ Created docs project in {}", report.path);
                eprintln!(
                    "  {} file(s) written{}",
                    report.files.len(),
                    if report.overwritten.is_empty() {
                        String::new()
                    } else {
                        format!("; {} overwritten with --force", report.overwritten.len())
                    }
                );
                eprintln!("  next: cd {} && docforge dev", report.path);
            }
            0
        }
        Err(diags) => fail_command("init", cli.json, diags),
    }
}

async fn cmd_build(cli: &Cli, args: &BuildArgs) -> i32 {
    let overrides = ConfigOverrides {
        out_dir: args.out_dir.clone(),
        strict: if args.strict { Some(true) } else { None },
    };
    let loaded = match load_config(cli, &overrides, "build") {
        Ok(l) => l,
        Err(code) => return code,
    };
    let outcome = build_project(&loaded, &args.options(), BuildMode::Production).await;
    let report_has_errors = has_errors(&outcome.report.diagnostics);
    let _ = report_has_errors;
    emit_outcome(
        &outcome,
        "build",
        args.timings,
        cli.verbose,
        cli.quiet,
        cli.json,
    )
}

fn cmd_check(cli: &Cli, args: &CheckArgs) -> i32 {
    let overrides = ConfigOverrides {
        out_dir: None,
        strict: if args.strict { Some(true) } else { None },
    };
    let loaded = match load_config(cli, &overrides, "check") {
        Ok(l) => l,
        Err(code) => return code,
    };
    let opts = BuildOptions {
        threads: args.threads.map(usize::from),
        no_cache: true,
        timings: args.timings,
    };
    let outcome = check_project(&loaded, &opts);
    emit_outcome(
        &outcome,
        "check",
        args.timings,
        cli.verbose,
        cli.quiet,
        cli.json,
    )
}

async fn cmd_preview(cli: &Cli, args: &PreviewArgs) -> i32 {
    let overrides = ConfigOverrides {
        out_dir: args.out_dir.clone(),
        strict: None,
    };
    let loaded = match load_config(cli, &overrides, "preview") {
        Ok(l) => l,
        Err(code) => return code,
    };
    match server::run_preview(&loaded, &args.host, args.port, cli.json).await {
        Ok(()) => 0,
        Err(diags) => fail_command("preview", cli.json, diags),
    }
}

async fn cmd_dev(cli: &Cli, args: &DevArgs) -> i32 {
    let overrides = ConfigOverrides::default();
    let loaded = match load_config(cli, &overrides, "dev") {
        Ok(l) => l,
        Err(code) => return code,
    };
    let cwd = match std::env::current_dir() {
        Ok(c) => c,
        Err(e) => {
            return fail_command(
                "dev",
                cli.json,
                vec![Diagnostic::error(
                    crate::diagnostics::codes::IO,
                    format!("cannot determine current directory: {e}"),
                )],
            );
        }
    };
    let opts = BuildOptions {
        threads: args.threads.map(usize::from),
        no_cache: args.no_cache,
        timings: args.timings,
    };
    match server::run_dev(
        loaded,
        cwd,
        cli.config.clone(),
        overrides,
        args.host.clone(),
        args.port,
        opts,
        cli.json,
    )
    .await
    {
        Ok(()) => 0,
        Err(diags) => fail_command("dev", cli.json, diags),
    }
}

fn cmd_clean(cli: &Cli) -> i32 {
    let loaded = match load_config(cli, &ConfigOverrides::default(), "clean") {
        Ok(l) => l,
        Err(code) => return code,
    };
    match clean_project(&loaded) {
        Ok(report) => {
            if cli.json {
                emit_json(json!({
                    "command": "clean", "ok": true, "output": report.output, "output_removed": report.output_removed,
                    "output_files_removed": report.output_files_removed, "dev_output": report.dev_output,
                    "cache": report.cache, "cache_removed": report.cache_removed, "cache_entries_removed": report.cache_entries_removed,
                    "warnings": report.warnings,
                }));
            } else if !cli.quiet {
                if report.output_removed {
                    eprintln!(
                        "✓ Removed verified output {} ({} files)",
                        report.output, report.output_files_removed
                    );
                } else {
                    eprintln!("• No output to remove at {}", report.output);
                }
                if report.cache_removed || report.cache_entries_removed > 0 {
                    eprintln!(
                        "✓ Removed cache entries ({} removed; cache dir removed: {})",
                        report.cache_entries_removed, report.cache_removed
                    );
                } else {
                    eprintln!("• No cache entries to remove at {}", report.cache);
                }
                print_diags_human(&report.warnings, cli.quiet);
            }
            0
        }
        Err(diags) => fail_command("clean", cli.json, diags),
    }
}

#[allow(dead_code)]
fn _assert_clean_report_serializable(_: &CleanReport) {}
