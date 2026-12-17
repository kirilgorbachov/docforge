---
title: Theming
description: The bundled design, theme modes, responsive layout, design tokens and accessibility.
order: 50
---

The default theme is bundled into the `docforge` executable. It has no external
fonts, CDN imports or icon packages. CSS and JavaScript are emitted with
content-hashed filenames and long-lived immutable caching.

## Modes and persistence

`theme.mode` selects the default:

- `system` uses the operating system preference at first paint.
- `light` and `dark` force a starting preference.

A tiny synchronous boot script runs before the stylesheet. It reads the
locally stored preference, resolves `system` with `prefers-color-scheme`, sets
`data-theme` on `<html>`, and marks the document as JavaScript-capable. This
happens before first paint, so the wrong theme is not flashed. Storage access
is wrapped: blocked storage, private mode and sandboxed frames still work.

The theme button cycles **light → dark → system**, persists the preference in
`localStorage["docforge:theme"]`, and updates its accessible label. When the
preference is `system`, OS theme changes apply live.

Without JavaScript, the initial HTML remains readable. The configured explicit
mode is honoured directly, and a `prefers-color-scheme` fallback applies the
dark token set when `theme.mode = "system"` and the OS is dark.

## Layout

| Width | Layout |
|---|---|
| ≥1200px | Sticky top bar, sticky scrollable sidebar, up to ~780px article and sticky TOC. The sidebar can be collapsed; state persists locally. |
| 1000–1199px | Sidebar becomes an accessible off-canvas drawer with focus trap, Escape/backdrop dismissal and focus restoration. Article and right TOC remain. |
| <1000px | Single content column; desktop TOC is replaced by a compact `<details>` "On this page" disclosure. |
| <760px | Mobile spacing, full-width cards/steps, compact icon-only search trigger and stacked pagination. |

Wide tables and code blocks scroll inside their own containers rather than
forcing page-level horizontal scrolling. Wide content is tested at 320 through
1920px; the acceptance screenshots use 390, 768 and 1440px.

Sidebar groups are native `<details>` elements, so expand/collapse still works
without JavaScript. Group state is not persisted across reloads. The overall
desktop sidebar collapse is stored in `localStorage["docforge:sidebar"]`.

## Components and accessibility

- Semantic landmarks: header, navigation, main, article, complementary TOC,
  footer and breadcrumbs; a skip link targets `#main-content`.
- Content, navigation, code, tables and all tab panels remain usable without
  JavaScript. Without JS, all tab panels are shown with titles, copy buttons
  are hidden with a visible fallback note, and search is replaced by a note.
- Tabs implement the WAI-ARIA tab pattern with roving `tabindex`; Left/Right,
  Home and End move and activate tabs. Inactive panels are hidden only when JS
  is active.
- Native `<dialog>` provides modal focus containment. Search is a combobox
  model with active-descendant tracking, arrow-key navigation and Enter to
  open. Results are real links; section links point to heading fragments.
- Theme controls, icon buttons, copy buttons and heading anchors have
  accessible names and custom focus-visible rings.
- Callouts use `role="note"`; task-list checkboxes are disabled and labelled;
  external links carry a visual indicator and `rel="noopener noreferrer"`
  where appropriate.
- `prefers-reduced-motion` disables non-essential transitions and smooth
  scrolling. Print styles hide chrome and flatten code/token colors.

Accent colors are checked at build time. `theme.accent` is preserved when it
already reaches WCAG AA (4.5:1 for normal text) against the theme background;
otherwise an accessible variant is derived for light and dark modes. Heading
and callout colors use the mode-specific accessible accent; code uses a dark
terminal surface in both modes.

## CSS custom properties

The theme exposes tokens for downstream customization. They are defined on
`:root` and overridden under `:root[data-theme="dark"]`:

| Group | Variables |
|---|---|
| Surfaces | `--df-bg`, `--df-bg-elevated`, `--df-surface`, `--df-surface-2` |
| Text | `--df-fg`, `--df-fg-soft`, `--df-muted`, `--df-faint` |
| Lines | `--df-border`, `--df-border-strong` |
| Accent | `--df-accent`, `--df-accent-strong`, `--df-accent-contrast`, `--df-accent-soft`, `--df-link`, `--df-link-hover` |
| Code | `--df-code-bg`, `--df-code-header`, `--df-code-fg`, `--df-code-muted` |
| Feedback | `--df-note`, `--df-tip`, `--df-warning`, `--df-danger` |
| Metrics | `--df-topbar-h`, `--df-sidebar-w`, `--df-radius`, `--df-shadow-sm/md/lg` |
| Type | `--df-font`, `--df-mono` |

The MVP does not load arbitrary custom CSS from configuration; these variables
document the theme contract for contributors and for future customization.
Changing theme configuration or bundled assets invalidates the stylesheet hash
and rebuilds pages that reference it.

## JavaScript budget

Initial framework JavaScript is the synchronous boot script plus the deferred
application script. Both are dependency-free and the lazy Pagefind runtime is
not part of that budget. The reference build reports Brotli sizes for the
hashed `boot` and `app` assets in `BENCHMARKS.md`; generated CSS includes the
theme plus syntax token rules.

The application code is a progressive enhancement only: no UI framework, no
hydration of rendered Markdown, and no client-side router.
