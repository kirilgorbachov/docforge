# SPECS.md — Rust-native documentation framework

**Version:** 0.1.0 MVP  
**Status:** Implementation specification  
**Working name:** `docforge` (temporary; check name availability before publishing)  
**Product type:** Open-source, self-hosted documentation framework and compiler

## 1. Mission

Build a modern documentation framework comparable in authoring experience and visual quality to Fumadocs, but architected from the ground up for exceptional performance using Rust.

The product transforms Markdown stored inside a software repository into a beautiful, responsive, searchable, production-ready documentation website. The user should need nothing more than a native executable, their documentation files, and an optional configuration file.

The central product promise is **premium documentation without a JavaScript build stack**. Performance is a measurable product requirement, not a marketing assumption based on implementation language.

The MVP must be useful for real projects, not merely a Markdown parser, benchmark demo, theme, or proof of concept.

### 1.1 Product principles

- **Rust-native:** the CLI, compiler, indexing orchestration, incremental build engine and development server are Rust. No Node.js, npm, React, Next.js or Python runtime is required to build or serve documentation.
- **Beautiful by default:** the bundled theme should feel like a modern developer product, with no custom CSS required.
- **Static-first:** emit complete, accessible HTML that works on ordinary static hosting; never require an application server in production.
- **Minimal browser runtime:** use CSS and native HTML wherever possible, small progressive-enhancement JavaScript where needed, and optionally Rust/WASM for search through a proven dependency. Do not ship a general-purpose UI runtime or hydrate the whole document.
- **Instant feedback:** incremental compilation and live preview should make edits feel immediate.
- **Docs as code:** repository files are the source of truth. No proprietary database, CMS, paid service, or external API is required.
- **Secure, deterministic, portable:** safe rendering, reliable invalidation, explicit dependencies and reproducible builds.

### 1.2 Competitive positioning

Fumadocs is the UX and authoring benchmark, not a codebase to port. Its content and UI architecture supports Markdown/MDX, search, navigation and static exports. Other relevant performance baselines are Rspress (Rust-assisted frontend tooling), Zola (Rust SSG) and mdBook (Rust documentation generator). The project must demonstrate measurable advantage over an appropriate baseline, not claim novelty merely because Rust is used.

## 2. Scope

### 2.1 Required MVP capabilities

| ID | Capability | Priority |
|---|---|---|
| M01 | Native CLI: init, dev, build, preview, check, clean | P0 |
| M02 | Markdown + GFM, YAML frontmatter, deterministic routing | P0 |
| M03 | Beautiful built-in responsive theme, dark/light/system modes | P0 |
| M04 | Automatic and configurable hierarchical navigation, breadcrumbs, TOC, previous/next | P0 |
| M05 | Build-time code highlighting, copy buttons, callouts, tabs, steps, cards | P0 |
| M06 | Full-text local search with keyboard-driven search dialog | P0 |
| M07 | Parallel cold builds, persistent cache, dependency-aware incremental builds | P0 |
| M08 | Local development server, file watching, live updates, diagnostics | P0 |
| M09 | Static deployment, base-path support, assets, SEO, link validation | P0 |
| M10 | Tests, benchmark harness, self-hosted product documentation, release packaging | P0 |

P0 means required for MVP completion. Optimize in this order: correctness, complete product UX, measured performance, further optimization.

### 2.2 Explicit non-goals

No hosted SaaS, authentication, user database, CMS, GitHub OAuth, AI assistant, automatic source-code documentation generation, arbitrary MDX/JSX execution, arbitrary plugin execution, React compatibility, i18n or versioned documentation management, OpenAPI interactive playground, visual editor, or full production SSR. Do not implement a general-purpose web framework or Markdown parser from scratch. Mermaid, custom executable components, remote sources, and advanced theming may be considered after MVP acceptance.

## 3. User experience and CLI

### 3.1 First run

