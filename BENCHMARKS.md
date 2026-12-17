# docforge benchmarks — 0.1.0

**Measured:** 2026-12-17 (Europe/Helsinki)
**Runner:** Apple M2 Max, 12 physical/logical cores visible, 64 GiB RAM, macOS
26.6.2 (Darwin 25.6.0), local SSD. **Not the Linux x86_64 reference runner**
described in `SPECS.md`; every number below is a separate macOS arm64
measurement, not a Linux release-gate result.
**Toolchain:** rustc/cargo 1.93.0; docforge 0.1.0 release binary (the measured
build; the final packaged macOS binary is 13,699,184 B — the suite ran before
final theme/ARIA and clean/init maintenance, which did not change build-pipeline
logic); Python 3.10.9; benchmark runner passes `--threads 8`; Node 24.22.3 for
the Fumadocs baseline.

This report distinguishes **measured results**, **provisional comparisons** and
**unmet/unverified gates**. It does not claim 10× speedups as release results:
the primary baseline is incomplete at 10,000 pages and was run once at each
size, while docforge numbers are 10-trial medians.

## 1. Workload and fixtures

Fixture generator: [`benchmarks/fixtures.py`](benchmarks/fixtures.py). Seed
`20261217`. Standard workload, nested groups, CommonMark/GFM, internal links and
anchors, representative code fences across 11 languages, and representative
directives. The generator writes pages deterministically and records counts and
a SHA-256 digest of page contents. The complete byte-level fixture manifests are
in [`benchmarks/results/fixture-standard-*.json`](benchmarks/results).

| Pages | Groups (pages/group) | Markdown bytes | Mean B/page | Headings (h2/h3/h4) | Internal link occurrences | Code fences | Directives | Page-content SHA-256 (prefix) |
|---:|---|---:|---:|---|---:|---:|---:|---|
| 100 | 10 (9–10) | 212,042 | 2,120.42 | 399 / 217 / 11 | 602 | 297 | 35 | `9d036140df16…` |
| 1,000 | 20 (49–50) | 2,143,243 | 2,143.24 | 3,999 / 2,197 / 111 | 6,172 | 2,997 | 366 | `84494a08d296…` |
| 10,000 | 100 (99–100) | 21,466,248 | 2,146.62 | 39,999 / 21,997 / 1,111 | 61,892 | 29,997 | 3,694 | `590e9d6f4182…` |

Code fences rotate through Rust, TypeScript, JavaScript, Python, Bash, JSON,
TOML, YAML, HTML, CSS and SQL. Each page has ≥2 headings and ≥2 internal links
(heading anchors, group overview, next/previous page). A subset carries notes,
tabs, steps and cards. A code-heavy variant and a real redistributable corpus
are specified in `SPECS.md`; they are **not measured here** and remain work.

## 2. Protocol

- Every cold trial removes `dist/` and `.docforge/` before building. Warm no-change
  trials start from the previous successful generation and run
  `docforge --json build --timings`; every manifest entry and content hash is
  verified on each warm build.
- Body-edit trials append one unique plain-paragraph marker to a deterministic
  non-index page (no heading, route, title, ordering or metadata change), then
  rebuild. The same page is edited sequentially; trials are not randomized
  across pages. 10 edit trials per size were run, **not** the ≥30 randomized
  trials in the full protocol.
- Wall time is `perf_counter` around the complete process invocation, including
  startup, locking, cache verification, build, search indexing, staged
  publication and JSON output. Internal stage times come from monotonic
  `Instant` measurements in the JSON report.
- Peak RSS is macOS `/usr/bin/time -l` “maximum resident set size”, i.e. the
  docforge process, not a summed process tree. There is no separate child
  process for compilation/indexing.
- 10 cold + 10 warm + 10 edit trials per size = 30 recorded trials per size, 90
  total. All trials exited 0. Raw samples are in
  [`benchmarks/results/docforge-standard-*.json`](benchmarks/results) and
  [`timings.csv`](benchmarks/results/timings.csv); runner metadata is in
  [`docforge-meta.json`](benchmarks/results/docforge-meta.json).
- `benchmarks/run.py` is the reproducible command. The protocol is explicit that
  HTML and the Pagefind index are published as one coherent generation; a
  separate “HTML-ready but old search” state is deliberately never served.
  Therefore total time is the conservative HTML-ready+search-ready upper bound,
  and the `search` stage is reported separately.

## 3. Absolute performance results

