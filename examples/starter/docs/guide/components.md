---
title: Components
description: Callouts, tabs, steps, cards, code blocks and GFM, all authored in declarative Markdown.
order: 10
---

Components are plain Markdown containers. They are parsed structurally at
build time — no MDX, JSX or executable templates are involved.

## Callouts

Use a title to give a callout a more specific heading.

:::note title="Important"
Notes highlight useful context that is not strictly required.
:::

:::tip
Use a tip for a shortcut, a recommendation, or an expert trick.
:::

:::warning
Warnings flag something that may cause problems if ignored.
:::

:::danger
Danger is for destructive operations and data-loss risks.
:::

## Tabs

Tabs render accessible keyboard controls and remain readable without
JavaScript: every panel is shown with its title.

:::tabs
:::tab title="macOS"
```bash
brew install example
```
:::
:::tab title="Linux"
```bash
cargo install example
```
:::
:::tab title="Windows"
```powershell
winget install example
```
:::
:::

## Steps

Write each step as a level-three heading inside `:::steps`.

:::steps
### Install
Install the CLI with Cargo or a platform package.
### Configure
Create `docforge.toml` beside your `docs/` directory.
### Deploy
Run `docforge build` and upload `dist/` to your static host.
:::

## Cards

Cards render as ordinary links. This whole card is clickable.

:::cards
:::card title="Search" href="./index.md#choose-a-guide"
Local full-text search with keyboard navigation and section results.
:::
:::card title="Markdown" href="/getting-started/"
CommonMark plus GFM tables, task lists, strikethrough, autolinks and footnotes.[^1]
:::
:::

## Code blocks

Code is highlighted at build time, with a copy button and raw source preserved
for copying. Unknown languages safely fall back to plain text.

```rust
fn main() {
    let greeting = "Hello, docs!";
    println!("{greeting}");
}
```

```typescript
type Result<T> = { ok: true; value: T } | { ok: false; error: string };
const answer: Result<number> = { ok: true, value: 42 };
```

```bash
cargo install docforge --locked
docforge build --timings
```

## GitHub Flavored Markdown

| Feature | Supported | Notes |
|---|:---:|---|
| Tables | Yes | Optional column alignment |
| Task lists | Yes | Disabled checkboxes, readable with no JS |
| Strikethrough | Yes | `~~old~~` → ~~old~~ |
| Autolinks | Yes | Plain `https://example.com` and email addresses |
| Footnotes | Yes | Keep definitions at the end of the page |

- [x] Write the page
- [x] Build the site
- [ ] Share the link with your team

Visit <https://example.com> or write <docs@example.com>. A bare URL such as
https://example.com/guides is linked automatically as well.

## Plain HTML is escaped

Raw HTML is never executed. A line such as `<div onclick="run()">` is displayed
as literal text, not markup. Use declarative directives for richer layouts.

[^1]: Footnote definitions belong at the end of the Markdown file.
