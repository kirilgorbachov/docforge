---
title: Incremental builds
description: Fingerprints, dependency classes, cache verification and safe staged publication.
order: 70
---

Incremental correctness is defined by one rule: a warm or edited build must
produce the same site, search behavior and link-validation result as a clean
build. Performance only matters after that.

## What is cached

The persistent cache lives in `build.cache_dir` (`.docforge/` by default):

| Artifact | Purpose |
|---|---|
| `state-build-<hash>.json` | Per-output-directory production state: config/framework hashes, target, document hashes and metadata, headings, link audits/issues, asset hashes and the output manifest. |
| `state-dev-<hash>.json` | The same for `.docforge/dev-site/`. |
| `highlights.json` | Memoised highlighted code keyed by language + source + highlighter cache version. Shared safely through atomic writes. |
| `dev-site/` | Last coherent dev generation. |
| `build.lock`, `dev.lock` | Exclusive build ownership; a second concurrent build using the same cache is refused with `DF6005`. |

`--no-cache` bypasses reading and writing all of these and performs a full build.
Cache schema, compiler version, config hash and framework-asset hash participate
in state compatibility. A corrupt or stale state file is discarded with a
`DF6006` warning and rebuilt.

## Fingerprint classes

Build classification recomputes content hashes for every Markdown page and
asset on every invocation. Modification times are never used for correctness.
The first matching class wins:

1. **Warm no-change** — config, framework, output target, document hashes and
   asset hashes match the stored state. The output manifest and every output
   file hash are verified. All pages and the search bundle are reused without
   rendering or writing.
2. **Body-only edit** — exactly one or more existing pages changed content,
   their metadata is identical to cached metadata, and the set of pages/assets
   is unchanged. Only changed active pages are rendered. Unchanged output files
   are reused via hard links (copy fallback). Link validation uses cached
   audits/headings plus new ones. Pagefind is rebuilt from changed HTML plus
   unchanged verified HTML when any active page changed. An edit only to a
   draft inactive in production updates state and reuses output/search.
3. **Asset-content change** — asset keys are unchanged but one or more hashes
   differ. Pages and search are reused; changed assets are copied and the
   manifest updated. Link targets and fixtures remain valid because asset keys
   and routes did not change. (A change to `theme.logo` or config is class 5.)
4. **Full rebuild** — anything else: first build, missing/corrupt cache,
   configuration/theme/framework/compiler change, output target change, added
   or removed pages or assets, any frontmatter/route/title/order/nav/draft/
   hidden/redirect change, or unverifiable previous output. Every active page
   is parsed and rendered again; syntax highlighting still reuses persisted
   block results. Pagefind is rebuilt.

Examples:

| Edit | Result |
|---|---|
| Change a paragraph or code block in one page | Class 2 |
| Change a page's title, `order`, `slug`, `draft`, `hidden`, `redirect_from`, or add/delete a page | Class 4 |
| Replace `logo.svg` contents, same path | Class 3; HTML/search unchanged |
| Add a new public image or remove an asset | Class 4 (new link targets may resolve or break) |
| Change accent, logo path, nav, site title/url, search on/off, strict mode | Class 4 |
| Touch a file without changing bytes (or set the same mtime with new bytes) | Content hashes decide; only real changes rebuild |
| Delete/corrupt a file in `dist/` | Verification fails, or state is repaired by a full rebuild; extras are refused as `DF6002` |
| Corrupt `state-*.json` or `highlights.json` | Warning `DF6006`; full rebuild / re-highlight |

We do not claim end-to-end O(1) rebuilds. Every build hashes inputs and verifies
prior artifacts; global metadata, search indexing and asset hashing remain
proportional to their inputs. JSON reports expose `cache_hits`, `parsed_pages`,
`rendered_pages`, `reused_pages`, `files_written`, `files_reused`,
`search_rebuilt` and `invalidation`, so a rebuild's work can be audited.

## Dependency and invalidation model

- A page's immutable record contains its source ID, input hash, resolved
  metadata, headings/anchors, link audits and issue records. The global link
  index and anchor map come from active pages.
- Heading or anchor changes in a body edit revalidate all cached link audits.
  A removed anchor referenced by any page fails validation before publication.
- Any metadata change that can alter global navigation is treated broadly: all
  pages are re-rendered. This is deliberate; an incorrect narrow invalidation
  would silently desynchronise breadcrumbs, sidebar order or previous/next.
- Code highlighting is memoised per block by content, language and highlighter
  version, so a full rebuild after a global edit still avoids re-tokenising
  unchanged code blocks.
- Pagefind indexing is currently full whenever active HTML changes. Its cost is
  counted in search timing; benchmarks report HTML-ready and search-ready
  separately.

## Verification and safe publication

Production output is never edited in place. A build:

1. Validates content, routes, navigation, anchors and links in memory. Any
   error stops before output is touched.
2. Builds a staging directory next to the output directory and writes or
   hard-links the complete desired file set.
3. Computes a BLAKE3 manifest for every generated file and writes
   `.docforge-manifest.json`.
4. Moves the previous output to a backup, renames the staging directory into
   place, and removes the backup. If promotion fails, the previous directory
   is restored.

The staging directory is marked as docforge-owned while in progress. A stale
unowned staging or backup path is refused, not deleted. The output directory
is only ever replaced if it is empty or had a valid docforge manifest with no
unexpected files. A failed validation, render, search-index or publish step
leaves the last successful output active.

Filesystem caveats: a directory swap is implemented with two renames. Crash
recovery between them is not guaranteed by every filesystem or on Windows when
files are open; docforge does not promise atomic replacement of non-empty
directories on all platforms. It does promise that it will not report success
until promotion completes, and it refuses paths it cannot verify. Preview and
clean verify the manifest and hashes before serving or deleting.

## Determinism

- Traversal, rendering, manifest keys, sitemap routes and diagnostics are
  sorted deterministically.
- Production HTML contains no build timestamps, random IDs, absolute
  filesystem paths or machine-specific metadata.
- Output manifests are ordered maps; hashed asset names derive from content.
- Incremental vs clean equivalence is tested for body edits, search results,
  delete/rename and asset changes on fixtures. Pagefind artifacts are tracked
  by hash; their internal file names are content-hash based. Any unavoidable
  third-party nondeterminism must be documented and tested for equivalent
  results rather than masked.

## Measured expectations

The absolute targets in `SPECS.md` are release gates, not claims. The repository
contains a deterministic fixture generator and benchmark runner. `BENCHMARKS.md`
records the machine, versions, raw samples, medians/dispersion and which gates
were met or missed. Warm measurements never skip input/artifact verification.
