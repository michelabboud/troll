The registry's entries and the groups that hold them, in two layouts: Cards
and List. Every section of the page is built from the same `.entry` node;
the Cards / List switch changes one class on the container and builds nothing
again.

The preview renders the same content twice, once per layout: an app group with
three components, a single claim, a lease stack, an unregistered listener and a
red zone, each under its section heading.

## The density switch

`.segmented` in the toolbar, labelled *Layout*, holds two buttons, *Cards* and
*List*, each with an icon and `aria-pressed`. `applyDensity` in `app.js`
toggles `list-view` on `#registry-rows` and sets both `aria-pressed` values.
The choice is stored in `localStorage` under `troll.console.density` as `cards`
or `list` and is shared by the Console and Apps screens. Cards is the default,
also for an unknown stored value or when storage refuses the read. A switch
reuses every entry node, its focus, its listeners and its IDs, and makes no
request (`test_density_toggle_keeps_nodes_and_makes_no_requests`,
`test_density_persists_and_survives_denied_storage`).

## Anatomy of an entry

`<article class="entry" aria-label="…" tabindex="-1">` is a grid with four
parts:

- **`.entry-port`** — a `.chip.port` with the port number and a `code.bind`
  line under it. A bind too long for the port column (at most 9rem) wraps inside
  it.
- **`.entry-title`** — `.entry-name` (weight 650) and `.entry-notes`, one
  `.row-note` per fact: service and role, and who claimed it; for a lease, its
  purpose and its holder.
- **`.entry-facts`** — in order: for a lease, the expiry block first (see
  StateBadge); then a `.state-line` of pills; one `.row-note` per owning
  process (*name · PID n*); a `.row-note` link to each red zone the port falls in;
  then, for a claim, the `code.link-target` URL, a *Used by* note and a
  *Container* note when the claim has them.
- **`.entry-actions`** — named buttons and links, each an `icon-action` with a
  16px inline SVG and a `.action-label`. Which ones appear depends on the entry:

| Entry | Actions |
|---|---|
| Claim, component or service | *Open* (only with a valid web field, see below), *Add components* (a single claim only), *Edit*, *Release* (*Remove* for a component) |
| Lease | *Edit*, *Renew*, *Release* |
| Unregistered listener | *Claim* (primary) |
| Red zone | *Edit*, *Disable* or *Enable*, *Remove* |

Release, Remove and Disable use the `danger` button style. Each action's
`aria-label` names its target, for example *Edit orchard component web on port
41010*; where another allocation or listener shares the port number the name
adds the bind (`bindNote`).

**Open** is an `<a class="button icon-action open-link">` that exists only on
a permanent claim. `claimLink` builds its URL from the claim's `web` field:
`http` or `https`, a path matching `WEB_PATH`, and a bind of `127.0.0.1`,
`0.0.0.0`, `::1` or `::`, mapped to `127.0.0.1` or `[::1]`. The page sets
`target="_blank"` and `rel="noopener noreferrer"` on it. The preview uses
`href="#"` and leaves `target` off so that a click does not open a tab.

**Zones.** A red zone is `.entry.zone-entry`. Its grid puts the title, then
`code.zone-ranges`, then the facts and actions on separate lines. Its facts are
an *Enabled* or *Disabled* pill and a `ul.zone-conflicts` of links to the
claims and leases inside it; an enabled zone that holds none shows a *No
conflicts* note instead of the list (`zoneEntry`). A zone named `.` or `..` has its three buttons
disabled and a note pointing to the command line.

## Groups

| Group | Where | Markup | Heading | Actions |
|---|---|---|---|---|
| App | Console | `article.group` | `h4` project name | *Show in Apps*, *Add components*, *Release app* |
| Stack | Console | `article.group` | `h3` project name, with the stack ID beside it | *Show in Apps*, *Renew stack*, *Release stack* |
| Project | Apps screen | `section.group.project` | `h3` with a `.chip.project-mark` initial | *Add components*, *Release app* |
| Stack in a project | Apps screen | `article.group` | `h5` stack ID, with *Stack · N leases* beside it | *Renew stack*, *Release stack* |