A new user downloads a platform-specific executable or installs with Cargo. Within one minute of installation, they must be able to open a functional local documentation site.

```sh
docforge init my-docs
cd my-docs
docforge dev
# http://127.0.0.1:3000

docforge build
# dist/ is deployable on static hosting
```

For an existing repository, users may create `docforge.toml` manually and run `docforge dev`. `init .` may scaffold an existing directory but must never overwrite user files without explicit consent; default to refusing collisions and listing them.

### 3.2 Commands

| Command | Contract |
|---|---|
| `init [path]` | Create minimal starter with examples of every supported component. No network calls. |
| `dev` | Initial build, serve local site, watch inputs, rebuild affected pages, notify browser. |
| `build` | Generate complete, production-ready output and search index; retain reusable cache. |
| `preview` | Serve existing production output exactly as built; never rebuild silently. |
| `check` | Validate config, content, routes, navigation, local links and anchors without publishing. |
| `clean` | Remove only verified framework-owned output and cache; refuse unsafe paths. |

Common options: `--config <path>`, `--verbose`, `--quiet`, `--json` diagnostics. Build options: `--out-dir`, `--threads <n>`, `--no-cache`, `--strict`, `--timings`. Server options: `--host`, `--port`; default to loopback. `--help` and `--version` required. CLI errors return nonzero codes with actionable source paths, line/column where available and stable diagnostic codes. Normal human-readable output goes to stderr where stdout is reserved for machine-readable output. A failed build never reports success.

### 3.3 Repository structure

```text
my-project/
├── docforge.toml
├── README.md
├── docs/
│   ├── index.md
│   ├── getting-started.md
│   ├── installation.md
│   ├── guide/
│   │   ├── index.md
│   │   └── configuration.md
│   ├── api/
│   │   ├── index.md
│   │   └── authentication.md
│   └── images/
│       └── architecture.svg
├── public/
│   └── logo.svg
├── .docforge/       # cache; gitignored
└── dist/            # generated output; gitignored
```

## 4. Configuration and content contract

### 4.1 Configuration

TOML is the sole MVP configuration format. All paths are relative to the configuration file's directory. Unknown keys are errors, to prevent silent typos. Document all defaults.

```toml
[site]
title = "My Project"
description = "Developer documentation for My Project"
url = "https://example.com" # optional site origin, no path
base_path = "/docs/"        # default "/"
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
logo = "/logo.svg"         # site-relative asset, base path applied
mode = "system"

[search]
enabled = true

[[nav]]
label = "Getting started"
items = ["index", "getting-started", "installation"]

[[nav]]
label = "Guides"
directory = "guide"

[[nav]]
label = "API reference"
directory = "api"
```

`site.title` defaults to the project directory name; other optional config defaults permit running against a plain `docs/` folder without a config. Validate title, URLs, accent color, base path and directory relationships. Disallow overlapping input/output/cache directories, repository roots as output, unsafe paths and collisions with reserved generated files.

### 4.2 Documents

````markdown
---
title: Installation
description: Install and configure My Project.
order: 20
sidebar_label: Install
slug: /setup/installation/
draft: false
---

Install the CLI to get started.

## Requirements

- Linux, macOS or Windows

## Installation

```sh
cargo install my-project
```
````

Supported frontmatter: `title`, `description`, `order` (integer), `sidebar_label`, `slug` (optional unique site-relative route), `draft`, `hidden` (navigation only, remains searchable), and `redirect_from` (list of old site-relative routes). Missing title falls back to first H1, otherwise humanized filename. Render exactly one generated document title/H1; suppress a duplicate leading H1 if it supplies or repeats the title. Drafts are excluded from production, and visible with a banner in dev. Links to drafts fail production validation if otherwise unresolved. Document metadata errors are fatal with file location.

CommonMark plus GFM tables, task lists, strikethrough, autolinks and fenced code blocks. Support footnotes as a documented extension. Unknown Markdown constructs follow the parser's documented semantics; do not silently execute embedded HTML or JavaScript. `.md` is the supported extension; `.mdx` is not executed or claimed as compatible. Detect unsupported `.mdx` in content and provide migration guidance.

