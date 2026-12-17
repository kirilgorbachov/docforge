# MVP completion matrix — docforge 0.1.0

**Assessment date:** 2026-12-17
**Primary evidence host:** Apple M2 Max, 12 cores, 64 GiB, macOS 26.6.2 / Darwin
25.6.0, Rust 1.93.0. This is **not** the Linux reference runner from SPECS §8.

## Bottom line

**Functional MVP:** the complete end-to-end flow works on macOS arm64: scaffold
an empty repository, edit Markdown, run incremental builds, validate, search,
preview, clean and deploy static output. The self-hosted documentation (14
pages) is built by the product itself. All committed Rust tests (49 unit + 5
integration) and all 14 browser checks pass; axe reports 0 WCAG 2.2 AA
violations on the tested pages/search state.

**Release definition of done is not fully satisfied.** Cross-platform release
builds are configured but only macOS arm64 was executed locally. Competitive
performance gates are incomplete, the 10,000-page RSS gate is missed, independent
HTML-ready and browser-runtime/search-latency metrics are unmeasured, and some
protocol items (30 randomized edits, code-heavy/real corpora, secondary
baselines, CPU profiles) are missing. See [BENCHMARKS.md](BENCHMARKS.md) and
"Known gaps" below. Do not read "functional" as "all performance/release gates
passed."

## P0 capability matrix

Legend: **✅ implemented + verified**, **⚠️ implemented, evidence partial**,
**❌ required evidence/behavior missing**.

| ID | Capability | Status | Evidence and limits |
|---|---|---|---|
| M01 | Native CLI: `init`, `dev`, `build`, `preview`, `check`, `clean` | ✅ / ⚠️ dev server | All commands exist; build/check/clean/init/base-path/clean refusal/preview-missing are integration-tested. `dev` was exercised end-to-end (startup, status, incremental edit, SSE overlay, invalid-edit recovery, reload) with Playwright during implementation, and preview is covered by the browser suite. A committed automated watcher/SSE regression test is still missing (gap). |
| M02 | Markdown + GFM, YAML frontmatter, deterministic routing | ✅ | pulldown-cmark parser; YAML typed validation; routing table, case-folded collisions, reserved outputs, links/anchors/redirects. Unit tests cover slugs, frontmatter, routing, links, GFM tables/tasks/strike/autolinks, raw HTML escaping and duplicate routes; integration covers base-path rewrites and redirects. `.mdx` rejected (`DF2005`) with guidance. |
| M03 | DocForge Glass responsive built-in theme, dark/light/system | ✅ | Original bundled CSS/JS: floating glass top rail, sidebar, TOC and search sheet above satin content, home bento, pointer light, concentric shapes, pre-paint theme resolution, responsive 390/768/1440 drawer/compact TOC, no horizontal page scroll, reduced motion/transparency/contrast support, no external assets. 14 screenshots in [`screenshots/`](screenshots). Browser suite + axe: 0 violations on home, DocForge Glass guide, components and search in light/dark; no-JS OS-dark fallback tested. |
| M04 | Navigation, breadcrumbs, TOC, previous/next | ✅ | Auto and explicit nav, directory expansion, sorting, `Other` group, hidden/draft rules, duplicate/unknown errors, redirects, active state, prev/next. Unit + browser checks; large-tree focused sidebar documented and benchmarked. TOC H2–H4, scroll tracking, copyable heading anchors; steps skipped from TOC by design. |
| M05 | Build-time highlighting, copy, callouts, tabs, steps, cards | ✅ | Required 11 languages verified against the syntax set; unknown language falls back to escaped plain text; raw source preserved for copy; syntect token CSS hashed into theme. Callout kinds, tabs (arrow/Home/End keyboard, no-JS readable fallback), semantic steps, cards, task lists, tables, footnotes all rendered; browser tests cover tabs/copy/fallbacks; starter/self docs include every component. |
| M06 | Full-text local search, keyboard dialog | ✅ / ⚠️ budgets | Pagefind 1.6 native Rust indexing + modular runtime bundled; lazy import; Cmd/Ctrl+K, `/`, Escape, arrows, Enter; loading/empty/error+retry; real result + section links; safe DOM excerpts with entity decoding; base-path URLs verified. Browser/axe pass. Lazy payload size/first-search latency and warm ≤100 ms p95 are not measured (gap). |
| M07 | Parallel cold builds, persistent cache, dependency-aware incremental builds | ✅ / ⚠️ protocol | Rayon parsing/rendering, persistent state + highlight cache, content-hash invalidation classes, warm verification, hard-link reuse, Pagefind reindex on active HTML. 10-trial benchmarks; same-size/same-mtime edit integration; clean-vs-incremental equivalence checked manually on a stress sequence and in fixture runs. Formal property-based tests and a committed exhaustive clean-vs-warm test are missing. |
| M08 | Dev server, watching, live updates, diagnostics | ⚠️ | Implemented: loopback default, base path, MIME/cache headers, recursive watcher + debounce, serialized generations, SSE reload after coherent build, diagnostics overlay, last-good preview preserved, recovery, port errors, dev output isolated under `.docforge/dev-site`, structural config restart diagnostic. Manually verified with Playwright including SSE overlay and recovery; no committed automated dev test; HTML-ready/search-ready split not implemented. |
| M09 | Static deployment, base path, assets, SEO, link validation | ✅ | Complete static output, hashed assets, public/content asset copy, base-path link rewriting without double prefix, canonical/OG, sitemap/robots only with `site.url`, redirects, custom 404, `.nojekyll`, manifest, link/anchor validation, strict/non-strict modes, asset collision/reserved checks. Integration base-path test; browser preview. CSP guidance documented; CSP is not injected by the preview server. |
| M10 | Tests, benchmark harness, self-hosted docs, release packaging | ⚠️ / ❌ evidence | 49 unit + 5 integration tests pass; 14 browser checks pass; deterministic fixtures + 10-trial benchmarks + raw JSON/CSV + 100/1k Fumadocs baseline; self-hosted docs build; release script produced a macOS arm64 archive and SHA-256; CI/release/Pages workflows + Dependabot. **Missing:** cross-platform executed builds, 30 randomized edits, additional workloads/corpora, secondary baselines, CPU profiles, browser performance/lazy-search metrics, and a fair 10k baseline. |

