A pill saying what a port or a lease is doing right now, and, for a lease,
the expiry block that sits beside it. The pills are the fastest thing to scan
on the page.

The preview shows each label the page can produce, and seven lease cases with
their meter, relative text and exact time, read at 12:00:00 UTC.

## The four styles

`.state` takes one of four modifiers:

| Class | Tokens | Labels the page puts in it |
|---|---|---|
| `live` | `live` on `live-bg` | *Listening* |
| `quiet` | `quiet` on `quiet-bg` | *Silent*, *Listener unknown*, *Lease state unknown*, *Disabled* |
| `warning` | `warning` on `warning-bg` | *Overdue*, *Expiring soon*, *Expires within 5 minutes*, *Enabled* (a red zone) |
| `conflict` | `danger` on `danger-bg` | *Zone conflict*, *Reclaimable* |

A permanent claim, a lease and an unregistered listener show *Listening*,
*Silent* or *Listener unknown* from the listener scan: an unregistered listener
is always *Listening*; a registered row whose status is neither listening nor
silent is *Listener unknown* (`listenerFacts` in `app.js`). *Zone conflict* is
added when the zone read lists the row in a conflict with an enabled red zone. A port can be both, and
both pills show in one `.state-line`, a wrapping flex row.

## Lease timing

`expiryFacts` builds `div.expiry` for each lease entry, ahead of the listener
pills. It holds, in order:

1. A `.state-line` of lease pills, when there are any:
   - *Overdue* (`warning`) or *Reclaimable* (`conflict`) when the core's lease
     `state` says so, or *Lease state unknown* (`quiet`) when it says that.
     These three come from the core's `state` alone.
   - *Expires within 5 minutes* (`warning`) when the lease is not overdue or
     reclaimable and has more than zero and fewer than 300 seconds left.
   - *Expiring soon* (`warning`) when it is not overdue or reclaimable and
     has more than zero and at most 7,200 seconds left, and the five-minute
     pill is not shown.
   A lease more than two hours out shows only the pills from the core's
   `state`.
2. `.relative-expiry`: the remaining or elapsed time through
   `Intl.RelativeTimeFormat` with `numeric: "always"`, for example *in 4
   minutes* or *1 minute ago*, in the largest unit that fits.
3. The meter, or *Time remaining unavailable* when the lease's start and end do
   not give a positive interval.
4. `<time class="row-note">` with the exact `expires_at` as both its text and
   its `datetime`.

The pills and the meter are recalculated from the clock on each render
(`test_lease_expiry_and_meter_edges`) and after a renew
(`test_lease_take_edit_renew_and_release_use_the_created_identity` in
`tests/browser/test_mutations.py`).

### The lease meter

A native `<meter class="lease-meter">`: `min` 0, `max` the lease's length in
seconds (`expires_at` minus `leased_at`), `value` the seconds remaining
clamped to that range. Its accessible name is *Time remaining on lease on port
N* (with the bind added when the port is shared), its `aria-valuetext` is the
relative text, and its fallback content reads *N% of the lease remains*. It is
a `.45rem` pill-shaped bar with a 1px `control` border on a `band` track. The
filled part is `accent`. With `.warm`, which is set under the same
five-minute condition as the *Expires within 5 minutes* pill, the fill is
`warning`. In List the meter is 4rem wide; in forced-colors mode it uses the
browser's own appearance.

## Construction

`display: inline-flex`, 12px text at weight 690, `.3rem` radius (4.2px), padding
`.15rem .4rem`, and a `::before` dot of `.4rem` (5.6px) in `currentColor`. The
dot gives each state a second channel beyond hue and inherits the ink.
`white-space: nowrap` keeps a pill on one line.

In forced-colors mode the stylesheet adds a 2px `currentColor` border to the dot
(`.state::before`).

## Rules

- **Ink, ground and dot go together.** A bare coloured word is not a state.
- **No row is tinted by state.** The only entry-level tint is `.match`
  (`accent-soft`), which means "matches your filter".
- **The label is a word, not a glyph.** Contrast for each pair in each of the six
  palettes is measured in `project/accessibility.md`.
- **Urgency has text as well as colour.** *Expires within 5 minutes* is a pill
  and, in the summary, `#leases-urgent` says the same count in words; see the
  MetricTile card.
