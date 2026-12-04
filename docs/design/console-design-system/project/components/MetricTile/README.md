Four counts across the top of the registry, each one a button that filters the
tables below it to the rows it counted.

That dual role is the whole idea: the number tells you something is wrong, and
pressing the same number shows you which rows. A separate filter control would
make the reader translate "3 expiring" into a query. Here the count *is* the
query.

## Structure

`.summary` is a four-column grid that drops to two columns below 47rem (658px
at this root size). Each `.metric` is a real `<button>` with `aria-pressed`,
laid out as a grid with `align-content: space-between`, so the label sits on
the top edge and the count on the bottom edge however tall the tile grows. A
`min-height` of 6.15rem (86px) keeps all four level when one label wraps to two
lines.

## States

- **Resting** — `surface` ground, `rule` border.
- **Hover** — `band` ground, `control` border. The border change is what makes
  it read as pressable; the ground change alone would be too quiet.
- **Pressed** (`aria-pressed="true"`) — `accent-soft` ground, `accent` border.
  Matching rows in the tables below then take the same `accent-soft`, which is
  how a reader connects the tile to its rows.
- **Disabled** — before the first snapshot arrives. The count shows `—`, not
  `0`: unknown and zero are different facts and must not look alike.

## Rules

- The count is `mono` with tabular figures and weight 720. Four counts ticking
  over on a timer must not shift the layout.
- The label is `muted` at weight 550 — the only place 550 is used. It is a
  label, so it stays below the number in rank.
- `expire-ink` (`warning`) and `conflict-ink` (`danger`) mark the two counts
  that mean something is wrong. The first two counts are plain `text`: 44
  unclaimed listeners is an observation, not a problem.
- Keep it to four. The grid is fixed at four columns and a fifth tile would
  wrap to a second row, which breaks the one-glance reading the bar exists for.

## The ink follows the value, not the column

Until 0.0.55 the two right-hand tiles carried `expire-ink` and `conflict-ink`
in the markup, so a count of `0` rendered in warning or danger: on a healthy
machine the two calmest numbers on the page were drawn as the two loudest.

The ink is applied by script now, from a `DRIFT_INK` map, and only when the
count is above zero. The `—` shown before the first snapshot carries none
either — unknown and zero must not look alike, and neither should look alarming.
