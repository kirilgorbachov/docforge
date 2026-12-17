---
title: Markdown and routing
description: Frontmatter, CommonMark/GFM behaviour, links, heading IDs, slugs, redirects and drafts.
order: 40
---

`.md` is the supported page extension. `.mdx` is detected during discovery and
reported as an error with migration guidance; JSX is never executed. Other
files under the content directory are static assets.

## Frontmatter

YAML frontmatter is optional and must start on line 1 with `---` and end with
`---` or `...`. Unknown keys are errors.

| Key | Type | Behaviour |
|---|---|---|
| `title` | string | Page title and H1. If absent, the first H1 supplies it; otherwise the filename is humanized. |
| `description` | string | Page metadata/Open Graph description, falling back to `site.description`. |
| `order` | integer | Sorting hint for automatic navigation and directory expansion. |
| `sidebar_label` | string | Shorter navigation, breadcrumb and previous/next label. The page H1 still uses `title`. |
| `slug` | string | Optional mount-relative route. Lowercase URL-safe segments; normalized to leading/trailing `/`. |
| `draft` | boolean | Default `false`. Excluded from production, visible with a banner in dev. |
| `hidden` | boolean | Default `false`. Omitted from navigation but still rendered, linkable and searchable. |
| `redirect_from` | list of strings | Old mount-relative routes that generate static redirect pages. |

```yaml
---
title: Installation
description: Install and configure My Project.
order: 20
sidebar_label: Install
slug: /setup/installation/
draft: false
hidden: false
redirect_from:
  - /old-installation/
---
```

### Exactly one H1

The template always generates the page H1 from `title`. A leading body H1 that
supplies or repeats the title is suppressed. Any remaining body H1 is demoted
to H2, so a page never contains a second H1. Heading IDs and TOC entries are
computed after this adjustment.

## Routing

Without `slug`, a source path maps deterministically:

| Source | Route | Output |
|---|---|---|
| `docs/index.md` | `/` | `index.html` |
| `docs/getting-started.md` | `/getting-started/` | `getting-started/index.html` |
| `docs/guide/index.md` | `/guide/` | `guide/index.html` |
| `docs/guide/setup.md` | `/guide/setup/` | `guide/setup/index.html` |
| `docs/guides/API Guide.md` | `/guides/api-guide/` | `guides/api-guide/index.html` |

Each path segment is NFKC-normalized, lowercased, and runs of characters
outside Unicode alphanumerics collapse to `-`; leading/trailing `-` is removed.
Empty segments fall back to `page`. URLs percent-encode non-ASCII characters.
Output directories use the decoded Unicode names.

An explicit `slug` must already be a lowercase URL-safe slug: Unicode
alphanumerics plus `- _ . ~`, with segments separated by `/`. Percent escapes
are decoded into Unicode. Every canonical route ends with `/`; `/` is valid.

Duplicate routes are rejected **case-insensitively**, including generated route
collisions (for example `Guide.md` and `guide.md`, or `foo.md` alongside
`foo/index.md`). Routes, assets, redirects and generated files share one
case-folded output namespace. Reserved first segments are `assets`, `pagefind`
and `__docforge`; reserved files are `404.html`, `sitemap.xml`, `robots.txt`,
`.docforge-manifest.json` and `.nojekyll`. File-versus-directory conflicts are
rejected before rendering or writing.

## Markdown support

CommonMark semantics come from `pulldown-cmark`; GFM tables, task lists,
strikethrough and fenced code are enabled. Footnotes are a documented extension.

- **Tables** support column alignment and are wrapped in a keyboard-scrollable
  region with `<th scope="col">`.
- **Task lists** render disabled checkboxes with accessible labels.
- **Autolinks** cover CommonMark angle-bracket links plus GFM-style bare
  `https://`, `www.` and email addresses. Autolinking is suppressed inside
  existing links and code spans/blocks, and URL display is HTML-escaped.