`.group` has a `band` ground, a 1px `rule` border and `.75rem` radius. Its
`.group-head` holds `.group-title` (the heading and a muted `.small` summary,
such as *3 ports · 1 listening*) and the `.actions`. A group's entries sit in
`.entries` inside it. *Release app* appears only for a project that the
`/api/v1/apps` read lists; a project's leases are never part of it. A
project section on the Apps screen splits into `.project-part` groups headed
*Claims* and *Leases*.

A single claim or service outside any group is named by its project and shows
the service as a note. Inside a group the entry is named by its component, or
by its service when there is no component.

## Cards

`.entries` is a grid of `repeat(auto-fill, minmax(min(21rem, 100%), 1fr))`
with a `.75rem` gap and `perspective: 1600px`. `.entry` is a `surface` card
with a `.75rem` radius, an inset highlight and a drop shadow, turned with
`rotateX(2deg)`. On hover only the shadow changes, so the card does not move
under the pointer (`test_a_card_does_not_move_under_the_pointer_on_hover`).
Under `prefers-reduced-motion: reduce` the perspective, transform and
transition are removed.

Long names, notes and facts wrap with `overflow-wrap: anywhere`.

## List

`.list-view .entries` is one bordered surface and each `.entry` is one row of
four columns: `6.5rem` for the port, `minmax(0, 1.6fr)` for the title,
`minmax(0, 3fr)` for the facts and `10.5rem` for the actions. A row has a fixed
`block-size`, so every row in a list is the same height (`test_list_rows_are_compact_and_aligned`).

- The name, notes, facts, bind and zone ranges are single lines clipped with an
  ellipsis. A row that holds focus shows them in full over the rows below,
  without moving any of them (`.entry:focus-within`;
  `test_long_values_are_disclosed_in_both_layouts`,
  `test_list_disclosure_keeps_lower_controls_in_place`).
- The notes of a row run together on one line, separated by ` · `.
- The `.action-label` is hidden. On hover or keyboard focus of the button it
  appears as a small tooltip positioned under the button. The `aria-label`
  carries the name in every layout.
- A lease's meter is 4rem wide.
- Below 47rem a row has `block-size: auto`, takes the Cards grid areas (port
  and title, then facts, then actions) and shows its values in full.

## Empty and filtered states

`.panel.empty` is one muted line in place of a section's entries. It says what
the section is and how to create the first entry:

| Section | Text |
|---|---|
| Apps | *No apps. Reserve an app to allocate its component ports.* |
| Services and single claims | *No single claims. Claim a port to register it.* |
| Leases | *No leases. Take a lease or stack to reserve temporary ports.* |
| Listening with no claim | *No unregistered listeners.* |
| Red zones | *No red zones. Add a zone to block allocation in its ranges.* |
| Projects | *No projects.* |

While a filter or search is active every one of them reads *No matching
entries.*, because none exist and none match are different facts.

## Filter match and stale data

- A grouped entry that matches the active filter takes `.match` (`accent-soft`
  ground), its notes darken to `text`, and it gets a first note, *Matches
  filter*, so that List's ellipsis cannot clip it
  (`test_list_keeps_the_match_marker_visible`). Rows of the same group that do
  not match stay in view as context, and `#match-summary` counts the matches
  apart from the context rows.
- When the last read failed and the rows are kept, `#registry-rows` takes
  `.stale` and the `.panel`, `.group` and `.entry` borders turn dashed. In List
  the `.entries` surface takes the dashed border; the Cards `.entries` grid is
  not outlined (`test_stale_page_outlines_panels_but_not_the_cards_grid`).

## Rules

- Project, component, service and purpose names, stack IDs, owners and
  holders, process names, dependent projects, containers, and zone labels and
  reasons are rendered through `<bdi class="isolated-text" dir="auto">`
  (`unicode-bidi: isolate`), built with `textContent`. A right-to-left project
  name does not reorder the text around it.
- An entry is never recoloured as a whole; the only entry-level tint is
  `.match`.
