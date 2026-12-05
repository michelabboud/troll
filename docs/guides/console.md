# Work with ports in the Troll console

## Open the console

On Linux, run `troll init` to configure Troll on first use. To run the
console in your terminal, skip service activation in the wizard and run
`troll serve`. Leave it running and open the address it prints with
`http://` in front, for example `http://127.0.0.1:7201/`. To let the
operating system choose the console port, run `troll serve --port 0`
and use the printed address.

To run Troll as a Linux user service, run `troll setup service` after
`troll init`. Setup writes the unit. Run the two commands it prints,
`systemctl --user daemon-reload` and `systemctl --user enable --now troll.service`,
to load and start it. Find its listening address in
`journalctl --user-unit=troll.service` and open it in the browser. Use the
running service directly if it is already active. Only one instance can run
for a given Troll state directory.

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

Pick a port for a local web server you control. The example uses port
8123. If that port is already in use or registered for something else,
choose another and substitute it throughout. To try the link without an
existing app, run this in a separate terminal. It serves a small example
page from its own directory and binds only to loopback.

```sh
troll check 8123
```

Once the port is free, create and serve the demo directory.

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
value. For a shared service, clear and save the **Dependent projects**
field before changing its role to **App**. The terminal equivalent for
that first edit is `troll edit 8123 --clear-used-by` on the corresponding
service port.

The web link uses a scheme and path saved on the claim. The full URL is
built from those fields, the port and the bind address. Use **Clear web
link** in the edit form or `troll edit 8123 --no-web` to remove it.
Keep the demo claim for the red zone exercise below.

## Reserve a project's ports together

Use an app reservation when a project needs several permanent ports.
Troll allocates all requested components together. It tries the lowest
contiguous block in the configured app range (10000–19999 by default), then
uses the lowest free ports if a block will not fit. Use a new project name
for the example.

Before either CLI release below, review the members with
`troll app show console-demo-app`. For removal, set `COMPONENT_TAG` to the
`db` row's tag. For whole-app release, set `APP_TAG` to the header tag
from a fresh `app show`. Both releases leave all processes running.

| Step | In the console | On the command line |
|---|---|---|
| 1. Reserve the app. | In **Apps**, click **Reserve app** and enter `console-demo-app`. Add rows for `frontend` and `backend`, then submit **Reserve app**. A component such as `db:service` gets the service role. A **Pinned port** requests a specific port for that component. | `troll app reserve console-demo-app --components frontend,backend`. To pin a component, add `--port COMPONENT=PORT`. |
| 2. Add a port. | On the app header, click **Add components**, enter `db:service`, and submit **Add components**. | `troll app add console-demo-app --components db:service` |
| 3. Use the assigned ports. | Read the component names and ports in the app's rows. Use a component's **Edit** action to add its web scheme and path if it serves a page. | `troll env console-demo-app` prints assignments such as `PORT_FRONTEND=10000` for your shell or `.env` file. Set a link with `troll app edit console-demo-app frontend --web /`. |
| 4. Remove a component or release the app. | Open a component's row actions and choose **Remove component** to release its port. To release the whole app, use **Release app**, review the members and type `console-demo-app` to confirm. | `troll app remove console-demo-app db --if-tag "$COMPONENT_TAG"` removes that component. `troll app release console-demo-app --confirm console-demo-app --if-tag "$APP_TAG"` releases the whole app. |

If a service has dependents, review them before adding `--force-shared`
to a single release. For a standalone claim,
confirm it with `troll check <port>` and use
`troll release <port> --if-tag <tag> --force-shared` with that claim's tag.
For a labeled component, add `--force-shared` to its guarded `troll app remove`
command. Troll refuses a whole-app release while any member has a dependent
outside the project. These releases leave all processes running.

## Borrow one port or a temporary stack

In these terminal examples, set `LEASE_PORT` and `LEASED_AT` to the
`port` and `leased_at` from your own lease reply. Set `GROUP` to the
returned group ID for your stack.

