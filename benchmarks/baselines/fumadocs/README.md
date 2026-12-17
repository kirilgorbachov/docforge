# Fumadocs + Next.js static-export baseline

This directory is a **benchmark baseline for docforge**, not product runtime or product source.
It uses Node.js only for benchmark tooling, as SPECS.md permits. The product build and site
generated here are Fumadocs + Next.js, used to measure a comparable documentation pipeline.

**Status (2026-12-17):** working 100-page and 1,000-page static exports with search verified;
single measured runs recorded below. The 10,000-page build **did not complete** on this host
because the volume ran out of disk space; it is reported as a failure and is not a timing result.

## Pinned stack

| Component | Version |
|---|---|
| Node.js (tested) | `v24.22.3` (package `engines`: `^22.15.0 || >=23.5.0`; Node `v22.17.0` is also installed but was not benchmarked) |
| npm | `11.19.1` |
| `next` | `16.5.3` (production build uses Turbopack) |
| `fumadocs-core` / `fumadocs-ui` | `17.0.1` / `17.0.1` |
| `fumadocs-mdx` | `16.1.4` |
| `react` / `react-dom` | `19.3.1` / `19.3.1` |
| `typescript` | `7.0.2` |
| `tailwindcss` / `@tailwindcss/postcss` | `4.3.5` / `4.3.5` |
| `postcss` / `serve` | `8.5.34` / `14.2.8` |

All direct dependencies are exact-pinned in [package.json](package.json) and resolved in
[package-lock.json](package-lock.json) (`sha256 32fe0a087c416953a97682c84427a9dea40457215506401a4dc7ac714ad9f94e`).
The lockfile was validated with `npm ls --package-lock-only --depth=0` after the final edit.

Official references consulted on 2026-12-17 (current stable at that time):

- Manual installation: <https://www.fumadocs.dev/docs/next/manual-installation>
- Static export: <https://www.fumadocs.dev/docs/next/deploying/static>
- Built-in static search: <https://www.fumadocs.dev/docs/next/search/orama> and <https://www.fumadocs.dev/docs/headless/search/orama>
- Reference app: `examples/next-static` in `fuma-nama/fumadocs` at commit
  [`e57fc31e1040a69c432f843e0c613dd78194cf21`](https://github.com/fuma-nama/fumadocs/tree/e57fc31e1040a69c432f843e0c613dd78194cf21/examples/next-static)
  (2026-12-15). The reference snapshot itself is not vendored here.

### Deliberate baseline configuration

- **Static export**: `output: 'export'` in [next.config.mjs](next.config.mjs), with the official
  `createMDX()` plugin. No server is needed to serve `out/`.
- **Search**: Fumadocs' current documented default, ZBSearch, in static mode
  (`staticGET` route + `useStaticSearch()`). This is not Pagefind; current Fumadocs docs
  recommend ZBSearch. The index is `out/api/search` and is fetched lazily by the dialog.
- **Mount point**: `baseUrl: '/'` in [lib/source.ts](lib/source.ts), so `/` and
  `/group-01/page-001` line up logically with docforge's route tree. The official example
  mounts at `/docs`; changing `baseUrl` is a documented loader option.
- **Trailing slashes**: Next's default is kept, exactly as in the official `next-static`
  example. Fumadocs URLs are `/group-01` and `/group-01/page-001`, exported as
  `out/group-01.html` and `out/group-01/page-001.html`. Docforge uses `/group-01/` and
  directory-index files. Route count is identical; the path shape differs and is recorded here.
- **No remote fonts**: the official example uses `next/font/google` (Inter). This baseline uses
  system fonts so production builds make no network requests and repeated timings are stable.
- **No LLM/OG routes**: the official example's `llms*`, `og/*` and `(home)` routes are omitted;
  they are not part of this benchmark comparison. A plain `app/not-found.tsx` provides 404 UI.
- **No site URL/canonical/sitemap** are configured for the fixture; that is outside the scope
  of this baseline harness. Fumadocs' generated `404.html` and `_not-found.html` (two extra
  HTML files) are expected and are not content routes.

## Reproduce

Node 24.22.3 is recommended. In the agent environment Node was not on the default `PATH`;
use the Node 24 bin directory:

```sh
export PATH="$HOME/.nvm/versions/node/v24.22.3/bin:$PATH"
cd benchmarks/baselines/fumadocs

npm ci
node scripts/generate-fixture.mjs --pages 1000 --clean
node scripts/run-build.mjs --mode cold --label fumadocs-1000-cold
node scripts/run-build.mjs --mode warm --label fumadocs-1000-warm
npx serve out -l 4173        # http://127.0.0.1:4173/
```