### 4.3 Routing and navigation

- `docs/index.md` → `/`; `docs/guide/index.md` → `/guide/`; `docs/guide/setup.md` → `/guide/setup/`, prefixed by configured base path in public URLs only.
- Output directory represents the site mount root: `/docs/guide/` maps to `dist/guide/index.html` when base path is `/docs/`.
- Define a deterministic URL-safe slug algorithm, percent encode where needed; reject ambiguous, traversal, case-folding and duplicate route/asset collisions before writing. Reserve `/assets/`, `/pagefind/`, `/404.html` and internal dev paths.
- Rewrite relative Markdown links and image URLs using the originating document path; resolve links to renamed routes and validate fragments. Preserve queries/fragments and external URLs. Support root-relative internal URLs with base-path handling; do not double prefix.
- Generate stable heading IDs, disambiguating duplicates predictably. TOC includes H2–H4 by default.
- With no `nav`, derive nested folders and pages; sort by `order`, then title, then normalized path. With explicit groups, preserve declared order; directory entries recursively expand; append unassigned visible pages deterministically in an `Other` group. Unknown and duplicate explicit entries are errors.
- Breadcrumbs, active sidebar state and previous/next derive from the same navigation model. Hidden pages are reachable by direct link but omitted from navigation. Generate static redirect pages with safe internal targets, canonical link and fallback link; reject redirect cycles and collisions.

## 5. Built-in components

Use a documented, declarative Markdown extension, not a Turing-complete templating language. Parse directives structurally, recognize only outside fenced/inline code and support nested Markdown with bounded depth. Attribute values must be typed, escaped and validated. Unknown directives and malformed structure produce diagnostics.

```markdown
:::note title="Important"
This configuration is required.
:::

:::tabs
:::tab title="macOS"
`brew install example`
:::
:::tab title="Linux"
`cargo install example`
:::
:::

:::steps
### Install
Install the CLI.
### Configure
Create the configuration file.
:::

:::cards
:::card title="Quick start" href="./getting-started.md"
Start using the framework.
:::
:::
```

Support `note`, `tip`, `warning`, `danger`, `tabs`/`tab`, `steps`, `cards`/`card`. Specify a full grammar including indentation, nested closing rules (close most recent open directive), quoted attributes and literal escaping. Disallow arbitrary attributes and event handlers. Implement accessible tab controls with keyboard navigation and a readable no-JS fallback. Steps render semantic ordered lists, cards render ordinary links. Build-time highlighting supports common languages (Rust, TypeScript, JavaScript, Python, Bash, JSON, TOML, YAML, HTML, CSS, SQL); unknown languages safely render as plain text. Preserve source text for copy buttons. No browser-side highlighter.

## 6. Default theme

The theme is a first-class deliverable. Use an original visual design inspired by the quality and usability of Fumadocs; do not copy branding or proprietary assets. Bundle all CSS, icons and minimal scripts in the executable. No external fonts or CDN dependencies by default.

Desktop layout:

```text
┌───────────────────────────────────────────────────────────────┐
│ Logo / Project         Search documentation…   GitHub  Theme │
├────────────────┬───────────────────────────┬──────────────────┤
│ Getting started│ Getting started > Setup   │ On this page     │
│  Overview      │                           │  Requirements    │
│  Installation  │ Installation              │  Installation    │
│                │ Description               │  Next steps      │
│ Guides         │                           │                  │
│  Configuration │ ## Requirements           │                  │
│                │                           │                  │
│ API reference  │ [syntax-highlighted code] │                  │
│                │                           │                  │
│                │ Previous          Next →  │                  │
└────────────────┴───────────────────────────┴──────────────────┘
```

