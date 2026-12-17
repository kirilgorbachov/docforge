# docforge

**A Rust-native documentation framework and static compiler for Markdown repositories.**

**Live documentation:** [kirilgorbachov.github.io/docforge](https://kirilgorbachov.github.io/docforge/)

`docforge` turns Markdown in your repository into a fast, responsive,
searchable documentation site. It needs one native executable, your docs and an
optional `docforge.toml` — no Node.js build stack, no hydration runtime, no
hosted service and no external font/CDN requests.

This repository contains the complete 0.1.0 MVP, its self-hosted documentation,
tests, benchmark harness, browser checks, release packaging and measured
evidence. Start with [the documentation](docs/index.md) or run `docforge dev`.

The default theme is now **DocForge Glass**. Its design research, material
recipe and live component specimen are in [the DocForge Glass guide](docs/guide/docforge-glass.md).

> **Status:** functional MVP implemented and verified on macOS arm64. The P0
> completion matrix, measured performance gate results and honest gaps are in
> [COMPLETION.md](COMPLETION.md) and [BENCHMARKS.md](BENCHMARKS.md). This
> project does not claim performance success where a gate is unmet or a fair
> baseline is missing.

## Quick start

```sh
cargo build --release --locked
./target/release/docforge init my-docs
cd my-docs
../target/release/docforge dev
# open http://127.0.0.1:3000

../target/release/docforge build
# dist/ is ready for any static host
```

This repository's own site is built with the same binary:

```sh
cargo build --release --locked
./target/release/docforge check --strict
./target/release/docforge build --strict
./target/release/docforge preview
```

## Why it is different

- **One native binary.** Initialization, compilation, search indexing, file
  watching, SSE and the preview server are Rust. Node is allowed only in
  test/benchmark tooling and is never required to build or serve docs.
- **Static first.** Production is complete HTML, one content-hashed stylesheet
  and boot/app script, local assets and a bundled Pagefind search index. No
  application server is required at runtime.
- **Beautiful by default.** DocForge Glass is an original Liquid Glass–inspired
  theme: floating glass chrome over calm satin content, a Polar pearl light
  canvas, a Midnight ink dark canvas, concentric shapes, fine-pointer light
  feedback, and accessible light/dark/system modes with a pre-paint boot script
  and no theme flash.
- **Declarative components.** Callouts, tabs (ARIA keyboard controls with a
  readable no-JS fallback), semantic steps, cards, build-time syntax
  highlighting for the common languages, tables, task lists, footnotes and GFM
  autolinks — authored in Markdown, never executable MDX.
- **Correct incremental builds.** Inputs are content-hashed; unchanged output
  is reused only after verification; body-only edits rebuild affected pages and
  a coherent search generation; global metadata edits rebuild broadly; a clean
  build and an incremental build are tested for equivalence.
- **Safe publication.** Output is rendered in memory, validated, staged beside
  the output directory, hashed into a manifest, then swapped with rollback. A
  failed build never reports success and leaves the working output in place.
- **Local search.** Pagefind 1.6's native Rust indexing API and modular browser
  runtime are bundled. The dialog is lazy (not part of initial JS), supports
  keyboard navigation, section links, safe highlighted excerpts and explicit
  loading/empty/error states.
- **Measured.** The repository ships deterministic fixtures, raw per-trial
  data, medians/p95/dispersion, peak RSS and a fair external baseline. Numbers
  are never invented; unmet gates are reported as unmet.

## Requirements

- **Build/product runtime:** Rust stable (pinned in `rust-toolchain.toml` to
  1.93.0) and a C toolchain available to dependencies. Prebuilt executables do
  not need Rust, Node or Python.
- **Browser tests / benchmarks only:** Node.js 20+ and Playwright for browser
  checks; Python 3.10+ for benchmark orchestration. Neither is used by the
  product build or runtime.
- **Platforms:** macOS arm64 is tested locally. Linux x86_64/arm64 and Windows
  x86_64 are configured in the release workflow and require CI verification;
  see [COMPLETION.md](COMPLETION.md) for the exact tested matrix.

## Install

### From source

```sh
cargo build --release --locked
install -m 755 target/release/docforge "$HOME/.local/bin/docforge"
docforge --version
```

or `cargo install --path . --locked` from this checkout.

### From release archives

`scripts/package.sh` builds a target-specific archive and checksum:

```sh
scripts/package.sh
# release/docforge-aarch64-apple-darwin.tar.gz
# release/docforge-aarch64-apple-darwin.tar.gz.sha256
```

Extract the archive, verify with `shasum -a 256 -c <archive>.sha256`, and put
`docforge` on `PATH`. Cross-platform archives are produced by the release
workflow; a locally built archive is provided under `release/` with its
checksum. Installation instructions and platform support are repeated in
[COMPLETION.md](COMPLETION.md).

## Commands

| Command | What it does |
|---|---|
| `docforge init [path]` | Offline starter scaffold with examples of every supported component. Refuses collisions and writes nothing if any occur; `--force` overwrites only scaffold paths. |
| `docforge dev` | Initial dev generation in `.docforge/dev-site/`, local server (`127.0.0.1:3000`), recursive watch of content/public/config, debounced rebuilds, coherent SSE reloads and in-browser diagnostics. |
| `docforge build` | Complete production output + search index into `dist/` (or `--out-dir`), using persistent cache; staged publication and verification. |
| `docforge preview` | Verify and serve existing production output exactly as built. Never rebuilds or adds dev UI/SSE. |
| `docforge check` | Validate config, content, routes, navigation, links and anchors by rendering active pages in memory; writes nothing. |
| `docforge clean` | Remove verified framework-owned output, dev output and known cache entries; refuses unowned/extra/unknown files and unsafe paths. |

Common options: `--config <path>`, `--verbose`, `--quiet`, `--json`.
Build options: `--out-dir <dir>`, `--threads <n>`, `--no-cache`, `--strict`,
`--timings`. Server options: `--host`, `--port` (loopback default; port `0`
chooses a free port). Run `docforge <command> --help` for the canonical list.

Human output is written to **stderr**; `--json` is the only stdout payload and
contains diagnostics, statistics, invalidation reasons and monotonic stage
timings. Exit codes: `0` success (warnings possible), `1` command failure,
`2` CLI usage error. Full contract: [CLI reference](docs/guide/cli.md).

## A taste of the authoring format

````markdown
---
title: Installation
description: Install the CLI and verify the version.
order: 20
sidebar_label: Install
redirect_from:
  - /old-installation/
---

## Requirements

- Linux, macOS or Windows

## Install

```sh
cargo install docforge --locked
```

:::note title="Install locally"
Use `cargo install --path . --locked` from a source checkout.
:::

:::tabs
:::tab title="macOS"
`brew install example`
:::
:::tab title="Linux"
`cargo install example`
:::
:::
````

Routing is deterministic: `docs/guide/setup.md` → `/guide/setup/`, with output
at `dist/guide/setup/index.html`. Frontmatter `slug` overrides the route. A
leading body H1 that supplies/repeats the title is suppressed and other H1s are
demoted, so every page has exactly one generated H1. Unknown frontmatter keys,
unknown directives, malformed attributes, unsafe URLs and route/asset/output
collisions are errors with stable `DFxxxx` codes and source locations.

See the [component catalogue](docs/guide/components.md) for the full directive
grammar, the [Markdown and routing guide](docs/guide/markdown.md), and the
[diagnostics reference](docs/reference/diagnostics.md).

## Configuration at a glance

```toml
[site]
title = "My Project"
description = "Developer documentation for My Project"
url = "https://example.com"        # optional origin only
base_path = "/docs/"               # default "/"
language = "en"
repository = "https://github.com/example/my-project"
edit_url = "https://github.com/example/my-project/edit/main/docs/{path}"

[build]
content_dir = "docs"
public_dir = "public"
out_dir = "dist"
cache_dir = ".docforge"
strict = true

[theme]
accent = "#6366f1"
logo = "/logo.svg"
mode = "system"

[search]
enabled = true

[[nav]]
label = "Getting started"
items = ["index", "getting-started"]

[[nav]]
label = "Guides"
directory = "guide"
```

Every key, default and validation rule is documented in
[Configuration](docs/guide/configuration.md). Unknown keys are errors. Content,
public, output and cache directories are relative to the config file, cannot
overlap, and may not escape the project or use the repository root as output.
Base paths are applied to public URLs only; output always represents the mount
root.

## Architecture

The implementation is intentionally one focused Rust crate rather than a set
of disconnected crates; boundaries are modules with explicit data types:

| Module | Responsibility |
|---|---|
| `config`, `diagnostics`, `slug` | TOML loading and path safety, stable diagnostic codes, deterministic heading/route slugs. |
| `frontmatter`, `directives`, `markdown` | YAML metadata, structural directive grammar, CommonMark/GFM rendering, links, headings, TOC, autolinks, footnotes. |
| `highlight` | Build-time syntect highlighting (extended syntax set via two-face), memoised by content/language/version. |
| `content` | Discovery, `.mdx`/HTML/symlink rejection, route graph, redirects, navigation, output-namespace collision validation. |
| `assets`, `template` | Embedded original theme assets, hashed names, WCAG-checked accent derivation, deterministic page/redirect/404 HTML. |
| `search` | Pagefind native Rust adapter over active page HTML; modular JS/WASM bundle selection. |
| `build` | Incremental classification, persistent state and highlight cache, verification, staged publication, clean safety, check mode. |
| `server` | Loopback-first static preview and dev server: MIME/cache headers, base-path routing, watcher, SSE, diagnostics overlay API. |
| `init`, `cli` | Offline starter embedding, collision-safe scaffolding, command parsing, JSON/human reporting. |

The pipeline follows the design in `SPECS.md`: discover/fingerprint → parse/
metadata/directives → global routes/navigation/link graph → parallel render/
highlight/template → search indexing and validation → verified publication.
The full invalidation model is in
[Incremental builds](docs/guide/incremental-builds.md); material product
decisions and departures are recorded in [DECISIONS.md](DECISIONS.md).

### Search and sidebar at scale

Pagefind indexes only active page articles via `data-pagefind-body`; navigation,
breadcrumbs, footer, raw-code copy sources and drafts are excluded. The runtime
is imported lazily when the dialog first opens. Result rows are real links; an
additional section row deep-links to Pagefind sub-results. Excerpt handling
never uses `innerHTML`: only Pagefind's `<mark>` tags become elements and a
fixed HTML-entity decode is applied exactly once to text nodes.

Very large navigation trees (>400 visible entries) use a focused sidebar:
the branch containing the current page is expanded, while other sections
become links to their first page with a page count. This avoids embedding a
10,000-link sidebar in every page and keeps large builds and search memory
bounded. Normal sites keep the complete collapsible tree. This is documented in
[Configuration](docs/guide/configuration.md#navigation).

## Performance and benchmarks

See [BENCHMARKS.md](BENCHMARKS.md) for methodology, machine/compiler versions,
fixture seed and counts, raw per-trial JSON/CSV, medians/p95/dispersion, peak
RSS, browser results and the competitive analysis against Fumadocs.

Reproduce from the repository root:

```sh
cargo build --release --locked
python3 benchmarks/run.py --sizes 100,1000,10000 \
  --cold-trials 10 --warm-trials 10 --edit-trials 10 --threads 8
```

Fixtures are deterministic (`seed=20261217`): standard workload, average ~2.1
KiB/page, nested groups, ≥2 headings and internal links per page,
representative code fences and directives. The runner records every trial,
including failures; raw data lives under `benchmarks/results/`.

**Do not read this as a blanket "10x faster" claim.** The primary Fumadocs
baseline was built and measured for 100 and 1,000 pages only; its 10,000-page
attempt exhausted disk during export, so no 10,000-page comparison exists.
Performance differentiation is therefore reported as incomplete, and unmet
absolute gates (notably 10,000-page peak RSS and independent HTML-ready
latency) are listed explicitly. See [COMPLETION.md](COMPLETION.md).

## Tests and quality

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Browser suite (builds/previews the self-hosted site first):
cd tests/browser
npm ci
npx playwright install chromium
node run.cjs --docforge ../../target/release/docforge --project ../..
```

The Rust unit suite covers slugging, config/path validation, frontmatter,
directive grammar and nesting, link resolution/rewriting, markdown rendering,
escaping, highlighting, fixtures/Pagefind bundle generation and init
collision safety. Integration tests cover scaffolding, build output, base
paths, incremental equivalence, strict/non-strict validation, clean safety and
preview absence. The browser suite checks search, keyboard flows, themes,
mobile navigation, copy, tabs, no-JS readability, output screenshots and axe
accessibility results on representative pages.

The theme validation evidence and screenshots are kept under `screenshots/`;
the test harness is in `tests/browser/`.

## Self-hosted documentation

The [documentation](docs/index.md) is rendered by this compiler and served from
`dist/` during `docforge preview`. It covers getting started, DocForge Glass and
its design research, all components, Markdown/routing, configuration, CLI,
incremental builds, search, theming, deployment and the diagnostics reference.
`docforge check --strict` validates the docs themselves.

## Security

- Raw HTML is never executed or passed through: HTML blocks/inline HTML are
  escaped and shown as literal text. No MDX, JSX, plugins, templates or shell
  execution exist in the build pipeline.
- Link schemes are allow-listed (`http`, `https`, `mailto`, `tel`; images only
  `http`/`https`). `javascript:`, `data:`, `file:`, protocol-relative URLs and
  control characters are hard errors even in non-strict mode.
- Frontmatter/directive attributes are typed, escaped and validated. Directive
  nesting is bounded; file sizes and asset types are bounded; symlinks are
  rejected; paths are canonicalized and checked for overlap/escapes.
- HTML assets are rejected; SVG is only referenced with `<img>` and never
  inlined. The preview server denies hidden paths/manifest access, never lists
  directories and never serves outside the output root.
- Output is verified (manifest + content hashes) before preview, clean,
  incremental reuse and publication. Non-owned output is never overwritten or
  deleted. `.git`, cache and source files are never served.
- See [SECURITY.md](SECURITY.md) and the deployment guide's tested CSP
  recommendation. Static sites with arbitrary trusted user-added assets have
  the normal same-origin responsibilities of any static site.

No telemetry, remote fetch, shell execution or third-party plugins exist in the
build/runtime. There are no secrets in output or diagnostics.

## Repository layout

```text
src/                  single Rust crate (library + CLI binary)
assets/               original theme CSS, boot/app JS, favicon
design/               theme/renderer interface contract
docs/                 self-hosted product documentation
examples/starter/     scaffold source, embedded by `docforge init`
benchmarks/           deterministic fixtures + runner + baseline + results
tests/                browser suite and integration support
screenshots/          release screenshots (390/768/1440, light/dark)
.github/workflows/    CI, release packaging, Pages deployment
scripts/              packaging/install helpers
```

## Known limitations and next steps

The MVP is functionally complete for the implemented flows, but the following
are not fully complete and are not hidden:

- Cross-platform release builds are configured but only macOS arm64 is locally
  verified. Linux/Windows need CI execution.
- The 10,000-page cold build meets time but exceeds the 1 GiB peak-RSS target on
  the measured macOS runner; the warm HTML-ready latency is not independently
  observable because publication is coherent (HTML + search together).
- The competitive performance gate is incomplete: no 10,000-page Fumadocs
  baseline and no dev-start baseline. See [BENCHMARKS.md](BENCHMARKS.md) and
  [COMPLETION.md](COMPLETION.md).
- Benchmark edit trials are sequential deterministic body edits on one page
  (10 per size), not the 30 randomized trials described by the full protocol.
- Advanced theming (custom CSS/plugin hooks), i18n/versioned docs, Mermaid,
  MDX/JSX, remote sources and interactive OpenAPI are explicit non-goals or
  post-MVP work.
Material departures and rationale: [DECISIONS.md](DECISIONS.md). P0 matrix:
[COMPLETION.md](COMPLETION.md). Full specification:
[SPECS.md](SPECS.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)), or
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option. Third-party dependencies retain their licenses; a generated
summary is in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