`npm ci` installs the pinned dependencies (the initial dependency install was observed at ~16 s
on a warm npm registry cache; this was not a controlled setup benchmark). First `npm ci`
downloads dependencies; after that, builds themselves need no network.

- `node scripts/generate-fixture.mjs --help` documents options (`--pages`, `--seed`, `--out`,
  `--manifest`, `--clean`, `--code-heavy`).
- `node scripts/run-build.mjs --help` documents the measured build runner. It cleans `.next/`
  and `out/` for `--mode cold`, reuses them for `--mode warm`, writes
  `results/<label>.json` and `results/<label>.raw.log`, and validates every expected HTML
  output plus the search artifact.
- `npm run build` is the stock raw `next build`; `npm run benchmark:cold` /
  `npm run benchmark:warm` invoke the runner with default labels.
- `npm run fixture:1000` regenerates the fixture and resets `fixture-manifest.json`.
- Generated `content/docs/`, `out/`, `.next/`, `node_modules/` and the working
  `fixture-manifest.json` are gitignored and are not checked into this directory. The fixture
  is reproduced by the deterministic generator.

`--mode cold` removes only the baseline's own `.next/` and `out/`, not dependencies. It is a
cold build in the framework-cache sense (empty Next/Turbopack cache), with installed
dependencies and normal OS page cache, matching SPECS.md §8.1's definition.

## Fixture contract

[scripts/generate-fixture.mjs](scripts/generate-fixture.mjs) emits the common-feature corpus.
Directive syntax is deliberately absent from this primary fixture: `:::note` / tabs / steps /
cards cannot be shared between docforge's declarative directive grammar and Fumadocs' MDX
React components. The common-feature mapping therefore removes directives from both sides;
Fumadocs-native components and a full-product fixture were not benchmarked here.

Layout for `N` pages (`N >= 2`):

- `content/docs/index.mdx` — root overview (1 page).
- `content/docs/meta.json` — explicit root page order.
- 20 nested groups `group-01` … `group-20` (for `N >= 21`; fewer groups for tiny fixtures).
  Each group has `meta.json` with a title and explicit page order, an `index.mdx`, and
  `page-001.mdx` … `page-NNN.mdx`.
- `N - 1` non-root pages are distributed as evenly as possible over 20 groups, so for the
  measured sizes: 1000 = 1 root + 19 groups × 50 pages + 1 group × 49 pages; 10000 =
  1 root + 19 groups × 500 pages + 1 group × 499 pages.
- Each generic page has a `title`/`description`, introductory text, five H2s and one H3,
  a GFM table, a GFM task list, strikethrough, two fenced code blocks, and 2+ internal link
  occurrences (relative `.mdx` links resolved by `createRelativeLink`, plus an overview link).
  The root page has three H2s, a table, and internal links. The group index is a page too and
  links to its first child, the next group, and the overview.
- Code fences rotate over ten commonly used languages: `rust`, `typescript`, `bash`,
  `python`, `json`, `toml`, `yaml`, `html`, `css`, `sql`. Plain `javascript` is the one
  SPECS.md language not represented (see **Known gaps**). Each page has two fence slots drawn
  from two rotated language streams, so the 1,000-page fixture contains 199–201 fences per
  language.
- Seed `20261217`; no timestamps, hostnames, absolute paths, or random IDs are emitted.
  Changing `--pages` or `--seed` changes the deterministic corpus. Links use the source
  extension `.mdx`; docforge's equivalent fixture should map those to `.md` links.

| Pages (incl. root) | Groups | Markdown bytes | Mean bytes/page | Headings (H2 + H3) | Internal link occurrences | Code blocks | Content SHA-256 (fixture v1) |
|---:|---:|---:|---:|---:|---:|---:|---|
| 100 | 20 | 236,842 | 2,368.4 | 498 + 99 = 597 | 202 | 199 | `1151b183b949d947e6a414046dcddf96fa68d60c087663a0143fc11118a6c4a3` |
| 1,000 | 20 | 2,387,858 | 2,387.9 | 4,998 + 999 = 5,997 | 2,002 | 1,999 | `7d155cbbed63cfe76f6d09ab0fd9a58ee15d220399defb5cd8cccf7b3bf27e54` |
| 10,000 | 20 | 23,919,424 | 2,391.9 | 49,998 + 9,999 = 59,997 | 20,002 | 19,999 | `93b0499b497f0454dab7056fa74350d13bc75686d1b411c7883641ad3a22d10a` |

The mean is ~2.3 KiB including frontmatter, tables and code fences, aiming at the spec's
~2 KiB/page workload. Archived manifests are in `results/fixture-manifests/` for 1000 and
10000. The 100-page manifest was overwritten by later generations and is not archived, but
its exact stats/hash are in `results/fumadocs-100-cold.json`.

