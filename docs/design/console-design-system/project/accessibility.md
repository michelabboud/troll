# Accessibility

The table uses the WCAG relative-luminance formula on the colours in the
embedded stylesheet. The Rust test compares unrounded ratios against 4.5:1 for
text and 3:1 for operable edges, meaningful indicators and focus. System light
uses Daylight. System dark uses the same colours as Slate.

The lowest text ratio is **4.58:1**, Parchment's primary-action ink on its
hover fill. The lowest non-text ratio is **3.18:1**, Daylight's control edge
on the resting primary-action fill. For the two artboard control placements,
the lowest ratios are **3.38:1** against the page and **3.66:1** against a card,
both in Daylight.

The artboard supplies the danger ink and tinted hover ground for release
openers. The confirmation uses its filled destructive pair in every enabled
state and adds an underline on hover. The focus outline sits outside the
button on the adjacent dialog surface. Operable edges use `control` by default.
The pressed metric uses accent ink at its edges, as do the hovered primary
action and the pressed layout button. Card and list
dividers use the decorative `rule`. The lease meter's fill is measured against
its track, which carries a `control` edge.

## Contrast ratios

| Pair | Use | Minimum | Slate | Graphite | Harbor | Daylight | Meridian | Parchment |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `text` on `surface` | Cards, inputs, dialogs and tooltips | 4.5 | 13.98 | 14.54 | 13.73 | 15.85 | 17.46 | 16.09 |
| `text` on `canvas` | Page headings and body | 4.5 | 16.51 | 16.51 | 16.44 | 14.65 | 15.53 | 14.64 |
| `text` on `band` | Insets, groups and hovered metrics | 4.5 | 15.08 | 15.32 | 14.97 | 15.44 | 16.68 | 15.30 |
| `text` on `soft` | Neutral button hover and read-only fields | 4.5 | 15.08 | 15.32 | 14.97 | 15.44 | 16.68 | 15.30 |
| `text` on `button` | Neutral buttons and selects | 4.5 | 13.79 | 13.88 | 12.23 | 15.85 | 17.46 | 16.09 |
| `text` on `accent-soft` | Pressed metrics and matched rows | 4.5 | 13.62 | 13.33 | 12.55 | 13.77 | 14.75 | 13.55 |
| `muted` on `surface` | Hints, binds and row notes | 4.5 | 6.42 | 6.90 | 7.16 | 6.58 | 7.36 | 7.53 |
| `muted` on `canvas` | Toolbar labels and sweep hint | 4.5 | 7.58 | 7.84 | 8.57 | 6.08 | 6.54 | 6.85 |
| `muted` on `band` | Headers, insets and metric hover | 4.5 | 6.92 | 7.27 | 7.80 | 6.41 | 7.03 | 7.16 |
| `muted` on `soft` | Disabled buttons | 4.5 | 6.92 | 7.27 | 7.80 | 6.41 | 7.03 | 7.16 |
| `muted` on `accent-soft` | Pressed labels and matched rows | 4.5 | 6.26 | 6.33 | 6.54 | 5.72 | 6.22 | 6.34 |
| `accent` on `surface` | Links and dialog summary | 4.5 | 6.81 | 7.47 | 8.00 | 7.47 | 6.16 | 5.88 |
| `accent` on `canvas` | Links on the page | 4.5 | 8.05 | 8.48 | 9.58 | 6.90 | 5.48 | 5.35 |
| `accent` on `accent-soft` | Links in matched rows | 4.5 | 6.64 | 6.84 | 7.31 | 6.49 | 5.20 | 4.95 |
| `accent` on `soft` | Hovered Open link | 4.5 | 7.35 | 7.87 | 8.72 | 7.28 | 5.88 | 5.59 |
| `accent-text` on `accent-fill` | Primary, pressed layout and current screen | 4.5 | 6.64 | 6.84 | 7.31 | 6.49 | 5.20 | 4.95 |
| `accent-text` on `accent-hover` | Hovered primary, layout and screen | 4.5 | 4.81 | 5.20 | 4.96 | 5.96 | 4.86 | 4.58 |
| `warning` on `surface` | Positive expiry counts | 4.5 | 8.59 | 9.01 | 8.35 | 5.93 | 6.75 | 6.26 |
| `warning` on `band` | Hovered expiry counts | 4.5 | 9.27 | 9.49 | 9.11 | 5.77 | 6.46 | 5.95 |
| `warning` on `accent-soft` | Pressed expiry counts | 4.5 | 8.38 | 8.26 | 7.64 | 5.15 | 5.71 | 5.27 |
| `danger` on `surface` | Positive conflict counts | 4.5 | 6.71 | 7.09 | 6.80 | 6.54 | 7.31 | 6.57 |
| `danger` on `band` | Hovered conflict counts | 4.5 | 7.24 | 7.47 | 7.42 | 6.37 | 6.98 | 6.25 |
| `danger` on `accent-soft` | Pressed conflict counts | 4.5 | 6.54 | 6.50 | 6.22 | 5.68 | 6.17 | 5.53 |
| `danger` on `button` | Release or removal opener | 4.5 | 6.63 | 6.77 | 6.06 | 6.54 | 7.31 | 6.57 |
| `danger` on `danger-bg` | Release hover, errors and pills | 4.5 | 7.11 | 7.17 | 7.17 | 5.72 | 6.31 | 5.77 |
| `dFillInk` on `dFill` | Destructive confirmation states | 4.5 | 5.61 | 5.44 | 5.65 | 6.54 | 7.31 | 6.57 |
| `chip-ink` on `chip-a` | Port chips and project marks | 4.5 | 6.78 | 8.33 | 6.55 | 9.15 | 9.13 | 8.66 |
| `live` on `live-bg` | Listening pills | 4.5 | 8.23 | 8.65 | 8.54 | 4.77 | 5.15 | 5.66 |
| `quiet` on `quiet-bg` | Silent and unknown pills | 4.5 | 6.92 | 7.27 | 7.80 | 6.41 | 7.03 | 7.16 |
| `warning` on `warning-bg` | Warning pills, banners and insets | 4.5 | 9.27 | 9.49 | 9.11 | 5.77 | 6.46 | 5.95 |
| `control` on `canvas` | Control edge on the page | 3.0 | 5.55 | 5.82 | 6.79 | 3.38 | 3.47 | 3.48 |
| `control` on `surface` | Control edge on a card or dialog | 3.0 | 4.69 | 5.12 | 5.67 | 3.66 | 3.90 | 3.82 |
| `control` on `band` | Edge on a header or inset | 3.0 | 5.06 | 5.40 | 6.19 | 3.56 | 3.72 | 3.64 |
| `control` on `soft` | Hover and read-only edge | 3.0 | 5.06 | 5.40 | 6.19 | 3.56 | 3.72 | 3.64 |
| `control` on `button` | Resting button edge | 3.0 | 4.63 | 4.89 | 5.05 | 3.66 | 3.90 | 3.82 |
| `control` on `accent-fill` | Resting primary edge | 3.0 | 4.58 | 4.70 | 5.19 | 3.18 | 3.29 | 3.22 |
| `control` on `accent-soft` | Edge in a matched row | 3.0 | 4.58 | 4.70 | 5.19 | 3.18 | 3.29 | 3.22 |
| `control` on `danger-bg` | Error banner and danger edge | 3.0 | 4.97 | 5.18 | 5.98 | 3.20 | 3.36 | 3.36 |
| `control` on `warning-bg` | Warning banner or inset edge | 3.0 | 5.06 | 5.40 | 6.19 | 3.56 | 3.72 | 3.64 |
| `accent` on `band` | Lease meter fill on its track | 3.0 | 7.35 | 7.87 | 8.72 | 7.28 | 5.88 | 5.59 |
| `warning` on `band` | Warm lease meter fill on its track | 3.0 | 9.27 | 9.49 | 9.11 | 5.77 | 6.46 | 5.95 |
| `accent-text` on `canvas` | Hovered primary, layout and screen edge | 3.0 | 8.05 | 8.48 | 9.58 | 6.90 | 5.48 | 5.35 |
| `accent-text` on `surface` | Hovered primary edge on a card or dialog | 3.0 | 6.81 | 7.47 | 8.00 | 7.47 | 6.16 | 5.88 |
| `live` on `surface` | Success banner indicator | 3.0 | 8.75 | 8.95 | 8.78 | 5.33 | 5.89 | 6.38 |
| `focus` on `canvas` | Focus on the page | 3.0 | 8.05 | 8.48 | 9.58 | 6.90 | 5.48 | 5.35 |
| `focus` on `surface` | Focus on a card or dialog | 3.0 | 6.81 | 7.47 | 8.00 | 7.47 | 6.16 | 5.88 |
| `focus` on `band` | Focus on a header or inset | 3.0 | 7.35 | 7.87 | 8.72 | 7.28 | 5.88 | 5.59 |
| `focus` on `accent-soft` | Focus within a matched row | 3.0 | 6.64 | 6.84 | 7.31 | 6.49 | 5.20 | 4.95 |
| `focus` on `danger-bg` | Focus in an error banner | 3.0 | 7.22 | 7.54 | 8.44 | 6.54 | 5.31 | 5.16 |
| `focus` on `warning-bg` | Focus in a warning banner or inset | 3.0 | 7.35 | 7.87 | 8.72 | 7.28 | 5.88 | 5.59 |

