# Engineering decisions and material departures

This file records choices that were not fully specified, or where the 0.1.0
implementation deliberately differs from a suggestion in `SPECS.md`. The spec
remains the product source of truth; unmet requirements are reported in
[COMPLETION.md](COMPLETION.md), not hidden by this document.

## Architecture and CLI

1. **One Rust crate with module boundaries, not nine crates.** A single
   `docforge` library + binary keeps vertical slices compiled and tested
   together while retaining explicit records (`model`), stages and ownership.
   Clippy/rustfmt/test commands still operate on the workspace (one member).
   Splitting would add ceremony without an independent reuse/publishing need in
   the MVP.
2. **Human output on stderr, JSON on stdout.** `--json` emits one JSON report
   for build/check/clean/init, or newline-delimited ready/build events for
   long-running dev/preview. Clap help/version use stdout by convention.
   Exit codes are 0 success, 1 command/validation failure, 2 CLI usage.
3. **`build.strict` defaults to `true`.** Missing config therefore produces
   production-safe validation. `--strict` forces it for one command. With
   `strict = false` in production, soft link/anchor findings are warnings and
   output is published; unsafe URL schemes, draft-target links and structural
   errors remain hard. Dev always downgrades soft findings to warnings so a
   broken work-in-progress link does not block live editing.
4. **`init --force` is explicit consent.** Default collision behavior writes
   nothing and lists colliding scaffold paths. `--force` overwrites only paths
   the scaffold itself would write; unrelated files in an existing directory
   are never removed.

## Content, routing and components

5. **Routes are lowercase, trailing-slash canonical.** Auto routes slugify
   segments (NFKC, lowercase, non-alphanumeric runs → `-`). Explicit `slug`s
   must already be lowercase URL-safe segments (`- _ . ~` plus Unicode
   alphanumerics), with `/` separators. Duplicate checks are case-folded across
   pages, redirects, assets and reserved output paths. Non-ASCII routes are
   percent-encoded in URLs; output uses decoded Unicode directory names.
6. **Reserved output namespace has five files and three directories.**
   `/assets/`, `/pagefind/`, `/__docforge/`; `404.html`, `sitemap.xml`,
   `robots.txt`, `.docforge-manifest.json`, `.nojekyll`. `sitemap.xml` and
   `robots.txt` are generated only with `site.url`, but are always reserved so
   adding a URL later cannot collide with a previously valid asset/route.
7. **Title and H1 policy.** Title = frontmatter `title`, else first H1, else
   humanized filename. A body H1 whose text matches the title (case/whitespace
   normalized) is suppressed; any other H1 is demoted to H2. This guarantees
   one generated H1 and a deterministic TOC. Step titles (`###` inside
   `:::steps`) are H3 elements with IDs/anchors but deliberately excluded from
   the TOC.
8. **Raw HTML is escaped and shown literally, not passed through or silently
   deleted.** This avoids needing an HTML sanitizer allowlist and makes
   unsupported HTML visible to authors. HTML tags cannot execute or inject
   attributes. `.mdx` is rejected with migration guidance rather than executed.
9. **Directive grammar is deliberately small.** `:::` markers with quoted
   `key="value"` attributes, max depth 16, nearer closers, fenced/indented code
   literal, `\:::` escape. Only `title`/`href` exist. `tabs`/`cards` may contain
   only their child directives; directives inside a `card` are rejected because
   the card itself is an `<a>`; Markdown links inside cards are flattened to
   styled text to avoid nested anchors. Callout/tab/card titles are plain text.
10. **GFM extended autolinks are implemented at the Text-event layer.**
    pulldown-cmark 0.13 supplies CommonMark/GFM tables, task lists,
    strikethrough and angle autolinks, but not GFM extended `www.`/bare URL
    autolinks. Text events not inside an existing link or card are scanned with
    precompiled URL/email regexes; trailing punctuation and unmatched closing
    brackets are trimmed; display text and hrefs are escaped; no nested links
    are produced. Code spans/blocks and existing links are untouched.
11. **Footnotes are supported via pulldown-cmark; definitions are expected at
    the end of a page.** They render in a section/ordered list with backlinks.
    Definitions interleaved inside other content are not a supported layout.
12. **Internal content assets map to the content-relative path at the output
    root** (`docs/images/a.svg` → `images/a.svg` → `/images/a.svg` with base).
    Public assets similarly map to the root. Relative Markdown links are
    resolved against the source document path and rewritten to canonical URLs;
    root-relative links are interpreted as documentation-mount root and get
    `base_path` exactly once (already-prefixed targets are not double-prefixed).
    Public/generated assets cannot be targeted with `..` relative escapes out of
    content; use root-relative URLs.
