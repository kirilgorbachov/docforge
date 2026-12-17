---
title: DocForge Glass
description: A Liquid Glass–inspired default theme for documentation—what we borrowed, what we invented, and how the material works.
sidebar_label: DocForge Glass
order: 55
---

**DocForge Glass** is the default theme for `docforge`. It borrows the *ideas*
behind Apple's Liquid Glass — light-bending chrome, concentric shapes, adaptive
contrast and fluid feedback — and translates them into a calm reading system for
the web.

It is not a copy of a platform UI. There are no Apple assets, licensed fonts or
external requests. Every gradient, glyph and interaction is original, built
from HTML, CSS and a few lines of dependency-free JavaScript.

:::tip title="See it, then read it"
Switch the theme with the button in the top rail, open search with
`Ctrl/⌘ K`, and resize the window to watch the sidebar become a glass drawer.
The page you are reading is the specimen.
:::

## The brief

Documentation has two jobs: help people **find** things, and help them **read**
without friction. We gave those jobs two different surfaces:

- **Glass is for chrome.** The floating top rail, the sidebar, the contents
  inspector and the search sheet live in a functional layer above the page.
- **Paper is for content.** Article text, cards, callouts, tabs, steps, tables
  and code sit on satin surfaces with no backdrop blur. They remain calm,
  legible and — importantly — *not every element competing for attention*.
- **Light is feedback.** A soft highlight tracks the pointer across glass,
  controls contract slightly when pressed, and the selected navigation item
  wears a bright inner rim. Nothing moves for decoration alone.

This follows the central hierarchy lesson from Apple's *Meet Liquid Glass*
session: glass works when it floats above content, not when it covers
everything.

## What we borrowed

Apple describes Liquid Glass as a “digital meta-material that dynamically bends
and shapes light.” Its optical layers — rim, specular highlights, lensing,
softened backdrop and adaptive shadow — give controls definition while letting
content show through. Five ideas shaped DocForge Glass:

1. **Lensing gives shape.** A crisp light rim, a shadow with a hint of colour
   and a blurred backdrop make a surface feel lifted without an opaque box.
2. **Glass is a functional layer.** Navigation may float; body content should
   not become glass. Stacking glass on glass quickly turns a hierarchy into
   visual noise.
3. **Material adapts.** Controls should stay legible over any content. Tinting
   belongs to the selected item or primary action, never to every control.
4. **Geometry is concentric.** A capsule bar holds circular icon buttons; a
   28 px panel surrounds 12–20 px rows and cards that nest inside it cleanly.
5. **Motion is part of the material.** A press contracts, a highlight follows
   the light, and a search sheet arrives from the control that opened it.

Apple's design-system talk adds the practical details: group controls by
function, keep hierarchy in layout rather than decoration, and use rounded
rectangles for dense desktop controls with capsules for standout actions.

## The material recipe

Glass in DocForge is a recipe, not a single `background` rule. The real tokens
live in the theme stylesheet and can be tuned through the
[CSS custom properties](./theming.md).

```css
/* A glass surface needs light, depth and a graceful edge. */
--df-glass-fill: linear-gradient(145deg,
  rgba(255, 255, 255, 0.80),
  rgba(255, 255, 255, 0.49) 43%,
  rgba(255, 255, 255, 0.61));

--df-glass-shadow:
  0 0 0 1px var(--df-glass-outline),
  0 24px 58px -28px rgba(38, 51, 124, 0.44),
  inset 0 1px 0 rgba(255, 255, 255, 0.97),
  inset 0 -1px 0 rgba(255, 255, 255, 0.28);

.topbar__inner {
  background: var(--df-glass-fill);
  -webkit-backdrop-filter: blur(30px) saturate(185%);
  backdrop-filter: blur(30px) saturate(185%);
  box-shadow: var(--df-glass-shadow);
  border-radius: 999px;
}
```

Three small details make it feel like a material rather than a blur effect:
the **top inner highlight**, the **thin outer outline**, and a **colour-tinted
ambient shadow**. In dark mode the fills become low-chroma ink and the highlight
turns cool and restrained.

## Two canvases

The light canvas, *Polar pearl*, is an airy off-white washed with soft glacier
blue, orchid and aqua. *Midnight ink* is a deep navy-black canvas lit by cobalt,
cyan and violet. Both use the same iris accent (`#4655e1` by default) and the
same geometry, so switching modes changes the lighting, not the hierarchy.

