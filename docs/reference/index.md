---
title: Reference
description: Command, configuration and diagnostic references for docforge 0.1.0.
sidebar_label: Overview
order: 0
---

The reference pages describe stable external contracts. Version-specific
implementation details belong in the guides and `DECISIONS.md`.

:::cards
:::card title="CLI reference" href="../guide/cli.md"
Every command, option, output stream, exit code and server endpoint.
:::
:::card title="Configuration reference" href="../guide/configuration.md"
All TOML keys, defaults, validation rules and navigation semantics.
:::
:::card title="Diagnostics" href="./diagnostics.md"
Stable `DFxxxx` codes, their meaning and how to resolve them.
:::
:::

## Compatibility

- **Configuration:** TOML only; unknown keys are rejected.
- **Content:** `.md` only with CommonMark + GFM and the documented directive
  extension; `.mdx` is explicitly unsupported.
- **Routing:** canonical page routes end in `/`; output is static HTML with
  directory-index files.
- **Search:** Pagefind 1.6 native Rust indexing plus Pagefind's modular browser
  runtime, bundled at `/pagefind/`.
- **Theme assets:** generated CSS/JS filenames change whenever their contents
  change; do not hardcode hashes outside generated pages.
- **Manifest:** `.docforge-manifest.json` schema 1; external tools may read it
  but should not edit generated files if they want `preview`/`clean`/incremental
  reuse to keep passing verification.

## Version

This documentation describes docforge 0.1.0. The project uses semantic
versioning for the CLI, config schema and cache schema. Cache schema changes
cause safe misses; they never reuse incompatible intermediate data.
