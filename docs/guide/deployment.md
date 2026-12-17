---
title: Deployment
description: Static hosting, base paths, caching, CSP recommendations and CI without a Node build step.
order: 80
---

`docforge build` emits a self-contained static directory. Any host that serves
files can deploy it: GitHub Pages, Cloudflare Pages, Netlify, S3/CloudFront,
nginx, Caddy or a plain object store.

## Output layout

```text
dist/
├── index.html
├── getting-started/index.html
├── guide/setup/index.html
├── old-installation/index.html        # static redirects
├── 404.html
├── sitemap.xml                         # only when site.url is configured
├── robots.txt                          # only when site.url is configured
├── assets/
│   ├── theme.<hash>.css                # theme + syntax token CSS
│   ├── boot.<hash>.js
│   ├── app.<hash>.js
│   └── favicon.<hash>.svg
├── pagefind/                           # bundled Pagefind runtime + index
├── logo.svg                            # public/ and content assets copied
├── .nojekyll
└── .docforge-manifest.json             # ownership + integrity manifest
```

Assets are content-hashed; pages use relative-to-mount URLs built from
`site.base_path`. No absolute filesystem path appears in generated output.

## Base paths

Set `site.base_path` when the site is served below a domain root:

```toml
[site]
url = "https://example.com"
base_path = "/docs/"
```

Output still represents the mount root (`dist/guide/setup/index.html`), while
public URLs become `https://example.com/docs/guide/setup/`. Markdown
root-relative links are base-aware and accept either `/guide/setup/` or an
already prefixed `/docs/guide/setup/` without double-prefixing. Canonical URLs,
Open Graph URLs, sitemap locations, favicon/theme links, navigation, RSS-free
metadata, search runtime paths and the dev SSE endpoint all use the same base.

For a GitHub Pages project site at `https://USER.github.io/REPO/`, configure
`url = "https://USER.github.io"` and `base_path = "/REPO/"`.

## Caching

The bundled preview server sends:

- hashed assets (`assets/theme.*`, `app.*`, `boot.*`, `favicon.*`):
  `Cache-Control: public, max-age=31536000, immutable`;
- HTML: `no-cache`;
- Pagefind index files and unhashed public assets:
  `public, max-age=0, must-revalidate`;
- missing paths: the themed `404.html` with status 404.

It also sends `X-Content-Type-Options: nosniff`,
`Referrer-Policy: strict-origin-when-cross-origin` and `X-Frame-Options:
SAMEORIGIN`. Reproduce these headers on your host. Do not cache HTML at the CDN
without a purge strategy; do cache hashed assets for a year.

## Security headers and CSP

The theme needs no remote scripts, fonts, images or styles. The search runtime
loads bundled JS/WASM from `/pagefind/` and creates a web worker. A restrictive
CSP compatible with the principles above is:

```http
Content-Security-Policy: default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: https:; font-src 'self'; connect-src 'self'; worker-src 'self' blob:; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'
```

Notes:

- `'wasm-unsafe-eval'` is needed by Pagefind's WebAssembly runtime.
- `worker-src 'self' blob:` allows Pagefind's worker bootstrap. Include
  `worker-src`/`child-src` fallbacks for older browsers.
- There are no inline scripts, inline event handlers or inline styles generated
  by docforge pages. External images in Markdown require `img-src https:`.
- If you add third-party scripts or fonts yourself, extend the policy
  deliberately; docforge does not load any by default.

SVG assets are user-supplied files. They are referenced with `<img>` and never
inlined; browsers do not run scripts in images. A static site with arbitrary
trusted user-added assets has the same-origin security responsibilities as any
static site. Do not publish secrets in `public/` or content assets. Active
HTML assets (`.html`, `.htm`, `.xhtml`, `.shtml`, `.mhtml`) are rejected during
discovery; the generated 404 page and output manifest are reserved.

## GitHub Actions without a Node build step

The repository ships an example workflow that installs a released `docforge`
binary (or builds it with Cargo), runs `docforge check` and `docforge build`,
then deploys `dist/` with the official Pages action. There is no `npm install`,
Next.js or React step anywhere in the product pipeline.

```yaml
name: docs
on:
  push:
    branches: [main]
permissions:
  contents: read
  pages: write
  id-token: write
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: cargo build --release --locked
      - run: ./target/release/docforge check --strict
      - run: ./target/release/docforge build --strict
      - uses: actions/upload-pages-artifact@v3
        with:
          path: dist
```

Release archives and checksums are produced by the release workflow. Verify
the checksum before installing on a runner.

## Preview and local verification

`docforge preview` serves existing production output and never rebuilds. It
verifies the manifest and every file hash first, binds to loopback by default,
serves with correct MIME types and base-path semantics, never lists
directories, and refuses hidden paths (including the manifest). To preview an
alternate output directory, pass `--out-dir`.

## Rollback and ownership

Keep the previous deployment artifact in your hosting pipeline for instant
rollback. Locally, output is staged and swapped with a backup; a failed build
leaves the prior `dist/` in place. `docforge clean` only deletes verified
framework-owned output and known cache entries; unrelated files cause a refusal
rather than silent deletion.

If a build's output directory contains unexpected user files, docforge refuses
to publish over it. Move those files out or use a new `--out-dir`.