- Desktop: sticky top bar, independently scrollable/collapsible sidebar, comfortable content width (~760px), sticky right TOC; adapt between ~768px and ~1200px; mobile has a navigation drawer and compact TOC.
- Typography: system sans-serif body, monospace code, clear hierarchy, readable line lengths, restrained borders and accent colors, consistent spacing.
- Dark/light/system preference, persisted locally without flashing the wrong theme; accessible focus and contrast in both modes. Use CSS variables for customization.
- Search button opens a command-palette style dialog (`Cmd/Ctrl+K`, Escape, arrows, Enter). Results show title, breadcrumb/section where available, highlighted excerpt and link. Handle loading, empty and failure states.
- TOC scroll tracking, heading anchor copy, code copy, sidebar expand/collapse, active route, external GitHub link and optional edit link.
- Content, links, sidebar navigation, code blocks and all component text remain usable with JavaScript disabled. Search and copy controls may degrade with a clear fallback. Respect reduced motion. Semantic landmarks, skip link, focus management and WCAG 2.2 AA contrast/accessibility targets.
- Normal HTML navigation is the baseline. Optional native cross-document view transitions or bounded same-origin prefetch may be added after measurement, never at the expense of correctness, network usage or accessibility. No custom SPA router is required for MVP.

Acceptance: Playwright snapshots at 390px, 768px and 1440px in both themes; no unintended horizontal scroll (code/tables may scroll locally), broken layout or visible theme flash. Automated accessibility checks must report no serious/critical violations on representative pages; manually verify keyboard flows. Keep screenshots in the release evidence.

## 7. Technical architecture

### 7.1 Build pipeline

```text
Repository files + TOML
        │
        ▼
Discovery / fingerprinting ─────► Persistent cache
        │                               ▲
        ▼                               │
Parallel parse + metadata + directives  │
        │                               │
        ▼                               │
Global route / navigation / link graph ─┘
        │
        ▼
Parallel render + highlight + template assembly
        │
        ▼
Assets + search indexing + validation
        │
        ▼
Publish complete artifact / preview generation
        │
        ├── dist/ (static host)
        └── Rust dev server (watch + SSE)
```

Suggested workspace (consolidate crates if boundaries add complexity):

```text
crates/
  cli/       # CLI, scaffold, diagnostics
  core/      # config, discovery, routes, metadata, graph
  markdown/  # parser, directive AST, heading/link extraction
  render/    # HTML generation, templates, syntax highlighting
  build/     # scheduler, persistent cache, output manifest
  search/    # search indexing adapter
  server/    # preview, file watch, SSE
assets/      # original theme CSS, icons, minimal JS, templates
examples/
benchmarks/  # fixtures, adapters, runner, results schema
tests/       # integration/E2E fixtures
```

Use stable Rust, a pinned toolchain and committed `Cargo.lock`. Native implementation preferences (not immutable requirements): `clap`, `serde`, `toml`, maintained YAML parser, `pulldown-cmark` (event stream; consider `comrak` if AST simplifies correctness), `rayon`, `blake3`, `syntect` or another measured native highlighter, `ammonia` if sanitizing HTML, `axum`/`tokio`, `notify`, `tracing`, and a maintained Pagefind Rust indexing interface. Verify dependency licenses, maintained status, target compatibility and API before adopting. Prefer safe Rust; no project-owned unsafe code unless justified by measurement and reviewed. Do not introduce bespoke parsers, search engines or template compilers solely to claim Rust purity.

### 7.2 Compiler and incremental graph

The build system must expose explicit, testable stages. Immutable per-document intermediate records contain normalized source ID, input fingerprint, metadata, headings, link dependencies, renderable representation and searchable text. Global indexes resolve routes, anchors, navigation and reverse link dependencies. Shared theme/config inputs have separate fingerprints. Track highlighter/theme/parser/index versions and settings in cache keys.

