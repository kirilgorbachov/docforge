---
title: Configuration
description: Every TOML key, its default, validation rules and navigation strategy.
order: 20
---

Configuration is TOML only. Unknown keys are errors, so a typo cannot silently
disable a feature. All configured paths are relative to the directory that
contains the config file. With `--config <path>`, that directory is the project
root; without a config file, the current directory is the root and defaults
apply, so a plain `docs/` folder works immediately.

```toml
[site]
title = "My Project"
description = "Developer documentation for My Project"
url = "https://example.com"       # optional origin, no path
base_path = "/docs/"              # default "/"
language = "en"                   # default "en"; BCP 47-style tag
repository = "https://github.com/example/my-project"
edit_url = "https://github.com/example/my-project/edit/main/docs/{path}"

[build]
content_dir = "docs"              # default "docs"
public_dir = "public"             # default "public" (may be absent)
out_dir = "dist"                  # default "dist"
cache_dir = ".docforge"           # default ".docforge"
strict = true                     # default true

[theme]
accent = "#6366f1"                # default "#6366f1"
logo = "/logo.svg"                # optional; asset at site mount root
mode = "system"                   # "system" (default), "light", or "dark"

[search]
enabled = true                    # default true

[[nav]]
label = "Getting started"
items = ["index", "getting-started"]

[[nav]]
label = "Guides"
directory = "guide"
```

## Site

| Key | Default | Rules |
|---|---|---|
| `site.title` | project directory name | Non-empty; single line. |
| `site.description` | `""` | Single line; emitted in page metadata when non-empty. |
| `site.url` | unset | Optional origin only: `http://` or `https://`, optional port, no path/query/fragment/credentials. When set, pages get canonical/Open Graph URLs, and `sitemap.xml` + `robots.txt` are generated. |
| `site.base_path` | `"/"` | Path prefix where the site is mounted. A leading/trailing `/` is added if omitted. No whitespace, `//`, `.`/`..`, query, fragment or encoded separators. URL-safe ASCII plus percent-encoding only. |
| `site.language` | `"en"` | ASCII letters/digits/`-`, beginning with a letter. Used for `<html lang>` and Pagefind language detection. |
| `site.repository` | unset | Absolute `http(s)` URL shown as the GitHub link in the top bar. |
| `site.edit_url` | unset | Absolute `http(s)` URL template containing `{path}` exactly once. `{path}` is the content-relative Markdown path with URL-encoded segments. |

`base_path` affects public URLs only. Output files always represent the site
mount root: with `base_path = "/docs/"`, the route `/guide/setup/` maps to
`dist/guide/setup/index.html` and is served at `/docs/guide/setup/`.

## Build

| Key | Default | Rules |
|---|---|---|
| `build.content_dir` | `"docs"` | Must exist and be a directory. Safe relative path; must not overlap public/out/cache. |
| `build.public_dir` | `"public"` | Copied to the output root. Optional; if absent, no public assets are added. |
| `build.out_dir` | `"dist"` | Production output. May not be the repository root or overlap inputs/cache. |
| `build.cache_dir` | `".docforge"` | Persistent state, highlight cache and the dev generation directory. |
| `build.strict` | `true` | When true, soft link/anchor findings fail builds and checks. `--strict` forces it true. When false in production, soft findings are warnings and the build succeeds; unsafe URLs and draft-target links remain hard errors. Dev always reports soft findings as warnings so editing remains fluid. |

`docforge` refuses unsafe paths before reading content:

- Paths must be relative, non-empty, free of `..`, NUL or backslashes, and must
  stay inside the project root after resolving existing symlinks.
- Content, public, output and cache directories must be pairwise disjoint, and
  none may be the project root or inside `.git`.
- Output/cache paths that exist as files, or symlinks escaping the project,
  are errors.

`--out-dir` overrides `build.out_dir`. A relative `--out-dir` is resolved
against the process working directory (not the config directory); an absolute
path outside the project is allowed only if it is not an ancestor of the
project.