The canvas is not flat white. A fixed field of large, soft colour gradients gives
the glass something to refract as you scroll. Because the content layer stays
opaque or nearly so, those colours never compromise the reading surface.

## A live specimen

:::note title="Notes keep their manners"
Callouts are tinted by meaning — blue for context, aqua for a tip, amber for a
warning, rose for danger — with a small lifted icon medallion and enough
contrast to pass WCAG AA. They are satin, never blurred glass.
:::

:::tabs
:::tab title="Surface"
Content panels use a barely-there satin gradient with an inset highlight and a
soft contact shadow. The effect separates layers without pretending to be a
window.
:::
:::tab title="Light"
A pointer highlight moves across the top rail, sidebar, contents inspector and
search sheet. On touch devices it simply stays still.
:::
:::tab title="Motion"
Presses contract by a few percent. Tabs slide into a capsule, the search sheet
scales up from the page, and all of it disappears under `prefers-reduced-motion`.
:::
:::

The new home page uses the same component markup as the rest of the site, laid
out as a bento: one large “Getting started” tile in a deep iris-to-teal gradient,
four smaller satin cards with colour-coded icon orbs, and a decorative glass
prism rendered entirely in CSS. Constrained widths drop the bento from four
columns to two, then one, without losing content or tap targets.

:::cards
:::card title="Navigation as glass" href="./theming.md#layout"
Read how the top rail, sidebar drawer and contents inspector adapt across sizes.
:::
:::card title="Content as paper" href="./components.md"
Explore callouts, tabs, steps, cards, tables and copyable code in their new skins.
:::
:::card title="Theme controls" href="./theming.md#modes-and-persistence"
Light, dark and system modes still resolve before first paint, without a flash.
:::
:::

## Step by step

:::steps
### Soften the backdrop
Use blur and saturation on chrome only. Give content a satin fill with an inset
highlight and a quiet border. If everything is glass, nothing reads as lifted.
### Add the light
A hairline outer outline, a top inner highlight and a low-opacity pointer
highlight make the surface feel curved. Keep the highlight below the text and
disable it for reduced motion and reduced transparency.
### Protect the reader
Check contrast in both themes, keep accessible names and focus rings, and test
no-JavaScript, high-contrast and reduced-motion paths. The material is only
beautiful if it remains usable.
:::

## Reading is the priority

| Layer | Treatment | Why it works |
|---|---|---|
| Top rail, sidebar, TOC | Regular glass with adaptive fills and rims | Groups navigation above the page |
| Search sheet | Large glass panel with dimmed, blurred backdrop | Focuses the task without leaving the document |
| Cards, callouts, steps | Satin fill, inset highlight, soft shadow | Clear grouping that stays quiet while reading |
| Code blocks | Deep ink plate with a specular top edge | Reliable syntax contrast in both themes |
| Links and selected states | Iris accent with a visible hover/focus state | Small areas of colour carry the interaction |

Hovering an ordinary card lifts it by three pixels and warms its rim; focusing
anything shows a strong accent ring. On narrow screens the sidebar becomes a
rounded glass drawer with a focus trap and Escape-to-close behaviour, and the
contents inspector becomes a compact disclosure.

## Accessibility is part of the material

- `prefers-reduced-transparency: reduce` removes the blur and raises glass fill
  opacity so content behind controls cannot interfere with legibility.
- `prefers-contrast: more` replaces translucent fills with solid surfaces and
  strengthens outlines.
- `prefers-reduced-motion: reduce` disables pointer highlights, press
  contraction, sheet animations and smooth scrolling.
- Light and dark palettes are verified with axe WCAG 2.2 AA checks. Text is
  never placed directly on a busy animated backdrop.
- Semantic landmarks, a skip link, real focus rings, a native `<dialog>` and
  progressive no-JS behaviour remain intact.

## Primary sources

- [Meet Liquid Glass — WWDC25, Apple Developer](https://developer.apple.com/videos/play/wwdc2025/219/)
- [Get to know the new design system — WWDC25, Apple Developer](https://developer.apple.com/videos/play/wwdc2025/356/)
- [Human Interface Guidelines: Materials](https://developer.apple.com/design/human-interface-guidelines/materials)
- [Adopting Liquid Glass](https://developer.apple.com/documentation/technologyoverviews/adopting-liquid-glass)

For the implementation details, token reference and theme-resolution behaviour,
continue to [Theming](./theming.md).
