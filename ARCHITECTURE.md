# Architecture

*This document describes the Linux implementation on `main`; platform status is noted where relevant.*

## One core, four surfaces

```
            command line      MCP server       HTTP API + web page
            (troll ...)       (troll mcp)      (troll serve)
                  \               |               /
                   +----------- troll-core ------+        troll-probe
                                  |                           |
                         registry.toml (locked)      the OS's listening sockets
```

- **`crates/troll-core`** implements the registry model, validation, claims,
  leases, the sweep, and platform-free drift comparisons. It allocates, renews, releases, and reclaims entries
  through the locked store, which validates `registry.toml` and saves changes
  using a hard link for the first write and a backup and rename for later changes.
  See `link(2)` and `rename(2)`. The core
  takes listener checks, process checks, and a clock through traits. It
  computes lease states on demand and sweeps only reclaimable leases.
- **`crates/troll-probe`** implements `ListenerProbe` on Linux by reading
  `/proc/net/tcp*` and matching socket inodes with visible process file
  descriptors. Each socket keeps all visible owners, and `ProbeReport`
  exposes the number of malformed table rows. The core's port check reads
  only the TCP tables, and its process check reads `/proc/<pid>/stat`.
  Display classification uses the lowest-PID owner and checks project paths
  before executable names, with a process-name fallback when the executable
  is unavailable. Probing on other platforms returns an unsupported error.
- **`crates/troll`** is the binary. Its clap command tree resolves configuration
  and runs registry operations through the core. Doctor checks configuration, filesystem capabilities and live drift without creating a missing registry home. It joins live listeners from
  the probe to registry entries and renders human or versioned JSON output.
  House help uses a platform colour policy; the short and full agent guides are
  embedded at compile time. The [JSON guide](docs/guides/json-output.md) describes
  the fields and exit codes. `troll with` leases a port, starts a child with
  inherited standard streams, and attempts to release its lease after the
  child exits.
  `troll mcp` uses rmcp over standard input and output. Its ten tools call
  the same registry and inspection builders as the command line on Tokio's
  blocking pool. The HTTP API validates any supplied lease identity; MCP requires one for
  single-lease renewals and releases.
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

`crates/troll/src/setup` renders and installs a Linux systemd user unit. The
installer shares the platform's private staging writer with state files.
Configuration and unit writes publish atomically. A first install refuses
to replace a file that appeared during the operation. The separate activation
confirmation in interactive init is the only path to the systemctl runner,
which is injected in tests.

## HTTP service

`crates/troll/src/serve` runs the Axum HTTP/1.1 API on IPv4 loopback. Its
middleware checks the exact `Host` on every request, requires a matching
HTTP `Origin` and startup token for mutations, checks the media type for routes with
bodies, and logs the method, path, status and duration. The token lives in a
private state directory, where startup publishes it using an atomic
replacement. The service emits no cross-origin resource sharing headers.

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

`troll serve` embeds the dashboard HTML, JavaScript and CSS from
`crates/troll/web` at compile time. The page and assets pass through the same
`Host` check as the API. The HTML response carries the current session token
in a meta tag and uses `Cache-Control: no-store`. A Content Security Policy
restricts scripts, styles and API requests to the same origin, permits local
and data images, and disallows framing, form submission and a base URL.

Every five seconds the browser requests an automatic refresh when refresh is not
paused and the page is visible. It also checks those conditions when visibility
changes and when refresh resumes. A refresh reads the ports, drift, apps and
zones endpoints and retains the last successful view on a fetch error. It renders
process names as text. The console can create and edit claims, apps, leases and
red zones, release entries, and preview and run a sweep of reclaimable leases.
A stack can be renewed or released as a group; an edit targets one lease member.
Claim, component, app and zone actions that release or disable send the reviewed
entry or app tag. Single-lease release sends the reviewed entry tag and
creation timestamp. Group release sends the reviewed group ID and
`group_tag` from the ports response. Troll checks the holder on every
group member. The browser sweep sends the reviewed port, bind and creation
timestamp for each lease and removes only matches that remain reclaimable.
Releasing or sweeping entries leaves processes running. Mutations use the
session token header and a matching origin. [Service reference](docs/guides/json-output.md#service)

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