- Use bounded parallelism for reading, hashing, parsing, highlighting and page rendering. Avoid one task per file with unbounded memory. Load highlighter resources once and share immutable state; use per-thread state when required.
- Use content hashes for correctness, not modification time alone. Reuse unchanged intermediate artifacts and rendered fragments; memoize highlighted blocks by content, language and theme settings. Cache schema version changes cause safe misses.
- Cache may be file-based initially. No database server. Corrupt/incomplete cache entries are discarded with diagnostics and rebuilt. Cache writes are atomic per record; isolate concurrent builds or lock cache ownership.
- Body-only edit with unchanged headings, routes and navigation metadata: rebuild changed page body and output page, refresh search; do not rerender unrelated pages.
- Heading/slug/title/order changes: update derived metadata and invalidate only affected dependents where possible. If a global sidebar or breadcrumb changes, rebuilding all pages that embed it is valid; reuse parsed/highlighted bodies. Rename/delete removes stale output, aliases and search records, validates affected links.
- Configuration/theme changes invalidate the appropriate stages; broad invalidation is acceptable when necessary for correctness.
- Do not claim O(1) end-to-end rebuilds when global metadata, search indexing or file discovery requires broader work. Report stage timings, cache hits, parsed pages, rendered pages, files written and invalidation reason.
- Verify incremental output equals clean output for every tested edit sequence, including search semantics, deleted routes and assets. Deterministic traversal and sorting; no timestamps, absolute paths or random IDs in production files. For third-party search artifacts verify byte reproducibility, or document and isolate any unavoidable nondeterminism and test equivalent results.

### 7.3 Output and publishing

Every route emits complete HTML, metadata, title, description, canonical URL (if configured), CSS/JS assets with content-hashed filenames, sitemap and robots metadata when site URL is configured, and custom 404 page. Use relative or base-path-aware URLs consistently. Copy referenced local assets and public files safely; preserve relative asset mapping, and reject reserved output collisions. Use ordinary static HTML, no SPA fallback requirement. Include redirects and sitemap entries only for canonical non-draft pages as appropriate. Do not use absolute filesystem paths in output.

Generate into staged files or a generation directory; validate before switching active dev generation. Production builds must preserve last successful published files if validation/render/index fails; write to staging first, then replace output with recoverable rename/rollback (document platform limitations; do not promise atomic replacement of nonempty directories on all OSes). Avoid copying every unchanged output on warm builds where a safe strategy permits; use content-addressed artifacts or verified reuse. Measure actual publication overhead. Track output manifest and prune removed files. Refuse unsafe output paths or unrelated files unless explicit safe ownership is established. Preview server never exposes cache, source files, config, `.git` or secrets.

### 7.4 Search

Prefer Pagefind's Rust indexing interface and browser search runtime, bundled as part of the executable/deployable artifact. Validate embedded integration on all release targets. No separate user-installed Node.js or search service. Index main content and headings, excluding navigation, footer and drafts (dev may index visible drafts with their banner). Support title and body search, section links, excerpts and keyboard interaction; load index lazily, never on initial page load. Test representative technical terms (e.g. `async`, `HTTP 401`, `cargo install`) and document tokenizer limitations.

For MVP, full search reindex after a changed production build is permitted, but counted in build latency. Dev may rebuild search in a separate cancellable generation, debounced after edits; mark search as updating and never serve a mixed index generation. Benchmarks report HTML-ready latency and search-ready latency separately. If full indexing dominates the performance budget, profile before considering a Rust-built incremental index; do not silently omit search or benchmark it disabled for one framework only.

### 7.5 Development server

- Default `127.0.0.1:3000`; bind publicly only on explicit request. Serve static generated content with correct MIME types and base-path semantics; serve useful 404s; no directory listing.
- Watch source, config and public assets, ignore output/cache and temporary files, debounce editor save bursts (~50 ms default), handle rename/delete and watcher errors. Serialize generations, coalesce queued changes and recover without restart.
- Server-sent events notify clients only after a coherent HTML generation is ready. Reload page or replace affected fragment with a small script, preserving scroll where possible. No full JS development bundle.
- Invalid edits preserve last good preview, show concise browser diagnostics and print source-linked terminal errors; clearing error restores preview. Search status must reflect the current index generation.
- `preview` serves production output without dev overlay/SSE. Graceful shutdown and port-conflict diagnostics.

