---
title: Theming
description: DocForge Glass, the bundled design system — modes, material layers, responsive layout, design tokens and accessibility.
order: 50
---

The default theme is **DocForge Glass**, bundled into the `docforge` executable.
It is an original Liquid Glass–inspired system: floating glass chrome above
quiet satin content, with no external fonts, CDN imports or icon packages. CSS
and JavaScript are emitted with content-hashed filenames and long-lived
immutable caching.

For the design research and the principles behind the material, read
[DocForge Glass](./docforge-glass.md).

## Modes and persistence

`theme.mode` selects the default:

- `system` uses the operating system preference at first paint.
- `light` and `dark` force a starting preference.

A tiny synchronous boot script runs before the stylesheet. It reads the locally
stored preference, resolves `system` with `prefers-color-scheme`, sets
`data-theme` on `<html>`, and marks the document as JavaScript-capable. This
happens before first paint, so the wrong theme is not flashed. Storage access is
wrapped: blocked storage, private mode and sandboxed frames still work.

The theme button cycles **light → dark → system**, persists the preference in
`localStorage["docforge:theme"]`, and updates its accessible label. The icon and
the accent tokens follow the resolved theme. When the preference is `system`, OS
theme changes apply live.

Without JavaScript, the configured explicit mode is honoured directly, and a
`prefers-color-scheme` fallback applies the full dark token set — including the
DocForge Glass surfaces — when `theme.mode = "system"` and the OS is dark.

## Material layers

DocForge Glass is deliberately not “glass everywhere.” It has four layers:

| Layer | Used by | Character |
|---|---|---|
| Ambient canvas | The page background | Fixed, soft radial colour fields — *Polar pearl* in light mode, *Midnight ink* in dark — give the glass something to refract |
| Glass chrome | Top rail, sidebar, desktop TOC, search sheet | Backdrop blur with saturation, gradient haze, light border, inset highlight and a lightly tinted shadow |
| Satin content | Prose, cards, callouts, tabs, steps, tables | Opaque or nearly opaque fills with an inset highlight and a soft contact shadow; **no backdrop blur** |
| Ink plate | Code blocks | Deep opaque gradient with a fine specular top edge for dependable syntax contrast |

A pointer-positioned highlight travels across glass chrome on fine-pointer
devices. It sits below the text, uses a low-opacity wash and is removed when the
pointer leaves. Buttons and tabs contract slightly when pressed; cards lift by a
few pixels on hover; the search sheet scales and fades into place.

### What stays where

- **Glass belongs to navigation and controls.** It is never placed behind the
  article column, and cards and callouts do not stack a second blur on the
  sidebar or search sheet.
- **Colour is reserved for selection and emphasis.** The iris accent marks the
  active nav link, current TOC section, selected tab, primary card and link
  affordances. Neutral controls stay quiet.
- **Radii nest concentrically.** The top rail is a full capsule around circular
  icon buttons; the 28 px sidebar holds 12–22 px rows; the search sheet is a
  32 px panel with rounded result rows inside.
- **The home page is a bento.** At wide widths the landing page shows a large
  gradient “Getting started” card beside four smaller icon-orbs cards. The
  layout reduces to two columns and then one. A purely decorative CSS glass
  prism appears beside the hero only when there is space.

## Layout

| Width | Layout |
|---|---|
| ≥1200px | Floating top rail; sticky, independently scrollable glass sidebar (274px); up to ~760px article with a compact glass TOC. The sidebar can be collapsed offline; state persists locally. |
| 1000–1199px | Sidebar becomes a rounded glass off-canvas drawer with focus trap, Escape/backdrop dismissal and focus restoration. Article and right TOC remain side by side. |
| <1000px | Single content column; desktop TOC is replaced by a compact satin `<details>` disclosure. |
| <760px | Compact capsule top rail, icon-only search, full-width cards and stacked pagination. The home hero drops its prism and the bento becomes one column. |

Wide tables and code blocks scroll inside their own containers rather than
forcing page-level horizontal scrolling. The theme is checked from 320 through
1920px; the acceptance screenshots use 390, 768 and 1440px.

Sidebar groups are native `<details>` elements, so expand/collapse works without
JavaScript. Group state is not persisted across reloads. The overall desktop
sidebar collapse is stored in `localStorage["docforge:sidebar"]`.

## Components and accessibility

- Semantic landmarks: header, navigation, main, article, complementary TOC,
  footer and breadcrumbs; a skip link targets `#main-content`.
