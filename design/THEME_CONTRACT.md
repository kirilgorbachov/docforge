# docforge theme contract (internal)

> **Implementation notes (0.1.0):** The shipped renderer follows this contract
> with three refinements validated after the first draft: the sidebar/three-column
> breakpoint is 1200px (not 1180px); very large navigation trees (>400 entries)
> use a focused sidebar where only the current branch expands and other sections
> are links to their first page; and search results are a list of real `<a>`
> links with `aria-current` marking the keyboard selection (the earlier
> combobox/listbox sketch was replaced to avoid nested-interactive ARIA). Tests
> and the accessibility evidence reflect the implemented markup.

> **DocForge Glass (current default):** the renderer also adds `page page--home`
> to the body on the `/` route and `page page--docs` on every other page. These
> classes are presentation hooks only: the home class enables the larger hero,
> decorative prism and bento card layout; it does not change semantic markup.
> Glass styling is intentionally limited to `.topbar__inner`, the sidebar,
> `.toc--desktop`, the search sheet and the dev overlay. Cards, callouts, tabs,
> steps and tables remain satin content surfaces with no backdrop blur. The
> accessibility modifiers `prefers-reduced-transparency`, `prefers-contrast` and
> `prefers-reduced-motion` have dedicated token overrides in `theme.css`.

The Rust renderer emits the markup below. `assets/theme.css`, `assets/app.js`,
`assets/boot.js` and `assets/favicon.svg` implement it. Do not change class
names or data attributes without updating `src/template.rs` and both sides of
the contract.

## Root elements

```html
<!doctype html>
<html lang="en" data-theme="light" data-theme-preference="system"
      data-theme-default="system"
      data-base-path="/docs/" data-dev="false">
```

`data-theme` is the resolved theme (`light` or `dark`). `data-theme-preference`
is the user's stored choice (`light`, `dark`, or `system`). The initial HTML is
`light`; `boot.js` runs synchronously in `<head>` before first paint, reads
`localStorage["docforge:theme"]` (falling back to `data-theme-default`), resolves
`system` via `matchMedia`, sets all three attributes and adds `js` to `<html>`.
It must not throw when storage is unavailable (private mode, sandboxed iframe).

`assets/boot.<hash>.js` is loaded synchronously in `<head>` before the
stylesheet; `assets/app.<hash>.js` is loaded with `defer`. `data-dev="true"`
adds SSE + diagnostics behaviour; production pages have no dev overlay and
never open an EventSource.

## Body skeleton

