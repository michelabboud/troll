One button shape, four intents, and a deliberate refusal to make the
destructive one loud.

`.button` is `inline-flex`, `min-height: 2.2rem` (31px), `radius-button`, a 1px
`control` border on `surface`, label at weight 650. The same class works on
`<button>` and `<a>`; `text-decoration: none` and `white-space: nowrap` are set
so a link never underlines or breaks inside the shape.

## Variants

**Primary** — `accent-fill` ground, `accent-text` label, border matching the
fill. One per section header at most: *Reserve app*, *Claim port*. On hover it
moves to `accent-hover`, which darkens in light and lightens in dark — hover
always steps away from the page.

**Secondary** — the base. `surface` ground, `control` border, `soft` on hover.
Most buttons in the console are this.

**Danger** — `danger` ink on the ordinary secondary shape. **No fill.** Every
app panel header carries a *Release app*, and filling them all red would make
the registry look like a list of problems. The red lettering is enough to make
a reader pause, and the confirmation dialog does the real work of preventing
mistakes.

**Disabled** — `soft` ground, `muted` label, `rule` border, `cursor: default`.
Every write control ships disabled and is enabled only once the snapshot has
loaded and the page's access token has been accepted, so the console can never
offer an action it cannot perform.

## Grouping

`.actions` is a flex row with a 0.42rem gap, justified to the end. Order inside
it is least to most destructive, left to right, so the dangerous one is never
where a hand lands by default. In a dialog, `.form-actions` is the same row
with the cancel path first and the committing button last.

## Rules

- The dangerous button is never primary, and never the first button in a row.
  The one exception is a dialog that exists only to destroy something, where
  `#dialog-submit.danger` additionally takes a `danger` border.
- Labels are verb phrases naming the object: *Add components*, *Release stack*,
  *Preview sweep*. Never *OK*, never *Submit*.
- A button that acts on a whole section lives in that section's header. A
  button that acts on one row lives in that row's actions menu. Nothing acts on
  the registry from the masthead.
- Do not add a size scale. The one exception already in the system is
  `.form-actions .button`, which grows to 2.45rem to match the input height
  beside it.
