---
title: Documentation people enjoy reading
description: A complete starter showing docforge's routing, navigation, theme, components and search.
sidebar_label: Overview
---

Welcome to **My Project**. This starter is a working documentation site: it has
automatic navigation, a responsive theme, build-time syntax highlighting and
fully local search — with no JavaScript build stack.

:::tip title="Ready in seconds"
Run `docforge dev`, edit a Markdown file, and your browser updates. Everything
is plain files in your repository.
:::

## Where to go next

:::cards
:::card title="Getting started" href="./getting-started.md"
Install the CLI, write your first page and run a build.
:::
:::card title="Components" href="./guide/components.md"
Callouts, tabs, steps, cards and code blocks — every supported component.
:::
:::card title="API reference" href="./api/index.md"
A realistic reference page with tables, tabs and structured endpoints.
:::
:::

## How this site is built

1. Markdown and YAML frontmatter live in `docs/`.
2. `docforge build` parses pages in parallel, resolves links and navigation,
   highlights code at build time, and writes complete static HTML to `dist/`.
3. A compact Pagefind index is generated in the same build. Search is lazy:
   it is only downloaded when a reader opens the search dialog.

There are no Node.js packages, hydration bundles or external services required
to build or serve the result.

## Try the search

Press <kbd>Ctrl</kbd>+<kbd>K</kbd> (or <kbd>⌘</kbd>+<kbd>K</kbd> on macOS), type
`accent` or `cargo install`, and use the arrow keys to pick a result.
