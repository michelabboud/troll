A page-level message in the main column, between the toolbar and the registry:
loading, a failed read, an incomplete scan, lost page access, and the result of
the action you just took.

`.banner` is `margin-block-start: .65rem`, `padding: .65rem .8rem`, `--surface`
ground, a 1px `--rule` border and radius `.4rem`. A button inside one has
`.45rem` above it. Empty banners and hidden banners take no space, by two
mechanisms: `.banner:empty { display: none }` and the `hidden` attribute.
`#action-result:empty` is the exception: it stays in the layout, with no margin,
padding or border.

## The banners in `index.html`

| Banner | Element | Shown when | Text |
|---|---|---|---|
| Loading | `p#loading-status.banner`, `role="status"` | until the first read settles | *Loading registry…* |
| No script | `noscript > p.banner.warning` | scripting is off | *JavaScript is required to load the port registry.* |
| Read failed | `div#fetch-error.banner.error` | a read failed (`stale`) | *Could not refresh the registry.*, the cause, and *Showing stale data from the last successful refresh.* when a snapshot exists; a *Retry* button |
| Scan incomplete | `p#scan-warning.banner.warning` | `/ports` or `/drift` reported `complete: false` | *Listener scan incomplete: up to N rows per scan could not be read. Ports or owners may be missing.* |
| Access | `div#access-warning.banner.warning` | no page token, or one the server rejected | *Page access token unavailable. Reload the console.*, the server's rejection message, a *Reload* button |
| Action result | `p#action-result.banner`, `role="status"` | after an action, or a failed attempt to open one | the result, with class `success` or `error` |

**Neutral** — the base. **Error** — `--danger-bg` ground, `--danger` ink. The read
failure's paragraph has `role="alert"`. **Warning** — `--warning-bg` ground,
`--warning` ink. **Success** — `--surface` ground with a `.23rem` `--live` rule on
the leading edge.

## Stale

When a read fails, the page keeps the last snapshot, adds `.stale` to
`#registry-rows` (panels, groups and entries get dashed borders), and shows the
read-failure banner. *Retry* is disabled while a read is in flight. Test:
`test_a_network_failure_keeps_stale_rows_until_retry` (`test_console.py`).

## Action results

`showActionResult(message, state)` in `actions.js` sets the class to `banner
success` or `banner error` and the content to the message. Both keep
`role="status"`. The text keeps line breaks (`white-space: pre-line`): an
allocation lists its ports, a sweep lists the leases it removed. Examples from the
shipped page: *Lease released. Port 42010 (127.0.0.1) · atlas · Soak run*; *Could
not open this action: the registry could not be refreshed. Retry, then try
again.* An action that was saved but may not be durable ends in an error result
saying so. Opening an action clears the previous result.

## Access

When a write is answered with 401 the page records the message (`tokenRejected`),
every `[data-write]` control is disabled, and the access banner appears with the
message in its second paragraph. While the dialog is open the message shows in the
dialog instead and the banner's second paragraph is empty. Test:
`test_a_rejected_page_token_sends_one_refused_write` (`test_mutations.py`).

## Rules

- A banner reports the state of the page or the result of an action. Anything
  about one port belongs on that port's entry.
- The read failure and the lost access carry their own button inside the banner,
  *Retry* and *Reload*.
- Among the banners, `role="alert"` is on the read failure's paragraph only.

## Banner or inset?

A banner is page-level and lives in the main column. An **Inset** is the dialog's
form of the same notice. The two share the error and warning treatments — the
same tokens — but they are separate classes: `.banner.error` and `.inset.error`
differ in border and leading rule.
