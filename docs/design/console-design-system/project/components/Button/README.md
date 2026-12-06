One button shape in a few intents, an icon form for the controls on entries,
and a destructive intent that is filled only on the button that commits a
destructive dialog.

`.button` is `inline-flex`, `min-height: 2.2rem`, `gap: .35rem`,
`padding: .25rem .62rem`, a 1px `--control` border, radius `.36rem`, background
`--button`, 14px text at weight 650, `text-decoration: none` and
`white-space: nowrap`. The same class is on `<button>` and `<a>`.

## Intents

**Primary** — `.button.primary:not(:disabled)`: `--accent-fill` ground,
`--accent-text` label. On hover the ground is `--accent-hover` and the border
`--accent-text`. It is on *Reserve app* (`#reserve-app`), on *Claim* for an
unregistered listener, on the committing button of a dialog that does not
destroy anything, and on the dialog's review button.

**Secondary** — the base rule: `--button` ground, `--control` border, `--soft`
ground on hover. The section header buttons (*Claim port*, *Take lease*, *Take
stack*, *Add zone*, *Preview sweep*) and *Cancel* use it unchanged.

**Danger** — `.button.danger:not(:disabled)`: `--danger` ink on the secondary
shape, `--danger-bg` ground on hover. It is on *Release* and *Remove* (the
component form) on entries, *Release app* and *Release stack* in group headers,
*Disable* and *Remove* on zones. *Enable* is secondary.

**Danger, committing** — in the action dialog the committing button of a
destructive action is `#dialog-submit.danger:not(:disabled)`: `--dFill` ground,
`--dFillInk` label, label underlined on hover. `actions.js` sets the class from
the action's `danger` flag (`openAction`). `test_palettes.py`
(`test_shipped_palettes`) measures its resting, hover and focus states.

**Link** — `.button.open-link`: transparent ground, `--accent` label, label
underlined on hover. It is the `<a>` that opens a claim's web link; see
*Open* below.

**Pressed and current** — `.segmented .button[aria-pressed="true"]` and
`[aria-current="page"]`: `--accent-fill` ground, `--accent-text` label and
border. In forced-colours mode the border is `Highlight` and the label is
underlined. The Cards / List control and the Console / Apps links use it.

**Disabled** — `.button:disabled`: `--soft` ground, `--muted` label, `--rule`
border, `cursor: default`. `renderAccess` in `app.js` disables every `[data-write]`
control while there is no snapshot, no page token, or a rejected one. Inside the
dialog, `updateDialogControls` disables Cancel and the committing button while a
request is pending, and the committing button while a read must be retried or a
review is owed.

## Icon actions

Every write control on an entry or group is built by `writeButton` in `app.js`:
`<button class="button icon-action" data-write>` holding a 16×16 `<svg
class="icon">` (`aria-hidden`, `focusable="false"`, 1rem, `stroke: currentColor`,
width 1.75) and `<span class="action-label">`. `danger` and `primary` add those
classes. **Open** (`openLink`) and *Show in Apps* (`screenLink`) are links built
separately. The glyph geometry is fixed in `ICONS`; registry text never reaches an
SVG attribute.

| Glyph | Label | Where |
|---|---|---|
| add | Add components | ungrouped claim, app group, project |
| edit | Edit | claim, lease, zone |
| renew | Renew, Renew stack | lease; stack header |
| release | Release, Remove, Release app, Release stack | claim, component, lease, groups |
| claim | Claim | unregistered listener |
| enable, disable | Enable, Disable | zone |
| remove | Remove | zone |
| open | Open | claim with a valid web link |
| cards, list | Cards, List | the layout switch in the toolbar |

**Accessible name.** The `aria-label` starts with the visible label and adds the
target: *Edit orchard on port
41010*, *Release lease on port 42010*, *Remove component orchard component web
on port 41010*, *Add components to orchard*. When another claim, lease or
listener holds the same port, the name of a button that targets a port ends with
the bind (`bindNote`): *Release shared-one on port 41060 on 127.0.0.1*. A listener's name always carries it:
*Claim unregistered port 43010 on 127.0.0.1*. Tests:
`test_actions_and_dialogs_name_the_bind_on_a_shared_port` and
`test_no_two_write_buttons_share_a_name_on_the_dense_registry` in
`test_views.py`.

**Cards and List.** In Cards the icon and its label are both visible. In List
`.action-label` inside an entry's actions is `display: none` (group headers keep
their labels), each button is at least 2.2rem wide, and
`:hover` or `:focus-visible` shows the label in a small panel under the button,
aligned to its end edge, with `pointer-events: none`.

**Open.** `openLink` builds `<a class="button icon-action open-link">` with
`target="_blank"` and `rel="noopener noreferrer"`. Its name is *Open
&lt;component or project&gt; on port N (opens in a new tab)*. `claimLink` returns
a link only for an `http` or `https` scheme, a valid port and path, and a bind of
`127.0.0.1`, `0.0.0.0`, `::1` or `::`.

## Grouping

`.actions` is a flex row with a `.42rem` gap, aligned to the end. `.entry-actions`
is the same row on an entry, wrapping, with a `.4rem` gap and a 1px `--rule` line
above it (List removes the line). `.form-actions` is the dialog's row: `.42rem`
gap, aligned to the end, `.8rem` above it, and its buttons grow to
`min-height: 2.45rem`.

Order in a row runs from the least to the most destructive: *Open*, *Add
components*, *Edit*, *Renew*, *Release*. In the dialog row it is *Cancel*, *Retry
read*, *Use current values*, the review button, and the committing button last.

## Rules

- A button that acts on a whole section is in that section's header. A button
  that acts on one entry is in that entry's actions. The masthead holds *Refresh
  now* and *Pause refresh* and the theme select; nothing there writes to the
  registry.
- Labels are verb phrases naming the action. The target goes in the accessible
  name.
- The danger intent is never the first button in a row.
- There is no size scale. `.form-actions .button` is the one size change.
