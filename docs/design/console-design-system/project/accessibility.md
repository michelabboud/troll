# Accessibility

Measured, not asserted. Every ratio below was computed from the hex values in
`tokens.json` using the WCAG 2.x relative-luminance formula, for both themes.

## Text contrast

WCAG AA wants 4.5:1 for body text and 3:1 for text at 24px or above. **Every
text pairing the console actually uses clears 4.5:1 in both themes.** The
weakest is `muted` on `soft` at 5.88:1 — still a third above the bar.

| Ink on ground | Light | Dark |
|---|---|---|
| `text` on `surface` | 15.85 | 14.39 |
| `text` on `canvas` | 14.66 | 16.14 |
| `text` on `band` | 15.05 | 13.57 |
| `text` on `accent-soft` | 13.77 | 10.41 |
| `muted` on `surface` | 6.58 | 7.85 |
| `muted` on `band` | 6.25 | 7.40 |
| `muted` on `canvas` | 6.09 | 8.81 |
| `muted` on `soft` | 5.88 | 6.75 |
| `accent` on `surface` | 7.47 | 9.27 |
| `accent` on `canvas` | 6.91 | 10.39 |
| `accent` on `accent-soft` | 6.49 | 6.70 |
| `accent-text` on `accent-fill` | 7.47 | 8.50 |
| `danger` on `surface` | 7.07 | 9.91 |

That `muted` holds above 5.8:1 everywhere is the single best thing about this
palette. Secondary text in most interfaces is a grey chosen by eye and lands
near 3:1; here it is a genuine second rank that is still comfortably readable.

## State pills

Each pill is its ink on its own ground. All four clear 4.5:1 in both themes.

| Pill | Light | Dark |
|---|---|---|
| `live` on `live-bg` | 7.35 | 7.37 |
| `quiet` on `quiet-bg` | 6.30 | 7.03 |
| `warning` on `warning-bg` | 6.00 | 8.11 |
| `danger` on `danger-bg` | 6.16 | 7.86 |

The four are also separable without colour. Each carries a dot in
`currentColor`, each is labelled in words — *Listening*, *Silent*, *Zone
conflict* — and the inks differ in lightness, not only hue. Nothing in this
system asks a reader to tell red from green.

## Non-text contrast — one finding

Borders, form-control edges and other meaningful non-text boundaries need 3:1.

| Boundary | Light | Dark |
|---|---|---|
| `control` on `surface` | **3.07** | 4.74 |
| `control` on `canvas` | **2.84** ✗ | 5.31 |
| `focus` on `canvas` | 5.23 | 10.39 |
| `focus` on `surface` | 5.65 | 9.27 |

**`control` on `canvas` is 2.84:1, below the 3:1 minimum.** This is the real
case, not a hypothetical one: the *Pause refresh* button in the masthead, the
toolbar's process-kind select, and every secondary button in a section header
sit with their `control` border against `canvas` or `surface` at roughly these
ratios. In light mode the outline of an interactive control is at or just under
the threshold.

Dark mode is fine at 4.74 and 5.31. The fix, if it is taken, is to darken
`control` in the light theme only — around `#7a8699` would bring it to about
3.6:1 on canvas without changing anything else.

`rule` is 1.34:1 in light and 1.59:1 in dark. That is correct and not a finding:
`rule` is a decorative divider, and the system's own guidance says a boundary
you can operate must use `control` instead.

## Beyond contrast

What the shipped markup already does, worth keeping:

- A skip link to the registry, visible on focus.
- Every section is a landmark with `aria-labelledby`, and each heading takes
  `tabindex="-1"` so a jump link can move focus to it.
- Summary tiles are real `<button>`s with `aria-pressed`, not styled divs.
- Tables use `<th scope="col">` and `<th scope="row">`; the row header is the
  component or project name, which is the right anchor for a screen reader
  reading a port row.
- Each scrollable table is a labelled `role="region"` with `tabindex="0"`, so a
  keyboard user can scroll a wide table without a mouse.
- Errors are `role="alert"`, status lines are `role="status"`.
- `unicode-bidi: isolate` on every user-supplied name, so a project named in a
  right-to-left script cannot reorder the row around it.
- The focus ring is never removed, anywhere.

One gap to note beside the contrast finding: the state pill's dot is generated
content on a `::before`, so it disappears under forced-colors / high-contrast
mode. The word beside it carries the meaning, so nothing is lost — but the
pill's ground disappears too, and the four states become visually identical
there. Worth a `forced-colors` block if the console is ever used that way.