`wall` = complete invocation. `p95` is linear-interpolated; median is the 50th
percentile. RSS is the median trial peak. Full min/max/mean/stdev are in the raw
JSON.

| Workload | Metric | Result | Target | Verdict (macOS arm64, provisional vs Linux target) |
|---|---|---:|---:|---|
| 100 cold | wall median | **312.32 ms** (p95 320.64; 298.26–324.96) | ≤ 1 s | ✅ |
| 1,000 cold | wall median | **984.29 ms** (p95 997.84; 971.18–999.57) | ≤ 5 s | ✅ |
| 10,000 cold | wall median | **9,653.42 ms** (p95 9,807.37; 9,574.25–9,809.76) | ≤ 30 s | ✅ |
| 1,000 warm no-change | wall median | **92.15 ms** (p95 102.76; 89.01–109.85) | ≤ 250 ms | ✅ |
| 1,000 body edit | wall median / p95 | **1,134.73 ms / 1,163.23 ms** | HTML-ready ≤ 500 ms; search-ready ≤ 3 s | ⚠️ Search-ready ≤3 s provisionally ✅; independent HTML-ready not verified (see below) |
| 1,000 body edit | search stage | median **534.73 ms**, p95 **557.69 ms** | — | reported separately |
| 10,000 body edit | wall median / p95 | **11,802.66 ms / 12,115.50 ms** | no absolute target | report only |
| 10,000 cold | peak RSS median | **3,544,965,120 B ≈ 3.30 GiB** (max 3.34 GiB) | ≤ 1 GiB | ❌ missed |
| 1,000 cold | peak RSS median | 591,888,384 B ≈ 564 MiB | only 10k target | report only |
| 100 cold | peak RSS median | 339,902,464 B ≈ 324 MiB | — | report only |

### Why HTML-ready is not independently claimed

Production and dev builds serialize a generation: page HTML is rendered,
validated, search is rebuilt, the staged directory is verified and only then is
it made active. No browser/monitor can observe new HTML before the new search
index; serving mixed generations was intentionally rejected for correctness.
The `render` stage for the 1,000-page edit is **0.6 ms** (the changed page only),
and the pre-search work is far below 500 ms, but that is not the same as a
served HTML-ready metric. **We mark the 500 ms HTML-ready gate unverified rather
than claiming a time that was not observed.** A future architecture could
publish HTML-only generations and update search separately with explicit
generation markers; that is not implemented in 0.1.0.

### Warm-edit invalidation evidence

For the 1,000-page edit trials, JSON reports:

- `cache_hits: 999`, `parsed_pages: 1`, `rendered_pages: 1`,
  `reused_pages: 999`;
- `invalidation: ["body-only edit in 1 page(s)"]`;
- `search_rebuilt: true`, with `search_files` at the bundled chunk count;
- every trial exit 0 and the new body marker present in the output.

For 100 / 1,000 / 10,000 pages, edits wrote 119 / 170 / 310 files and reused
100 / 1,000 / 10,000 page outputs respectively; publication uses hard links for
unchanged pages and verifies the previous manifest before reuse.

## 4. Asset budgets and other gates

Measured from the release-built self-hosted site (hashed files in `dist/assets/`,
Brotli quality 11 via Node `zlib.brotliCompressSync`):

| Asset | Raw | Brotli | Budget | Verdict |
|---|---:|---:|---:|---|
| `app.<hash>.js` | 28,694 B | 6,392 B | — | |
| `boot.<hash>.js` | 1,167 B | 436 B | — | |
| **Initial framework JS (boot + app)** | 29,861 B | **6,828 B** | ≤ 20 KiB Brotli | ✅ |
| **Theme CSS incl. syntax token CSS** | 50,491 B | **9,238 B** | ≤ 30 KiB Brotli | ✅ |
| favicon SVG | 1,003 B | 443 B | — | |

Lazy Pagefind runtime payload is **not** included in the JS budget and is not
hidden: the production Pagefind bundle for the 1,000-page fixture is 162 files,
and the browser loads `pagefind.js`/worker/WASM/fragments only when search opens.
First-search latency, transferred bytes and the full lazy payload are **not yet
measured**; that remains a gap.

### Release-gate status matrix

