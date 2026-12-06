A boxed notice inside the action dialog: the last refusal, the lost page access,
where the action stands, and the values the registry holds now.

`.inset` is `padding: .72rem .8rem`, `margin-block-start: .85rem`, radius `.4rem`,
`--band` ground and a 1px `--rule` border. The dialog holds four (`index.html`):
error, access and status between its description and its scope, and the current
values after the scope.

## Variants

**Error** — `#dialog-error-box.inset.error`: `--danger-bg` ground, no border, a
`.23rem` `--danger` rule on the leading edge. Its paragraph, `p#dialog-error.error-copy`,
is `--danger` ink at weight 700 with `role="alert"`. `showDialogError` fills it
with the message of a refused write or of an input check the script rejected, such
as *Port must be a whole number from 1 through 65535.*; it is hidden when the
message is empty.

**Access** — `#dialog-access.inset.warning`: `--warning-bg` ground, `--warning`
ink, a paragraph (*Page access token unavailable. Reload the console.*) and a
*Reload* button that reloads the page. `renderAccess` shows it whenever
`canWrite()` is false: the page has no token, or the server answered a write with
401.

**Status** — `p#dialog-status.inset` with `role="status"`: plain ground. The
text is whatever `showDialogStatus` was last given; hidden when empty.

| Status text | When |
|---|---|
| Could not read the current registry. Retry the read before submitting. | a read the action needs failed |
| Registry refreshed. Review the form before submitting. | *Retry read* succeeded |
| The details changed. Review the updated scope before submitting. | a registry read changed the scope of an open confirmation |
| The target is gone. Your draft is still in the form. | a registry read, or the read after a refused confirmation, found the target removed |
| Updated details reviewed. Confirm to submit. | *Review updated details* accepted a changed scope |
| Review the current details before confirming again. | a confirmation was refused and the scope was reloaded |
| Compare these values with your draft, then review the draft on the current version to resume. | an edit was refused and the entry, still there, was read again, or a reload after an uncertain outcome found a changed tag |
| Retry the read to compare the current entry with your draft. | reloading the edited entry failed |
| Current version reviewed. Save to submit the draft. | *Review draft on current version* or *Use current values* was chosen |
| The request outcome is uncertain. Retry the read before trying the action again. | the connection failed after the write was sent, and the read after it failed |
| The request outcome is uncertain. Current registry data has been reloaded. Review it before trying again. | the connection failed after the write was sent, and the read after it succeeded; for an edit whose reloaded entry has a changed tag, the compare status above is shown instead, and for an edit whose entry is gone, *The entry is gone. Your draft is still in the form.* is shown in the current-values area instead (`recoverUncertainWrite`, `reloadPatchTarget`) |
| The sweep preview changed. Review the updated leases before running the sweep. | the dry run before a sweep returned a different preview |
| Updated preview reviewed. Confirm to run the sweep. | *Review updated details* took a new sweep preview |
| Action completed. Refreshing the registry… | the write succeeded |
| The change was saved but may not be durable yet. Refreshing the registry… | the service answered `CommittedNotDurable` |

**Current values** — `#dialog-current.inset`: a `<strong>` title and either a
`.pairs` list or one paragraph. The title is *Current values*, *Changes since last
review* or *Registry after the request* (`showCurrent`). In a *Changes* list a
value reads *before → after*; a missing value is *—*.

## The pairs list

`.pairs` is a two-column `<dl>`: terms in the first column, values aligned to the
end of the second, a `.75rem` column gap. Terms wrap anywhere (`overflow-wrap:
anywhere`); values are wrapped in `<bdi class="isolated-text">`, because project,
service and container names are registry text.

## Rules

- An inset belongs to the dialog. Messages about the page are **Banner**s.
- Opening the dialog clears the error and status insets and the current values
  (`openAction`).
- The error inset does not clear the form. It appears above the fields, and what
  was typed stays.
- One error inset exists in the dialog, and it shows one message.
- `#dialog-current p` keeps line breaks (`white-space: pre-line`).
