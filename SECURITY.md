# Security policy and trust model

## Reporting

Please report suspected vulnerabilities privately to the maintainers of the
repository hosting this project (use the repository's security-advisory
mechanism, not a public issue). Include the docforge version, command/config,
input files needed to reproduce, and the observed impact. Do not include real
secrets. We aim to acknowledge reports within a few business days and will
coordinate disclosure after a fix is available.

## Trust boundaries

Documentation repositories are treated as **untrusted input to the compiler**.
`docforge` does not execute content, templates, scripts, imports, plugins, MDX
or shell commands during build. There is no database, CMS, hosted service,
telemetry, remote fetch, AI call or arbitrary plugin execution in the build or
runtime.

Trusted by design:

- The operator who supplies `docforge.toml`, content, public assets and the
  output directory.
- The static-host configuration and any additional assets the operator adds to
  the site. As with any static site, arbitrary user-supplied scripts/assets have
  same-origin authority. docforge itself generates no inline scripts, inline
  styles or third-party requests.
- The `docforge` executable and its pinned dependencies.

## Controls in 0.1.0

| Surface | Control |
|---|---|
| Raw Markdown HTML | HTML blocks/inline HTML are escaped and displayed literally; `<script>`, event attributes and embedded markup never reach the DOM as markup. No sanitizer allowlist is required. `.mdx` is rejected. |
| URL schemes | Links allow `http`, `https`, `mailto`, `tel`; images allow only `http`/`https`. `javascript:`, `data:`, `file:`, `vbscript:`, protocol-relative URLs, control characters and malformed URLs are hard errors. Internal URL resolution rejects escapes from the content root and unsafe characters. |
| Directives | Fixed names, typed quoted attributes (`title`, `href` only), documented escapes, attribute validation, no arbitrary attributes/event handlers, structure validation, depth 16 (hard parser ceiling 64). Titles are text. Card directives are rejected inside cards; nested Markdown links in cards are flattened. |
| Search DOM | No `innerHTML` for Pagefind data. Titles/breadcrumbs are text nodes; excerpt splitting recognizes only `<mark>`/`</mark>` tags and builds text nodes for everything else with a fixed one-pass entity decode. Result URLs must be same-origin HTTP(S). Search dialog uses native `<dialog>` with accessible names and focus restoration. |
| File discovery | Symlinks in content/public/cache/output are rejected (not followed). Paths are NFC-normalized; backslashes, control bytes, NUL, `.git`, hidden-path traversal and unsafe names are rejected or ignored. Active HTML assets are rejected. File-size bounds: Markdown 4 MiB, asset 64 MiB. |
| Config/paths | Unknown keys rejected. Paths relative to config, no `..`, inside project after canonicalization; content/public/out/cache pairwise disjoint; root/`/.git` disallowed; unsafe CLI out-dir ancestors of project rejected. |
| Routes/assets | Reserved `/assets/`, `/pagefind/`, `/__docforge/`, `404.html`, `sitemap.xml`, `robots.txt`, manifest, `.nojekyll`; case-folded collisions and file-vs-directory conflicts rejected before write. |
| Output ownership | Output must be absent, empty or a valid docforge manifest with no unexpected files. Non-owned output is refused, never overwritten/deleted. Manifest keys are validated (no absolute/`..`/backslash/control paths). Preview/clean verify content hashes; clean deletes only listed owned files and known cache entries, refuses extras/unknowns/symlinks. |
| Publication | Staging is separate and marked; validation/search precede promotion; backup rollback on rename failure; failed builds leave previous output. Manifest hashes BLAKE3. No timestamps or absolute paths in production files. |
| Dev server | Loopback bind default; public bind only by explicit `--host`; warning printed for non-loopback. Watches only relevant content/public/config; ignores cache/output and editor temp files. Source-linked diagnostics. SSE endpoint only in dev; production pages contain no SSE client. Dev output separate from production. |
| Preview server | Read-only; verifies manifest+hash; no directory listing; only active generated files under the verified out-dir; hidden path segments (incl. manifest) denied; symlinks denied; no cache/source/config/.git access; MIME/cache/security headers; custom 404. CSP is a documented deployment recommendation. |
| Clean | Acquires build+dev locks; pre-validates everything before deleting; refuses hash mismatches, extras, unknown cache entries and symlinks; cache unknown entry causes refusal instead of recursive deletion. |
| Secrets | No secrets are needed or written. Output contains only content/config/public data intended for publication; cache/state stays under configured cache dir; preview denies hidden output paths. Do not put secrets in content/public. |

## Deployment hardening

Use a restrictive CSP; see [Deployment](docs/guide/deployment.md#security-headers-and-csp).
Recommended response headers:

```http
Content-Security-Policy: default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: https:; font-src 'self'; connect-src 'self'; worker-src 'self' blob:; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'
X-Content-Type-Options: nosniff
Referrer-Policy: strict-origin-when-cross-origin
X-Frame-Options: SAMEORIGIN
Permissions-Policy: camera=(), microphone=(), geolocation=()
```

The bundled preview sends nosniff, referrer policy and frame options; CSP is left
to the host (the recommended policy is tested in deployment guidance, not
silently injected). If you add third-party images/fonts/scripts, widen the
relevant directive deliberately. Do not enable arbitrary HTML/MDX execution or
serve untrusted user uploads from the same origin.

## Known boundaries and non-goals

- Markdown authors can create links to external sites and (by config) an edit
  URL; those are visible content choices, not fetched at build time. Images are
  loaded by the browser when displayed.
- Public/content SVG files are user-supplied. They are referenced through
  `<img>`, which does not execute scripts in modern browsers; do not inline or
  import them into privileged same-origin contexts yourself.
- Static sites with arbitrary trusted user-added assets share the normal
  same-origin security responsibilities of any static site. CORS/CSP/Cookie
  configuration at the host is outside docforge.
- No defense against a malicious local operator, compromised build machine,
  malicious Rust dependency or a browser zero-day is claimed.
- Directory-swap atomicity depends on filesystem/platform behavior; see
  [Incremental builds](docs/guide/incremental-builds.md#verification-and-safe-publication).
- Search tokenization/stemming is Pagefind's; treating searchable docs as
  sensitive is not a supported boundary. Do not publish secrets.
- There is no authentication, authorization, multi-tenant hosting, rate limiting
  or remote content fetching; all are explicit non-goals.

## Supply chain

- Dependencies are pinned by committed `Cargo.lock`; the toolchain is pinned in
  `rust-toolchain.toml`. CI should run `cargo audit`/equivalent (see workflow).
- Third-party license summary: [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
- Project-owned code forbids `unsafe` (`unsafe_code = "forbid"`). Reviewed
  dependencies contain ordinary Rust/C/C++ build components as required by
  syntect's onig/fancy-regex choice and Pagefind WASM; the release uses the pure
  Rust fancy-regex backend for syntect.

## Release verification

- Release archives include SHA-256 checksums; verify before installing.
- Product source is tested with `cargo test --workspace`; browser checks live
  under `tests/browser/`. The benchmark and test evidence are reproducible; see
  README/BENCHMARKS.
