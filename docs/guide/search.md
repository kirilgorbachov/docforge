---
title: Search
description: How the local Pagefind bundle is generated, loaded lazily and queried from the keyboard-driven dialog.
order: 60
---

Search is local, static and offline. Pagefind 1.6 indexes rendered page HTML
through its Rust API during `docforge build`; the resulting runtime, WebAssembly
and index files are written under `/pagefind/`. There is no search service and
no Node.js dependency.

## What is indexed

Only the article body is indexed. It contains the generated page title,
description and rendered Markdown; sidebar, breadcrumbs, table of contents,
page footer and the raw-code copy source are excluded. Drafts are not indexed
in production. Dev builds include visible drafts and their banner is ignored.

Pagefind metadata supplies:

- `title` and `breadcrumb` (from the generated page header), and
- section results from H2–H6 headings, so a result can deep-link to an anchor.

Code fences are searchable as text, including identifiers such as `Vec<String>`
and `HTTP 401`. The index is language-aware: the configured `<html lang>` is
used by Pagefind to choose its stemmer when available. Unsupported languages
fall back to Pagefind's generic tokenizer; stemming is then unavailable.

## Runtime behaviour

- Search code is loaded lazily on first open. No Pagefind script or WASM is
  requested during initial page load, keeping the initial JavaScript budget
  limited to boot + theme application code.
- `Ctrl+K`/`Cmd+K` toggles the dialog; `/` opens it when focus is not already
  in a typing control. `Escape` closes it and restores focus to a sensible
  opener (the search trigger when the dialog was opened from page content).
- Input is debounced (120 ms) and stale responses are discarded. The dialog
  has explicit idle, loading, empty, error+retry and result states.
- Results show a breadcrumb eyebrow, page title, highlighted excerpt and
  section links when Pagefind returns them. Every result and section is a real
  same-origin link; Ctrl/Cmd-click and open-in-new-tab work. Selecting a
  result closes the dialog before navigating, including in-page fragments.
- `ArrowDown`/`ArrowUp` move the active option, `Enter` opens it, `Home`/`End`
  style focusing remains in the input. `aria-activedescendant`,
  `aria-selected`, `aria-expanded` and a live status region are updated.
- Search data is never assigned with `innerHTML`. Titles/breadcrumbs are text
  nodes. Pagefind's excerpt is split only on its own `<mark>` tags; all other
  text is decoded with a fixed entity set and inserted as text nodes. Result
  URLs must be same-origin HTTP(S) before navigation.
- Pages have no search UI when `search.enabled = false`.

## Base paths

Pagefind is imported from `{base_path}pagefind/pagefind.js` and initialised with
`basePath: "{base_path}pagefind/"`. The Rust indexer receives mount-relative
routes (`/guide/setup/`); Pagefind's runtime prepends its base URL, producing
`/docs/guide/setup/` when `base_path = "/docs/"`. This avoids double-prefixing
the base path in search links and is covered by a base-path browser test.

## Generations, caching and limits

- A production full build rebuilds the Pagefind index. A warm body-only edit
  re-renders affected pages, reuses unchanged HTML from the verified previous
  generation for search input, and rebuilds the index in the same staged
  generation. `search_rebuilt` and separate `search` timings appear in JSON.
- An asset-content-only change or a body edit restricted to a draft that is
  inactive in production leaves HTML unchanged and reuses the previous search
  bundle. Asset-set changes and configuration/framework changes trigger a full
  build and reindex.
- Dev uses fewer fragment files (`max_fragments = 20`) so repeated rebuilds
  write less; dev includes drafts.
- Pagefind output is content-hashed internally and tracked in the docforge
  output manifest. Every file is verified before reuse or preview. Search
  behavior equivalence between incremental and clean builds is tested; if a
  future Pagefind release introduces unavoidable byte-level nondeterminism it
  must be documented and isolated rather than hidden.

The benchmark harness reports HTML-ready and search-ready separately. Search is
not disabled or silently omitted for one framework in comparative benchmarks;
baseline search differences are recorded in the benchmark method.

## Known limitations

- Tokenization, stemming and CJK word segmentation are Pagefind's. Phrase
  queries and boolean operators are not exposed in this MVP dialog; a plain
  query is matched with AND-like Pagefind semantics.
- The stock Pagefind UI bundles are deliberately not emitted. The search
  dialog is docforge's own UI on Pagefind's modular JS API.
- There is no cross-device index; search is local to the deployed static site.
- `excerptLength` and result count are fixed at Pagefind defaults and 8 page
  results respectively. Section links are capped at four per page result.