```html
<body class="page page--home">
  <a class="skip-link" href="#main-content">Skip to content</a>
  <header class="topbar" data-topbar>
    <div class="topbar__inner">
      <button class="icon-button topbar__menu" type="button" data-nav-toggle
              aria-controls="sidebar" aria-expanded="false" aria-label="Open navigation">
        <span class="icon icon-menu" aria-hidden="true"></span>
      </button>
      <a class="brand" href="{base}" aria-label="{site title} home">
        <!-- one of: -->
        <img class="brand__logo" src="{base}logo.svg" alt="" width="28" height="28">
        <span class="brand__mark" aria-hidden="true">{inline svg or omitted when logo}</span>
        <span class="brand__name">{site title}</span>
      </a>
      <div class="topbar__actions">
        <button class="search-trigger" type="button" data-search-open
                aria-haspopup="dialog" aria-controls="search-dialog" aria-label="Search documentation">
          <span class="icon icon-search" aria-hidden="true"></span>
          <span class="search-trigger__label">Search documentation…</span>
          <kbd class="search-trigger__key" data-search-key>Ctrl K</kbd>
        </button>
        <a class="topbar__icon-link" href="{repository}" target="_blank"
           rel="noopener noreferrer" aria-label="GitHub repository">
          <span class="icon icon-github" aria-hidden="true"></span>
        </a>
        <button class="icon-button theme-toggle" type="button" data-theme-toggle
                aria-label="Switch to dark theme" title="Switch theme">
          <span class="icon icon-theme" aria-hidden="true"></span>
        </button>
      </div>
    </div>
  </header>
  <div class="shell">
    <aside class="sidebar" id="sidebar" data-sidebar aria-label="Documentation navigation">
      <div class="sidebar__scroll">
        <nav class="sidebar__nav" aria-label="Documentation">
          <!-- root page links (automatic nav only): -->
          <ul class="nav-list nav-list--root">
            <li class="nav-item"><a class="nav-link" href="...">Overview</a></li>
          </ul>
          <!-- groups / nested sections: -->
          <details class="nav-group" open>
            <summary class="nav-group__summary">
              <span class="nav-group__label">Getting started</span>
              <span class="icon icon-chevron" aria-hidden="true"></span>
            </summary>
            <ul class="nav-list">
              <li class="nav-item">
                <a class="nav-link is-active" aria-current="page" href="...">Installation</a>
              </li>
              <li class="nav-item nav-item--section">
                <details class="nav-subgroup" open>
                  <summary class="nav-subgroup__summary">
                    <span>Advanced</span>
                    <span class="icon icon-chevron" aria-hidden="true"></span>
                  </summary>
                  <ul class="nav-list nav-list--nested">
                    <li class="nav-item"><a class="nav-link" href="...">Caching</a></li>
                  </ul>
                </details>
              </li>
            </ul>
          </details>
        </nav>
      </div>
    </aside>
    <div class="sidebar-backdrop" data-sidebar-backdrop hidden></div>
    <div class="main-column">
      <div class="content-container">
        <nav class="breadcrumbs" aria-label="Breadcrumb">
          <ol class="breadcrumbs__list">
            <li class="breadcrumbs__item"><span class="breadcrumbs__label">Guides</span></li>
            <li class="breadcrumbs__item"><span class="breadcrumbs__label" aria-current="page">Configuration</span></li>
          </ol>
        </nav>
        <div class="content-layout has-toc"> <!-- or content-layout--no-toc -->
          <main class="main-content" id="main-content" tabindex="-1">
            <article class="article" data-pagefind-body>
              <!-- dev draft only -->
              <div class="draft-banner" role="status" data-pagefind-ignore>
                <strong>Draft</strong> This page is excluded from production builds.
              </div>
              <header class="page-header">
                <h1 class="page-title" data-pagefind-meta="title, breadcrumb[data-breadcrumb]"
                    data-breadcrumb="Guides / Configuration">Configuration</h1>
                <p class="page-description">Optional description.</p>
              </header>
              <!-- only when the page has H2-H4 headings; mobile compact TOC -->
              <details class="toc-mobile" data-pagefind-ignore>
                <summary class="toc-mobile__summary">
                  <span>On this page</span><span class="icon icon-chevron" aria-hidden="true"></span>
                </summary>
                <nav class="toc-mobile__nav" aria-label="On this page">
                  <ul class="toc__list"> ... same links as desktop ... </ul>
                </nav>
              </details>
              <div class="prose" data-content>
                <!-- rendered Markdown and components -->
              </div>
              <footer class="page-footer" data-pagefind-ignore>
                <a class="edit-link" href="..." target="_blank" rel="noopener noreferrer">
                  <span class="icon icon-edit" aria-hidden="true"></span> Edit this page
                </a>
                <nav class="pagination" aria-label="Pagination">
                  <a class="pagination__link pagination__link--prev" href="..." rel="prev">
                    <span class="pagination__eyebrow"><span class="icon icon-arrow-left" aria-hidden="true"></span> Previous</span>
                    <span class="pagination__title">Getting started</span>
                  </a>
                  <!-- or an empty <span class="pagination__spacer" aria-hidden="true"></span> -->
                  <a class="pagination__link pagination__link--next" href="..." rel="next">
                    <span class="pagination__eyebrow">Next <span class="icon icon-arrow-right" aria-hidden="true"></span></span>
                    <span class="pagination__title">API reference</span>
                  </a>
                </nav>
              </footer>
            </article>
          </main>
          <aside class="toc toc--desktop" aria-label="On this page" data-pagefind-ignore>
            <nav class="toc__nav">
              <p class="toc__title">On this page</p>
              <ul class="toc__list">
                <li class="toc__item toc__item--2"><a class="toc__link" href="#requirements">Requirements</a></li>
                <li class="toc__item toc__item--3"><a class="toc__link" href="#linux">Linux</a></li>
              </ul>
            </nav>
          </aside>
        </div>
      </div>
    </div>
  </div>
  <dialog class="search-dialog" id="search-dialog" aria-label="Search documentation">
    <div class="search-dialog__panel">
      <div class="search-dialog__search">
        <span class="icon icon-search search-dialog__icon" aria-hidden="true"></span>
        <input class="search-dialog__input" id="search-input" type="search"
               placeholder="Search documentation…" autocomplete="off" spellcheck="false"
               role="combobox" aria-autocomplete="list" aria-expanded="false"
               aria-controls="search-results" aria-describedby="search-status">
        <button class="search-dialog__close" type="button" data-search-close aria-label="Close search">
          <kbd>Esc</kbd>
        </button>
      </div>
      <div class="search-dialog__body">
        <p class="search-dialog__status" id="search-status" role="status" aria-live="polite"></p>
        <ul class="search-results" id="search-results" role="listbox" aria-label="Search results"></ul>
      </div>
      <div class="search-dialog__footer">
        <span><kbd>↑</kbd><kbd>↓</kbd> navigate</span><span><kbd>↵</kbd> open</span><span><kbd>Esc</kbd> close</span>
      </div>
    </div>
  </dialog>
  <!-- dev builds only; app.js fills it on an SSE diagnostics event -->
  <div class="dev-overlay" data-dev-overlay hidden role="alert" aria-live="assertive"></div>
  <a class="toast" data-toast role="status" aria-live="polite" hidden></a>
</body>
```

