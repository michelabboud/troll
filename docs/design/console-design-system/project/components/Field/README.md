A label, its control and its hint, stacked in one grid cell: the form pattern of
the action dialog.

`textField`, `selectField` and `checkField` in `actions.js` build every field.
`.field` is a `<label>` wrapping a `<span>` (the label text), the `<input>` or
`<select>`, and an optional `<small>` hint. There is no `for`/`id` pair to keep in
step. When a hint exists the input points at it with `aria-describedby`
(`field-NAME-hint`). `.field` is a grid with a `.25rem` gap, `align-content: start`
and `min-width: 0`.

## Layout

`.form-grid` is two equal columns with a `.65rem` gap; below 27rem it is one
column. `.wide` spans both. Inputs and selects are full width, `min-height:
2.45rem`, radius `.35rem`, a 1px `--control` border, weight 450. A `readonly`
input takes a `--soft` ground.

**Read-only.** *Port* and *Project* in *Edit claim*, *App name* in *Add
components* and *Label* in *Edit zone* are `readonly`; the edit claim form also
sets `aria-readonly="true"` on *Port* and *Project*. A read-only field has no
hint.

**Disabled.** Ticking *Clear container* disables *Container*; ticking *Clear web
link* disables *Web path* and *Web scheme*.

**Checkbox.** `.check-field.wide` is a horizontal label holding the checkbox and a
`<span>`, with `accent-color: var(--accent)` and a 1.12rem box.

**Repeating rows.** *Reserve app* and *Add components* use `fieldset.component-list`
with a `legend` (*Components*), a `p.small` introduction, and one
`.component-fields` row per component: *Component N*, *Pinned port N* and a
*Remove row* button named *Remove component row N*. The first field takes `2 1
10rem` of the row and the second `1 1 6rem`; their inputs are monospace. *Remove
row* is disabled while one row remains, and *Add component* adds a row and
focuses it.

## Weights

The label is weight 650, the hint 12px `--muted` at weight 400, the value 450.
The rule is `.field :is(.small, small), .component-list legend + p`, so it covers
the dialog's bare `<small>` hints, a `span.small`, and the paragraph after a
legend. `field_hints_and_drift_ink_match_their_markup` in `web.rs` asserts the
rule and that `actions.js` still builds hints as `element("small", …)`;
`test_shipped_palettes` in `test_palettes.py` reads a hint's computed weight and
ink.

## Hints

Hints are the shipped text. A field with no entry here has no hint.

| Field | Hint |
|---|---|
| Port, creating | Use a port from 1 through 65535. |
| Project, App name, Label, creating | Use 1–64 lowercase letters, digits, dots, underscores or hyphens. |
| Bind address, optional | Optional IPv4 or IPv6 address. Defaults to 127.0.0.1. |
| Bind address, required (*Edit claim*) | An IPv4 or IPv6 address. |
| Dependent projects | Service only. Separate dependent project names with commas. |
| Dependent projects, editing | the sentence above, then *Clear and save this field before changing a shared service to App.* |
| Container, creating | Optional container name. |
| Container, editing | Enter a new name to replace the container. Leave blank to keep it. |
| Web path | Optional. Starts with / and uses letters, digits, . _ ~ / or -. Up to 128 characters. |
| Web path, editing | the sentence above, then *An empty path on an existing link uses /.* |
| Component label (*Edit claim* of a component) | Use 1–32 lowercase letters, digits or hyphens. Clear to remove the label. |
| Duration | Optional. Use a positive number followed by s, m, h or d. |
| Expires in (*Edit lease*) | Optional. A duration resets expiry from now. Leave blank to keep the current expiry. |
| Holder process ID | Optional positive process ID. |
| Stack components | Separate names such as frontend, backend with commas. Use 1–32 lowercase letters, digits or hyphens per name. |
| Ports and inclusive ranges (zone) | For example, 21000-21049, 21100. Use bounds from 0 through 65535. |
| Reason (zone) | Optional. Up to 120 characters. |
| Components (introduction) | Use a name or add :service for the service role. Leave the port blank for automatic allocation. |

*Service description*, *Purpose*, *Role*, *Web scheme* and the confirmation field
(*Type NAME to confirm*) have none. No dialog field has a placeholder.

## Validation

`submitAction` calls `form.reportValidity()` after the preflight read and its
checks, before it builds the request; the browser's own message covers
`required` and `pattern`. A value the script rejects (for example *Port
must be a whole number from 1 through 65535.*) goes to the dialog's error
**Inset**, not under the field, and the form keeps everything typed.