13. **Mode-specific behaviour is explicit.** Dev includes drafts with a banner,
    indexes them, renders an overlay/SSE client and writes `.docforge/dev-site/`.
    Production excludes drafts from HTML/search/sitemap, links to drafts are a
    hard error, and production HTML contains no SSE/overlay hooks. The dev
    directory is separate so previewing/building production is never polluted
    by a running dev server.
14. **Hidden pages remain active** (HTML, canonical, linkable, searchable,
    sitemap) but are omitted from navigation (even if explicitly listed),
    previous/next and breadcrumb groups. Hidden direct pages show only their own
    breadcrumb label.

## Nav, theme and large sites

15. **Automatic nav ordering is explicit.** Root pages sort by `(order, label,
    title, source id)`; top-level folder sections sort by `(minimum descendant
    order, label, directory)` and remain after root pages. Inside a directory,
    inline pages and subfolders are sorted together by order, label/title/path.
    Folder labels use the visible `index.md` title, else humanized folder name.
    Explicit groups preserve config order and `items` order; directory groups
    expand recursively with the automatic rules. Unassigned visible pages are
    appended in `Other` using the same nested ordering. Duplicate explicit
    assignments (including items overlapping directory expansions) are errors.
16. **Focused sidebar above 400 visible entries.** To keep very large builds
    from embedding an `O(n²)` sidebar in every page, the branch containing the
    current page is expanded while other top-level/nested sections become links
    to their first page with a count. This is a performance/UX decision for
    large trees; normal documentation sites render the full collapsible tree.
    Navigation remains derivable from one model for active state, breadcrumbs
    and previous/next; no client router is introduced.
17. **1200px sidebar/three-column switch, 1000px desktop TOC switch.** The
    design contract's early sketch said ~1180px; implementation and validation
    consistently use 1200px, with extra compression for 1200–1399px. This is a
    visual breakpoint, not an external API; documented in the theme contract.
18. **Dark code terminal surface in both themes.** Original theme uses a deep
    code surface in light and dark modes; syntect token CSS is generated from
    `base16-eighties.dark`, scoped to code blocks, and appended to the hashed
    stylesheet. UI surfaces use theme tokens. This gives consistent code
    appearance and avoids two highlighting passes.
19. **Accent is adjusted for WCAG AA.** Configured hex is normalized; if it
    fails 4.5:1 against the theme background, an equal-lightness-derived
    accessible variant is used for links/UI contrast colors in that mode. The
    configured accent remains the base hue; appearance is documented in
    Theming.
20. **Tokens are exposed, custom CSS config is not in the MVP.** The theme
    uses CSS variables, but there is no arbitrary `custom_css`/plugin hook.
    This avoids unvalidated asset/config surface; advanced theming is listed as
    post-MVP. Users can build a derivative theme from the bundled source.
21. **No external fonts/CDNs/icons.** Icons are CSS masks with inline SVG
    data URIs from our own stylesheet; the default mark and favicon are original.

## Build, cache and publication

22. **Incremental classes are intentionally conservative.** Warm no-change
    verifies inputs, state, manifest and every output hash. Body-only edits
    parse/render only changed pages and reuse other outputs, but revalidate all
    cached link audits. Any metadata/title/order/slug/draft/hidden/redirect/nav
    change or any added/removed page/asset/key triggers a full re-render (with
    highlight cache reuse). Asset content-only changes skip page rendering and
    search; Pagefind is rebuilt whenever active HTML changes. We do not claim
    O(1) rebuilds.
23. **State is keyed by mode and output target.** `state-build-<hash>.json` and
    `state-dev-<hash>.json` isolate targets; `--out-dir` changes produce a new
    state target. Config hash includes effective overrides that affect output
    (e.g. strict); framework hash includes theme assets, syntax CSS, scripts,
    favicon and compiler version. Corrupt/mismatched state is discarded with a
    warning.
24. **Highlight cache is process-shared, persisted separately.** Code blocks
    are memoised by BLAKE3(language, content, cache version), bounded to 20k
    entries and saved atomically to `highlights.json`; corrupt caches are
    discarded with a warning. The cache is not part of output.
