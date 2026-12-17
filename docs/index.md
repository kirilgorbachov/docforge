---
title: Documentation at native speed
description: The Rust-native documentation framework for Markdown repositories — now in DocForge Glass, a luminous default theme that keeps your content first.
sidebar_label: Overview
order: 0
---

**docforge** turns Markdown in your repository into a fast, responsive,
searchable documentation site. You need a native executable, your docs and an
optional TOML file. There is no Node.js build stack, no hydration runtime and
no external service.

This site is rendered by the same `docforge` binary you can install today —
including **DocForge Glass**, the new default theme. Every page, callout, tab
and search result you see is produced by the compiler described in these
guides.

:::tip title="Read this site as a test"
The documentation you are reading is built by `docforge build` in this
repository. Run `docforge check` after editing it; the same link, anchor,
navigation and directive validation protects this site.
:::

## Start here

:::cards
:::card title="Getting started" href="./getting-started.md"
Install the CLI, scaffold a project and ship your first docs site.
:::
:::card title="DocForge Glass" href="./guide/docforge-glass.md"
Principles, the material recipe and a live specimen.
:::
:::card title="Components" href="./guide/components.md"
Callouts, tabs, steps, cards and code in their new skins.
:::
:::card title="Configuration" href="./guide/configuration.md"
Every TOML key, its default and validation rules.
:::
:::card title="Incremental builds" href="./guide/incremental-builds.md"
Cache keys, invalidation and safe publication.
:::
:::

## Designed to disappear

DocForge Glass treats the interface as a calm layer above the page. A floating
glass rail, an open sidebar and a compact contents inspector hold navigation
and search; article text, code and illustrations stay on quiet satin surfaces.
The result is an interface that feels present when you need it and fades away
when you are reading.

It is original work, designed for the web: system fonts, no external assets,
accessible light and dark modes, and motion that respects your settings.
[Read the design notes](./guide/docforge-glass.md) for the research, the
principles and the material recipe.

## What is in the box

| Area | What you get |
|---|---|
| Compiler | CommonMark + GFM, frontmatter, deterministic routing, link and anchor checks |
| Components | Notes, tips, warnings, dangers, tabs, steps, cards, build-time highlighting |
| Theme | DocForge Glass: floating glass navigation, satin content, light/dark/system modes |
| Search | Local Pagefind index built in-process; lazy, keyboard-driven dialog |
| Performance | Parallel parsing and rendering, persistent hashes, dependency-aware invalidation |
| Reliability | Verified output, staged publication with rollback, content-hash cache keys |
| Deployment | Plain static HTML, base-path support, sitemap/robots when a site URL is set |

## A small example

````markdown
---
title: Installation
description: Install the CLI and verify the version.
order: 20
sidebar_label: Install
---

## Requirements

- Linux, macOS or Windows

## Install

```sh
cargo install docforge --locked
```
````

That file becomes `/installation/` with a generated title, breadcrumbs, a
table of contents, active navigation state and a search record. Rename it or
change `slug` and outgoing links are rewritten or rejected before anything is
published.

## The product promise

The compiler is written in Rust, but the promise is not about the language.
It is that **correctness comes before speed, and speed is measured**. Clean
builds must equal incremental builds, cache and output corruption must be
detected rather than trusted, and a failed build must never replace the last
good site.

Read [Incremental builds](./guide/incremental-builds.md) for the invalidation
model, and see the repository's `BENCHMARKS.md` for measured results on the
reference workloads. Performance claims in this project are always tied to
reproducible commands, hardware, versions and raw data.

## Explore the guides

- [Command-line interface](./guide/cli.md) — every command, option and exit code.
- [Markdown and frontmatter](./guide/markdown.md) — authoring rules and routing.
- [Search](./guide/search.md) — how the Pagefind bundle is built and loaded.
- [DocForge Glass](./guide/docforge-glass.md) — research, material recipe and a live specimen.
- [Theming](./guide/theming.md) — design tokens, modes and accessibility.
- [Deployment](./guide/deployment.md) — static hosting, base paths and CSP.
- [Diagnostics reference](./reference/diagnostics.md) — stable error codes and fixes.