## 8. Performance — release gates

These are **unverified engineering targets**, not achieved results. Establish benchmarks in the first implementation phase. Never advertise a multiplier without reproducible results. Performance targets are measured on a reference machine: Linux x86_64, 8 physical CPU cores available to the process, 32 GiB RAM, local NVMe SSD, release build, idle system. Record exact CPU, OS, compiler and tool versions. Other machines (including macOS arm64) report separate measurements.

### 8.1 Workloads and absolute targets

Deterministic fixture generator: 100, 1,000 and 10,000 pages, average ~2 KiB Markdown/page, nested nav groups, at least two headings and internal links/page, representative code fences and directives; include realistic code-heavy variant and a real redistributable documentation corpus. Make fixture seed, total bytes, page/heading/code counts public. The standard fixture is the release-gate workload; report others without hiding slow cases.

| Metric | MVP target | Measurement |
|---|---:|---|
| Cold production build, 100 pages | ≤ 1 s | All output + search index; median |
| Cold production build, 1,000 pages | ≤ 5 s | All output + search index; median |
| Cold production build, 10,000 pages | ≤ 30 s | All output + search index; median |
| Warm no-change build, 1,000 pages | ≤ 250 ms | Full verification + cache; median |
| Warm body-only edit, 1,000 pages | ≤ 500 ms HTML-ready; ≤ 3 s search-ready | p95, production build with cache |
| Dev first ready, 100 pages | ≤ 1 s | Process start to successful HTTP page |
| Dev body edit, 1,000 pages | ≤ 150 ms HTML-ready; ≤ 2 s search-ready | p95, edit to browser update / fresh index |
| Peak RSS, 10,000-page build | ≤ 1 GiB | Whole process tree, cold build |
| Initial framework-owned JS | ≤ 20 KiB Brotli | Excludes lazy search, includes theme/boot code |
| Initial framework-owned CSS | ≤ 30 KiB Brotli | All CSS needed for representative page |
| Browser runtime | LCP ≤ 1.5 s, CLS ≤ 0.05, TBT ≤ 100 ms | Mobile profile, fixed test network; median of 5+ runs |
| Warm local search, 1,000 pages | ≤ 100 ms | p95, query to displayed results; index initialized |

Cold means empty framework cache and absent generated output with installed dependencies and OS page cache in normal warmed state; report separately if testing physical cold disk. Warm means valid cache/output from a previous complete build. No-change warm build must verify inputs and artifacts; not simply skip execution. Measure body-only edits without heading/nav changes and separately report metadata, rename/delete, global theme and asset edits. Lazy search payload and first-search latency must also be reported (not hidden by the initial JS budget).

### 8.2 Competitive benchmark and marketing gate

Primary baseline: current stable Fumadocs + Next.js static export, using official documented setup and a pinned lockfile. Secondary: Rspress and Zola (prefer comparable documentation theme), and mdBook where reasonable. Record versions, configurations and feature gaps. Do not compare development builds against production builds or omit search/indexing/highlighting selectively.

**Stretch goal: 10x faster cold builds than Fumadocs for 1,000 and 10,000 pages.** Minimum performance differentiation gate: at least 3x faster median cold production build at both sizes in feature-equivalent primary comparisons, plus at least 2x faster median cold dev startup at 1,000 pages. Report warm incremental performance where comparable; do not invent a direct equivalent when a baseline cannot perform that operation. If no fair comparison exists for a metric, mark it N/A and explain. If minimum gate fails, deliver honest results and mark performance differentiation incomplete rather than declaring success.

Benchmark protocol:

- Use identical semantic content, route count, code languages, enabled features and comparable search quality. For common-feature benchmark map equivalent directives or remove them from all frameworks. Run an additional full-product fixture per framework with differences explicitly reported. Where appropriate, use a common Pagefind indexing configuration across tools for a compiler-specific comparison; also measure each framework's recommended full production pipeline separately. Count all indexing and static export work in full-product times.
- Pin toolchain versions, use release native binary, exclude one-time dependency installation and Rust compilation from normal build timings, but publish installation sizes and setup times separately. Disable network access after dependency installation where feasible. Same CPU limits, storage, machine, environment and cache policy for all tools. Report process-tree RSS and disk output including search.
- Run ≥ 10 cold and no-change trials per primary size and ≥ 30 randomized edit trials for p95 incremental metrics. Interleave baseline runs, record raw samples, median, p95, peak RSS and phase timings. Use monotonic clocks, not shell output estimates. Report confidence intervals or dispersion, and all failed runs. Never drop outliers silently.
- Browser benchmark: same Chromium version, fixed viewport/device and network/CPU throttling, same content and assets, local HTTP static server for all outputs, cold browser contexts. Measure LCP, CLS, TBT, navigation, search latency and transferred bytes. Use Lighthouse/Playwright or equivalent; document exact settings. Node is allowed in benchmark/test tooling, never the product build/runtime.
- Produce `BENCHMARKS.md`, machine-readable JSON/CSV raw results, scripts, reproducible commands and CPU profiles for bottlenecks. Include fair comparisons, limitations and date. Do not publish 10x claim unless demonstrated on labeled workloads.

## 9. Security, reliability and correctness

Treat documentation and config as untrusted input. Default raw HTML to escaped or safely stripped; permit only explicitly supported safe Markdown constructs. Sanitize generated untrusted HTML if needed, escape text/attributes and validate URL schemes (e.g. HTTP(S), mailto where appropriate, local links; reject javascript/data in links and unsafe embedded content). Avoid DOM `innerHTML` for unsanitized search data. No arbitrary scripts, remote fetches, shell execution, executable templates or third-party plugins during build. Assets are user-supplied; document SVG/HTML asset trust boundaries, do not inline unsanitized SVG, and reject active HTML assets by default. Provide a deployable CSP recommendation compatible with the theme and search; no remote scripts required.

Normalize paths, prevent symlink escapes, traversal, output collisions, cache poisoning across incompatible versions, dev-server unauthorized filesystem access, and unbounded directive nesting. Validate UTF-8; bound file sizes, nesting and task queues with clear errors. Default to no telemetry. No secrets in generated output or logs. Test malicious Markdown, URL/path encodings, symlinks, malformed config, cache corruption, interrupted writes and repeated rebuilds. Explicitly document that a static site hosted with arbitrary trusted user-added assets has the same-origin security responsibilities of any static site.

## 10. Tests and quality gates

| Layer | Minimum coverage |
|---|---|
| Unit | Slugs, config, frontmatter, directive parser, links, dependency fingerprints, output mapping, escaping |
| Parser | CommonMark/GFM representative conformance, nested directives, malformed input, fenced literal cases |
| Integration | Build complete fixture, base-path hosting, static links/anchors, redirects, asset collisions, no Node required |
| Incremental | Clean-vs-warm equivalence after edits, rename/delete, nav changes, asset changes, same-size same-mtime edits, corrupt cache |
| Server | Watcher, SSE, current generations, invalid-edit recovery, port collision, static preview, path attacks |
| Browser | Search, keyboard, themes, mobile navigation, TOC, copy, tabs, no-JS readability, deep links, accessibility |
| Performance | Automated benchmark runner, stage timing, reference thresholds, raw results |
| Release | Build and smoke-test executables for Linux x86_64/arm64, macOS arm64 and Windows x86_64 (document additional supported targets) |