25. **The cache lock is exclusive per mode, for one build at a time.** A
    second concurrent build using the same cache exits `DF6005`. Dev and
    production state are separate; `clean` acquires both locks. Atomic
    per-record writes and content-addressed highlight reuse tolerate the dev/
    build shared cache safely.
26. **Publication is staged beside output + manifest + backup swap.** Output
    is complete only after validation, search and manifest creation. Existing
    non-empty output must have a valid docforge manifest with no extra files;
    otherwise output is refused. Previous output is role-protected by a
    temporary staging marker and backup. Unchanged outputs are hard-linked
    (copy fallback), not rewritten.
27. **Platform limitation stated honestly.** Directory replacement uses two
    renames; this is not promised as atomic non-empty-directory replacement on
    every filesystem/Windows when handles are open. Failed promotion restores
    the previous directory; a crash between renames may require manual
    recovery/rebuild. Preview/clean verify hashes and refuse changed output
    rather than deleting it.
28. **Pagefind full reindex is permitted and counted.** We use Pagefind's
    native Rust API, not a bespoke search engine. Production uses its directory
    scanner (parallel HTML parse) over a temporary cache/search-input containing
    only active pages; dev uses `max_fragments=20`, production bundles at
    `max_fragments=128` to bound file-write/publication overhead. Search/section
    semantics are unchanged. Full reindex of changed active HTML is reported as
    `search` timing; HTML+search are one coherent generation.
29. **Search UI is ours; Pagefind's stock UI bundles are omitted.** We ship
    only modular Pagefind JS + worker/WASM + index data and implement a matching
    themed dialog. Titles/breadcrumb/excerpt are inserted with DOM text nodes;
    only Pagefind's `<mark>` tags become elements; a fixed entity decoder runs
    once on text chunks. Results and section links are real anchors. Stock UI
    files are excluded to avoid unused bytes.
30. **Mount-relative routes are passed to Pagefind.** Pagefind's JS derives a
    base URL from `basePath`; passing `/docs/...` would double-prefix under a
    non-root base. The engine supplies output-path HTML and mount-relative
    URLs, and the runtime prepends the base once. Result URLs are validated as
    same-origin HTTP(S) before navigation.
31. **HTML-ready and search-ready are not separately published.** A coherent
    generation means no mixed HTML/search state is served. Consequently the
    500 ms HTML-ready target is marked unverified; total coherent latency and
    search stage are reported instead. This is a deliberate correctness-first
    trade-off, not an omitted benchmark.

## Deployment and security

32. **Output is self-contained static HTML.** `404.html`, `.nojekyll` and a
    hashed output manifest are always emitted. `sitemap.xml`/`robots.txt` are
    emitted only with `site.url`; canonical/og:url use the configured origin +
    base path. No absolute filesystem paths, timestamps or machine metadata
    appear in production files.
33. **Preview is strict and read-only.** It verifies manifest+hash and refuses
    missing/corrupt/extra output; it never rebuilds, never serves hidden paths
    (including the manifest), never lists directories, denies symlinks, and
    uses base-path routing with a custom 404. MIME types and cache headers are
    explicit. CSP is a documented deployment recommendation rather than an
    enforced preview header, because hosts may add their own policies and
    inline style/script policies vary; the recommended policy is documented and
    no inline executable content is generated.
34. **Dev config structural changes require a restart.** `site.base_path`,
    `build.content_dir`, `build.public_dir` and `build.cache_dir` are fixed for
    a running watcher/server; changing them emits a diagnostic overlay and keeps
    the last good config rather than serving mixed mounts. Other config values
    (theme, nav, site metadata, search flag, strict) hot-reload.
35. **Diagnostic codes are stable identifiers, not API classes.** New codes
    may be added in minor versions; existing meanings are documented in the
    diagnostics reference. Human output includes source path/line/column where
    available; JSON carries all fields.
36. **Active HTML assets are rejected.** `.html`, `.htm`, `.xhtml`, `.shtml`,
    `.mhtml` in content/public are errors; the only HTML is generated. SVG is
    allowed as a file and only referenced with `<img>`; it is never inlined.
    `.git` paths and symlinks are rejected. Public/content asset names are
    normalized to NFC for matching.
37. **Benchmark honesty over marketing.** The Fumadocs baseline is single-trial
    at 100/1,000, fails ENOSPC at 10k, uses ZBSearch rather than Pagefind and has
    documented feature/fixture differences. We report observed provisional
    ratios but mark the competitive gate incomplete. The 10k RSS gate is marked
    missed. No result is extrapolated to the Linux reference runner or to
    unmeasured workloads.
