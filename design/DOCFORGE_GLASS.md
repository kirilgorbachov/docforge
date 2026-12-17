# DocForge Glass — research and art direction

_Research date: 2026-12-17_

## Primary sources

- [Meet Liquid Glass — WWDC25 (Apple, session 219)](https://developer.apple.com/videos/play/wwdc2025/219/)
- [Get to know the new design system — WWDC25 (Apple, session 356)](https://developer.apple.com/videos/play/wwdc2025/356/)
- [Human Interface Guidelines: Materials](https://developer.apple.com/design/human-interface-guidelines/materials)
- [Adopting Liquid Glass — Apple Developer Documentation](https://developer.apple.com/documentation/technologyoverviews/adopting-liquid-glass)

## What Apple actually describes

Apple calls Liquid Glass a **digital meta-material** rather than a decorative
transparent fill. The pieces that matter for a web adaptation are:

1. **A functional layer, not a skin.** Glass belongs to navigation and controls
   floating above content. Sidebars and toolbars may use it; tables, cards and
   article copy should stay in the content layer. Avoid stacking glass on glass.
2. **Lensing and light.** A glass control is defined by its rim, specular
   highlights, softened backdrop and a shadow that separates it from what is
   behind it. Interaction makes the material flex and energise with light.
3. **Adaptive legibility.** Small controls adapt their tint to the content behind
   them. Larger surfaces stay stable while their edge treatment and shadows
   change with size. Tinting is reserved for primary or selected actions.
4. **Concentric geometry.** Capsules for compact, standalone controls and
   concentric rounded rectangles for nested layouts. Padding and radius work
   together instead of fighting each other.
5. **Motion as material.** Controls respond immediately — a small press
   contraction, a moving highlight, a smooth reveal from the control that opened
   it. Motion makes the layer feel fluid, never bouncy for its own sake.
6. **Built-in accessibility modifiers.** Reduced transparency makes the material
   more opaque, Increased Contrast replaces translucency with strong boundaries,
   and Reduce Motion removes elastic motion.

Apple also distinguishes the *Regular* and *Clear* variants and advises against
mixing them. Regular — adaptive, readable over any content — is the right base
for a documentation theme. Clear only makes sense over rich media with a dimming
layer; documentation is text and code, so DocForge does not use it.

Source talk wording: Liquid Glass “dynamically bends and shapes light”, is “best
reserved for the navigation layer”, and “brings life and vibrancy to the
material” through selective tinting. The design system talk adds concentricity,
grouped bar items and avoiding stacked backgrounds.

## DocForge Glass: our translation

**One line:** _Glass is chrome, paper is content._

DocForge Glass is an original web-native interpretation for documentation. We do
not copy Apple's assets, iconography or exact colours. Instead we translate the
material logic into a calm reading system:

- **Floating glass chrome** — a capsule-like top rail, a tall rounded sidebar
  panel, a compact contents inspector and the search sheet are the only surfaces
  with backdrop blur. Their backgrounds combine a cool white/haze gradient, a
  fine light rim, an inner top highlight and a soft coloured ambient shadow.
- **Satin content** — prose, tables, cards, callouts and code sit on opaque or
  nearly opaque "satin" surfaces. The card hover and active-nav states use a
  light fill and highlight rather than a second layer of blur. This follows the
  “avoid glass on glass” rule while keeping the hierarchy tactile.
- **Polar pearl and midnight ink** — light mode is an airy pearl canvas with
  diffused glacier-blue, orchid and aqua colour fields. Dark mode is deep ink
  with restrained cobalt, cyan and violet light. Accent: iris `#4655e1`, with
  aqua and violet as supporting light, never as text-sized noise.
- **Concentric cues** — 26–32 px shells surround 18–22 px content panels and
  capsule controls. The topbar is a 54 px pill; icon controls are circles; tabs
  are a segmented capsule; the search dialog is a large rounded sheet.
- **Light as feedback** — CSS custom properties drive a small specular highlight
  that follows a fine pointer across glass surfaces. Pressed controls contract
  a few percent; hover lifts the rim; selected nav items glow with a soft
  inner highlight. Everything is disabled or neutralised for reduced motion.
- **A home worthy of the theme** — the landing page gets a large, balanced hero,
  a decorative glass prism (pure CSS, hidden when space is tight) and a bento of
  five destination cards. The first card is a saturated “Getting started” tile;
  four smaller satin tiles carry colour-coded icon orbs. The same card markup
  remains portable and accessible.
- **Quiet reading first** — body text stays high contrast; shell glass never
  sits behind prose. Code keeps its own deep ink plate with a crisp specular
  edge. Focus rings, skip links, semantic landmarks and no-JS fallbacks survive.

## Material anatomy

| Layer | Literal treatment | Job |
|---|---|---|
| `ambient` | Fixed multi-radial colour field on the page background | Gives the glass something to refract and keeps large areas from feeling flat |
| `chrome glass` | Blur + saturation, gradient haze, hairline rim, inner top light, ambient shadow | Groups navigation and controls above content |
| `sheen` | Pointer-positioned radial highlight at low opacity | Makes controls feel lit and alive without hurting contrast |
| `satin content` | Semi-opaque card gradient, inset highlight, thin border, soft shadow | Holds real content with clear separation |
| `tint` | Accent-tinted fill only for selected/primary surfaces | Signifies selection or next action; never applied to every control |
| `ink plate` | Opaque, deep gradient code surface with subtle top glow | Maximal code legibility, consistent in both modes |

## Web constraints and fallbacks

- No external fonts, images, CDN imports or icon packages. System SF-alike sans
  and monospace stacks; SVG icons are inline data-URI masks.
- Effects rely on progressive CSS. If `backdrop-filter` is unavailable, the
  chrome falls back to a dense, readable frosted colour; all content remains
  usable without JS.
- `prefers-reduced-transparency: reduce` removes blur and increases fill opacity.
  `prefers-contrast: more` uses strong opaque fills and thicker boundaries.
  `prefers-reduced-motion: reduce` disables pointer glints, transforms and
  animations and uses instant scrolling.
- Glass chrome is sticky/fixed only where appropriate. On narrow screens the
  sidebar becomes a rounded glass drawer (≤1199 px), TOC becomes a compact
  disclosure (≤999 px), and the top rail becomes a compact capsule (≤760 px).
- Contrast is verified on the axe WCAG 2.2 AA tag set in light, dark, search and
  responsive states. Semi-transparent fills sit over known backdrop colours;
  text colours are set against their effective backgrounds.

## Implementation map

- `assets/theme.css` — all tokens, ambient, chrome, satin content, components,
  responsive/accessibility rules.
- `assets/app.js` — pointer-follow sheen on glass surfaces (small, dependency
  free); existing theme, nav, search, tabs, copy and dev behaviour unchanged.
- `assets/boot.js` — pre-paint theme resolution unchanged.
- `public/logo.svg`, `assets/favicon.svg` — new layered glass-document mark.
- `src/template.rs` — adds `page page--home` / `page page--docs` body classes for
  home-only hero and bento styling; no new JS dependency.
- `docs/guide/docforge-glass.md` — public design notes and live component
  specimen. `docs/guide/theming.md` — current tokens and behaviour.
- `tests/browser/run.cjs` — updated colour assertions, glass-page coverage and
  refreshed 390/768/1440 light/dark evidence.

## Design inspection checklist

- [ ] Glass only on topbar, sidebar, TOC and search sheet.
- [ ] No backdrop blur on cards, callouts, tabs, tables or prompts.
- [ ] Border radii feel concentric (parent radius > child radius).
- [ ] Hero and bento work at 1440, 768 and 390; no horizontal scroll at 320.
- [ ] Light and dark both read as the same material language.
- [ ] Focus ring visible on every interactive control; keyboard flows unchanged.
- [ ] No-JS fallback readable with OS dark handling.
- [ ] Search dialog feels like a sheet lifted from the top rail.
- [ ] Research claims are linked to Apple's primary sources.