- **Footnotes** use standard `[^label]` references and definitions. Keep
  definitions at the end of the page.
- **Raw HTML** is never executed or passed through. HTML blocks render as
  literal text in a `.raw-html` block; inline HTML is escaped. Attribute
  injection, `<script>` and event handlers therefore stay inert.
- **Mermaid**, math, JSX and arbitrary HTML embeds are not supported.

## Links, queries and anchors

Internal link targets are resolved against the originating source file:

| In `docs/guide/setup.md` | Resolves to |
|---|---|
| `../api/authentication.md` | the page generated from `docs/api/authentication.md`, including its explicit `slug` |
| `../api/authentication.md#tokens` | that route plus a validated heading anchor |
| `../images/architecture.svg` | content asset `images/architecture.svg` |
| `./diagram.svg` | content asset `guide/diagram.svg` |
| `/api/authentication/` | mount-root route, rewritten with `base_path` once |
| `/docs/api/authentication/` (when base is `/docs/`) | the same route, without double-prefixing |
| `#requirements` or `?tab=js#requirements` | the current page with fragment/query preserved |

Root-relative URLs are interpreted relative to the documentation mount. With
`base_path = "/docs/"`, `/guide/setup/` links to `/docs/guide/setup/`; a target
already beginning with `/docs/` is not prefixed twice. Public assets are
reachable by root-relative URL (`/logo.svg` → `/docs/logo.svg`).

Allowed external schemes are `http`, `https`, `mailto` and `tel` (images allow
only `http`/`https`). Protocol-relative URLs, control characters, `javascript:`,
`data:`, `file:` and other schemes are hard errors — even in non-strict builds.
Unresolved routes/anchors are soft findings: errors under strict mode, warnings
when `strict = false` in production, and warnings in dev.

Drafts are checked specially: while a draft is excluded from production, links
from active pages to its route are hard errors. In dev the draft is active, so
the link resolves and is validated normally. Links to a redirect route resolve
to the canonical target, including anchor validation.

Image sources must resolve to a real asset or an allowed external `http(s)` URL.
An image pointing at a page route is reported as `DF4005`.

## Heading IDs and TOC

Heading IDs are generated from the plain heading text: NFKC, lowercase,
alphanumeric runs joined by `-`, empty result becomes `section`. Duplicates use
`-1`, `-2`, … and skip suffixes already occupied, so the assignment is stable
and collision-free:

```text
## Setup      -> #setup
## Setup      -> #setup-1
## Setup-1    -> #setup-1-1
## Setup      -> #setup-2
```

The TOC includes rendered H2–H4 headings in document order. H5/H6 still get IDs
and copyable anchors. Step titles are rendered as H3 elements with IDs and
anchors, but are intentionally excluded from the TOC (they are list labels,
not document sections). Heading anchors are ordinary fragment links without
JavaScript; the enhancement copies the absolute URL and updates history.

## Drafts, hidden pages and redirects

- **Drafts** are omitted from production HTML, routes, navigation, sitemap and
  search. Their source is still parsed and their frontmatter/directives
  validated. In dev they are active, carry a banner and are indexed.
- **Hidden pages** are rendered with canonical URLs, may appear in the sitemap,
  and are searchable. They are omitted from navigation, breadcrumbs beyond
  their own label, and previous/next.
- **Redirects** are active-page routes under `redirect_from`. They generate a
  static HTML page at the old path with a meta refresh, canonical link, robots
  `noindex` and a fallback anchor. Redirect routes never enter the sitemap or
  search index. Collisions, chains and cycles are rejected.

## Diagnostics are source-linked

Parsing keeps original line numbers through frontmatter and directive parsing.
Markdown link findings point at the link's source line and column. Directive
errors point at the opening marker or offending line, and YAML errors carry
location data when the YAML parser provides it. See the
[diagnostics reference](../reference/diagnostics.md).