| Gate from `SPECS.md` §8 | Status | Evidence / reason |
|---|---|---|
| Cold 100 ≤1 s; 1,000 ≤5 s; 10,000 ≤30 s | ✅ on this macOS runner | Medians 0.312 s / 0.984 s / 9.653 s. Linux reference runner still required for formal sign-off. |
| Warm no-change 1,000 ≤250 ms | ✅ | 92.15 ms median; full input + manifest/hash verification. |
| Warm body edit 1,000 ≤500 ms HTML-ready | ⚠️ not verified | No independently served HTML-ready state; total coherent generation median 1.135 s. Render stage 0.6 ms. |
| Warm body edit 1,000 ≤3 s search-ready | ✅ provisional | Total coherent build p95 1.163 s; search stage p95 558 ms. |
| Dev first ready 100 ≤1 s | ⚪ not measured | Functional dev tested manually (SSE/diagnostics/rebuild); no benchmark harness for process start → first HTTP. |
| Dev body edit 1,000 ≤150 ms HTML / ≤2 s search | ⚪ not measured | Same HTML-ready caveat; dev search reindexes synchronously before reload. |
| Peak RSS 10,000 ≤1 GiB | ❌ missed | Median 3.30 GiB, max 3.34 GiB. Search indexing, cached page HTML/template strings and Pagefind structures dominate; no streaming publication was implemented. |
| Initial framework JS ≤20 KiB Brotli | ✅ | 6,828 B. |
| Initial framework CSS ≤30 KiB Brotli | ✅ | 9,238 B. |
| Browser LCP ≤1.5 s, CLS ≤0.05, TBT ≤100 ms | ⚪ not measured | No Chromium throttling/Lighthouse harness was run. Screenshots/axe pass; do not infer runtime budgets from them. |
| Warm local search 1,000 ≤100 ms p95 | ⚪ not measured | Indexed search is functionally verified; timing harness pending. The UI debounces 120 ms, so meeting 100 ms query-to-displayed would require reducing debounce or measuring after debounce. |
| Competitive 3× cold at 1,000 and 10,000; 2× dev startup at 1,000 | ❌ incomplete | 1,000 comparison is provisional only; no fair 10,000 baseline and no dev-start baseline. See §5. |

## 5. Competitive baseline — Fumadocs + Next.js static export

Baseline workspace and full method/caveats:
[`benchmarks/baselines/fumadocs/README.md`](benchmarks/baselines/fumadocs/README.md).
Raw results are under
[`benchmarks/baselines/fumadocs/results/`](benchmarks/baselines/fumadocs/results/).

Pinned stack: Fumadocs core/ui 17.0.1, `fumadocs-mdx` 16.1.4, Next.js 16.5.3,
React 19.3.1, TypeScript 7.0.2, Tailwind CSS 4.3.5, Node 24.22.3, with a
committed `package-lock.json` (sha256 recorded in the baseline README). Search is
Fumadocs ZBSearch static mode (the current official default), **not Pagefind**.
Setup followed official static-export docs with an upstream reference pinned at
`e57fc31` (2026-12-15).

### Recorded baseline trials (single trial each — not medians)

| Pages | Baseline run | Wall time | Exit | Peak RSS (single Next process) | HTML | Search | Notes |
|---:|---|---:|---|---:|---:|---:|---|
| 100 | cold | 3.7741 s | 0 | 810.9 MiB | 102 | 1.31 MiB (`/api/search`) | 100 unique page IDs; out 21.04 MiB |
| 1,000 | cold | 13.0875 s | 0 | 1,495.9 MiB | 1,002 | 13.65 MiB | out 928.5 MB / 885.5 MiB; .next 149 MiB |
| 1,000 | “warm” | 8.6666 s | 0 | 714.8 MiB | 1,002 | 13.65 MiB | Full Next static re-export reusing compiler cache; **not incremental**, so not comparable to docforge warm-edit targets. |
| 10,000 | cold | — | fail | — | — | — | ENOSPC during static export after ~38.5 s compile; `.next` ≈77 GiB + partial `out` ≈16 GiB filled ~81 GiB free. Raw log retained; no valid timing/output. |

Fixtures are similar but not byte-identical: baseline common workload 100 pages
236,842 B (2,368 B/page), 1,000 pages 2,387,858 B (2,388 B/page), 20 groups,
code blocks 199 / 1,999, links 202 / 2,002, no directive equivalents, and no
plain-JS fence; docforge standard fixture has 2,120 / 2,143 B/page, 10/20 groups,
297/2,997 code fences, 602/6,172 links and directives. The baseline README
documents mapping and feature-gap limitations. Search engines differ
(ZBSearch vs Pagefind); these numbers are therefore **not a fully
feature-equivalent primary comparison** and are not used to claim a formal
speedup gate.

