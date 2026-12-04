A label, its control and its hint, stacked in one grid cell — the only form
pattern in the system.

`.field` is a `<label>` wrapping its own input, so there is no `for`/`id` pair
to keep in sync and the whole block is a click target. It is a grid with a
0.25rem gap, `align-content: start` so fields in a row align at the top however
long their hints run, and `min-width: 0` so a long value cannot push the grid
wider than the dialog.

## Layout

`.form-grid` is two equal columns with a 0.65rem gap, collapsing to one column
below 27rem. `.wide` spans both. Inputs are full-width, `min-height: 2.45rem`
(34px), `radius-md`, 1px `control` border, and weight 450 — lighter than the
label above them, so typed values read as content rather than as more chrome.

A read-only input takes a `soft` ground. The border stays, so it still looks
like a field; the fill says you cannot change it.

**Checkbox** — `.check-field` is a horizontal label, 1.12rem box, with
`accent-color: var(--accent)` so the native control is themed without being
rebuilt. The system does not restyle checkboxes beyond that, and should not.

**Repeating rows** — `.component-list` is a `<fieldset>` for a variable-length
list, with `.component-fields` as a wrapping flex row whose first child flexes
2:1 against the second. The name field gets twice the width of the port field,
because names are long and ports are four digits. Port inputs are `mono`.

## Rules

- The label is weight 650, the hint is 12px `muted` at weight 400, the value is
  weight 450. Three ranks, always in that order.
- Hints say the constraint, not the obvious: *Use 1–64 lowercase letters,
  digits, dots, underscores or hyphens.* Never *Enter the app name.*
- A blank optional field states its default in the hint or the placeholder —
  *Leave the port blank for automatic allocation.* Never leave a person
  guessing what empty means.
- Validation failures appear in the dialog's error **Inset**, not under the
  field. The form keeps everything that was typed.

## Both hint forms, one style

The two hints in the top row are written differently on purpose: the left field
uses `span.small`, the right one a bare `<small>`. They render identically, and
that is the point of the card — the rule covers both.

It did not until 0.0.55. The stylesheet carried
`.field .small { font-weight: 400; color: var(--muted) }`, a class selector,
while the dialog builds every field hint as a bare `<small>`
(`element("small", options.hint)` in `actions.js`). So the rule matched
**nothing** on the live page, and hints inherited `.field`'s weight 650 in full
`text` ink, competing with the label above them.

The selector is `.field :is(.small, small)` now. Measured in a browser against
a running console: a dialog hint computes to **weight 400 in `#505e73`**, where
it was **650 in `#edf1f8`**. A test asserts both the rule and that the dialog
still creates `small` hints, so the two cannot drift apart again.