The topbar menu button is always in the DOM. CSS hides it when JavaScript is
disabled. Without JS the sidebar must remain usable as a normal static block at
all widths (in particular on mobile), search/copy controls may be hidden with a
clear `<noscript>` fallback, and all tab panels must be readable (see below).

## Component markup

### Callouts

```html
<div class="callout callout--note" role="note">
  <div class="callout__header">
    <span class="callout__icon icon icon-note" aria-hidden="true"></span>
    <p class="callout__title">Important</p>
  </div>
  <div class="callout__content"><p>Body Markdown…</p></div>
</div>
```

Kinds: `note`, `tip`, `warning`, `danger`. `role="note"` for all (and optional
`aria-label` isn't emitted). Define icons for `.icon-note`, `.icon-tip`,
`.icon-warning`, `.icon-danger`.

### Tabs

```html
<div class="tabs" data-tabs data-tabs-id="tabs-1">
  <div class="tabs__list" role="tablist" aria-label="Tabs">
    <button class="tabs__tab is-active" type="button" role="tab"
            id="tabs-1-tab-0" aria-controls="tabs-1-panel-0"
            aria-selected="true" tabindex="0">macOS</button>
    <button class="tabs__tab" type="button" role="tab"
            id="tabs-1-tab-1" aria-controls="tabs-1-panel-1"
            aria-selected="false" tabindex="-1">Linux</button>
  </div>
  <div class="tabs__panels">
    <div class="tabs__panel is-active" role="tabpanel" id="tabs-1-panel-0"
         aria-labelledby="tabs-1-tab-0" tabindex="0">
      <p class="tabs__panel-title">macOS</p>
      <!-- body -->
    </div>
    <div class="tabs__panel" role="tabpanel" id="tabs-1-panel-1"
         aria-labelledby="tabs-1-tab-1" tabindex="0">
      <p class="tabs__panel-title">Linux</p>
      <!-- body -->
    </div>
  </div>
</div>
```

With JS enabled (`html.js`): non-active panels are hidden by CSS
(`.tabs__panel:not(.is-active)`), JS sets `hidden` on them after init, arrow
keys/Home/End move focus and activate, and the fallback `.tabs__panel-title`
is visually hidden. With JS disabled: hide `.tabs__list` and show every panel
with its `.tabs__panel-title` visible. Both paths must be readable.

### Steps

```html
<ol class="steps">
  <li class="step">
    <h3 class="step__title heading" id="install">Install
      <a class="heading-anchor" href="#install" aria-label="Copy link to Install">
        <span class="icon icon-link" aria-hidden="true"></span>
      </a>
    </h3>
    <div class="step__body"><p>Install the CLI.</p></div>
  </li>
</ol>
```

Use CSS counters for the visual numbers while keeping `<ol>` semantics.

### Cards

```html
<div class="cards">
  <a class="card" href="/docs/getting-started/">
    <span class="card__title">Quick start</span>
    <div class="card__body"><p>Start using the framework.</p></div>
    <span class="card__arrow icon icon-arrow-right" aria-hidden="true"></span>
  </a>
</div>
```

Cards are ordinary links. Nested links inside card bodies are flattened to
plain text by the renderer.

### Code blocks

```html
<div class="code-block" data-language="rust">
  <div class="code-block__header">
    <span class="code-block__language">rust</span>
    <noscript><span class="copy-fallback">Copy needs JavaScript</span></noscript>
    <button class="copy-button" type="button" data-copy aria-label="Copy code">
      <span class="icon icon-copy" aria-hidden="true"></span>
      <span class="copy-button__label">Copy</span>
    </button>
  </div>
  <pre class="code-block__pre" tabindex="0"><code class="code-block__code language-rust">...highlighted spans...</code></pre>
  <pre class="code-raw" hidden>...escaped raw source for copying...</pre>
</div>
```

`html:not(.js) .copy-button { display:none }`; the `<noscript>` fallback is
visible only without JS. JS reads `.code-raw` textContent for clipboard and
updates `.copy-button__label` to "Copied" briefly; handle clipboard failure
with a "Copy failed" status and `execCommand("copy")` fallback.

### Heading anchors

Ordinary content headings look like:

```html
<h2 id="requirements" class="heading">Requirements
  <a class="heading-anchor" href="#requirements" aria-label="Copy link to Requirements">
    <span class="icon icon-link" aria-hidden="true"></span>
  </a>
</h2>
```

JS intercepts `.heading-anchor` clicks: copies the absolute URL with the
fragment (using clipboard with fallback), updates the hash with
`history.pushState`, and shows a toast. Without JS the plain anchor works.

TOC links are `<a class="toc__link" href="#...">`; JS scroll-spy adds
`is-active` and `aria-current="location"` to the matching links in both TOCs.

## JavaScript behaviour checklist

- Boot: theme resolution + `js` class before paint; no flash.
- Glass light: `app.js` binds `pointermove` / `pointerleave` on `.topbar__inner`,
  `.toc--desktop`, `.search-dialog__panel` and `[data-sidebar]` when
  `(hover: hover) and (pointer: fine)` matches and does not prefer reduced
  motion. It sets `--df-mx`, `--df-my` and `--df-lens` inline custom properties
  (no DOM nodes, classes or attributes are added). Without that helper the
  static glass gradients and rims remain.
- Theme toggle: cycles preference light → dark → system, persists in
  `localStorage["docforge:theme"]`, updates attributes, `aria-label`, icon
  state (`data-theme-preference` on `<html>`), and follows OS changes when
  preference is system.
- Navigation: at ≥1200px, `data-nav-toggle` collapses/restores the desktop
  sidebar (`html[data-sidebar-collapsed="true"]`, persisted in
  `localStorage["docforge:sidebar"]`). At <1200px it opens an off-canvas
  drawer (`html[data-nav-open="true"]`), sets `aria-expanded`, shows backdrop,
  locks scroll, focuses first link, traps Tab, closes on Escape/backdrop/link
  click, and restores focus to the toggle. `data-sidebar-backdrop` is hidden
  by default in HTML but CSS/JS manage it. On no-JS desktop/mobile the sidebar
  is a normal static block.
- Search: `Cmd/Ctrl+K` toggles the dialog; `/` focuses search only when not
  typing in an input. Opening lazily imports Pagefind and initialises it;
  debounce input; show loading, empty, error (with retry) states; arrow keys,
  Enter, Escape; click selects; all search data inserted with DOM text nodes,
  never raw `innerHTML`; excerpt `<mark>` tags are constructed safely. Set
  `aria-expanded`, `aria-activedescendant`, `aria-selected`, and announce
  status via `#search-status`. Search URL is `data-base-path + "pagefind/pagefind.js"`.
  Pagefind API:
  ```js
  const pf = await import(pagefindUrl);
  const instance = pf.createInstance({ basePath: basePath + "pagefind/" });
  await instance.init();
  const res = await instance.search(query); // { results: [{ data: async () => data }] }
  ```
  Result data has `url`, `meta.title`, `meta.breadcrumb` (optional),
  `excerpt` (safe to show as highlighted text), `sub_results` (optional).
  Validate result URLs before navigation (same-origin relative path only).
  Close with Escape/backdrop; restore focus to trigger. Search trigger has
  `<noscript>` fallback near it or in the dialog: "Search requires JavaScript."
  Your app.js can create any `<noscript>`-only style; the template includes a
  `<noscript>` note in the topbar.
- Code copy, heading copy, toast, TOC scroll-spy, tabs, mobile TOC auto-close.
- Dev: when `data-dev="true"`, connect to
  `EventSource(basePath + "__docforge/events")`; `reload` event reloads;
  `diagnostics` event renders an overlay from `{errors:[{message,path,line,column,code}]}`
  using safe DOM nodes; never `innerHTML` with diagnostics. Overlay is
  dismissible. Do not connect SSE in production.
- Respect `prefers-reduced-motion`.
- Respect `prefers-reduced-transparency: reduce` (remove blur and raise chrome
  opacity) and `prefers-contrast: more` (solid chrome, stronger borders).

## CSS expectations

- Bundled, original, no external fonts/CDNs/imports. System sans/mono stacks.
- Default visual language is DocForge Glass: four layers — ambient canvas,
  glass chrome (topbar/sidebar/TOC/search), satin content and opaque ink code
  plates. Glass belongs to navigation only; do not stack backdrop blur behind
  article content, cards, callouts or tabs. The home bento and CSS prism are
  decorative and hidden or simplified at constrained widths.
- CSS variables on `:root` and `[data-theme="dark"]` (plus media-query
  fallback for no-JS). Expose brand variables such as `--df-accent`,
  `--df-bg`, `--df-fg`, `--df-muted`, `--df-border`, `--df-surface`,
  `--df-code-bg`, etc. The renderer emits a `<style>`-free page, so set the
  accent from config by writing per-build CSS custom properties appended to
  `assets/theme.css` (lead does this by prepending `:root{--df-accent: ...}`).
- Layout: sticky topbar; sticky independently scrollable sidebar; readable
  ~760px article; sticky TOC right. Breakpoints as designed: sidebar static
  at ≥1200px and off-canvas drawer below; desktop TOC visible ≥1000px and
  compact `<details>` TOC below that; mobile single column. No unintended
  horizontal page scroll at 390px; wide tables/code scroll inside their own
  containers. Support 390/768/1440 and both themes.
- Accessible contrast (WCAG 2.2 AA), visible `:focus-visible`, skip link,
  semantic styles, `prefers-reduced-motion`, print friendliness is a bonus.
- Style all classes in the skeleton/components plus: `.sr-only`, `.heading`,
  `.heading-anchor`, `.raw-html`, `.table-wrap`, `.footnotes`,
  `.footnote-ref`, `.task-list-item` (if used), `.dev-overlay`, `.toast`,
  `.is-active`, `.copy-fallback`, `.pagination__spacer`, etc. The Rust
  renderer may add `class="language-rust"` on code; `syntect` emits
  `span.hl-*` tokens and separate CSS is appended by the lead — style the
  container, not token colors. Background of `pre` should work with both
  themes.

## Assets owned by theme

- `assets/theme.css` — full visual design, all breakpoints/themes.
- `assets/app.js` — progressive enhancement, no framework, no build step.
- `assets/boot.js` — tiny synchronous theme boot + `js` class.
- `assets/favicon.svg` — original mark, also referenced by `<link rel="icon">`.
  (Lead hashes and emits assets/favicon.<hash>.svg; template references it.)

Size budgets: initial CSS ≤30 KiB Brotli; boot+app initial JS ≤20 KiB Brotli.
Search's lazy Pagefind payload is separate. Keep app.js dependency-free ES2019+.

You may create a mock page under `.scratch/theme-mock/` for visual work; do not
add that to the product or commit scratch material. Run `node --check` on JS
and report file sizes (raw + gzip/brotli approx) when done.