`palette_meets_contrast_minimums` in `crates/troll/src/serve/web.rs` checks the
whole stylesheet for palette definitions and scoped assignments. The same
inventory generates this table with `cargo test --offline
palette_meets_contrast_minimums -- --nocapture`. The saved table and colour
tokens are compared with the embedded stylesheet by the offline Rust tests.
`test_shipped_palettes` in `tests/browser/test_palettes.py` reads computed
colours for focus, hover and pressed states from the served console in
Chromium, for the six palettes and both system schemes.

## Beyond contrast

- A skip link becomes visible on focus. Section headings and registry
  entries can receive focus from jump links.
- Summary tiles and the Cards / List buttons use `aria-pressed`. Errors and
  status lines have live-region roles.
- Icon actions carry a target-specific accessible name. In List the visible
  word appears on hover and keyboard focus. Lease time remaining is a labelled
  native meter, and the expiry text states urgency in words.
- User-supplied names use directional isolation to keep their text in order.
- State pills pair their status words with a dot. Forced-colours mode keeps
  the dot outline and uses a system highlight for focus and selected edges.
- On hover a card's shadow changes, with a shadow transition; the card's
  transform does not change. Under `prefers-reduced-motion: reduce` cards
  have no transform and no transition. Forced-colours
  mode underlines the pressed layout button and restores the meter's native
  appearance.
