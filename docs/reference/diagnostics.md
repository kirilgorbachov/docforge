---
title: Diagnostics
description: Stable docforge diagnostic codes, severity, likely causes and fixes.
order: 10
---

Diagnostics are printed to stderr in human mode, and included in the `--json`
report with `code`, `severity`, `message`, optional project-relative `path`,
`line`, `column` and `hint`. `DFxxxx` codes are stable identifiers; new
codes may be added in minor releases.

## General and I/O

| Code | Meaning | Usually means |
|---|---|---|
| `DF0001` | I/O or filesystem error | A source file could not be read/written, or a directory could not be created. Check permissions and paths. |
| `DF0002` | Internal/build infrastructure error | Worker-pool or unexpected compiler failure; report with `--verbose` output. |
| `DF0003` | No publishable documents | Content directory empty, or every page is a draft in production. Add/publish a page. |

## Configuration (`DF1xxx`)

| Code | Meaning | Fix |
|---|---|---|
| `DF1001` | Config file not found for `--config` | Check the path, or omit `--config`. |
| `DF1002` | Config read error | Check file permissions and encoding. |
| `DF1003` | TOML syntax/type error | Fix the reported line; values and table structure must match the schema. |
| `DF1004` | Unknown configuration key | Unknown keys are errors to prevent silent typos. Remove or correct the key. |
| `DF1005` | Invalid configuration value | Check URLs, accent hex, mode, language, edit-url placeholder, title/description. |
| `DF1006` | Invalid or overlapping directories | Paths are relative, inside the project, not root/.git, and content/public/out/cache must be disjoint. |
| `DF1007` | Invalid `[[nav]]` group | Each group needs a label and exactly one of `items`/`directory`; items must be content-relative page IDs. |

## Content, frontmatter and routing (`DF2xxx`)

| Code | Meaning | Fix |
|---|---|---|
| `DF2001` | Content directory missing/unreadable | Create `content_dir` or correct the config. |
| `DF2002` | Source is not valid UTF-8 | Save as UTF-8; the invalid byte offset is reported. |
| `DF2003` | YAML frontmatter syntax/unterminated | Close frontmatter with `---`; fix YAML indentation/typos. |
| `DF2004` | Invalid frontmatter field/type/unknown key | Supported keys: title, description, order, sidebar_label, slug, draft, hidden, redirect_from. |
| `DF2005` | `.mdx` file in content | Rename to `.md` and remove JSX/imports; use supported Markdown/directives. |
| `DF2006` | Duplicate route | Two pages generate the same route (case-folded). Rename a file or change `slug`. |
| `DF2007` | Invalid canonical route | Route must start/end with `/`; check slug/route internals. |
| `DF2008` | File exceeds size limit | Markdown ≤4 MiB; assets ≤64 MiB. Split or shrink. |
| `DF2009` | Symlink in content/public | Replace with real files/folders; symlink escapes are not followed. |
| `DF2010` | Reserved output collision | Route/asset/redirect claims a reserved output path or file/directory conflict (`assets/`, `pagefind/`, `404.html`, `sitemap.xml`, `robots.txt`, manifest, `.nojekyll`). Rename it. |
| `DF2011` | Invalid metadata value | Empty title/sidebar_label or multi-line metadata. |
| `DF2012` | Invalid redirect | Route invalid, duplicate, collides with page/redirect, chain/cycle, or target inactive. |
| `DF2013` | Invalid navigation | Unknown page/directory, empty group, duplicate explicit page, draft in production nav. |

## Directives (`DF3xxx`)

