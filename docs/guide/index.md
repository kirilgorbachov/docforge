---
title: Guides
description: Task-focused guides for authoring, configuring, building and shipping documentation.
sidebar_label: Overview
order: 0
---

These guides go deeper than a quick start. Each one describes the behaviour the
compiler implements today, including its failure modes.

## Choose a guide

:::cards
:::card title="Components" href="./components.md"
Every directive: callouts, tabs, steps, cards and build-time highlighted code.
:::
:::card title="Markdown & routing" href="./markdown.md"
Frontmatter, GFM, autolinks, raw HTML, links, anchors, slugs and redirects.
:::
:::card title="Configuration" href="./configuration.md"
All TOML keys and defaults, path safety, URLs and navigation derivation.
:::
:::card title="Command line" href="./cli.md"
`init`, `dev`, `build`, `preview`, `check`, `clean`, options and exit codes.
:::
:::card title="Incremental builds" href="./incremental-builds.md"
Fingerprints, cache keys, invalidation classes and safe publication.
:::
:::card title="Search" href="./search.md"
Pagefind indexing, lazy loading, keyboard behaviour and limitations.
:::
:::card title="Theming" href="./theming.md"
Design tokens, modes, responsive layout and accessibility commitments.
:::
:::card title="Deployment" href="./deployment.md"
Static hosting, base paths, caching, security headers and CI.
:::
:::

## Principles that shape the behaviour

- **Docs are code.** Markdown and one TOML file are the source of truth. No
  database or CMS is required.
- **Static first.** Production never depends on an application server.
- **Fail safely.** Validation errors abort before publication. Output is staged,
  verified and swapped with rollback.
- **Measure.** Warm and cold builds are timed separately, and incremental
  output is tested against clean output.

:::warning title="Production excludes drafts"
Pages with `draft: true` are rendered in dev with a banner and are indexed in
dev search. Production builds omit them; a link to a draft is a hard error.
:::
