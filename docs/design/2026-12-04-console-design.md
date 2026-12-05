# Troll web console

**4.11 · G3 design review** · [Static mockup](2026-12-04-console-mockup.html)

The maintainer opens Troll to see what is on each port and whether it is listening. Put the answer in the first screen. From there they can reserve an app, open a component's web page, free a stale lease, or fence a range.

## Page order

The header shows the address of this console, last successful refresh, and Pause/Resume. The four summary cells show **Listening unclaimed**, **Claimed silent**, **Leases expiring within 2 h**, and **Zone conflicts**. The drift cells retain the current filters and counts from `GET /api/v1/drift`. The conflict count is the number of distinct claims and leases affected by enabled zones. A row can name several overlapping zones. Keep the process-kind filter. When a filter matches a member of a group, keep the full group in view and mark the matching member so the scope of group actions is visible.

| Section | What the operator sees |
| --- | --- |
| **Apps** | One group per project with multiple permanent entries or a labeled component. Show every member, including services and older unlabeled entries. Each row shows the component or service description, role, port and bind, live/silent status, process when known, its web link when eligible, and its actions. The group header offers Add components and Release app. |
| **Services and single claims** | A project with one unlabeled claim appears here once. Show its project, description, role, port and bind, status, owner and web link when eligible. Show container and `used_by` when present. Standalone services and app-role claims use the same row layout. Grouping is presentation only. Core app membership remains every permanent entry with the same project. |
| **Leases and temporary stacks** | Show standalone leases and stacks grouped by `group`. Show each member's component, port, bind, listener status, holder, purpose and expiry. Put stack actions on the group header and member actions on their rows. A group with one surviving lease stays a stack. Show exact expiry with the relative time and keep overdue distinct from reclaimable. |
| **Unregistered listeners** | Show port, bind, executable, process ID, kind and Claim port. Prefill the claim with the observed port and bind. |
| **Red zones** | Show label, optional reason, ports and inclusive ranges, and enabled/disabled state. List affected claims and leases under each enabled zone, with links back to their rows. Turning on a zone can expose conflicts immediately. The affected entries remain visible and allocated. Zones govern Troll allocation. |

Use `GET /api/v1/ports` for rows and listener observations, `GET /api/v1/zones` for zones, and the drift route for summary data. Use `GET /api/v1/apps` for project membership and `GET /api/v1/apps/{app}` for app details if needed. Preserve the current incomplete-scan warning and distinguish unknown listener state from observed silence.

## Actions and forms

Routes below are relative to `/api/v1`. The action result comes from the server. On success, show the resulting values and refresh the affected rows and summary immediately, even while automatic refresh is paused.

