A `<details>` disclosure holding the actions for one row, collapsed until
someone wants it.

A registry on a busy machine runs to dozens of rows. Two visible buttons per
row would put a hundred buttons on the page and bury the data the page exists
to show. Collapsing them to one control per row is what keeps the table
readable.

## Construction

`<details class="menu">` with a `<summary>` styled by the same rule as
`.button`, so the trigger is visually a secondary button. The native marker is
removed (`list-style: none` plus the `-webkit-details-marker` reset) and
replaced by a literal `▾` in the label. When open, the summary's border becomes
`accent` — the one place `accent` is used as a pure state indicator.

`.menu-items` is a column with a 0.25rem gap; `.menu-items .button` overrides
the shape's centring to `justify-content: start`, so the labels form a readable
left edge.

## Why `<details>`

It is keyboard-operable, screen-reader-announced and closes on Escape without a
line of JavaScript. The page re-renders itself every few seconds from a fresh
snapshot, and the render loop explicitly reopens any menu that was open before
the rebuild and restores its focus — a menu that collapsed under the reader's
hand on every refresh would make the table unusable.

## Rules

- The summary always reads `Actions ▾`, never the name of the first action. Its
  `aria-label` carries the specifics — *Actions for preview on port 4391* — so
  a screen-reader user hears which row they are on.
- Same order as a button row: least destructive first, `danger` last.
- Grouped rows (inside an app or stack panel) get the menu; ungrouped rows show
  their buttons inline, because there is room. That is the only rule deciding
  between the two.
- Keep it to two or three items. This is a row's actions, not a command
  palette.
- The menu is in the last cell, `.row-actions`, which is `width: 1%` and
  end-aligned — it takes only the space it needs so the data columns keep the
  rest.
