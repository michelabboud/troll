A page-level message in the main column, between the toolbar and the registry:
loading, a fetch failure, a degraded scan, reduced access, or the result of the
action you just took.

Five of them sit stacked in the markup at all times, each hidden until it has
something to say. `.banner:empty { display: none }` means an empty one occupies
nothing, so the gap between the toolbar and the first section does not twitch
as messages come and go.

## Variants

**Neutral** — `surface` on `rule`. Loading, and anything with no valence.

**Error** — `danger-bg` ground, `danger` ink. Carries a `role="alert"`
paragraph and usually a *Retry* or *Reload* button. The only banner that gets
a full tinted ground and matching ink.

**Warning** — `warning-bg` ground, `warning` ink. A partial scan, or a page
opened without a write token. Something is reduced, nothing has failed.

**Success** — `surface` ground with a 0.23rem `live` rule down the leading
edge. Not a green fill: a confirmation should be quieter than a failure, and
this one carries the full text of what happened, so it can run several lines.

## Rules

- A banner reports the state of the page or the result of an action. Anything
  about one port belongs in that port's row.
- Errors and access warnings carry their own recovery button inside the banner.
  Never report a failure without the control that retries it.
- `role="status"` for things that change under the reader (loading, action
  results), `role="alert"` for failures. Do not use `alert` for a success — it
  interrupts.
- The success banner uses `white-space: pre-line`, because an action result can
  be several lines — the ports it allocated, the components it created.
- Never stack more than two visible at once. If loading, an error and a warning
  are all live, something upstream is wrong.

## Banner or inset?

A banner is page-level and lives in the main column. An **Inset** is the same
idea scoped to a dialog. They share the warning and error treatments
deliberately, so the colour means the same thing in both places, but they are
separate classes and must not be mixed.
