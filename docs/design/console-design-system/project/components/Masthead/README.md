The one piece of persistent chrome: the mark, which machine address you are
looking at, and when the page last refreshed.

It is a `<header class="masthead">` wrapping a `.wrap.masthead-inner` flex row
that pushes brand left and tools right, wrapping to two lines when narrow.

## The parts

**The mark** is CSS, not a file. `.brand-mark` is a 1.6rem (22.4px) tile in
`accent-soft` at `radius-md`, and its `::before` is an 8px square rotated 45°
with a 2px `accent` border — a diamond. It carries `aria-hidden="true"` because
the wordmark beside it already says the name.

**The address** is the single most important thing in this bar. A person may
have two troll instances open, and `127.0.0.1:7201` is how they know which
machine's registry they are reading. It is monospace, muted, and separated from
the wordmark by a 1px `rule` divider rather than by space alone.

**The theme picker** is a labelled native select offering System, Slate, Graphite,
Harbor, Daylight, Meridian and Parchment. System follows the operating system:
Daylight in light mode and Slate in dark mode. Selecting a palette applies it
until System is selected. The console stores an explicit selection in browser
localStorage; System removes the stored choice. If storage is unavailable, the
selection works for the open page.

**The pause control** is a plain secondary button that toggles its own label
between *Pause refresh* and *Resume refresh*. It ships `disabled` and is enabled
at startup before the first refresh, so the automatic cycle can be paused before
the first snapshot arrives.

**The timestamp** is `text`, not `muted`, while the words around it are muted —
the value outranks its label. It reads `Never` until the first refresh.

## Rules

- The 3px `accent` top border is the system's only heavy edge. Do not add a
  second one anywhere else; it is what makes this bar read as the top of the
  application rather than as a panel.
- The address is machine text: `mono`, and never abbreviated. Do not drop the
  port because it looks repetitive.
- Keep the refresh status and two controls on the right: *Refresh now* forces an
  immediate refresh, and *Pause refresh* stops the automatic cycle (then
  *Resume refresh* starts it again). Manual refresh works while paused.
- `min-height: 4rem` (56px) holds the bar steady while the timestamp changes
  width.