## Theme

`docforge` ships **DocForge Glass** as its default theme. Its material system,
responsive layout and tokens are documented in [Theming](theming.md); the
research and design notes are in [DocForge Glass](docforge-glass.md).

| Key | Default | Rules |
|---|---|---|
| `theme.accent` | `"#6366f1"` | 3- or 6-digit hex color, with or without `#`. Normalized to lowercase `#rrggbb`. Link/UI variants are derived to meet WCAG AA against both theme backgrounds. |
| `theme.logo` | unset | Root-relative asset path such as `"/logo.svg"`. Must resolve to a content or public asset; `base_path` is applied. |
| `theme.mode` | `"system"` | `system`, `light`, or `dark`. User choice is stored locally and can override the configured default. |

The generated theme stylesheet and boot/app scripts are content-hashed. Custom
CSS is not loaded by the MVP configuration; the CSS custom properties are
still documented in [Theming](./theming.md).

## Search

`search.enabled` defaults to `true`. Disabling it removes the search trigger,
dialog and Pagefind bundle from generated pages and skips indexing. Changing
the flag changes configuration validation and rebuilds the site completely.

## Navigation

With no `[[nav]]` entries, navigation is automatic:

1. Root-level visible pages become top-level links, sorted by explicit
   `order` (ascending, ordered pages first), then navigation label, title,
   and normalized source path.
2. Top-level folders become collapsible sections. A folder's label is the
   title of its `index.md` page when visible, otherwise a humanized folder
   name. Direct pages and nested folders are sorted together by the same
   `order`, label, path rules; a folder's order is the smallest explicit order
   among its visible pages.
3. Nested folders become nested collapsible sections.

Explicit groups preserve declaration order. Each group must set exactly one of
`items` or `directory`:

- `items` is a list of content-relative page IDs without `.md`, for example
  `"index"`, `"getting-started"`, or `"guide/index"`. A trailing `.md` is
  accepted and stripped.
- `directory` is a content-relative folder, expanded recursively with the same
  deterministic sorting as automatic navigation.

Validation rules:

- Unknown page IDs, unknown directories, empty groups and groups with
  duplicate page assignments are errors (`DF2013`).
- A page may appear only once across all explicit groups and directory
  expansions.
- Hidden pages (`hidden: true`) are omitted from navigation even if listed;
  groups left with no visible pages are errors.
- Draft pages are only available to dev navigation. Listing a draft in a
  production build is a navigation error; in dev it resolves normally.
- Visible pages not covered by explicit entries are appended in an `Other`
  group using automatic nested ordering. If every visible page is covered, no
  `Other` group is generated.

Breadcrumbs, previous/next links and active sidebar state all derive from this
same navigation model. Hidden pages remain directly reachable and searchable,
but have no navigation entry, previous/next links or breadcrumb trail beyond
their own title.

### Focused sidebar for very large trees

When a site has more than 400 visible navigation entries, the sidebar switches
to a focused rendering: the branch containing the current page is expanded in
full, while other sections become links to their first page with a page count.
This keeps a 10,000-page site from embedding a 10,000-link sidebar in every
page; navigation, breadcrumbs and previous/next still use the complete model.
At 400 entries or fewer, the complete collapsible tree is rendered. The full
model (and all validation/navigation semantics) is unchanged.

## Redirects

`redirect_from` is a list of old site-relative routes. Routes are
mount-relative (do not include `base_path`), start with `/`, and end with `/`
(a route without a trailing slash is normalized) or `.html`.

```yaml
redirect_from:
  - /old-installation/
  - /install.html
```

Generated redirect pages contain a meta refresh, a canonical link and a
readable fallback link. Redirect routes may not collide with canonical page
routes, assets, reserved outputs or one another; redirect chains and cycles
are rejected. Redirects are generated for active pages only (non-drafts in
production), and sitemaps exclude them.
