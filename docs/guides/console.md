# Work with ports in the Troll console

## Open the console

Use a dedicated terminal and a private registry for the walkthrough. Create
an absolute scratch directory and initialize it first.

```sh
console_home=$(mktemp -d /tmp/troll-console.XXXXXXXXXX) &&
export XDG_CONFIG_HOME="$console_home/config" XDG_STATE_HOME="$console_home/state" &&
troll init --yes
```

Complete the [startup preflight](../../RUNBOOK.md#startup-preflight). Confirm
the configuration selects the private registry under `"$console_home/config/troll"`
and the service will use `"$console_home/state/troll"`. The automatic sweep
evaluates that whole registry and preserves permanent claims, active, overdue
and unknown leases, and all processes. Your usual registry stays in place.
The operating system picks the console's listening port.

```sh
troll serve --port 0
```

Leave it running and open the printed loopback address with `http://` in
front. To use the terminal examples, export the same two absolute directory
paths in a second terminal before running them.

For a regular installation, use the [runbook](../../RUNBOOK.md#start-and-stop)
to start Troll or [verify a running service](../../RUNBOOK.md#verify-the-running-service)
before using its console. Only one instance can run per state directory.

![Light Troll console showing the port summary, registered projects, leases, listeners and red zones](../assets/console/console-light.png)

![Dark Troll console showing the port summary and registry rows with their actions](../assets/console/console-dark.png)

## Read the registry

| Section | What it shows |
|---|---|
| **Apps** | Permanent ports grouped by project when the project has several claims or a labeled component. The group includes supporting services and any unlabeled claims. |
| **Services and single claims** | Projects with one unlabeled permanent claim. Rows show the service description, role, port, bind address, listener status and any web link or dependent projects. |
| **Leases and temporary stacks** | Expiring reservations, with ports, holders, purposes and expiry times. A temporary stack groups one lease per component under a shared ID. |
| **Unregistered listeners** | Listening sockets with no matching registry entry, with their bind, process and kind when known. |
| **Red zones** | Port numbers and inclusive ranges that Troll can block for new allocations. Enabled zones link to existing entries in conflict. |

Use a summary tile to filter by unclaimed listeners, silent claims, leases
expiring within two hours, or zone conflicts. **Process kind** filters by the
observed listener classification. Matching rows stay visible with their
whole app or stack, so you can see what a group action would affect. The
terminal views are `troll list`, `troll list --drift`, `troll app list`,
`troll zone list` and `troll check <port>`.

## Claim a port, open its link and edit the claim

Pick a port for a local web server you control. The example uses 8123.
Verify it has no claim, lease or live listener and is outside every enabled
zone, the configured lease range and the operating system's ephemeral range.
Use the [fixed-port check](../../RUNBOOK.md#check-a-fixed-port) for the ranges.
If a check rules out 8123, choose another number, repeat the checks and
substitute it throughout this guide.

```sh
troll check 8123
troll zone list
```

Once the port passes the checks, create and serve the demo directory in a
separate terminal. The example binds only to loopback.

```sh
demo_site=$(mktemp -d) &&
printf '<h1>Troll console demo</h1>\n' > "$demo_site/index.html" &&
python3 -m http.server --bind 127.0.0.1 --directory "$demo_site" 8123
```

Use either the console steps or the equivalent terminal commands for each
change. They share the same registry.

| Step | In the console | On the command line |
|---|---|---|
| 1. Register the port. | In **Unregistered listeners**, find 8123 and click **Claim port** to use the observed port and bind. You can also start from **Services and single claims → Claim port** and enter them yourself. Set **Project** to `console-demo-web`, **Service description** to `Demo web`, **Role** to **App**, **Bind address** to `127.0.0.1`, **Web scheme** to **HTTP** and **Web path** to `/index.html`. Submit with **Claim port**. | `troll claim 8123 --project console-demo-web --service 'Demo web' --role app --bind 127.0.0.1 --web /index.html --web-scheme http` |
| 2. Open the page. | In the new claim's row under **Services and single claims**, click **Open console-demo-web**. The page opens in a new tab. | Run `troll check 8123` and open the printed link in your browser. |
| 3. Change the description. | In the claim's row, click **Edit**, change **Service description** to `Demo web preview`, and click **Save claim**. | `troll edit 8123 --service 'Demo web preview'` |

**Edit, never release and re-claim.** The port stays allocated throughout
the edit. The original claim date and claimant stay with the entry, along
with dependent projects unless you change them. A lease edit preserves its
original start time and holder. An entry tag is a 64-bit FNV-1a fingerprint
of the saved contents. Troll compares the tag you read with the current
tag to catch ordinary concurrent edits and returns the tag of the saved
entry. The fingerprint can collide and is intended for stale edit detection.
To guard a terminal edit based on an earlier read, copy the entry tag from
`troll check 8123` and pass it as `--tag "$TAG"` after setting `TAG` to that
value. To change a shared service you manage to **App**, first review its
current dependent projects and confirm they no longer use the service. Clear
and save the **Dependent projects** field. In the terminal, check the service
port, then run `troll edit "$SERVICE_PORT" --clear-used-by --tag "$SERVICE_TAG"`
with that port and the confirmed tag. The service claim stays allocated and
its process keeps running.

The web link uses a scheme and path saved on the claim. The full URL is
built from those fields, the port and the bind address. To clear the link,
first confirm you are editing your demo claim and its current web fields.
Use **Clear web link** or pass `--no-web --tag "$TAG"` to `troll edit 8123`
after reading the current tag. The claim stays allocated and the demo server
keeps running. Keep the demo claim for the red zone exercise below.

## Reserve a project's ports together

Use an app reservation when a project needs several permanent ports.
Troll allocates all requested components together. It tries the lowest
contiguous block in the configured app range (10000–19999 by default), then
uses the lowest free ports if a block will not fit. Check the **Apps** and
**Services and single claims** sections, or run `troll app list`, for
`console-demo-app`. If it exists, choose an unused project name distinct
from the demo claim's project and substitute it throughout this section,
including in confirmations. Continue only after your own reservation succeeds.

Before either release below, confirm the target belongs to your exercise.
Review the `db` component or every permanent member of the app, including
unlabeled claims, in the console confirmation or with
`troll app show console-demo-app`. For CLI removal, set `COMPONENT_TAG` to
the `db` row's tag. For whole-app release, set `APP_TAG` to the header tag
from a fresh `app show` after any component removal. Component removal leaves
the other members registered. Both actions leave all processes running.

Before using **Pinned port** or `--port COMPONENT=PORT` for any component,
use `troll check <port>` to confirm it has no claim, lease or live listener.
Use `troll zone list` to check enabled zones. Choose a free port outside those
zones, the lease range and the operating system's ephemeral range. See the
[fixed-port check](../../RUNBOOK.md#check-a-fixed-port).

| Step | In the console | On the command line |
|---|---|---|
| 1. Reserve the app. | In **Apps**, click **Reserve app** and enter `console-demo-app`. Add rows for `frontend` and `backend`, then submit **Reserve app**. A component such as `db:service` gets the service role. A **Pinned port** requests a specific port for that component. | `troll app reserve console-demo-app --components frontend,backend`. To pin a component, add `--port COMPONENT=PORT`. |
| 2. Add a port. | On the app header, click **Add components**, enter `db:service`, and submit **Add components**. | `troll app add console-demo-app --components db:service` |
| 3. Use the assigned ports. | Read the component names and ports in the app's rows. Use a component's **Edit** action to add its web scheme and path if it serves a page. | `troll env console-demo-app` prints assignments such as `PORT_FRONTEND=10000` for your shell or `.env` file. Set a link with `troll app edit console-demo-app frontend --web /`. |
| 4. Remove the `db` component, then release the app. | Choose **Remove component** on the `db` row, review its port, project and description, then confirm. Use **Release app**, review the remaining members and type `console-demo-app` to confirm. | `troll app remove console-demo-app db --if-tag "$COMPONENT_TAG"` removes that component. `troll app release console-demo-app --confirm console-demo-app --if-tag "$APP_TAG"` releases the remaining members. |

If you manage a shared service with dependents, review the service and those
projects before adding `--force-shared` to a single release. For a standalone
claim, confirm it with `troll check <port>` and use
`troll release <port> --if-tag <tag> --force-shared` with that claim's tag.
For a labeled component, add `--force-shared` to its guarded `troll app remove`
command. Troll refuses a whole-app release while any member has a dependent
outside the project. These releases leave all processes running.

## Borrow one port or a temporary stack

In these terminal examples, set `LEASE_PORT` and `LEASED_AT` to the
`port` and `leased_at` from your own lease reply. Set `GROUP` to the
returned group ID for your stack. Before acting on the group, compare the
group ID and current members in the console or `troll list --json` with your
own lease reply. Both single and group releases leave processes running.

| Step | In the console | On the command line |
|---|---|---|
| 1. Take one lease. | In **Leases and temporary stacks**, click **Take lease**, enter project `console-demo` and purpose `Preview`, then submit. You can set a duration such as `30m`, a holder process ID, and a bind address. Read the allocated port and expiry in the result. | `troll lease --project console-demo --purpose Preview --for 30m --json` |
| 2. Edit or renew it. | In the lease's row actions, choose **Edit lease** to change the purpose or set **Expires in**. Leave **Expires in** blank to keep the expiry. Choose **Renew lease** to reset expiry from now and review the returned expiry. | `troll lease-edit "$LEASE_PORT" --purpose 'Preview for review'` changes the purpose. `troll renew "$LEASE_PORT" --leased-at "$LEASED_AT" --for 1h` renews from now. |
| 3. Release it. | Choose **Release lease** on the row for the lease you just took. Review its port, project and purpose, then confirm. | `troll release "$LEASE_PORT" --leased-at "$LEASED_AT"` |
| 4. Take a stack. | Click **Take stack**, enter project `console-demo`, purpose `Stack preview`, and `frontend,backend` in **Stack components**. Submit and note the group ID and both ports. | `troll lease --project console-demo --purpose 'Stack preview' --group frontend,backend --json` |
| 5. Renew, then release the stack. | Use **Renew stack**, review the members and submit. Then use **Release stack** and review the group again before confirming. A stack renewal in the console uses the configured default duration. | `troll renew --group "$GROUP"`, then `troll release --group "$GROUP"` after checking the group again. Use the holder identity that took the stack. |

Lease and stack releases leave any processes on their ports running.
Browser stack renew and release use the running service's holder. If you
took a stack with a different `TROLL_HOLDER`, the browser shows a `NotHolder`
refusal for the service. Use the original holder to manage that stack.

To tie a temporary stack to a child process, run
`troll with --group frontend,backend -- your-dev-stack`, replacing
`your-dev-stack` with the command that starts your stack. The child gets
`PORT_FRONTEND` and `PORT_BACKEND`. Troll attempts to release the leases it
acquired for the command when the child exits. Other allocations and
unrelated processes stay in place.

## Block a port or range with a red zone

An enabled zone blocks new permanent claims, app port allocations, leases and
Troll's service-port selection in `troll init`. Existing claims and leases stay
allocated and appear as conflicts. Check the zone list, including disabled
zones, and use `console-demo-zone` only if the label is unused. If it is
taken or the add is refused for a duplicate, choose an unused label and
substitute it in the following steps. Continue once your own add succeeds.
Both disabling and removing a zone leave allocations and processes in place.

| Step | In the console | On the command line |
|---|---|---|
| 1. Exclude the port. | In **Red zones**, click **Add zone**. Enter label `console-demo-zone` and `8123` in **Ports and inclusive ranges**. Leave **Enabled** checked, then submit. The same field also accepts ranges such as `8120-8125` and comma-separated lists. | `troll zone add console-demo-zone --ports 8123` |
| 2. Inspect the conflict. | The enabled zone lists the claim on 8123. Follow its link to the claim, or choose the **Zone conflicts** summary tile to see affected entries. | `troll zone list` or `troll list --drift` |
| 3. Disable and remove the zone. | Choose **Disable** on your zone's row, review its label and ports, then click **Disable zone**. On that same zone, choose **Remove**, review the now-disabled policy, and confirm **Remove zone**. | In this private registry, confirm your zone's label and port with `troll zone list`, then run `troll zone disable console-demo-zone`. Read `troll zone list --json`, verify the disabled zone, and set `ZONE_TAG` to its current tag. Run `troll zone remove console-demo-zone --if-tag "$ZONE_TAG"`. |

Check that the demo claim is still registered after removing the zone.

## Sweep reclaimable leases

In **Sweep**, click **Preview sweep**. Review the leases Troll would remove
and the counts for kept overdue or unknown leases. Choose **Run sweep** only
if you manage every lease in the preview. The console sends the reviewed
port, bind and `leased_at` for each lease and removes it only if that identity
still matches and the lease is still reclaimable. An expired lease on a
listening port stays allocated as overdue. Permanent claims and all processes
remain in place.

`troll sweep --dry-run` previews the registry from a terminal. A bare
`troll sweep` reevaluates the whole registry and can remove a lease absent
from the preview. Use it only where you manage the entire registry, such as
the private registry in this guide. To apply a reviewed subset from a
terminal, send those identities in the HTTP [sweep request](json-output.md#read-the-registry-and-preview-or-run-a-sweep).
Both sweep forms leave permanent claims and processes alone.

## Finish the walkthrough

The demo claim still exists after the zone exercise. To release it in the
console, choose **Release port** on your `console-demo-web` row, review its
port, project and description in the dialog, then choose **Confirm removal**.
For terminal release, run `troll check 8123`, verify your permanent claim and
set `TAG` to its current tag before running `troll release 8123 --if-tag "$TAG"`.
The Python server and other processes keep running after release.

If you started the Python demo server, confirm it is the foreground job in
the separate terminal where you started it, then press Ctrl+C there. The
Troll console, its registry and unrelated processes stay available. To stop
the console itself, follow the [foreground stop instructions](../../RUNBOOK.md#start-or-stop-in-a-dedicated-terminal)
in its own terminal. The private registry stays available to the CLI.

## Recover a stale edit or refresh

The console refreshes its tables every five seconds while the page is
visible. Confirm you are on the console tab you want to pause, then use
**Pause refresh** to pause its automatic polling. The service, other tabs
and any open form stay active. **Resume refresh** restarts polling in that tab.
An open form keeps its draft and original tag while the tables update.
Successful changes refresh the tables even while polling is paused.
If a refresh fails, the last successful rows stay visible and marked
stale. Use **Retry** to fetch them again.

If you see a message such as `entry tag for port 8123 is stale`, someone
changed the entry after you opened the form. Troll refused the save and
the console reloads the entry alongside your draft. Compare the values,
choose **Review draft on current version**, then save if your edit still
makes sense. Where **Use current values** is available, confirm the entry and
compare its current values with your draft. Copy any draft text you need
before choosing that option. It replaces the open draft and leaves the saved
entry and other forms alone. If the entry is gone, copy any draft text you
need before closing the form. Closing it leaves the registry alone. On the
command line, re-read the entry with `troll check` and use the fresh tag for
the next edit.

## Safety

The console itself listens only on `127.0.0.1`. The server embeds a session
token in the page for changes. Keep it private, including when sharing page
source or request headers. If the console asks for a reload after rejecting
the token, confirm you are on the intended console and copy any draft you
need before reloading that tab. The reload fetches the current token and
leaves the registry and running services alone. Claim links open in a new
tab only on `127.0.0.1` or `[::1]`, even for wildcard binds. The console
renders registry text as plain text. See the [HTTP reference](json-output.md#service)
for the request rules.