Include property-based tests for route normalization and dependency invalidation, golden HTML snapshots and security regression fixtures. CI must run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, integration fixtures and browser tests. Use Cargo audit or equivalent dependency checks; record third-party licenses and any justified exceptions. Run benchmarks on a dedicated or controlled runner, not noisy shared CI as a hard absolute timing gate. Release artifacts include checksums and installation instructions. No fake tests, placeholder screens or TODO implementations in required flows.

## 11. Implementation sequence

1. **Foundation and baseline:** workspace, license (proposed MIT OR Apache-2.0), CLI scaffold, fixture generator, Fumadocs baseline setup, measurement harness and initial design tokens. Validate native search integration feasibility early.
2. **Compiler:** config, discovery, Markdown parsing, metadata, directives, route/link graph, deterministic HTML, safe assets, build/check commands and correctness fixtures.
3. **Product UI:** complete original theme, navigation, TOC, components, search dialog and static index, mobile layouts, keyboard and accessibility. Render the project's own documentation with the product itself.
4. **Incremental engine and dev UX:** persistent cache, explicit dependencies, invalidation tests, parallelism, file watch, SSE, coherent generations, preview and diagnostics.
5. **Optimization:** profile end-to-end builds, optimize measured bottlenecks, validate equivalent outputs after changes, browser budgets and comparative benchmarks.
6. **Release:** cross-platform packaging, CI, security tests, screenshots, example repo, deployment workflows (GitHub Pages and generic static hosting), README, own documentation and benchmark report.

## 12. Deliverables and definition of done

The repository must contain working production-quality MVP source, `README.md`, `SPECS.md`, `Cargo.lock`, pinned toolchain, licenses, CI, sample project, self-hosted documentation content, test fixtures, release configuration, benchmark scripts and `BENCHMARKS.md` with actual results. Include a GitHub Actions example that installs the released executable, runs `docforge build`, and deploys `dist/` without a Node build step.

The MVP is functionally complete only when an empty repository can be scaffolded, edited, built, searched, previewed, and deployed end-to-end; a real multi-page repository works without modifying source code; all P0 capabilities and correctness/security tests pass; the default UI meets theme acceptance criteria; and cross-platform builds are tested with any unsupported target clearly identified. The performance proposition is complete only when the absolute and competitive release gates are measured and met. If not, report each unmet gate as such, with profiles and the next optimization candidates. Do not conflate functional completion with performance success.

## 13. Instructions for the implementing coding agent

Develop the full MVP from scratch. Treat this specification as the source of truth. Make reasonable engineering decisions independently and document material departures in `DECISIONS.md`. Maintain a concise task checklist and update it from test evidence. Implement vertical slices that are usable, tested and benchmarkable; do not leave the product as a collection of unconnected crates. Prefer existing well-tested Rust libraries over unnecessary reinvention. When a requirement conflicts with measured performance, preserve correctness, record the conflict, and optimize or propose a transparent scope change. Do not weaken tests or manipulate benchmark workloads to meet a target. Final handoff must include commands to install, run, build, test and reproduce benchmarks; screenshots; results; known limitations; and a clear P0 completion matrix. Do not claim work is complete if required features or evidence are missing.

## 14. Reference projects and libraries

Reference these for documented behavior and fair benchmarking, not as permission to copy code or assets without checking licenses.

- Fumadocs: https://www.fumadocs.dev/docs/next ; https://www.fumadocs.dev/docs/mdx
- Fumadocs repository: https://github.com/fuma-nama/fumadocs
- Rspress: https://rspress.rs/guide/start/introduction
- Zola: https://www.getzola.org/documentation/getting-started/overview/
- mdBook: https://rust-lang.github.io/mdBook/
- Pagefind: https://pagefind.app/docs/ ; https://github.com/CloudCannon/pagefind
- pulldown-cmark: https://github.com/pulldown-cmark/pulldown-cmark
- Comrak: https://comrak.ee/
- Axum: https://github.com/tokio-rs/axum