| Step | In the console | On the command line |
|---|---|---|
| 1. Take one lease. | In **Leases and temporary stacks**, click **Take lease**, enter project `console-demo` and purpose `Preview`, then submit. You can set a duration such as `30m`, a holder process ID, and a bind address. Read the allocated port and expiry in the result. | `troll lease --project console-demo --purpose Preview --for 30m --json` |
| 2. Edit or renew it. | In the lease's row actions, choose **Edit lease** to change the purpose or set **Expires in**. Leave **Expires in** blank to keep the expiry. Choose **Renew lease** to reset expiry from now and review the returned expiry. | `troll lease-edit "$LEASE_PORT" --purpose 'Preview for review'` changes the purpose. `troll renew "$LEASE_PORT" --leased-at "$LEASED_AT" --for 1h` renews from now. |
| 3. Release it. | Choose **Release lease** in the row actions, review the port and purpose, then confirm. | `troll release "$LEASE_PORT" --leased-at "$LEASED_AT"` |
| 4. Take a stack. | Click **Take stack**, enter project `console-demo`, purpose `Stack preview`, and `frontend,backend` in **Stack components**. Submit and note the group ID and both ports. | `troll lease --project console-demo --purpose 'Stack preview' --group frontend,backend --json` |
| 5. Renew or release the stack. | Use **Renew stack** or **Release stack** on its group header. Review the members and submit. A stack renewal in the console uses the configured default duration. Edit an individual lease from its own row. | `troll renew --group "$GROUP"` or `troll release --group "$GROUP"`. Use the holder identity that took the stack. |

Lease and stack releases leave any processes on their ports running.
Browser stack renew and release use the running service's holder. If you
took a stack with a different `TROLL_HOLDER`, the browser shows a `NotHolder`
refusal for the service. Use the original holder to manage that stack.

To tie a temporary stack to a child process, run
`troll with --group frontend,backend -- your-dev-stack`, replacing
`your-dev-stack` with the command that starts your stack. The child gets
`PORT_FRONTEND` and `PORT_BACKEND`. Troll attempts to release the leases it
acquired for the command when the child exits.

## Block a port or range with a red zone

An enabled zone blocks new permanent claims, app port allocations, leases and
Troll's service-port selection in `troll init`. Existing claims and leases stay
allocated and appear as conflicts. You can see this by putting the demo
claim's port into a temporary zone.

| Step | In the console | On the command line |
|---|---|---|
| 1. Exclude the port. | In **Red zones**, click **Add zone**. Enter label `console-demo-zone` and `8123` in **Ports and inclusive ranges**. Leave **Enabled** checked, then submit. The same field also accepts ranges such as `8120-8125` and comma-separated lists. | `troll zone add console-demo-zone --ports 8123` |
| 2. Inspect the conflict. | The enabled zone lists the claim on 8123. Follow its link to the claim, or choose the **Zone conflicts** summary tile to see affected entries. | `troll zone list` or `troll list --drift` |
| 3. Disable and remove the zone. | Choose **Disable** on the zone row, review the label and ports, then click **Disable zone**. The zone stops blocking allocations. Choose **Remove** and confirm **Remove zone** to delete the policy entry. | `troll zone disable console-demo-zone`, then `troll zone remove console-demo-zone` |

To switch the policy back on before removal, choose **Enable** and confirm
**Enable zone**, or run `troll zone enable console-demo-zone`. When you
finish with the demo claim, review the `console-demo-web` claim's row before
choosing **Release port** and confirming. In the terminal, run
`troll check 8123`, confirm the permanent claim belongs to `console-demo-web`,
set `TAG` to its tag, and run `troll release 8123 --if-tag "$TAG"`. Releasing
the claim leaves any process on the port running. If you started the example
Python server, stop it with Ctrl+C in its own terminal.

## Sweep reclaimable leases

In **Sweep**, click **Preview sweep**. Review the leases Troll would remove
and the counts for kept overdue or unknown leases. Choose **Run sweep** to
apply it. The terminal equivalents are `troll sweep --dry-run`, then
`troll sweep`. Expired leases on listening ports stay allocated as overdue.
A sweep only removes reclaimable leases. It leaves all processes
running.

## Recover a stale edit or refresh

The console refreshes its tables every five seconds while the page is
visible. **Pause refresh** stops polling and **Resume refresh** restarts it.
An open form keeps its draft and original tag while the tables update.
Successful changes refresh the tables even while polling is paused.
If a refresh fails, the last successful rows stay visible and marked
stale. Use **Retry** to fetch them again.

If you see a message such as `entry tag for port 8123 is stale`, someone
changed the entry after you opened the form. Troll refused the save and
the console reloads the entry alongside your draft. Compare the values,
choose **Review draft on current version**, then save if your edit still
makes sense. Choose **Use current values** to replace the draft where that
option is available. If the entry is gone, copy any draft text you need and
close the form. On the command line, re-read the entry with `troll check`
and use the fresh tag for the next edit.

## Safety

The console itself listens only on `127.0.0.1`. The server embeds a session
token in the page for changes. Keep it private, including when sharing page
source or request headers. If the console asks for a reload after rejecting
the token, reload the page to get the current one. Claim links open in a new
tab only on `127.0.0.1` or `[::1]`, even for wildcard binds. The console
renders registry text as plain text. See the [HTTP reference](json-output.md#service)
for the request rules.
