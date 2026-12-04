The workhorse: a bordered panel with a `band` header naming a group, and a
table of its ports underneath.

Every section of the registry is built from this one shape — apps, services,
leases, unregistered listeners and red zones — with different columns. The
reader learns the pattern once.

## Anatomy

**`.group-head`** — a `band` strip with the group's name as an `<h3>`, a muted
summary beside it (*3 ports · 2 listening*), and the group's actions pushed
right. Its top corners match the panel's `radius-panel`; the bottom edge is a
1px `rule`.

**`.table-scroll`** — the table's wrapper, `overflow-x: auto`, and a labelled
`role="region"` with `tabindex="0"` so a keyboard user can scroll a wide table
without a pointer. The table has `min-width: 43rem` (602px) and does not
compress below it; on a narrow window the panel scrolls sideways rather than
crushing the port column. Horizontal scroll position is preserved across the
page's automatic refresh.

**Rows.** The first cell is a `<th scope="row">` holding the component name
with one or two `.row-note` lines under it — the service name and role, and who
claimed it. Stacking the secondary facts under the name instead of giving each
a column is what lets five columns carry about nine facts.

## The cells

- **Port / bind** — `.port` is the number in mono at weight 700, never
  wrapping. `.bind` sits under it as a 12px mono muted line. The port is the
  identity; the bind address is the qualifier.
- **Listener** — a `.state-line` of pills, then a `.row-note` per owning
  process (*node · PID 24918*), then a link to any red zone the port falls in.
  Observed reality, in order of importance.
- **Web page / dependencies** — a `.web-link` with a trailing `↗` and its
  resolved URL below in mono, so the target is visible before the click. Only
  rendered for `http`/`https` on a loopback bind with a validated path;
  everything else shows an em dash. An em dash in `muted` means "nothing here",
  and is never left blank.
- **Actions** — `.row-actions`, `width: 1%`, end-aligned, holding the
  **ActionsMenu**.

## Empty states

`.panel.empty` is the whole panel replaced by one muted line that says what the
section is and how to create the first one: *No red zones. Add a zone to block
allocation in its ranges.* When a filter is active the text changes to *No
matching entries.* — because "none exist" and "none match" are different facts.

## Rules

- Every user-supplied string goes through `.isolated-text`
  (`unicode-bidi: isolate`). Project names are arbitrary input and a
  right-to-left name must not reorder the row around it.
- Row headings and long names wrap with `overflow-wrap: anywhere`. A name is
  never truncated with an ellipsis — a port registry that hides half an
  identifier is useless.
- A row matching the active filter takes `.match` (`accent-soft`), and its row
  notes darken to `text` so they stay readable on the tint. That is the only
  row-level colour in the system.
- When the snapshot is stale the panel border goes dashed (`.stale .panel`) —
  the data is still shown, marked as possibly old, never blanked.
