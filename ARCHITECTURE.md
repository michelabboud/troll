# Architecture

*This document describes the Linux, macOS, and Windows implementation on `main`; platform-specific backends live in separated per-OS modules.*

## One core, four surfaces

```
            command line      MCP server       HTTP API + web page
            (troll ...)       (troll mcp)      (troll serve)
                  \               |               /
                   +----------- troll-core ------+        troll-probe
                                  |                           |
                         registry.toml (locked)      the OS's listening sockets
```

- **`crates/troll-core`** implements the TCP and UDP registry model (schema 3, or schema 4
  after the first park),
  validation, claims, leases, named `[pools]`, red zones (protocol-agnostic or
  TCP/UDP-scoped, with case-preserving labels and lowercase canonical keys),
  30-day removal history (`history.toml`), the sweep, and platform-free drift
  comparisons. It allocates, renews, releases, restores, and reclaims entries
  through the locked store, which validates `registry.toml` and saves changes
  using a hard link for the first write and a backup and rename for later
  changes. See `link(2)` and `rename(2)`. The core takes listener checks,
  process checks, and a clock through traits. It computes lease states on demand
  and sweeps only reclaimable leases.
- **`crates/troll-probe`** exposes a platform-selected `SystemProbe` implementing
  `ListenerProbe`, `ListenerCheck`, and `ProcessCheck` with zero `unsafe` code
  in separated per-OS modules:
  - **Linux (`linux.rs`)**: reads `/proc/net/tcp*` and `/proc/net/udp*`, matches
    socket inodes to process file descriptors, reads `/proc/<pid>/stat` and
    `/proc/<pid>/cgroup`.
  - **macOS (`macos.rs` + OS-agnostic `macos_parse.rs`)**: queries `lsof -nP -iTCP -sTCP:LISTEN -F pcuftn`,
    `lsof -nP -iUDP -F pcuftn`, `lsof -d cwd,txt`, `sysctl` (`net.inet.ip.portrange.*`,
    `kern.bootsessionuuid`), `ps -o lstart=`, and `id -u`.
  - **Windows (`windows.rs` + OS-agnostic `windows_parse.rs`)**: queries
    `netstat -ano -p TCP`/`TCPv6`/`UDP`/`UDPv6`, `netsh int ipv4/ipv6 show excludedportrange`
    for TCP and UDP (surfacing Hyper-V / WinNAT excluded port blocks so
    `troll-core` never allocates inside them), `netsh int ipv4 show dynamicport tcp`,
    and PowerShell CIM (`Win32_Process`, `Win32_OperatingSystem`) with
    `CREATE_NO_WINDOW`.
  - **Other platforms (`unsupported.rs`)**: return an unsupported error.
  Each socket keeps all visible owners, and `ProbeReport` exposes the number of
  malformed rows. Display classification uses the lowest-PID owner and checks
  project paths (resolving linked Git worktrees to their main repository name)
  before executable names, with a process-name fallback when the executable is
  unavailable. `service.rs` passively identifies service categories, web UIs,
  service units (Linux cgroups), and service-directory manifest/config files
  without active network probing or reading `.env` or command-line arguments.
  `container.rs` adds passive read-only Docker/Podman container attribution when
  a container proxy or unowned root listener is observed.
