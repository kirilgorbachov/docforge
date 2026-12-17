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
:::card title="Markdown" href="./markdown.md"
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

## Directive grammar

Directives are a small declarative container syntax parsed structurally before
Markdown rendering. Only the names and attributes below exist; there is no
expression evaluation, templating or plugin execution.

```text
directive     := note | tip | warning | danger | tabs | tab | steps | cards | card
opener        := ≤3 spaces ":::" name *( SP/TAB attr ) [ SP/TAB ] NL
closer        := ≤3 spaces ":::" *SP NL
name          := ASCII_LETTER *( ASCII_ALNUM | "_" | "-" )
attr          := key "=" ( '"' quoted '"' | "'" quoted "'" )
key           := "title" | "href"
quoted        := * ( escaped-char | any char except matching quote )
escaped-char  := "\\" ( "\\" | '"' | "'" | "n" | "t" | "r" )
```

- **Indentation:** up to three spaces before `:::` is allowed and not
  significant. Four or more spaces are Markdown indented code, so directives
  there are literal. Lines inside backtick/tilde fenced code blocks are always
  literal.
- **Closing rule:** a line containing `:::` (up to three leading spaces,
  optional trailing spaces) closes the **most recently opened** directive. A
  closer with no open directive, or a leftover open directive at EOF, is an
  error with source location.
- **Literal escaping:** prefix a line with `\:::` to show `:::` literally via
  Markdown's backslash escape. Inline code spans and fenced/indented code
  blocks are already ignored.
- **Attributes:** always quoted, with `\"`, `\'`, `\\`, `\n`, `\t`, `\r`
  escapes. Unknown keys, duplicate keys, unquoted values, missing required
  values and trailing garbage are errors. Values are trimmed and must be
  single-line non-empty strings.
- **Allowed attributes:** `note`/`tip`/`warning`/`danger` accept optional
  `title` (defaults: Note, Tip, Warning, Danger). `tab` requires `title`.
  `card` requires `title` and `href`. `tabs`, `steps` and `cards` accept no
  attributes.
- **Children:** `tabs` contains only `tab` children; `cards` contains only
  `card` children; `steps` contains Markdown and `### Step title` headings;
  every other directive accepts nested Markdown and nested directives.
  Directives inside a `card` are rejected because the whole card is an anchor.
  Tab titles must be unique within one `tabs` block.
- **Depth:** nesting is limited to 16 directive levels (a hard parse ceiling of
  64 prevents unbounded recursion). Exceeding the limit is `DF3005`.
- **Attribute escaping and safety:** titles are rendered as text, never as
  markup. `href` values go through the same scheme, path and anchor validation
  as Markdown links, so `javascript:`/`data:` are rejected. No arbitrary
  attributes or event handlers are accepted.

Nested Markdown in callouts, tabs, steps bodies and cards is rendered with the
same link resolution, heading IDs, highlighting and sanitization rules as
top-level Markdown. Cards flatten any Markdown links inside their body to
styled text to avoid nested interactive anchors; put links outside the card or
use separate cards.