| Action | Flow and input | HTTP |
| --- | --- | --- |
| **Claim port** | Enter port, bind, project, service description and role. A service can include container and dependent projects. Offer optional web scheme and path. | `POST /claims` |
| **Edit claim or app component** | Open with the current tag and values. Keep port and project fixed. Edit service description, role, bind, dependencies, container and web fields, with a clear-web option. Labeled components also support editing the component label through the core. Before clearing a field, the operator reviews the claim and current field value. Before changing a shared service's role to app, confirm its dependent projects no longer use it and clear them in a separate edit. The port stays allocated and its process keeps running. | `PATCH /claims/{port}` |
| **Release a claim or remove a component** | Confirm the port, project and service description for the entry the operator manages. A labeled component uses Remove component. An unlabeled member uses Release port. For a shared service, also confirm current dependent projects before sending `force_shared=true`. Other allocations and all processes stay in place. | `DELETE /claims/{port}` or `DELETE /apps/{app}/components/{component}` with the reviewed entry tag in `If-Match`. Both routes accept the force query. |
| **Reserve app or add components** | Enter the app/project name on reserve and show it fixed on add. Enter an optional bind and a repeatable list of component specs such as `frontend`, `backend`, `pgdb:service`, `redis:service`. Each can have an optional pinned port. Submit once. Show the returned component-to-port assignments, pins, and whether the automatically allocated ports formed a contiguous block. The core tries the lowest contiguous block in the configured app range (default 10000–19999), then the lowest free ports if necessary. A failed reservation or add allocates nothing. | `POST /apps` or `POST /apps/{app}/components` |
| **Release app** | Show the exact project name and every permanent member's port and description, including unlabeled members. The operator reviews every member, confirms they manage them all and types the project name to confirm. Display the refusal if a member has an external dependent. All leases, all processes and other projects' claims stay in place. | `DELETE /apps/{app}?confirm={app}` using the typed name and the reviewed app tag in `If-Match`. |
| **Take a lease or stack** | Enter project, purpose, optional duration, holder process ID and bind. A stack adds a list of component names. Show allocated ports, expiry and the returned group ID. The server sets the holder and the initial lease times. | `POST /leases` for a lease. Proposed for a stack: same route with a group component list. |
| **Edit a lease** | Edit a lease's purpose and optional expiry duration from now. Edit a stack's members individually using their row actions. An omitted field keeps its current value. | `PATCH /leases/{port}` with that lease's tag in `If-Match`. |
| **Renew a lease or stack** | Show the current expiry and return the resulting expiry. The single-lease form accepts an optional duration and sends the original `leased_at`. For a stack, show every member and renew together using the configured default duration, which is what the current group core operation supports. | `POST /leases/{port}/renew`. Proposed for a stack: `POST /lease-groups/{group}/renew`. |
| **Release a lease or stack** | For the operator's lease, confirm port, project and purpose. For their stack, confirm the group ID, project and full member port list before releasing the group under its original holder. Other entries stay allocated and processes keep running. | `DELETE /leases/{port}?leased_at={original-start}` or `DELETE /lease-groups/{group}`. |
| **Add or edit a zone** | Enter a unique label on add, optional reason, and one or more single ports or ranges, for example `21000-21049, 21100`. Offer an initial Enabled checkbox on add. Edit opens with the current tag and keeps the label fixed as the route key. Review the zone and its current reason or ranges before replacing them. Existing allocations and processes stay in place. | `POST /zones` or `PATCH /zones/{label}` |
| **Enable, disable or remove a zone** | Show the exact label, covered ports and current state of the policy the operator manages, and the affected entries. Existing allocations and processes stay in place. Enable reports conflicts on success. | `PATCH /zones/{label}` with the enabled flag, or `DELETE /zones/{label}`, both with the reviewed zone tag in `If-Match`. |
| **Sweep** | Preview reclaimable leases by port, project and purpose. Show kept overdue and unknown counts. The operator confirms when they manage every lease shown. Only those leases qualify for removal, and only while still reclaimable. Permanent claims and processes stay in place. | `POST /sweep` with `dry_run: true`, then `dry_run: false` and the reviewed `{port, bind, leased_at}` in `leases`. |

Every documented `PATCH` sends the `If-Match` tag from the last read of the entity being edited. Capture the tag with the original values when the form opens. On HTTP 412, show the core error verbatim, such as `entry tag for port 10421 is stale`, and reload the affected port via `GET /ports/{port}` or reload the zone from `GET /zones`. Preserve the attempted values next to the current values. Require the operator to review the new row and explicitly resume with the fresh tag before saving again. If the row disappeared, leave the draft visible with a message that the entry is gone.

Use labels and hints to explain input formats. The core validates the project name, port and IP bind, service and purpose text, service-only dependency list, container name, web fields, component names and uniqueness, lease duration and its configured limit, zone labels and ranges, and whether a requested allocation is allowed. Positive duration values use `s`, `m`, `h` or `d`. Show the returned expiry so the operator sees any cap applied by the core. Use inclusive zone bounds from 0 to 65535 and claim/pin ports from 1 to 65535. Surface `error.message` verbatim beside the form. Field hints can be static. Decisions about duplicates, busy ports, ranges, and dependencies belong to the core.

## Refresh, states and keyboard