## What was actually measured

Host for all runs: **Apple M2 Max, 12 logical CPU cores, 64 GiB RAM, macOS/Darwin 25.6.0
(arm64), Node v24.22.3**, idle local machine. These are **not** SPECS.md's reference
Linux x86_64/8-core runner, so the numbers below are separate macOS-arm64 observations and
must not be presented as satisfying the Linux release gates. Each row is a **single trial**,
not a median or p95; no outliers were dropped. Timings use `process.hrtime.bigint()` around
`next build` from just before spawn to process close. No compiler/installation time is included.

| Pages | Mode | Wall time | HTML files¹ | `out/` total | Search index | Peak RSS² | Result |
|---:|---|---:|---:|---:|---:|---:|---|
| 100 | cold | **3,774.1 ms (3.77 s)** | 102 | 21.04 MiB | 1,373,296 B (1.31 MiB) | 810.9 MiB | `results/fumadocs-100-cold.json` |
| 1,000 | cold | **13,087.5 ms (13.09 s)** | 1,002 | 885.48 MiB | 14,314,798 B (13.65 MiB) | 1,495.9 MiB | `results/fumadocs-1000-cold.json` |
| 1,000 | warm, no-change | **8,666.6 ms (8.67 s)** | 1,002 | 885.48 MiB | 14,314,798 B (13.65 MiB) | 714.8 MiB | `results/fumadocs-1000-warm.json` |

¹ Includes `404.html` and `_not-found.html`; the expected 100 / 1,000 content pages were all
present (`missingHtml: []`), and these two are the only unexpected HTML files.
² macOS `/usr/bin/time -l` `maximum resident set size` of the Next build process. The agent
sandbox blocks `ps`, so this is **not a process-tree RSS sum** and may undercount worker
processes; it is reported only as a labelled approximation (see `measurement.rssScope` in
each JSON). It is not comparable to SPECS.md's 10k process-tree RSS gate.

Checks performed by the runner on every successful run:

- Every manifest page resolved to its expected HTML file on disk (root → `out/index.html`,
  `/group-01` → `out/group-01.html`, `/group-01/page-001` → `out/group-01/page-001.html`).
- The static search artifact exists, is valid JSON, and its
  `internalDocumentIDStore.internalIdToId` contains exactly 100 / 1,000 unique page IDs,
  matching the manifest page count (the 100-page index runs from first record `/group-01` to
  last `/#…`); narrative is `advanced`, language `english`.
- `.next/cache` occupied 59.0 MiB (100 cold), 149.2 MiB (1,000 cold) and 146.1 MiB
  (1,000 warm) as printed by the runner.

**Warm no-change is not an incremental rebuild.** Next/Fumadocs re-runs the whole production
static export and only reuses compiler cache; the 34% improvement (13.09 s → 8.67 s) is full
build cache reuse. There is no Fumadocs equivalent of docforge's dependency-aware page cache,
so this row must not be compared with docforge's “warm body-only edit” or “warm no-change”
release targets. The baseline JSON notes `htmlReadyMs: null` and `searchReadyMs: null` because
Fumadocs emits HTML and `/api/search` inside one `next build`; it exposes no separate
HTML-ready completion signal, and no post-build search indexing step exists to time separately.

### Search and browser evidence

On the 100-page fixture, with `serve out -l 4173` running:

- `GET /`, `/group-01`, `/group-01/page-001`, `/api/search` all returned 200.
- `/nope` returned the custom 404 page; both `/group-01` and `/group-01/` returned 200 under
  `serve` (the canonical exported file is `out/group-01.html`).
- In headless Chromium (Playwright core 1.66.0 with the locally cached headless shell), a
  page load produced no console errors or page errors. Pressing `Meta+K` opened the Fumadocs
  search dialog. Query `cargo install docforge` displayed result cards with breadcrumbs
  (`Documentation > Getting started` and others) and highlighted excerpts containing the
  query. The screenshot is in
  [`results/search-dialog.png`](results/search-dialog.png); the page screenshot is
  [`results/page-desktop-1440.png`](results/page-desktop-1440.png).
- This was a manual probe, not a timed benchmark. `cargo install docforge` was the tested
  phrase; other search probes in the fixture are `HTTP 401`, `async runtime`, `incremental
  build`, `base path`, `search index`, `code highlighting`, `dark mode`, `static deployment`,
  and `accessibility audit`. The 100-page index is 1.31 MiB; first search requires downloading
  it, which is a known cost of Fumadocs' static ZBSearch mode.

