# Work with ports in the Troll console

## Applications dashboard

Open the printed local address. The dashboard groups permanent claims and
temporary leases by project. **Cards** shows one card per application.
Choose **Manage** or switch to **List** for component actions. Use **Add app**
to allocate a set of ports together, **Claim port** for a specific permanent
reservation, or **Lease port** for a temporary allocation. The layout and
theme are local display preferences. Auto follows the operating system.

**Scan local ports** updates the listener counts on Applications and Web
interfaces. **Review unclaimed** opens the detected sockets, including
listeners that have no project yet. A partial count covers visible results
only. System listeners appear separately and are read-only.

Choose **Claim** on a listener to check its original address, process and
service label. **Use detected name** fills the description for a specific
supported process or launchd label. Generic runtimes and port hints still
need your own description. Enter the project and review the role before
submitting. Choose **Service** for a shared service. Find the result under
**Claims & services**.

If another editor saves first, compare **Saved service** with **Your draft**.
Use the saved values or review the draft against the current revision.
Save again to apply your changes.

Use **Needs attention** to review expiring leases, conflicts and unclaimed
listeners. **Open UIs** lets you choose an interface when an app has several.
In **Claims & services**, filters keep other components marked **Context**.
Parking and releasing an app still include those permanent claims.

Use **Appearance** to set a mode and accent independently. **Refresh settings**
lets you refresh immediately, pause or choose 5, 15, 30 or 60 seconds. The
default is 30 seconds in the workspace. On phones, open **Navigation** for
the complete menu. **System ports** offers inspection and explanations only.

**API Docs** searches the bundled schema and shows the external access
policy. Use **OpenAPI JSON** to view or download the contract. The service
manager can filter and copy matching log lines. Choose another platform to
read installation guidance without changing the current host.

**Park all** frees the reservations but keeps the component settings.
**Reactivate** proposes original ports first. Review replacements and update
affected application configuration yourself. When a reservation moves,
the confirmation lists each old and new port. Recheck the original and
new port to verify where the process listens. Troll leaves processes alone. **Release all** removes both
active and parked entries after you type the project name. **Claims & services**
limits these actions to permanent claims. None stops a running process.
The first park upgrades the registry to schema 4. Upgrade all clients that
share the registry first. See [parking and compatibility](parking.md).

**Scan local ports** refreshes the operating system listener snapshot. Select
a port for process and ownership details. **Web interfaces** distinguishes
saved links from likely web apps. For a registered TCP listener you own,
**Check UI** offers a single HTTP HEAD request to its loopback address at
the configured path or root. No redirects, authentication or automatic
requests to other ports. A successful HTML response is marked for one minute.
A server can reject HEAD or require HTTPS or login. Use **Edit** to set the
scheme and path when needed. Only check trusted apps. A listener can change
between ownership verification and the request.

The top bar shows independent HTTP and MCP permissions. Changing either
applies to new requests. The dashboard remains available. MCP runs over
standard I/O under its client. Its permission is independent of whether
a client is connected. See [API access](json-output.md) and open
`/docs` for Swagger UI. **Tools & setup** includes the complete CLI help
from this binary and terminal examples for shell and file operations.
[Service manager](service-management.md) displays registration and startup
information and prepares commands for review in a terminal.

The detailed registry remains available under **Tools & setup** or
`/?screen=console`. The walkthrough and screenshots below cover this view.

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
front. Append `/?screen=console` for the detailed registry. To use the terminal examples, export the same two absolute directory
paths in a second terminal before running them.

