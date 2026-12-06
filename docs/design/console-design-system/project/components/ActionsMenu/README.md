The per-entry actions: named icon buttons on every entry. They replaced the
Actions menu of the old port table, and this card describes that change.

## What changed

The first console put one `<details class="menu">`, labelled `Actions ▾`, in the
last cell of each table row. The shipped page has no port table. Its markup has
no `<details class="menu">`, and `style.css` has no rule for `.menu`,
`.menu-items` or `.row-actions`. Each entry is an `<article class="entry">`
(`entry()` in `app.js`) whose last child, `.entry-actions`, holds the buttons
themselves; there is no disclosure to open. What the render loop keeps across a
rebuild is focus (see *Focus*).

The buttons are the ones the **Button** card describes: `.button.icon-action`,
an icon and a label, built by `writeButton`.

## Controls by entry

| Entry | Controls, in order |
|---|---|
| Claim in an app group or project | Open (when the claim has a valid web link), Edit, Release; a component claim says Remove |
| Claim outside a group (a service or a single claim) | Open (as above), Add components, Edit, Release |
| Lease, in a stack or alone | Edit, Renew, Release |
| Unregistered listener | Claim |
| Red zone | Edit, Disable or Enable, Remove |

Group headers carry their own: an app group, or a project with a permanent
claim, has *Show in Apps* (on the Console only), *Add components* and *Release
app*; a project with only leases has none; a stack has *Show in Apps* (on
the Console only), *Renew stack* and *Release stack*. *Release app* appears only
for a project the `/apps` read lists. A listener entry has *Claim* and no release
control.

The zones named `.` and `..` have their three buttons disabled and a note,
*Manage this zone with the command line.*

## Names

Each button's accessible name starts with its visible label and adds its target:
*Edit orchard on port 41010*, *Renew lease on port 42010*, *Remove component
orchard component web on port 41010*. When another claim, lease or listener holds
the same port, the name of an *Edit*, *Renew*, *Release* or *Remove*
control ends with the bind, as in *Release shared-one on port 41060 on
127.0.0.1*; an *Open* link puts the bind before *(opens in a new tab)*, and
*Add components* names the project only. The claim, component and lease release
dialogs name the bind in their title and in their scope sentence. A listener's
*Claim* name always includes the bind.

## Cards and List

The preview shows both layouts from the same markup. In Cards, each button shows
its icon and its label. In List, `#registry-rows` carries `.list-view`, the label
is hidden, and a button shows its label in a small panel under it on `:hover` and
on `:focus-visible`. Switching layout changes that one class; the entry nodes are
kept (`test_density_toggle_keeps_nodes_and_makes_no_requests` in `test_views.py`).

## Disabled

Every button on an entry is `[data-write]`, except on the zones named `.` and
`..`, whose buttons have the attribute removed and stay disabled. A
`[data-write]` button is disabled until the first read has loaded and the page
has a token, and again after the server rejects the token (`renderAccess`).

## Focus

Each control has a `data-focus-key`. When a poll replaces the entry nodes,
`restoreFocus` focuses the control with the same key; when that control is gone it
focuses the heading of the nearest labelled section. Closing the action dialog
returns focus to the button that opened it. Tests:
`test_entry_focus_survives_a_poll` and
`test_keyboard_focus_after_poll_modal_close_and_target_removal` in
`test_views.py`.

## Rules

- Buttons on an entry are in the entry's `.entry-actions`, the least destructive
  first and *Release* or *Remove* last.
- A new control on an entry is built by `writeButton`, so it has a glyph from
  `ICONS`, a visible label, a target-specific name and a focus key.