The Playwright probe was ad hoc and is intentionally not kept as a dependency or test script
in this baseline (the final package lock has no Playwright dependency). The static HTML,
search artifact, logs and screenshots remain as evidence.

### 10,000-page attempt — incomplete / failed

The 10,000-page fixture generated successfully in 1.30 s (23,919,424 bytes; manifest archived).
The production build was attempted cold and **failed with `ENOSPC: no space left on device`**
while copying `.next/server/app/group-16/page-100.html` to `out/`. Observed before cleanup:
`.next` ≈ **77 GiB**, partial `out` ≈ **16 GiB**; the host volume had only ~81 GiB free at the
start and fell below 1 GiB. The build log shows compilation succeeded (38.5 s), then static
generation reached 10,003 pages before failing. The build had been running for more than
600 s when it was observed still running; the exact failure timestamp was not captured and
there is **no valid wall time, RSS, HTML count or output tree** for 10k. The partial artifacts
were removed. See [`results/fumadocs-10000-cold.raw.log`](results/fumadocs-10000-cold.raw.log)
for the exact error; there is no `fumadocs-10000-cold.json` because validation never ran.
Do not cite the 10k build time or use this as a successful baseline.

A retry needs substantially more free disk (order of 100+ GiB for current Next/Turbopack
defaults), or an investigated reduction such as disabling Turbopack's build cache
(`experimental.turbopackFileSystemCacheForBuild: false`) or trying `next build --webpack`.
Neither was tested, and neither should be assumed to fix the disk blow-up. This is a baseline
feasibility limitation on the host, not a stage of a completed benchmark.

## Known gaps / limitations

- **10,000-page baseline is missing** (failed ENOSPC); no successful 3-way 100/1k/10k series.
- **One trial per size**, no median/p95/CI, no randomized interleaving with docforge, no raw
  CSVs beyond the three JSON results, no CPU profiles, no browser Lighthouse/LCP/CLS/TBT or
  transferred-byte measurements, and no `next dev` startup timing. These require a dedicated
  runner per SPECS.md §8.2 and were not performed here.
- **Not the reference machine**: macOS arm64 / 12 logical cores vs. SPECS Linux x86_64 / 8
  physical cores. No claim against the absolute release gates is made.
- **No full-product directive fixture**: the common-feature fixture excludes directives.
  Fumadocs callouts/tabs/steps/cards (its MDX components) were not benchmarked; adding them
  would require a separate full-product fixture and explicit feature mapping. This matters
  for comparing against docforge's directive-heavy pages.
- **No plain `javascript` fence**: ten of SPECS.md's eleven languages are exercised; add a
  `javascript` snippet to the generator and regenerate before using this fixture for a final
  language-coverage comparison. (The baseline's Shiki integration supports JS regardless.)
- **Output shape differs**: Fumadocs/Next static export writes Next RSC payloads and
  per-route `.txt` files alongside HTML; 1,000 pages produced 885 MiB in `out/` while the
  shipped `_next/` static bundle was only 1.15 MiB. That is a material full-product
  difference from docforge's minimal static HTML/JS output; compare end-to-end pipeline work
  and report output bytes alongside timings.
- **Fumadocs search is ZBSearch, not Pagefind**, following current official docs. Its index
  is a single large JSON file loaded lazily; no incremental search indexing or separate
  search-ready timing is measured.
- **No CI or release packaging** is provided for this baseline; it is a local reproducible
  benchmark project only.

## File map

| Path | Purpose |
|---|---|
| `scripts/generate-fixture.mjs` | Deterministic fixture + manifest generator |
| `scripts/run-build.mjs` | Cold/warm measured build runner, validation, JSON + raw log output |
| `app/`, `components/`, `lib/` | Minimal static-export Fumadocs app with ZBSearch dialog |
| `next.config.mjs`, `postcss.config.mjs`, `tsconfig.json`, `package.json`, `package-lock.json` | Pinned baseline configuration |
| `results/fumadocs-100-cold.json`, `.raw.log` | Measured 100-page cold run |
| `results/fumadocs-1000-cold.json`, `-warm.json` (+ raw logs) | Measured 1,000-page cold/warm runs |
| `results/fumadocs-10000-cold.raw.log` | ENOSPC failure log for the 10k attempt |
| `results/fixture-manifests/` | Archived 1000- and 10000-page deterministic manifests |
| `results/generate-*.log` | Fixture generation output and hashes |
| `results/search-dialog.png`, `page-desktop-1440.png` | Search and rendered-page evidence |

No numbers in this README are estimated or copied from another tool. All successful timings
come from the recorded JSON files; the failed 10k attempt is explicitly marked failed.
