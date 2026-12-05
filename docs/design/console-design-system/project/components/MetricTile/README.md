The summary row at the top of the page: three headline tiles and a fourth
tile that is itself a button. Seven numbers come from two reads, and four of
them are buttons that filter the entries below.

The preview shows the row three ways: a busy registry with one filter pressed,
a calm registry where every drift count is zero, and the row before the first
snapshot arrives.

## Structure

`.summary` is a four-column grid that drops to two columns below 47rem (658px
at this root size) and to one below 27rem. It sets `perspective: 1600px`, and
each `.stat` is turned with `rotateX(2deg)`.

Three tiles are `.stat` cards with a `.stat-label`, a large `.stat-value`
count, a third element, and one `.metric` button:

| Tile | Headline count | Counts | Read | Third element | Button |
|---|---|---|---|---|---|
| Claims held | `#claims-held` | permanent claims: the `apps` and `services` rows | `/api/v1/ports` | `.rack-frame` with the rack | Claimed silent |
| Leases held | `#leases-held` | the `leases` rows | `/api/v1/ports` | `#leases-urgent` | Leases expiring within 2 h |
| Listening now | `#listening-now` | distinct socket `id` values over every claim row's listeners, every lease row's listeners and the `unregistered` rows | `/api/v1/ports` | none | Listening unclaimed |

`renderSummary` in `app.js` computes the three headline counts. A socket
reported on two rows is counted once
(`test_headline_counts_come_from_the_one_ports_read` in
`tests/browser/test_views.py`).

The fourth tile, `.stat.stat-drift`, has no heading and no headline count. Its
`.metric` button fills the tile and shows *Zone conflicts* over its count, at
`min-height: 6.1rem` and the headline count size, so it is as tall as its
neighbours in the row at 1280px and at 600px.

## The four drift buttons

Each button is a `<button class="metric" data-drift="…" aria-pressed>` and its
count is `counts[key]` from `/api/v1/drift`, a separate read from `/ports`:

| `data-drift` | Label | Count |
|---|---|---|
| `claimed_silent` | Claimed silent | `counts.claimed_silent` |
| `leases_expiring` | Leases expiring within 2 h | `counts.leases_expiring` |
| `listening_unclaimed` | Listening unclaimed | `counts.listening_unclaimed` |
| `zone_conflicts` | Zone conflicts | `counts.zone_conflicts` |

Pressing a button sets that filter and sets `aria-pressed="true"`; pressing it
again clears it. Only one drift filter is active at a time. It intersects with
the search box and the two selects (`renderRegistry`, `matchingRows`). The
accessible name of a button is its label followed by its count, for example
*Listening unclaimed 2*.

## The leases-held note

`#leases-urgent` is `.stat-note`. It reads *N lease(s) expire(s) within five
minutes* and takes `.urgent` (`warning` ink, weight 650) when any lease has more
than zero and fewer than 300 seconds left and its core state is not overdue or
reclaimable. Otherwise it reads *No lease expires within five minutes* in muted
ink. The page clock decides this at each render. It is separate from the
two-hour window in the *Leases expiring within 2 h* label, whose count comes
from `/drift`
(`test_five_minute_urgency_is_apart_from_the_two_hour_drift_window`).

## The claims rack

`.rack-frame` (`aria-hidden="true"`) holds `.rack`, eight `<i>` slabs of fixed
heights (30, 22, 27, 14, 24, 19, 29 and 11px), each filled with a
`mark-front` to `mark-side` gradient. `.rack` is tilted with
`rotateX(54deg) rotateZ(-40deg)` to read as an isometric rack. The heights are
fixed in the stylesheet and do not change with any count. Under
`prefers-reduced-motion: reduce` the transform is removed and the slabs sit
side by side; in forced-colors mode each slab gets a 1px `CanvasText` border.

## States

- **Resting** (`.metric`) — `surface` ground, `control` border.
- **Hover** — `band` ground, `control` border. A `.stat` also changes its
  shadow on hover; neither the card nor its button moves
  (`test_a_card_does_not_move_under_the_pointer_on_hover`).
- **Pressed** (`aria-pressed="true"`) — `accent-soft` ground, `accent` border.
  In forced-colors mode the border is `Highlight` and the label is underlined.
- **Disabled** — before the first snapshot, and the whole row stays this way
  until a read succeeds. Every headline count and every button count shows `—`,
  and the buttons take the `rule` border.

## Ink

- The count is `mono` with tabular figures and weight 720; the label is
  `muted` at weight 550.
- `expire-ink` (`warning`) and `conflict-ink` (`danger`) are applied by script,
  from the `DRIFT_INK` map in `app.js`, to the `leases_expiring` and
  `zone_conflicts` counts, and only when the count is above zero. The two
  counts at zero, and the `—` before the first snapshot, take the ordinary
  text ink. `claimed_silent` and `listening_unclaimed` never take either ink
  (`test_zero_counts_are_neutral_and_positive_counts_warn`).

## Rules

- Keep it to four drift buttons. `.summary` is a four-column grid and a fifth
  tile would start a second row.
- *Refresh now* in the masthead performs the read; the summary has no refresh
  control of its own.
- The rack carries `aria-hidden="true"`, as the masthead's cube does.
