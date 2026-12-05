A native `<dialog id="action-dialog">`, and the only place the page writes to the
registry.

Every claim, component, app, lease, stack, zone and sweep change goes through
this one element. `openAction` in `actions.js` fills it from a description of the
action, so the markup holds one dialog and the fields are generated into it. The
dialog is named by `aria-labelledby="dialog-title"`; its description is
`#dialog-description` or, for an action that has a scope and no description,
`#dialog-scope-summary`.

## Order of contents

Fixed, top to bottom, as in `index.html`. Each part is `hidden` or empty until it
has something to say:

1. **Title** — `h2#dialog-title`: the action and its target.
2. **Description** — `p#dialog-description.muted`: set by *Edit claim*, *Edit
   lease*, *Reserve app* and *Add components*, empty for the rest.
3. **Error inset** — `#dialog-error-box.inset.error`: the last refusal or input
   check.
4. **Access inset** — `#dialog-access.inset.warning`: *Page access token
   unavailable. Reload the console.* and a *Reload* button.
5. **Status inset** — `p#dialog-status.inset`, `role="status"`.
6. **Scope** — `#dialog-scope`: a summary sentence (`#dialog-scope-summary`), a
   list of entries, and for a changed scope a *Previously reviewed details*
   disclosure.
7. **Current values** — `#dialog-current.inset`: a `.pairs` list or one sentence.
8. **Fields** — `fieldset#dialog-fields`, border and padding removed; for an app
   release it holds the *Type NAME to confirm* field.
9. **Actions** — `.form-actions`.

The scope comes before the fields and the buttons.

## Release confirmations

A release names its target and says what the registry removes, in the scope
summary. Two constants in `actions.js` carry the last two sentences:
`SINGLE_PORT_RELEASE_EFFECT` and `LISTED_PORTS_RELEASE_EFFECT`. The sentence is
decision 7 of the troll plan: troll removes the registry entry and never stops or
signals the process listening on the port.

| Release | Title | Summary sentence | List | Committing button |
|---|---|---|---|---|
| Claim | *Release port N · service* | *Remove the claim for service on port N from the registry.* + single-port sentence | the claim | *Confirm removal* |
| Shared service | same | *Remove the shared service claim for service on port N from the registry.* + single-port sentence + *Review its dependent projects below.* | the claim, with *Used by* | *Confirm removal* |
| Component | *Remove component NAME on port N* | *Remove the NAME component of project on port N from the registry.* + single-port sentence | the claim | *Confirm removal* |
| Component with dependents | same | *Remove the NAME component of project on port N from the registry.* + single-port sentence + *Review its dependent projects below.* | the claim, with *Used by* | *Confirm removal* |
| Lease | *Release lease on port N* | *Remove the lease for project on port N from the registry.* + single-port sentence | the lease | *Release lease* |
| Stack | *Release stack GROUP* | *Remove all leases in stack GROUP from the registry.* + listed-ports sentence | every lease | *Release stack* |
| App | *Release app NAME* | *Remove N claims for NAME from the registry.* + listed-ports sentence | every claim | *Release app*, after typing NAME |

The single-port sentence is *Anything listening on this port keeps running. Troll
never stops or signals it.* The listed-ports sentence is *Anything listening on
any of the listed ports keeps running. Troll never stops or signals it.* A bind
(*on 127.0.0.1*) follows `port N` only when another claim, lease or listener
holds the same port. `test_release_dialogs_name_targets_and_cancel_without_writing`
(`test_console.py`) opens five kinds (component, shared service, app, lease and
stack), compares the title and the sentence word for word, counts the list, and
checks that Cancel sends no write. The plain claim's dialog is checked in
`test_live_page_guards_and_claim_release`. A dependent added to the shared
service under an open dialog is `test_shared_service_added_dependent_requires_review`.

The zone and sweep dialogs describe their own scope. A zone says *Remove LABEL ·
Enabled · Ports …* (or *Enable*, *Disable*) and lists the allocations it
conflicts with. A sweep says *Would remove N leases · X overdue kept · Y unknown
kept* and lists the leases.

Initial focus is *Cancel* for an action with a scope, the confirmation field for
an app release, and the first editable field for the rest.

## The buttons

*Cancel* first, then the recovery paths, then the committing button last
(`updateDialogControls`):

- **Retry read** appears when the page could not read the registry for this
  action. The committing button stays disabled until the read succeeds.
- **Use current values** appears for an edit when the entry changed under the
  draft; it replaces the form with what the record holds.
- **Review draft on current version** or **Review updated details** appears when
  the entry or the scope changed; the committing button stays disabled until it
  is used.
- The committing button is `.button.primary`, or `.button.danger` — a `--dFill`
  fill — for a destructive action. Its label is the action's own: *Save claim*,
  *Confirm removal*, *Release lease*, *Run sweep*.

`.form-actions .button` is `min-height: 2.45rem`.

## States

| State | What the dialog shows |
|---|---|
| Pending | The form has `aria-busy="true"`; Cancel and the committing button are disabled. |
| Stale at open | If the last read failed, `startAction` reads again before opening. When that fails no dialog opens, and the result banner says *Could not open this action: the registry could not be refreshed. Retry, then try again.* |
| Read fails at submit | Status *Could not read the current registry. Retry the read before submitting.*, **Retry read** shown, committing button disabled. |
| Scope changed | A poll or a refusal changes what the action would affect: status *The details changed. Review the updated scope before submitting.* (or *Review the current details before confirming again.* after a refused write), the summary is redrawn, and the review button is shown. |
| Draft against a newer entry | An edit refused with 404 or 412 reloads the entry and shows *Changes since last review* or *Current values*, with *Compare these values with your draft, then review the draft on the current version to resume.* |
| Outcome unknown | A connection failure after the write was sent reads the registry again and says *The request outcome is uncertain. Current registry data has been reloaded. Review it before trying again.* |
| Access lost | A 401 shows the server's message in the error inset, and shows the access inset with its fixed text; every `[data-write]` control is disabled. When the dialog closes, the access banner shows the server's message. |
| Saved, not durable | The dialog closes; the result banner says the change was saved but may not be durable yet. |

Tests: `test_failed_submit_preflight_requires_retry_and_another_confirmation`,
`test_changed_scope_during_submit_preflight_requires_review_before_any_write`,
`test_durability_error_uses_error_banner` (`test_console.py`) and
`test_a_rejected_page_token_sends_one_refused_write` (`test_mutations.py`).

## Construction

`width: min(38rem, calc(100% - 2rem))`, `max-height: calc(100% - 2rem)` with
`overflow: auto`, a 1px `--control` border, radius `.55rem`, padding `1.05rem`.
The backdrop is `rgb(12 19 34 / 55%)`. Escape fires the dialog's `cancel` event,
which `actions.js` turns into `closeAction` unless a request is pending.

## Rules

- One dialog, one action. No tabs, no steps.
- An error never clears the form. The error inset appears above the fields and
  the typed values stay (`test_an_open_edit_keeps_its_draft_over_two_polls_and_reviews_a_concurrent_edit`).
- A destructive dialog names its targets in the scope list.
- The dialog is native, so the browser supplies the focus trap and the backdrop.
  Do not rebuild it as a positioned element.
