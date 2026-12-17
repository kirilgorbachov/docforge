---
title: Getting started
description: From an empty folder to a deployable documentation site.
order: 10
---

You need a single native `docforge` executable. There is no npm install step.

## Install the CLI

```bash
cargo install --path . --locked
docforge --version
```

If you are working from a checkout of this starter, run
`cargo install --path ../.. --locked` from the repository root instead.

## Start the development server

```bash
docforge dev
```

Open <http://127.0.0.1:3000>. The server watches `docs/`, `public/` and
`docforge.toml`, rebuilds incrementally, and reloads the page over
server-sent events. Invalid edits keep the last good preview visible and show
diagnostics in the browser and terminal.

## Build for production

```bash
docforge build
docforge preview
```

`dist/` is a complete static site. Upload it to any static host. Use
`docforge check` in CI to validate configuration, frontmatter, directives,
routes, navigation, links and heading anchors without writing output.

## Your first edit

Create `docs/guide/hello.md`:

```markdown
---
title: Hello, docs
---

## A new heading

Write normal Markdown, add a [link](../getting-started.md), and save.
```

The page is routed to `/guide/hello/` automatically. Add it to navigation with
`directory = "guide"` in `docforge.toml`, or let the automatic **Other** group
pick it up.

:::note title="Frontmatter at a glance"
`title`, `description`, `order`, `sidebar_label`, `slug`, `draft`, `hidden` and
`redirect_from` are supported. Unknown keys are hard errors, so typos never
fail silently.
:::

## Next steps

- Explore every [component](./guide/components.md).
- Read the [API reference](./api/index.md) for a realistic multi-section page.
- Deploy `dist/` to GitHub Pages, Cloudflare Pages, Netlify or any static host.