## Test evidence run

Commands executed successfully on the evidence host:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
#   unit tests:        49 passed, 0 failed
#   integration tests:  5 passed, 0 failed

./target/release/docforge build --strict          # 14-page self docs
./target/release/docforge check --strict --json   # ok=true, 14 pages, 0 diagnostics, 265 ms
cd tests/browser && node run.cjs                  # 14/14 browser checks; 0 console errors

python3 benchmarks/run.py --sizes 100,1000,10000 \
  --cold-trials 10 --warm-trials 10 --edit-trials 10 --threads 8
# 90 recorded trials, all exit 0

bash scripts/package.sh
shasum -a 256 -c release/docforge-aarch64-apple-darwin.tar.gz.sha256
# archive extracted; binary reports docforge 0.1.0
```

The final self-doc check ran after the last release build: `ok=true`, 14 pages,
14 routes, 1 asset, 0 diagnostics, 265 ms total. `docforge check` is also part
of the Pages workflow.

Browser suite details (from `tests/browser/test-results.json`):

- 14/14 checks passed; 0 browser console/page errors.
- Axe-core 4.10.3, WCAG 2.2 AA tag set:
  - guide/components light: **0** violations;
  - guide/components dark: **0** violations;
  - home light and dark: **0** violations;
  - DocForge Glass guide light and dark: **0** violations;
  - search dialog with results: **0** violations.
- Checked: single H1/active sidebar/component counts, DocForge Glass hero/bento
  and pointer light, glass-only chrome, the design-notes page, tab click +
  ArrowRight, search idle/results/links/section links, Enter navigation/dialog
  close/focus restore, arrow navigation/empty state, theme cycling/persistence,
  mobile drawer focus/Escape/backdrop/no horizontal scroll, 320px home
  containment, no-JS navigation/tabs/dark fallback/copy fallback, reduced
  motion, and screenshots at 390/768/1440 in light/dark.
- Screenshots: `screenshots/guide-components-{390,768,1440}-{light,dark}.png`,
  `screenshots/home-{1440-light,1440-dark,768-light,390-light}.png`,
  `screenshots/docforge-glass-1440-{light,dark}.png`,
  `screenshots/search-dialog-1440-light.png`,
  `screenshots/search-theme-dark-1440.png`.

## Release-gate outcomes

| Gate | Result | Notes |
|---|---|---|
| Functional P0 flows | ✅ on macOS arm64 | See matrix; evidence gaps noted for automated dev and exhaustive incremental property tests. |
| Theme acceptance (snapshots, no flash/horizontal scroll, axe, keyboard) | ✅ | 14 screenshots; browser+axe evidence above; additional checks confirmed pointer light, glass-only chrome, 320px containment, reduced motion and contrast-mode styles. |
| Cross-platform builds | ❌ not verified | Release workflow targets Linux x86_64/arm64, macOS arm64/x86_64, Windows x86_64; only macOS arm64 packaged/tested here. |
| Cold 100 / 1k / 10k time | ✅ provisional (macOS) | 0.312 s / 0.984 s / 9.653 s medians; Linux reference runner not run. |
| Warm no-change 1k | ✅ | 92.15 ms median. |
| Warm body edit 1k HTML-ready | ⚠️ unverified | No independently served HTML-only generation; coherent total median 1.135 s. Render stage 0.6 ms. |
| Warm body edit 1k search-ready | ✅ provisional | Coherent total p95 1.163 s; search stage p95 558 ms. |
| Dev first ready 100 / dev edit 1k | ⚪ unmeasured | Functional dev verified; no benchmark harness. |
| 10k peak RSS ≤1 GiB | ❌ missed | 3.30 GiB median / 3.34 GiB max. |
| Initial JS/CSS budgets | ✅ | JS 6,828 B Brotli; CSS 9,238 B Brotli. |
| Browser LCP/CLS/TBT | ⚪ unmeasured | No throttled Lighthouse/Playwright timing run. |
| Warm local search ≤100 ms p95 | ⚪ unmeasured | Functional search verified. UI debounce is 120 ms; would need tuning/measurement. |
| Competitive minimum gate (3× at 1k and 10k; 2× dev startup at 1k) | ❌ incomplete | Fumadocs baseline single-trial 100/1k only; 10k failed ENOSPC; dev-start N/A. Observed 1k ratio ≈13.3× is provisional, not a formal gate. |

## Known gaps / required follow-up

1. **Cross-platform verification:** run CI/release matrix; fix any platform
   compile or packaging issues; record platform smoke tests. Windows directory
   swap and file-handle limitations need real testing.
2. **10k RSS:** 3.3 GiB is far over budget. Stream/search indexing memory and
   avoid holding all rendered pages/Pagefind structures; then remeasure.
3. **Independent HTML-ready latency:** coherent publication means HTML/search
   become visible together. The 500 ms gate is unverified; either implement a
   safe two-phase generation or explicitly amend the gate in a future spec.
4. **Benchmark protocol completion:** 30 randomized edit trials, code-heavy and
   real-world corpora, Linux reference runner, dev-start/dev-edit timings,
   browser/LCP/CLS/TBT/search latency/lazy payload, Fumadocs 10k + dev startup,
   Rspress/Zola/mdBook, CPU profiles and confidence intervals. Raw evidence is
   incomplete; no marketing claims should be made until these exist.
5. **Automated dev-server regression test:** add watcher/SSE/invalid-edit tests
   to the committed suite; current dev verification was manual Playwright.
6. **Property-based tests / exhaustive incremental equivalence:** add
   proptest-style coverage for route normalization and cache invalidation, and
   automated clean-vs-warm comparisons for rename/delete/theme/asset sequences.
7. **Release packaging:** local archive is macOS arm64 only; release workflow
   archives need CI run. Dependency notices should be regenerated and license
   files bundled at release time.
8. **Theme:** custom CSS configuration is not implemented (tokens exposed); no
   i18n/versioned docs, Mermaid, MDX or advanced theming (explicit non-goals or
   post-MVP).
9. **Deployment workflow:** GitHub Pages is enabled for this repository and
   `.github/workflows/pages.yml` builds the self-hosted docs from source on
   every push to `main`: [kirilgorbachov.github.io/docforge](https://kirilgorbachov.github.io/docforge/).

## Material decisions

See [DECISIONS.md](DECISIONS.md). The most consequential are: single-crate
module architecture; strict default with dev soft-warning behavior; escaped
literal raw HTML; dev output separate from `dist/`; conservative invalidation
classes; coherent HTML+search publication; Pagefind directory indexing and
fragment bundling; focused sidebar above 400 entries; verified manifest +
staged backup swap; honest partial benchmark reporting.

## Handoff commands

```sh
# Build / run self docs
cargo build --release --locked
./target/release/docforge check --strict
./target/release/docforge build --strict
./target/release/docforge preview

# Package current host
bash scripts/package.sh
shasum -a 256 -c release/docforge-aarch64-apple-darwin.tar.gz.sha256

# Tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
(cd tests/browser && npm ci && npx --yes playwright@1.57.0 install --with-deps chromium && node run.cjs)

# Benchmarks
python3 benchmarks/run.py --sizes 100,1000,10000 --cold-trials 10 --warm-trials 10 --edit-trials 10 --threads 8
```