For a regular installation, use the [runbook](../../RUNBOOK.md#start-and-stop)
to start Troll or [verify a running service](../../RUNBOOK.md#verify-the-running-service)
before using its console. Only one instance can run per state directory.

![Troll console in the Daylight theme, Console screen, Cards layout: summary tiles, filters, the storefront app with its four components, three single claims, one stack of leases and two standalone leases](../assets/console/console-light.png)

*Daylight theme, **Console** screen, **Cards** layout. The registry is synthetic: a throwaway service answered every read with made-up data held by the holder `demo`.*

![Troll console in the Slate theme, Apps and local ports screen, List layout: one section per project with compact claim and lease rows and icon-only actions](../assets/console/console-dark.png)

*Slate theme, **Apps and local ports** screen at `/?screen=apps`, **List** layout, from the same synthetic data.*

## Read the detailed screens

The detailed console has three screens: **Console** (`/?screen=console`), **Apps and local ports**
(`/?screen=apps`), and **History (30d)** (`/?screen=history`). **Console** and
**Apps and local ports** share one live snapshot of the registry and switch
without a new read. Each refresh reads `/dashboard/api/v1/snapshot` and
`/dashboard/api/v1/parking`; the snapshot combines ports, drift, apps and zones
from one registry load and one listener scan. **History (30d)** additionally
loads `/dashboard/api/v1/history` when selected. Back and Forward move between
screens. The masthead shows the running `troll` version badge (`v…`), the theme
picker, and refresh controls; summary tiles, search, filters and the Cards /
List switch sit above the screens.

| Screen and section | What it shows |
|---|---|
| Console: **Claims → Apps** | A panel for each project with several permanent claims or a component label. Its header has **Show in Apps**, **Copy .env** (when components are labeled), **Open web UIs** (when two or more web interfaces exist), **Add components** and, when the apps read lists the project, **Release app**; each component is an entry inside it. **Reserve app** is on the section header. |
| Console: **Claims → Services and single claims** | Permanent claims that are not part of an app panel. **Claim port** is on the section header. A single claim also has **Add components**. |
| Console: **Leases** | A panel for each temporary stack, named by its project with the stack ID, and the leases that belong to no stack in a region labelled **Standalone leases**. **Take lease** and **Take stack** are on the section header. |
| Console: **Listening with no claim** | Listening sockets that no claim or lease covers, with process name, process kind and a **Claim** action. |
| Console: **Red zones** | Every zone, enabled or disabled, with its ports and inclusive ranges. Zone labels preserve display case (`[A-Za-z0-9._-]`) and match case-insensitively on their lowercase key. An enabled zone blocks new allocations in them; a disabled zone blocks none. Each enabled zone lists the claims and leases in conflict as links. **Add zone** is on the section header. |
| Console: **Sweep** | **Preview sweep**. This section appears on the Console screen only. |
| Apps and local ports: **Projects** | One section per project, including a project that holds only leases. It has a **Claims** group if the project has permanent claims and a **Leases** group if it has leases, with a stack shown under its stack ID. The header shows how many claims and leases the project has, how many entries are listening, and **Copy .env**, **Open web UIs**, **Add components**, and **Release app** where applicable; a project's leases are never part of **Release app**. |
| Apps and local ports: **No claim** | The same listening sockets as **Listening with no claim**. |
| History (30d): **Removed apps and ports** | Claims, components, apps, leases, and stacks removed within the last 30 days, showing remaining retention days and a confirmed **Restore** action. |

An entry is state-accented (live, silent, warning, danger, unregistered, or
history) and shows its port and bind address, a textual state (**Listening**,
**Silent** or **Listener unknown**, plus **Zone conflict** where one applies),
any passively detected service badge (Web UI, Frontend, Database, Cache,
Broker, API, Proxy, Container), the process names and PIDs, and for a claim its
owner, `used_by`, container and web link, or for a lease its holder and expiry.
Each entry includes an **Info** button opening the Extra Info modal (process
paths, service unit, detected service-directory files, and one-click copy
buttons) and an **Open** link (new tab) when a claim has a local web link or a
detected loopback web interface is listening. Red zones are listed on the
Console only; a zone link takes you to the Console, and **Show in Apps** takes
you from a Console panel to the same project or stack on the other screen.

When several unclaimed sockets share the same port, protocol and bind, the
console adds a socket identifier to the row and its actions. Use it to
distinguish the current observations. A claim covers the endpoint across
those sockets. It does not select or control one process.

Whitespace-only labels and line or paragraph separators appear as visible
Unicode codes such as `U+0020` and `U+2028`. The editor keeps the original text.

### Summary tiles

| Tile | What it counts |
|---|---|
| **Claims held** | Permanent claims in the latest read. Its **Claimed silent** button filters to claims and leases with no listener. |
| **Leases held** | Leases in the latest read. A line under it reads `No lease expires within five minutes` or, for example, `1 lease expires within five minutes`. Its **Leases expiring within 2 h** button filters to leases the service's drift read reports as expiring within two hours. |
| **Listening now** | The distinct listening sockets in that read, whether or not a claim or lease covers them. Its **Listening unclaimed** button filters to sockets with no claim or lease. |
| **Zone conflicts** | Claims and leases whose port is inside an enabled zone, as the drift read reports them. The button filters to them. |

Each filter button toggles: select it to filter, select it again to clear
it, and only one of the four applies at a time. The four button counts come
from the drift read (`troll list --drift` shows the same lists); the headline
numbers come from the ports portion of the same snapshot and listener scan. Above zero, the
**Leases expiring within 2 h** count takes the warning colour and the
**Zone conflicts** count takes the danger colour.

The terminal views are `troll list`, `troll list --drift`, `troll app list`,
`troll zone list`, `troll check <port>`, `troll explain <port>`, and `troll history`.

### Search and filter

The toolbar has five controls that combine. A row is shown only if it passes
all of them, and applying them in any order gives the same rows.

| Control | Choices and behaviour |
|---|---|
| **Search** | Up to 120 characters, split on whitespace. Every term must appear, case-insensitively, within one field of the row: its port number, its service (claims) or purpose (leases), its project, component, stack ID, its owner (claims) or holder (leases), or the name of a process listening on it. A term never matches across two fields. |
| **Process kind** | **All kinds**, **Ours**, **System**, **Third-party** or **Unknown**. A row with no listener has kind Unknown. |
| **Listener** | **Any listener state**, **Listening**, **Silent** or **Listener unknown**. **Any listener state** clears only this choice. A listening socket with no claim counts as Listening; a registered row whose status is neither listening nor silent counts as unknown. |
| **Protocol** | **All protocols**, **TCP** or **UDP**. Matching members keep their group's other members visible as context. |
| Summary tile | One of the four filter buttons above. |

When a filter is active, a line under the toolbar reads, for example,
`3 matched · 2 context rows shown`. When one member of an app, stack or
project matches, the whole group stays visible so you can see what a
group action would affect. The members that match carry a **Matches filter**
note, and the others are the context rows. On the Console, a red zone is
shown while a filter is active only if one of the allocations in conflict
with it matches. With nothing matching, a section reads `No matching
entries.`; with no filter it reads its own empty message, such as `No apps.
Reserve an app to allocate its component ports.`

A link that targets an entry or group, such as a zone's conflict link or
**Show in Apps**, takes focus there. If a filter hides the target, the link
clears the filters first; if the target does not exist on that screen, the
filters and focus stay as they were.

While the first read is in progress the page shows `Loading registry…`. If
the listener scan skipped rows, a warning says up to that many rows per scan
could not be read and that ports or owners may be missing.

### Cards, List and the theme

**Cards** is the default layout. **List** shows the same entries as compact,
aligned rows. Switching changes one class on the container and makes no new
read. The **Theme** control offers **System**, **Slate**, **Graphite**,
**Harbor**, **Daylight**, **Meridian** and **Parchment**. **System** follows
the operating system's colour scheme: Daylight when it is light and Slate when
it is dark, and it follows later changes of that setting. Any other choice
stays until you change it.

Where the preferences live:

- The theme and the layout are two separate values in the browser's local
  storage under the keys `troll.console.theme` and `troll.console.density`.
  They hold only a theme or layout name. See
  [ADR 0015](../adr/0015-console-display-preferences.md).
- Reset the theme by choosing **System**, which removes its key. Reset the
  layout by choosing **Cards**, which stores `cards`. A stored value that is
  not one of the allowed names is treated as the default.
- When the browser denies access to local storage, both controls still change
  the open page, but nothing is stored, so a reload starts from the defaults.
  The registry still loads.

### Lease timing

A lease's expiry block shows its state pills, a relative time such as `in 4
minutes`, a meter and the exact expiry in a `time` element.

| What you see | Where it comes from |
|---|---|
| **Overdue**, **Reclaimable**, **Lease state unknown** | The lease state the service reports. The browser's clock plays no part. |
| **Expires within 5 minutes** | The browser's clock: more than zero and under five minutes remain, and the lease is not overdue or reclaimable. It also sets the line under **Leases held** and turns the meter warm. |
| **Expiring soon** | The browser's clock: from five minutes up to two hours remain, and the lease is not overdue or reclaimable. A lease with exactly five minutes left gets this pill. |
| The meter | A labelled meter, `Time remaining on lease on port N`. Its value is the time remaining out of the time between `leased_at` and `expires_at`, kept between zero and the total. It is warm under five minutes unless the lease is overdue or reclaimable. |
| `Time remaining unavailable` | The two times do not give a positive interval. |

The five-minute marker is the page's own and is separate from the two-hour
count on the summary tile, which the service computes. The page recalculates
the relative time, the pills and the meter each time it renders, including
after a renew.

## When macOS cannot read all listeners

A warning identifies the affected protocols. Review the observed port,
address and process before using **Claim** on an unregistered user listener.
If a listener is missing, use **Claim port** with the known port and address.
Use **Edit** on a permanent claim to change its service description. System
listener rows remain read-only. A claim records intent and leaves the process
alone. A missing listener marked **Unknown** might still be running.

Troll can show a launchd job label when the job is visible in its domain.
A label is a hint and never changes a saved service name.

## Use the action buttons

In **Cards**, each action shows an icon and a text label. In **List**, the
rows show only icons, and the label appears while the pointer is over the
button or the button has keyboard focus. Every action also has an accessible
name that includes its target, for example `Edit storefront component web on
port 13000`, `Release metrics on port 47100`, `Renew lease on port 20017`,
`Release stack review-7`, `Open web on port 13000 (opens in a new tab)` and
`Claim unregistered port 5173 on 127.0.0.1`. When two entries share a port
number, the name distinguishes the protocol and bind, for example
`on port 8123/udp on ::1`. TCP and UDP reservations on the same number are
separate entries; review both the protocol and bind in the confirmation.

- **Open** is a link styled as a button, on a permanent claim with valid web
  fields. It opens `http` or `https` at the claim's port and path in a new
  tab, and appears only for binds `127.0.0.1`, `0.0.0.0`, `::1` and `::`.
- **Open Likely UI** tries HTTP at `/` on the corresponding loopback address.
  Troll offers this shortcut for a listening TCP claim without web fields,
  a lease or an unregistered listener when passive detection suggests a web
  service. The service may need HTTPS or a different path. A group marked
  **includes Likely** includes at least one such guess. Displaying the
  shortcut sends no request. See [the link decision](../adr/0023-likely-web-links.md).
- A group **Open web UIs** action deduplicates its TCP links and reports
  `Requested opening … web interfaces`. The browser may block popups, so this
  message does not prove that tabs opened. Allow popups for this console if
  expected tabs are missing. UDP entries have no web shortcut.
- **Edit**, **Renew** and **Add components** are neutral buttons. **Claim**
  on a listening socket with no claim has the primary style.
- **Release**, **Remove** (a component), **Release app**, **Release stack**,
  and a zone's **Disable** and **Remove** use the red danger style.

Every release confirmation names its target and lists what it removes. The
dialogs for a single claim, a component and a single lease say: `Anything
listening on this port keeps running. Troll never stops or signals it.` The
dialogs for an app and a stack list the ports and say: `Anything listening on
any of the listed ports keeps running. Troll never stops or signals it.`
When a claim or component lists dependent projects, its confirmation shows
them after `Used by` and adds `Review its dependent projects below.`
**Confirm removal** then sends the release with `force_shared=true`, the
console's form of the command line's `--force-shared`.
**Release app** also asks you to type the app name. If the target changes
while a confirmation is open, the dialog says so, shows the changes and keeps
its confirm button disabled until you choose **Review updated details**.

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
| 1. Register the port. | In **Listening with no claim**, find 8123 (typing `8123` in **Search** narrows the list) and click **Claim**, which fills in the observed port and bind. You can also start from **Services and single claims → Claim port** and enter them yourself. Set **Project** to `console-demo-web`, **Service description** to `Demo web`, **Role** to **App**, **Bind address** to `127.0.0.1`, **Web scheme** to **HTTP** and **Web path** to `/index.html`. Submit with **Claim port**. The dialog closes and the status reads `Claim registered.` followed by the saved claim's details. | `troll claim 8123 --project console-demo-web --service 'Demo web' --role app --bind 127.0.0.1 --web /index.html --web-scheme http` |
| 2. Open the page. | The claim is under **Services and single claims**, because its project has one permanent claim and no component label. In its card, follow the **Open** link (named `Open console-demo-web on port 8123 (opens in a new tab)`). The page opens in a new tab. | Run `troll check 8123` and open the printed link in your browser. |
| 3. Change the description. | Match the project, bind and description to the claim you just created. Click **Edit**, change **Service description** to `Demo web preview`, and click **Save claim**. | Match the same fields in your step 2 check and set `TAG` to that entry's tag. Run `troll edit 8123 --tag "$TAG" --service 'Demo web preview'`. |

`troll list --json` lists a claim with the App role under `apps` and one with
the Service role under `services`; see [`list`](json-output.md#list).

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
keeps running. A **Likely** shortcut may still appear after you clear the
configured link. Keep the demo claim for the red zone exercise below.

## Reserve a project's ports together

Use an app reservation when a project needs several permanent ports.
Troll allocates all requested components together. It tries the lowest
contiguous block in the configured app range (10000–19999 by default), then
uses the lowest free ports if a block will not fit. Check **Claims → Apps**
and **Services and single claims**, the projects on **Apps and local ports**,
or run `troll app list`, for
`console-demo-app`. If it exists, choose an unused project name distinct
from the demo claim's project and substitute it throughout this section,
including in confirmations. Continue only after your own reservation succeeds.

Before either release below, confirm the target belongs to your exercise.
Review the `db` component or every permanent member of the app, including
unlabeled claims, in the console confirmation or with
`troll app show console-demo-app`. For CLI removal, set `COMPONENT_TAG` to
the `db` entry's tag. For whole-app release, set `APP_TAG` to the header tag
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
| 3. Use the assigned ports. | Read the component names and ports on the app's entries. Match the frontend port and bind to your reservation. Use its **Edit** action to add its web scheme and path if it serves a page. | `troll env console-demo-app` prints assignments such as `PORT_FRONTEND=10000` for your shell or `.env` file. Match the frontend entry in `troll app show console-demo-app` to your reservation and set `FRONTEND_TAG` to its component tag. Use `troll app edit console-demo-app frontend --tag "$FRONTEND_TAG" --web /`. |
| 4. Remove the `db` component, then release the app. | Choose **Remove** on the `db` entry (its name is `Remove component console-demo-app component db on port N`), review its port, project and description in the dialog, then choose **Confirm removal**. Use **Release app**, review the remaining members and type `console-demo-app` to confirm. | `troll app remove console-demo-app db --if-tag "$COMPONENT_TAG"` removes that component. `troll app release console-demo-app --confirm console-demo-app --if-tag "$APP_TAG"` releases the remaining members. |

On the command line, a single release of a shared service with dependents
needs `--force-shared`; review the service and those projects before adding
it. The console's release of such a claim is described under
[Use the action buttons](#use-the-action-buttons). For a standalone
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

Before step 2, match the current lease to your own reply by port, protocol,
bind, project, holder and `leased_at`. Check the row in the console or run
`troll check "$LEASE_PORT" --json` and set `LEASE_TAG` to the reviewed lease
tag. If you lack the reply or the lease differs, leave it alone. A stale tag
requires another comparison.

| Step | In the console | On the command line |
|---|---|---|
| 1. Take one lease. | In **Leases**, click **Take lease**, enter project `console-demo` and purpose `Preview`, then submit. You can set a duration such as `30m`, a holder process ID, and a bind address. Read the allocated port and expiry in the result. | `troll lease --project console-demo --purpose Preview --for 30m --json` |
| 2. Edit or renew it. | On the lease's entry, choose **Edit** to open **Edit lease on port N**, change the purpose or set **Expires in**, and click **Save lease**. Leave **Expires in** blank to keep the expiry. Choose **Renew** to open **Renew lease on port N**, optionally enter a **Duration**, and click **Renew lease** to reset expiry from now. Review the returned expiry. | `troll lease-edit "$LEASE_PORT" --tag "$LEASE_TAG" --purpose 'Preview for review'` changes the purpose. `troll renew "$LEASE_PORT" --leased-at "$LEASED_AT" --for 1h` renews from now. |
| 3. Release it. | Choose **Release** on the entry for the lease you just took. Review its port, project and purpose, then click **Release lease**. | `troll release "$LEASE_PORT" --leased-at "$LEASED_AT"` |
| 4. Take a stack. | Click **Take stack**, enter project `console-demo`, purpose `Stack preview`, and `frontend,backend` in **Stack components**. Submit and note the group ID and both ports. | `troll lease --project console-demo --purpose 'Stack preview' --group frontend,backend --json` |
| 5. Renew, then release the stack. | On the stack's panel, use **Renew stack**, review the members and submit. Then use **Release stack** and review the group again before confirming. A stack renewal in the console uses the configured default duration. | `troll renew --group "$GROUP"`, then `troll release --group "$GROUP"` after checking the group again. Use the holder identity that took the stack. |

Each lease entry shows its expiry as described under [Lease timing](#lease-timing).
Lease and stack releases leave any processes on their ports running.
Both stack actions send the reviewed group tag. If the group changes
after review, the server refuses the stale request. Review the updated
members and expiry times before resubmitting.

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
| 2. Inspect the conflict. | The enabled zone lists the claim on 8123 as a link, `Port 8123 · console-demo-web claim`, and the claim's entry shows **Zone conflict** with the zone's label as a link. Follow either link, or choose the **Zone conflicts** summary tile to see affected entries. | `troll zone list` or `troll list --drift` |
| 3. Disable and remove the zone. | Choose **Disable** on your zone's entry, review its label and ports, then click **Disable zone**. On that same zone, choose **Remove**, review the now-disabled policy, and click **Remove zone**. | In this private registry, confirm your zone's label and port with `troll zone list`, then run `troll zone disable console-demo-zone`. Read `troll zone list --json`, verify the disabled zone, and set `ZONE_TAG` to its current tag. Run `troll zone remove console-demo-zone --if-tag "$ZONE_TAG"`. |

Check that the demo claim is still registered after removing the zone.

## Sweep reclaimable leases

In **Sweep**, which is on the Console screen only, click **Preview sweep**. The
**Sweep leases** dialog reads, for example, `Would remove 1 lease · 0 overdue
kept · 0 unknown kept` and lists the leases Troll would remove. Choose **Run sweep** only
if you manage every lease in the preview. The console sends the reviewed
port, protocol, bind and `leased_at` for each lease and removes it only if that identity
still matches and the lease is still reclaimable. An expired lease on a
listening port stays allocated as overdue. Permanent claims and all processes
remain in place.

`troll sweep --dry-run` previews the registry from a terminal. A bare
`troll sweep` reevaluates the whole registry and can remove a lease absent
from the preview. Use it only where you manage the entire registry, such as
the private registry in this guide. To apply a reviewed subset from a
terminal, send those identities in the HTTP [sweep request](json-output.md#read-the-registry-and-preview-or-run-a-sweep).
The reviewed list comes from the dry run. If the next read confirms that
same list, no additional review is needed. A changed preview still requires
review before removal. Both sweep forms leave permanent claims and processes alone.

## Finish the walkthrough

The demo claim still exists after the zone exercise. To release it in the
console, choose **Release** on your `console-demo-web` entry (named `Release
console-demo-web on port 8123`), review its port, project and description in
the dialog, then choose **Confirm removal**.
For terminal release, run `troll check 8123`, verify your permanent claim and
set `TAG` to its current tag before running `troll release 8123 --if-tag "$TAG"`.
The Python server and other processes keep running after release.

If you started the Python demo server, confirm it is the foreground job in
the separate terminal where you started it, then press Ctrl+C there. The
Troll console, its registry and unrelated processes stay available. To stop
the console itself, follow the [foreground stop instructions](../../RUNBOOK.md#start-or-stop-in-a-dedicated-terminal)
in its own terminal. The private registry stays available to the CLI.

## Recover a stale edit or refresh

The console reads the registry every five seconds while the page is visible,
and again when the tab becomes visible. **Last refreshed** shows the time of
the last successful read, and **Refresh now** reads at once. Confirm you are on
the console tab you want to pause, then use **Pause refresh** to pause its
automatic polling. **Refresh now** still reads. **Resume refresh** restarts
polling in that tab.
An open form keeps its draft, its original tag and its title while the
entries update. For a claim, the title names the service description read
when the form opened; for a component, it names the component and port.
Successful changes refresh the entries even while polling is paused.
If a read fails, the last successful entries stay visible with dashed outlines,
and a message starts `Could not refresh the registry.`, then gives the error,
and ends `Showing stale data from the last successful refresh.` Use
**Retry** to fetch them again. While the data is stale, opening an action
first tries a fresh read and stops with a message if that read fails.

When several addresses share a port and protocol, check the bind in the
action name. The console uses the reviewed tag to edit, renew or release
that allocation. If the bind disappears, reopen the intended entry.
**Release app** stays disabled while a listed service has dependents in
another project. The dialog lists those projects.

An edit form sends the tag it read when it opened, and Troll compares it
with the entry's current tag when you click **Save claim**, **Save lease** or
**Save zone**. If they differ, Troll refuses the save with a message such as
`entry tag for port 8123 is stale`. The console then reads the entry again.
If the entry is still there, the console updates the dialog title from it and
shows the changed fields of a claim under **Changes since last review**, or
the entry's **Current values** otherwise. A claim can be released and
registered again by the same person on the same day. The console warns that
the claim could be a replacement. Confirm the current allocation is still
yours before applying a draft. If unsure, cancel. The save button stays
disabled until you choose one of two buttons.

- **Review draft on current version** keeps your draft and takes the entry
  just read, with its tag, as the version the save edits.
- **Use current values** replaces the draft with the entry's current values.
  Copy any draft text you need before choosing it.

Either button shows `Current version reviewed. Save to submit the draft.` and
enables the save button. If the entry is gone, the dialog says `The entry is
gone. Your draft is still in the form.` and the save button stays disabled.
Copy any draft text you need before closing the form. On the command line,
re-read a claim or lease with `troll check` and pass the fresh tag to
`troll edit` or `troll lease-edit` with `--tag`.

A confirmation for a release, a removal, a zone change or a sweep has no draft
to keep, and it reads the registry again before it sends anything. If the
target changed, the dialog shows the new details, lists the changes since your
last review where it can, and keeps its confirm button disabled until you
choose **Review updated details**. If the target is gone, the dialog says `The
target is gone. Your draft is still in the form.` If a read fails, **Retry
read** repeats it. If the connection fails while a request is in flight, the
dialog says `The request outcome is uncertain`, reloads the registry and shows
the current data to review before you try again. If the service reports that a
change was saved but may not be durable yet, the banner says so and the
registry is read again.

## Restore a removed allocation

Open **History (30d)** to find a released or swept claim, component, app,
lease or stack. Search and Protocol filter the history; Process kind and
Listener are disabled there. Choose **Restore**, review every protocol, port
and bind, and confirm. Restoration uses the saved allocations, not a new
port selection. Registry conflicts and enabled zones are checked by protocol
under the lock. A permanent claim may restore over a live listener.

Leases also need readable operating-system allocation ranges and a complete
listener scan, no listener on the restored protocol and port, and no
protocol-specific OS exclusion. Restored leases start now with their original
duration capped at the current maximum; the old holder PID is cleared. A
refused restore keeps its history entry. Entries expire after 30 days.

If history cannot load, its banner explains the failure and offers **Retry**.
After a later failure, the last successful history stays visible, marked
stale, with Restore disabled. A restore dialog rereads history before sending
its request. A failed read prevents submission; changed membership requires
**Review updated details** before confirmation.

## Safety

In browsers supporting Trusted Types, the console policy blocks plain strings
in HTML injection APIs and disallows creating conversion policies. The console
renders registry data as text. The separate API documentation page uses
its own renderer.

The console itself listens only on `127.0.0.1`. The server embeds a separate dashboard session
token in the page for every dashboard read and change. External HTTP access
and MCP permissions do not disable the dashboard. Keep it private, including when sharing page
source or request headers. If the console asks for a reload after rejecting
the token, confirm you are on the intended console and copy any draft you
need before reloading that tab. The reload fetches the current token and
leaves the registry and running services alone. Claim links open in a new
tab only on `127.0.0.1` or `[::1]`, even for wildcard binds. The console
renders registry text as plain text. See the [HTTP reference](json-output.md#service)
for the request rules.