- **`crates/troll`** is the binary. Its clap command tree resolves configuration
  and runs registry operations through the core. Doctor checks configuration,
  filesystem capabilities and live drift without creating a missing registry
  home. It joins live listeners from the probe to registry entries (classifying
  `troll serve`'s own verified listener as `ours`) and renders styled human
  terminal output, plain raw text for pipes/AI/CI, or versioned JSON output.
  House help and tables use the platform colour policy (`style.rs`); the short
  and full agent guides are embedded at compile time. The
  [JSON guide](docs/guides/json-output.md) describes the fields and exit codes.
  `troll with` leases a port or stack, optionally renews it with a bounded
  `--heartbeat` capped at `lease_max`, starts a child with inherited standard
  streams, and attempts to release its lease after the child exits.
  `troll mcp` uses rmcp over standard input and output. Its eleven tools call
  the same registry and inspection builders as the command line on Tokio's
  blocking pool. The HTTP API validates any supplied lease identity; MCP
  requires one for single-lease renewals and releases.
  [MCP JSON reference](docs/guides/json-output.md#mcp)

## First-run setup

`crates/troll/src/wizard` drives init through a `Prompter` trait. The vendored
[setup wizard renderer](crates/troll/vendor/setup-wizard/PROVENANCE.md)
formats cards. Troll owns input, validation and colour selection, and sends
interactive prompts to standard error so standard output can carry JSON.
Preview reads the registry and live TCP tables. Only an existing registry
home can acquire a coordination file during preview. Once the user confirms,
init locks its configuration directory, rechecks the ranges and the chosen
port, and makes the permanent claim through the normal locked registry update.
It publishes mode 0600 configuration after the claim. A retry can reuse a
matching claim if publication was interrupted.

`crates/troll/src/platform/` splits OS-specific path resolution, store opening
(`Store::without_dir_sync` on Windows where directory `FlushFileBuffers` is
unsupported for non-admins), private file/directory creation, directory locking,
service logging, and graceful shutdown into `unix.rs`, `linux.rs`, `macos.rs`,
`windows.rs`, and `unsupported.rs`, keeping `crates/troll/src/platform.rs` as
the thin facade holding ADR 0004's sole signal-forwarding function.

`crates/troll/src/setup/` renders and installs a per-OS user background service:
a systemd user unit on Linux (`systemd.rs`), a `launchd` user agent plist
(`~/Library/LaunchAgents/io.troll.serve.plist`) on macOS (`launchd.rs`), and a
Task Scheduler XML definition (`troll-serve-task.xml` registered via `schtasks`)
on Windows (`scheduled_task.rs`). Configuration and service-definition writes
publish atomically, and activation runners are injected in tests.

## HTTP service

`crates/troll/src/serve` runs the Axum HTTP/1.1 API on IPv4 loopback. Its
middleware checks the exact `Host` on every request, requires a matching
HTTP `Origin` and token for mutations, checks the media type for routes with
bodies, and logs the method, path, status and duration. External HTTP access
under `/api/v1/` has an independent disabled/read-only/read-write policy.
The console uses `/dashboard/api/v1/` with a separate dashboard token on
every request, including reads; a supplied Origin must match on reads too.
Disabling external HTTP or MCP access leaves the dashboard available. Tokens
are published atomically in the private state directory. The service emits
no cross-origin resource sharing headers.

Handlers use the CLI's result builders and JSON types. They share one
configuration, store and probe, and dispatch registry and probe work to
Tokio's blocking pool. Lease deletion only searches leases. Single-lease and
stack deletions accept optional tags in `If-Match`. The locked update
compares the lease tag or the tag of all current group members and refuses a
mismatch with `412 Stale`. The background sweep uses the same builder,
removes only reclaimable leases and leaves all processes running. It waits
one configured interval before its first run.
On SIGINT or SIGTERM the service stops accepting connections and allows up to
ten seconds for active requests and any sweep in progress to finish.

## Web page

`troll serve` embeds the page and assets from `crates/troll/web` at compile
time, including the detailed console (`index.html`, `style.css`, `app.js`,
`actions.js`), workspace, service manager, API documentation and bundled schema
(`crates/troll/src/serve/web.rs`). The page and assets pass through the same
`Host` check as the API. The HTML response carries the current session token
in a meta tag, injects the bound port and `CARGO_PKG_VERSION`, and uses
`Cache-Control: no-store`. A Content Security Policy restricts scripts, styles
and API requests to the same origin, permits local and data images, and
disallows framing, form submission and a base URL. The page has no inline
script, style attribute or event attribute, and builds its icons as SVG
elements from fixed geometry.

One route, `/`, serves the application dashboard. The query `?screen=console`
selects the detailed registry, `?screen=apps` selects **Apps and local ports**,
and `?screen=history` selects **History (30d)**. A fragment names an entry or
group to focus. The detailed console's classic scripts share one top-level
scope: `app.js` holds reads and rendering; `actions.js` holds dialogs and
writes. Workspace scripts provide the application landing page and its
navigation, access settings, service manager and API documentation.

The detailed console refreshes every five seconds while visible and unpaused.
Each refresh requests `/dashboard/api/v1/snapshot` and
`/dashboard/api/v1/parking`. The snapshot supplies ports, drift, apps and zones
from one registry load and one listener scan. A failed refresh retains the
last successful snapshot, marked stale. The two detailed registry screens
share that snapshot and switch without a request. History is fetched lazily
from `/dashboard/api/v1/history` and refreshed while its screen is active.
Its independent failure banner distinguishes unavailable history from stale
history and disables Restore until a successful read. Restore rereads history
before submission and requires review if the saved membership changed.
All registry and process text is rendered as text or attribute values.

An entry is one node whatever the layout: **Cards** and **List** differ by a
class on the container. The detailed console stores allowlisted theme and layout names in two
`localStorage` keys. The application dashboard has its own display and
refresh preferences; these preferences contain no registry entries. [ADR 0015](docs/adr/0015-console-display-preferences.md)

The console calls the dashboard namespace for registry writes; the paths
below describe the equivalent external API. It claims ports and
edits claims (`POST /api/v1/claims` and `PATCH /api/v1/claims/{port}`), reserves apps and adds
components (`POST /api/v1/apps` and `/api/v1/apps/{app}/components`), takes
leases and stacks, edits one lease, renews a lease or a stack
(`POST /api/v1/leases/{port}/renew`, `/api/v1/lease-groups/{group}/renew`),
adds, edits, disables, enables and removes red zones, and previews and runs a sweep (`POST /api/v1/sweep`). It
releases claims, components, apps, leases and stacks with `DELETE`.

A claim release, a component removal, an app release, a single-lease release
and a zone's enable, disable or removal send the reviewed entry, app or zone
tag in `If-Match`; a single-lease release also sends the lease's creation
timestamp. A stack release sends the reviewed `group_tag` from the ports
response in `If-Match`, and Troll checks the holder on every group member. An
edit sends the tag it read in `If-Match` and only the fields that differ from
it. A single-lease renew sends the reviewed creation timestamp and no tag. A
stack renew sends no tag. The browser sweep sends the reviewed
port, bind and creation timestamp for each lease and removes only matches that
remain reclaimable. Before a confirmation is sent, the page reads the registry
again and, if the reviewed details changed, asks for a new review. Releasing
or sweeping entries leaves processes running. Mutations use the session token
header and a matching origin. [Service reference](docs/guides/json-output.md#service)

Removal history retains released or swept allocations for 30 days. Restore
checks registry conflicts and enabled zones by protocol under the lock.
Permanent claims may restore over live listeners. Lease restore additionally
requires readable OS allocation ranges, a complete listener scan and no live
listener on each restored protocol and port, and respects protocol-specific
OS exclusions. A lease gets a new start time, its original duration capped
at the current maximum (or the default for an invalid original duration),
and no old holder PID. A refusal preserves the recovery entry.

TCP and UDP entries can share a port number. Console identities, action
labels and confirmation scopes distinguish them by protocol and bind.
Only TCP entries can offer web links. Group Open actions deduplicate links
and report how many tab openings were requested; popup blocking prevents
them from proving which tabs opened.

## Invariants

1. **The registry file under a lock is the source of truth.** The command line
   and the MCP server call the core directly. Stopping the HTTP service takes
   down the HTTP API, the web page and the automatic sweep.
2. **Registry changes use a lock and a synced temporary file.** The first
   write publishes by hard link and creates no backup. Later changes write the
   previous registry to the backup and rename the new registry into place; see
   `link(2)` and `rename(2)`.
3. **troll never stops, kills or signals a process.** An expired lease whose
   port still listens is shown as overdue, never reclaimed. **One strict
   exception ([ADR 0004](docs/adr/0004-one-signal-exception-for-troll-with.md)):**
   `platform::forward_stop_signal_to_own_child` can pass a received SIGINT,
   SIGTERM or SIGHUP unchanged to the unreaped child held by `troll with`.
   With foreground terminal delivery, only SIGTERM is forwarded
   ([ADR 0006](docs/adr/0006-signal-forwarding-and-the-terminal.md)).
   This function is the sole signal sender. troll waits for the child
   without escalating.
4. **Nothing platform-specific in the core.** It goes behind a trait in
   `troll-probe` or a `platform` module in the binary.
5. **The service binds 127.0.0.1.** Every request is checked against a `Host`
   allowlist; every mutating request carries a token and a matching HTTP origin.

## Version

The root `VERSION` file is the single source of truth. The workspace version
in `Cargo.toml` must equal it; `crates/troll/tests/version.rs` enforces that.