### Provisional observed ratios

| Pages | docforge cold median | Fumadocs cold (one trial) | Ratio (baseline / docforge) | Comparable? |
|---:|---:|---:|---:|---|
| 100 | 0.3123 s | 3.7741 s | ≈12.1× faster | Provisional; differing fixture/search/directive details |
| 1,000 | 0.9843 s | 13.0875 s | ≈13.3× faster | Provisional; differing fixture/search; single baseline trial |
| 10,000 | 9.6534 s | no valid build | N/A | No 10,000 baseline |

Even though the observed 100/1,000 ratios exceed the 10× stretch goal, **the
minimum competitive gate is not satisfied** because it requires fair 3×
comparisons at *both* 1,000 and 10,000 pages and a 2× dev-start comparison at
1,000 pages. Neither the 10,000 baseline nor dev-start baseline exists. No
marketing claim is made from these provisional numbers.

Secondary baselines (Rspress, Zola, mdBook) were not built or measured. The
release gate is therefore incomplete.

## 6. What was optimized (and observed effects)

These are development observations, not the official trials above:

- **Parallel Pagefind directory indexing** (`add_directory` over active page HTML)
  replaced per-page `add_html_file` calls. A 1,000-page body edit dropped from
  about 3.9 s total to about 1.8 s before other optimizations; search indexing is
  parallelised by Pagefind while still serializing a coherent generation.
- **Focused sidebar for large nav trees** (>400 visible entries): the current
  branch expands, other sections become links to their first page with counts.
  This reduced a 10,000-page cold build from 90.6 s / 23.5 GB RSS to 10.3 s /
  3.6 GB RSS and keeps the sidebar usable without a 10,000-entry overlay on
  every page. Normal sites (<400 entries) render the complete collapsible tree.
- **Bundled Pagefind fragments** (`max_fragments = 128` production, 20 dev):
  fewer files to hash/write/publish, same search/section semantics. Warm 10k
  edit dropped from ~13.3 s to ~11.8 s; search-ready remains ~5.9 s on 10k.
- **Hard-link reuse + verified staging**: unchanged page outputs are not copied
  or re-rendered; the previous manifest is verified before reuse.
- **Memoised highlighting** by content/language/version reduces full-rebuild
  tokenisation after global edits. The 100-page fixture's cold build is ~0.31 s
  including syntect initialization and a complete Pagefind build.

## 7. Known bottlenecks and next measurements

1. **10k peak RSS (3.3 GiB)** is dominated by holding all rendered page HTML and
   by Pagefind's in-memory indexing structures. Next candidates: stream page
   template output directly to staging/search input, release per-page strings
   after indexing, build search in a bounded worker/memory arena, or a
   pagefind/older-index reuse strategy. Do not claim the 1 GiB gate until
   measured.
2. **10k body edit (~11.8 s)** is dominated by full search reindex (~5.9 s) and
   publish (~4.4 s). HTML render is ~0.6 ms. Search-ready at 1,000 (1.16 s total
   p95) meets 3 s, but HTML-only readiness is not independently exposed.
3. **Warm search latency** needs a real Playwright timing harness (index
   initialized; query → rendered results). No claim is made here.
4. **Browser runtime** needs Lighthouse/Chromium with mobile CPU/network
   throttling and cold contexts. Only layout, interaction, screenshots and axe
   results are currently evidenced.
5. **Randomized 30-edit trials**, code-heavy variant, real corpus, dev-start/dev-
   edit measurements, secondary baselines and CPU profiles/flamegraphs remain
   open. This report lists them as missing rather than filling the gap with
   estimates.

## 8. Reproduce

```sh
# From the repository root, with Rust stable and Python 3.10+:
cargo build --release --locked
python3 benchmarks/run.py --sizes 100,1000,10000 \
  --cold-trials 10 --warm-trials 10 --edit-trials 10 --threads 8

# Fixture only:
python3 benchmarks/fixtures.py --pages 1000 \
  --target .scratch/bench-fixtures/standard-1000 \
  --manifest-out benchmarks/results/fixture-standard-1000.json
```

The runner records failures in `benchmarks/results/docforge-standard-*.json`;
none of the 90 official trials failed. The 10k Fumadocs failure is preserved in
[`benchmarks/baselines/fumadocs/results/fumadocs-10000-cold.raw.log`](benchmarks/baselines/fumadocs/results/fumadocs-10000-cold.raw.log).