- **Loading and empty.** Render the shell and a “Loading registry…” status with placeholder counts. A successful empty response shows zero counts and section-specific empty messages with the relevant create action. A filtered-out section says “No matching entries.”
- **Fetch failure.** Show a persistent error with Retry. Keep any last successful rows and their timestamp, mark them stale, and get a fresh target before offering a write from those rows. When the first fetch fails, leave the shell and Retry visible.
- **Refused action.** Keep the dialog open and preserve inputs. Announce the server's refusal once. Disable duplicate submits while pending. After a transport failure, re-read state before presenting a retry so a committed write can be seen.
- **Token missing or rejected.** Keep read-only inspection available. Disable mutations and show “Page access token unavailable. Reload the console.” A 401 also shows the server's error text and offers Reload. Preserve a draft while that decision is on screen.
- **Five-second refresh.** Update the overview and tables on a separate render path from the open form or confirmation. Keep input nodes, drafts, original tags, focus and selection intact. If refreshed details change the scope of a confirmation, show the change and require a fresh review before sending. Restore focus to the same row action when it survives, or to the section's heading when it disappears.
- **Visual direction.** Follow `prefers-color-scheme`. Use an off-white or charcoal canvas, bordered table surfaces, and muted blue for actions and focus. Green means listening, neutral means silent, amber means overdue or approaching expiry, red means conflict, reclaimable or a refusal. Pair every color with text. Use system sans at 28 px for the title, 18 px for section headings, 14 px for rows and controls, and 12 px for metadata, with tabular mono for ports and binds. Keep rows compact with two lines for secondary data and let narrow screens scroll wide tables inside labeled regions.
- **Keyboard.** Use real buttons, links, labels and tables with headers. Give row actions accessible names that include the target and use a visible focus ring. Enter submits a form. Escape cancels an idle dialog. Initial confirmation focus is on Cancel, or the app-name field for typed confirmation. Return focus to the opener on close. Announce errors and action results, while routine poll updates stay quiet.

## Web links and browser boundary

Offer a link on a permanent entry with `web` set and an eligible bind. For `127.0.0.1` or `0.0.0.0`, build `<scheme>://127.0.0.1:<port><path>`. For `::1` or `::`, use `<scheme>://[::1]:<port><path>` per [D16](../plans/2026-11-29-troll-plan.md#32-decisions). Other binds and all leases show no link. Use the validated `http` or `https` scheme (default `http`) and absolute path (default `/`, at most 128 characters from `[A-Za-z0-9._~/-]`). Append the path to the complete origin, including when the path starts with `//`. Labels identify the component and signal a new tab. Use `target="_blank" rel="noopener noreferrer"`. Store only the scheme and path in the registry.

Render every registry string and refusal through `textContent` for display. Set form values via DOM properties. Build link targets from the validated fields above and encode route identifiers as path segments or query values. The product uses embedded HTML, CSS and JavaScript served from its own origin. It sends this `Content-Security-Policy` header.

```text
default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'
```

Mutations use `X-Troll-Token` from the served page. The server enforces the allowed Host, served Origin, 64 KiB body limit and core validation. Keep the token out of URLs, persistent browser storage and logs.

## G3 questions

1. **Stack mutation contract.** Task 4.12 calls for editing, renewing and releasing by group. Section 3.5 omits group HTTP routes and D17 specifies group renew and release without a group-edit operation. The current core has group allocation, renewal and release, plus edit by port. Ratify the proposed group routes and a single locked group edit of purpose/expiry with a group tag. Specify the tag read and the membership/holder checks with 4.10 before wiring the UI. A series of per-port requests would permit partial edits.
2. **Shared component removal.** Section 3.5 documents the force query for claim release, and the core's component removal takes the same force decision. Give the component-removal route the same query parameter after the named shared-service confirmation.
3. **IPv6 link example.** The lane brief gives the IPv4 URL template. D16 and its decision record give an explicit IPv6 mapping. Retain `[::1]` for IPv6 loopback and wildcard binds and cover it in the browser check.

**Gate G3: approved by the maintainer on 2026-12-04 ("approve G3"), with the three recommendations below as rulings.**

## Coordinator's recommendations on the G3 questions (2026-12-04)

1. **Stack mutations:** add the two group routes the core already supports and
   D17 names — renew and release a stack by its group id — and **no stack
   edit**. D14's edits are per entry by design, the plan names no group edit,
   and each lease in a stack keeps its own purpose; the page edits a stack's
   members one at a time. The mockup's "Edit stack" button would go.
2. **Shared component removal:** yes, the same named confirmation and the
   `force_shared` query as claim release (the core already takes it).
3. **IPv6 links:** yes, `[::1]` for `::1` and `::` binds, per D16 and ADR 0012.

Checked by the coordinator in a browser at 1400 px, light and dark: both
render cleanly; no console error from the page itself.
