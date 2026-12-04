A pill saying what a port is doing right now — the fastest thing to scan on the
page, and the only place the system spends colour on meaning.

## The four states

| Pill | Means | Tokens |
|---|---|---|
| `live` | A socket is genuinely listening on this port. | `live` on `live-bg` |
| `quiet` | Claimed but silent, or a listener Troll cannot identify. | `quiet` on `quiet-bg` |
| `warning` | Something will lapse — a lease near expiry. | `warning` on `warning-bg` |
| `conflict` | A real clash: the port sits inside a red zone. | `danger` on `danger-bg` |

`quiet` covers two different facts — *Silent* and *Listener unknown* — and that
is intentional. Both mean "nothing to act on here", and giving the second its
own colour would imply it needs attention.

## Construction

`display: inline-flex`, 12px text at weight 690, `radius-sm`, and a `::before`
dot of 0.4rem (5.6px) in `currentColor`. The dot is the reason the pill works:
it gives each state a second channel beyond hue, and it costs nothing because
it inherits the ink.

Several pills on one row go in a `.state-line`, a wrapping flex row — a port
can be both listening and in conflict, and both facts show.

## Rules

- **Always ink, ground and dot together.** A bare coloured word is not a state
  in this system.
- **Never colour the row.** A row tinted `danger-bg` would drown the four pills
  inside it. The only row tint is `accent-soft`, and it means "matches your
  filter", not "something is wrong".
- **Never use a state ink as body text.** `live` as a text colour reads as a
  link; `danger` as text reads as an error message. They belong inside the pill.
- **The label is a word, not a glyph.** Each pill clears 4.5:1 in both themes
  and is legible without colour — see the Accessibility section.
- `white-space: nowrap`, so a pill never breaks across lines mid-state.

## Known issue

The dot is generated content and the ground is a background colour, so under
forced-colors mode both disappear and the four states become visually
identical. The words still distinguish them, so nothing is lost outright, but
the at-a-glance reading is. A `forced-colors` block giving each state a border
would fix it.
