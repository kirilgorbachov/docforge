---
title: Command line
description: Commands, options, output conventions, diagnostics and exit codes.
order: 30
---

`docforge --help` and `docforge <command> --help` always describe the installed
binary. The CLI never downloads anything and requires no Node.js runtime.

## Commands

| Command | Contract |
|---|---|
| `docforge init [path]` | Scaffold the embedded starter offline. Refuses collisions by default and writes nothing if any occur. `--force` overwrites only scaffold paths. |
| `docforge dev` | Build a dev generation into `.docforge/dev-site/`, serve it, watch inputs, rebuild affected pages and notify browsers over SSE. |
| `docforge build` | Produce complete production output and the search bundle in `dist/` (or `--out-dir`), reusing persistent cache state. |
| `docforge preview` | Verify and serve existing production output exactly as built. Never rebuilds, never adds dev status/SSE. |
| `docforge check` | Validate config, content, routes, navigation, links and anchors by rendering all active pages in memory. Writes nothing. |
| `docforge clean` | Remove verified framework-owned production output, dev output and known cache entries. Refuses unsafe paths, extras and changes. |

### Common options

These may appear before or after the subcommand:

| Option | Effect |
|---|---|
| `--config <path>` | Use this TOML file; its parent is the project root. Without it, `./docforge.toml` is used if present, otherwise defaults apply in the current directory. |
| `--verbose` | Print invalidation reasons, cache counts and stage timings; conflicts with `--quiet`. |
| `--quiet` | Suppress progress and warnings; errors still print. |
| `--json` | Write one JSON document to stdout. Human diagnostics move inside that report; stderr stays quiet for machines. |

### Build options

| Option | Effect |
|---|---|
| `--out-dir <dir>` | Override `build.out_dir`. Relative paths resolve against the working directory. |
| `--threads <n>` | Bounded worker threads for parsing and page rendering (1–1024). Default: available parallelism. Highlighter state is shared immutably. |
| `--no-cache` | Do not read or write persistent state/highlight caches. Complete output is still produced. |
| `--strict` | Force `build.strict = true` for this invocation. |
| `--timings` | Print stage timings (also part of `--json`). |

`dev` accepts `--threads`, `--no-cache`, `--timings`, `--host` and `--port`.
`check` accepts `--threads`, `--strict` and `--timings`. `preview` accepts
`--host`, `--port` and `--out-dir` (to preview an alternate build).

### Server options

Defaults are `--host 127.0.0.1 --port 3000`. Binding to a non-loopback address
is only done when explicitly requested; dev prints a warning when it happens.
Use `--port 0` to let the OS choose a port and report the actual URL.

## Output and exit codes

- Normal human output goes to **stderr**. `--json` is the only thing written
  to stdout, and it includes `command`, `ok`, diagnostics, statistics and
  timings.
- Exit code `0`: success (warnings may be present).
- Exit code `1`: config, content, validation, build, clean or server failure.
- Exit code `2`: command-line usage error from the argument parser.
- A failed build never prints success and leaves the previous output intact.
  Error records include stable codes, project-relative source paths and
  line/column where available.

Example JSON shape (abridged):

```json
{
  "command": "build",
  "ok": true,
  "mode": "production",
  "pages": 42,
  "cache_hits": 40,
  "parsed_pages": 2,
  "rendered_pages": 2,
  "reused_pages": 40,
  "files_written": 18,
  "files_reused": 43,
  "search_rebuilt": true,
  "invalidation": ["body-only edit in 2 page(s)"],
  "timings_ms": {"compile": 1.2, "render": 14.7, "search": 36.0, "publish": 8.1, "total": 67.4},
  "diagnostics": []
}
```

## Development server behaviour

- Default dev output is `.docforge/dev-site/`, separate from production
  `dist/`. Drafts render with a banner and are searchable in dev.
- Content, public assets and the config file are watched recursively; editor
  temp files, output and cache directories are ignored. Saves are debounced
  for roughly 50 ms of quiet.
- Generations are serialized. A rebuild publishes a complete staged directory
  before SSE clients receive `reload`.
- Failed edits keep the last good preview. The terminal prints source-linked
  diagnostics; browsers receive a dismissible overlay built from the same
  records. Fixing the edit rebuilds and reloads.
- `GET {base_path}__docforge/events` is the SSE endpoint and
  `GET {base_path}__docforge/status` returns `{generation, ok, errors}`. These
  paths exist only in dev and are reserved in production.
- Config edits hot-reload. Structural changes to `site.base_path`,
  `build.content_dir`, `build.public_dir` or `build.cache_dir` require a dev
  restart; the server reports a diagnostic instead of silently mixing
  generations. Other changes apply on the next rebuild.
- Port conflicts produce an actionable error before serving. Ctrl+C shuts the
  listener down gracefully.

## Check, clean and preview semantics

`check` always uses production inclusion rules: drafts are parsed and their
frontmatter/directives validated, but only active pages are rendered and linked.
A link to a draft is an error. It does not inspect or modify output, build
Pagefind, or write cache.

`preview` requires a valid manifest and verifies every listed file hash before
serving. If output is missing, corrupt or has unexpected files, it exits with a
diagnostic and tells you to build; it never repairs output silently.

`clean` refuses before deleting anything when:

- output is non-empty without a valid manifest, contains files not listed in
  the manifest, or fails manifest verification;
- the cache directory contains unknown entries or symlinks;
- dev output fails verification; or
- another build holds the cache lock.

Only after all checks pass does it remove manifest-listed output files, verified
dev output and known cache entries. Cache entries include state files,
`highlights.json`, lock files and the dev-site generation.