- Content, navigation, code, tables and all tab panels remain usable without
  JavaScript. Without JS, all tab panels are shown with titles, copy buttons are
  hidden with a visible fallback note, and search is replaced by a note.
- Tabs implement the WAI-ARIA tab pattern with roving `tabindex`; Left/Right,
  Home and End move and activate tabs. They are styled as a compact segmented
  capsule on a satin panel.
- Native `<dialog>` provides modal focus containment. Search is a combobox model
  with active-descendant tracking, arrow-key navigation and Enter to open.
  Results are real links; section links point to heading fragments.
- Theme controls, icon buttons, copy buttons and heading anchors have accessible
  names and a strong accent focus ring.
- Callouts use `role="note"`; task-list checkboxes are disabled and labelled;
  external links carry a visual indicator and `rel="noopener noreferrer"` where
  appropriate.
- `prefers-reduced-transparency: reduce` removes backdrop blur and raises glass
  opacity. `prefers-contrast: more` replaces translucent fills with solid
  surfaces and strengthens borders. `prefers-reduced-motion: reduce` disables
  pointer highlights, transforms, animations and smooth scrolling.
- Print styles hide chrome, flatten inked surfaces and keep code readable.

Accent colours are checked at build time. `theme.accent` is preserved when it
already reaches WCAG AA (4.5:1 for normal text) against the DocForge Glass
background (`#f4f5fb` light, `#070b14` dark); otherwise an accessible variant
is derived. Heading and callout colours use the mode-specific accent; code uses
its dark ink plate in both modes. The documentation site itself uses
`#4655e1`; the framework default when `theme.accent` is omitted is `#6366f1`.

## CSS custom properties

The theme exposes tokens for downstream customization. They are defined on
`:root` and overridden under `:root[data-theme="dark"]` (and in the no-JS system
dark fallback):

| Group | Variables |
|---|---|
| Surfaces | `--df-bg`, `--df-bg-elevated`, `--df-surface`, `--df-surface-2` |
| Text | `--df-fg`, `--df-fg-soft`, `--df-muted`, `--df-faint` |
| Lines | `--df-border`, `--df-border-strong` |
| Accent | `--df-accent`, `--df-accent-strong`, `--df-accent-contrast`, `--df-accent-soft`, `--df-link`, `--df-link-hover` |
| Code | `--df-code-bg`, `--df-code-header`, `--df-code-fg`, `--df-code-muted` |
| Feedback | `--df-note`, `--df-tip`, `--df-warning`, `--df-danger` |
| Metrics | `--df-topbar-h`, `--df-topbar-pad`, `--df-sidebar-w`, `--df-gutter`, `--df-radius`, `--df-shadow-sm/md/lg` |
| Type | `--df-font`, `--df-mono` |
| Glass chrome | `--df-glass-fill`, `--df-glass-fill-soft`, `--df-glass-border`, `--df-glass-outline`, `--df-glass-shadow`, `--df-glass-blur`, `--df-glass-inner`, `--df-glass-inner-hover`, `--df-glass-inner-edge`, `--df-glass-sheen`, `--df-glass-sheen-opacity` |
| Satin content | `--df-content-fill`, `--df-content-edge`, `--df-content-shadow`, `--df-well`, `--df-well-strong`, `--df-highlight`, `--df-track-fill`, `--df-track-border`, `--df-table-head`, `--df-hover-row` |
| Ambient + hero | `--df-ambient`, `--df-backdrop`, `--df-hero-fill`, `--df-hero-edge`, `--df-hero-shadow` |

The MVP does not load arbitrary custom CSS from configuration; these variables
document the theme contract for contributors and future customization. Changing
theme configuration or bundled assets invalidates the stylesheet hash and
rebuilds pages that reference it.

## JavaScript and budget

Initial framework JavaScript is the synchronous boot script plus the deferred
application script. Both are dependency-free and the lazy Pagefind runtime is
not part of that budget. The reference build reports Brotli sizes for the hashed
`boot` and `app` assets in `BENCHMARKS.md`; generated CSS includes the theme plus
syntax token rules.

The application code is a progressive enhancement only: no UI framework, no
hydration of rendered Markdown and no client-side router. The DocForge Glass
addition is a small pointer-highlight helper that sets two CSS custom properties
on glass surfaces; without it, the static glass rims, gradients and shadows
still work.