| Code | Meaning | Fix |
|---|---|---|
| `DF3001` | Unknown directive | Use note, tip, warning, danger, tabs, tab, steps, cards, card. |
| `DF3002` | Malformed or disallowed attribute | Use `key="value"` with only documented key(s); quote and escape values. |
| `DF3003` | Unclosed directive | Add `:::` closers; close the most recent open directive first. |
| `DF3004` | Unexpected `:::` closer | Remove extra closer or add matching opener. A literal line must be escaped `\:::` or fenced. |
| `DF3005` | Nesting too deep | Maximum directive depth is 16. Flatten the structure. |
| `DF3006` | Misplaced/nested directive structure | `tab` only directly in `tabs`; `card` only in `cards`; tabs/cards contain only their children; no directives inside a card. |
| `DF3007` | Missing required child/attribute | `tab` needs `title`; `card` needs `title` and `href`; `tabs`/`cards` need at least one child. |
| `DF3008` | Malformed steps | Steps needs `### Step title` sections; no text before the first step or outside steps content. |

## Links and assets (`DF4xxx`–`DF5xxx`)

| Code | Meaning | Fix |
|---|---|---|
| `DF4001` | Unresolved local link/image | Check path, extension and source-relative resolution; use `.md` for pages. |
| `DF4002` | Missing heading anchor | Link to an existing heading ID; duplicates receive `-1`, `-2`, … |
| `DF4003` | Link targets a draft in production | Publish the draft or remove the link. Hard error even when non-strict. |
| `DF4004` | Unsafe/unsupported URL scheme or malformed URL | Use https/http/mailto/tel (images http/https only); no javascript:, data:, file:, `//`, raw whitespace or control characters. Hard error. |
| `DF4005` | Image resolves to a page, not an asset | Use an image file under `public/` or the content directory. |
| `DF4006` | Reserved for ambiguous link resolution | Current resolver uses deterministic priority; report if encountered. |
| `DF4007` | Link targets `.mdx` | Unsupported; rename the target to `.md`. |
| `DF5001` | Unsafe asset path/name | Remove backslashes, control bytes, `.git` paths or non-UTF-8 names. |
| `DF5002` | Active HTML asset rejected | HTML must be authored as Markdown pages; binaries/assets only. |
| `DF5003` | Asset collision | Content and public assets map to the same output path; rename one. |
| `DF5004` | Logo asset missing | `theme.logo` must resolve to a public/content asset path. |

Soft link/anchor findings (`DF4001`, `DF4002`, `DF4005`, `DF4007`, and some
`DF4006` cases) become errors when `build.strict = true` (the default) in
production/check. `DF4003`, `DF4004` and URL-path escape failures are always
errors. Dev reports soft findings as warnings so an edit is not blocked by a
work-in-progress link, while hard errors keep the last good preview.

## Cache, output and clean (`DF6xxx`)

| Code | Meaning | Fix |
|---|---|---|
| `DF6001` | Output not owned by docforge | Non-empty directory without a valid manifest, or a path that is a file. Use an empty/new `--out-dir`, or move unrelated files. |
| `DF6002` | Unexpected output files/symlink | Move unrelated files out or run safe `clean` for framework files. Docforge refuses to delete what it does not own. |
| `DF6003` | Clean refused | Output/cache failed verification, contains unknown cache entries, or cache is busy. Resolve and retry. |
| `DF6004` | Publish or staging I/O failure | Check permissions/disk; previous output is restored where possible. |
| `DF6005` | Cache locked by another process | Wait for the other build/dev, or use a different cache directory. |
| `DF6006` | Cache/output verification warning | Corrupt state/highlight cache/output was detected; safe rebuild/re-highlight was performed or attempted. |

## Search, server and scaffolding (`DF7xxx`–`DF9xxx`)

| Code | Meaning | Fix |
|---|---|---|
| `DF7001` | Pagefind indexing failed | No output replaced; inspect Pagefind error; ensure pages contain indexable text. |
| `DF8001` | Server bind failure | Port in use or invalid host; use another port or `--port 0`. |
| `DF8002` | Preview output missing/corrupt | Run `docforge build`; preview never rebuilds. |
| `DF8003` | Server I/O or structural dev change | Restart dev after changing base_path/content/public/cache paths. |
| `DF8004` | File watcher failure | Check directory permissions/existence and restart. |
| `DF9001` | Init refused due to collisions | Nothing was written. Choose a new directory, move files aside, or explicitly pass `--force`. |
| `DF9002` | Init target invalid | Target exists and is not a directory; pass a directory path. |
