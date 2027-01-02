<p align="center"><img src="docs/assets/readme/hero.webp" alt="A chibi troll at a PORTS toll booth asks for tickets as travellers queue with port-number flags" width="760"></p>

# troll

The port manager that guards the bridge: nothing crosses without paying the toll.

> **Status** — Cross-platform Rust binary supporting **Linux (`x86_64` & `arm64`), macOS (`arm64` & `x86_64`), and Windows (`x86_64`)**: manages **TCP and UDP** claims, leases, named `[pools]`, apps, declarative `troll.toml` (`sync`), atomic `env --write`, red zones,
> and 30-day removal `history` (with atomic restore), inspects drift and diagnoses ports (`explain`) with passive read-only Docker/Podman container attribution,
> and provides `doctor`, `serve`, `mcp` and `--llm-guide`.
> `troll serve` serves the local HTTP API and application dashboard, with Swagger UI at `/docs`.
> `troll mcp` serves the Model Context Protocol over standard input and output.
> `troll init` configures the registry and `troll setup service` writes a user service definition
> (systemd user unit on Linux, `launchd` LaunchAgent on macOS, Task Scheduler XML on Windows).
> `troll import-legacy <dir>` previews legacy claims and `--apply` imports the permanent candidates in one update.
> See the [current work](PLAN.md) and the original [plan](docs/plans/2026-11-29-troll-plan.md), [cross-platform plan](docs/plans/2026-12-06-cross-platform-plan.md), and [v0.4.0 UDP plan](docs/plans/2026-12-06-udp-and-v04-plan.md).
>
> Prefer pictures? Take the [illustrated tour](https://claude.ai/artifact/Y1Q8J5EuoXw7HBa9dDd79y) of the troll's bridge.

## Chapter 1 · The messy ledger

*In which the bridge gets rather crowded.*

On a machine full of development servers and coding agents, handwritten port claims can outlive the work that needed them. Troll peers at an illustrative ledger, eyes sparkling with concern:

| Claim files | Ports claimed | Claimed ports listening | Listening without a claim |
| ---: | ---: | ---: | ---: |
| ~1,000 | ~2,000 | a couple of dozen | a few dozen |

Those proportions are the point, and they are what prompted this program: claims
outnumbering listeners by two orders of magnitude, and listeners nobody claimed
at all.

`troll` is one Rust binary for managing ports on one machine. Claim long-lived ports, lease expiring ones, and see what's listening and who owns it.

## Chapter 2 · Three kinds of travellers

*In which every cart gets the right ticket.*

<table>
  <tr>
    <td align="center"><img src="docs/assets/readme/permanent.webp" alt="Troll plants a port 8123 flag on a castle tower beneath a permanent banner" width="220"></td>
    <td align="center"><img src="docs/assets/readme/lease.webp" alt="Troll hands a fox a golden ticket for a 24-hour lease on port 20017" width="220"></td>
    <td align="center"><img src="docs/assets/readme/ephemeral.webp" alt="Troll waves a robot cart with a port zero flag through the gate" width="220"></td>
  </tr>
  <tr>
    <td><strong>Permanent</strong><br>For a long-lived app or shared service; stays until released.</td>
    <td><strong>Leased</strong><br>For a port needed before startup. The default duration is 24 hours, the default maximum is 7 days, and the default range is 20000–24999.</td>
    <td><strong>Ephemeral</strong><br>Bind port 0; the operating system picks an available port. Nothing is registered.</td>
  </tr>
</table>

```mermaid
flowchart TD
    Start["Need a port"] --> Long{"Long-lived app or shared service?"}
    Long -- "Yes" --> Permanent["Permanent claim"]
    Long -- "No" --> Known{"Must know the port before startup?"}
    Known -- "Yes" --> Lease["Lease"]
    Known -- "No" --> Ephemeral["Bind port 0"]
```

> A shared service, such as a database or cache, is claimed once with the projects that use it. Any local user of the account can release the claim. To release a service you manage, confirm its claim and dependents with `troll check PORT --json`, then pass its tag with `--if-tag`. A service listing dependents also requires `--force-shared`. Processes on the port keep running.

## Chapter 3 · The troll's spellbook

*In which a ticket earns a most satisfying stamp.*

Install and configure troll with the [quick start](#quick-start) first.
Check the example port and the zone list. Use a port with no claim, lease or
live listener, outside every enabled zone, the configured lease range and the
operating system's ephemeral range. See the [fixed-port check](RUNBOOK.md#check-a-fixed-port).
If any check rules out 8123, choose another port, repeat the checks and set
`CLAIM_PORT` to that number.

```sh
CLAIM_PORT=8123
troll check "$CLAIM_PORT"
troll zone list
```

Continue once the permanent claim succeeds. Set `LEASE_PORT` and `LEASED_AT`
to the `port` and `leased_at` values from your own lease reply.

```sh
troll claim "$CLAIM_PORT" --project demo --service web
troll lease --project demo --purpose preview --json
```

Releasing that lease leaves any process on its port running. The sweep
example previews which leases are reclaimable and leaves them registered.
The `with` example attempts to release only the lease it acquires when its
child exits.

```sh
troll with --project demo -- sh -c 'printf "Leased port %s\n" "$PORT"'
troll check "$LEASE_PORT"
troll explain "$CLAIM_PORT"
troll list
troll renew "$LEASE_PORT" --leased-at "$LEASED_AT"
troll release "$LEASE_PORT" --leased-at "$LEASED_AT"
troll history list
troll sweep --dry-run
troll doctor
troll --llm-guide
```

To release the permanent claim from this example, run `troll check "$CLAIM_PORT"`.
Confirm that it is the permanent `demo` claim for `web` that you created and
set `TAG` to its current tag. Run `troll release "$CLAIM_PORT" --if-tag "$TAG"`.
The guard checks that the saved contents still match their tag. An identical
recreation can have the same tag. Any process on the port keeps running.

Subcommands accept `--json` for scripts and agents. Add `--full` to
`troll --llm-guide` to print the complete manual.

Run `troll init` to configure a lease range and claim the dashboard's service
port. On a fresh registry the search starts at 7201. Init checks allocations
and live listeners, and excludes enabled red zones, the configured lease
range and the operating system's known ephemeral range for both suggested and
manually entered service ports.

On an installation that is already configured, interactive init can replace
`config.toml` and can write or upgrade the background service definition
(systemd user unit on Linux, `launchd` user agent plist on macOS, or Task
Scheduler XML on Windows), so establish both targets first. The [runbook's init notes](RUNBOOK.md#start-and-stop) say
how a replacement is published and why a running service keeps the settings it
started with. The
[startup preflight](RUNBOOK.md#startup-preflight) resolves which
`config.toml` init will read and write, and the
[unit file review](docs/guides/json-output.md#setup-service) resolves the unit
entry, including symlinked parents.

**Interactive init decides nothing until the end.** It asks a series of
questions — the registry home, the lease range, the service port, and
conditionally an app range, a well-known-ports zone, whether to write a
background service definition, whether to enable it, and whether to replace an existing
`config.toml` — and every answer is only a plan until the final
**Summary — apply these settings?** confirmation. Declining the summary
abandons all of it: no configuration is written, no claim is made and no unit
is installed. The one thing an earlier step can leave behind is
`registry.lock`, which reading an existing registry creates.

Three of those questions decide what happens to your files, and they are worth
separating:

- **Background service — write a user service definition for troll serve?**
  (systemd unit on Linux, `launchd` plist on macOS, Task Scheduler XML on
  Windows). This is the question that governs the service file. No here means
  no file is written or upgraded.
- **Enable the service now**, asked only after a yes to the unit. It governs
  enablement and startup, not the file, so **answering no here does not spare
  the unit file.**
- **Replace existing `config.toml`**, shown with a line-by-line preview and
  asked only when the lease range, the service port or an explicit app range
  changes. No here abandons the run.

So a yes to the unit, a no to activation and a yes to the summary leaves the
unit **written, upgraded, or kept unchanged** — unchanged when the installed
unit already matches what troll generates now — and init reports which.

Use `troll init --yes` to initialise a fresh installation with defaults. If a
configuration file already exists, `--yes` keeps it byte for byte and makes no
service-port claim. If that file lacks `service_port`, see the
[runbook remedies](RUNBOOK.md#failure-modes).

Decline activation in the wizard and follow the [startup preflight](RUNBOOK.md#startup-preflight)
before starting the console. The automatic sweep evaluates the whole registry
the process actually opens, removing reclaimable leases and keeping permanent
claims and leases that are active, overdue or of unknown state.

On a shared workstation, use `troll serve --private` to require a login
for the console and API. Read the [private access guide](SECURITY.md#private-loopback-access)
before starting it. The default assumes a single user.

Before registering `troll mcp`, check the client account, configuration scope
and any existing server named `troll`. Confirm which executable, configuration
and registry the client will use. Follow the [MCP registration guide](docs/llm-guide-full.md#mcp)
to add just that entry. Keep other servers and running services in place.

## Chapter 4 · A lease's little life

*In which an expired ticket does not mean an empty cart.*

```mermaid
stateDiagram-v2
    active --> overdue: Expired and still listening
    active --> reclaimable: Expired and silent
    active --> reclaimable: Holder process dead and port silent
    overdue --> reclaimable: Port goes silent
    reclaimable --> swept: Sweep
```

`troll` never stops or kills a process to reclaim a port. With ordinary terminal input the `troll with` child receives Ctrl-C once, from the terminal or from troll, whose one strict exception lets it pass received stop signals unchanged to its own child without escalating.

## Chapter 5 · Four doors, one troll

*In which all roads lead to the same ledger.*

Model Context Protocol (MCP) is how coding agents such as Claude Code and Codex call tools.

```mermaid
flowchart LR
    CLI["Command line"] --> Core["troll-core"]
    MCP["MCP server"] --> Core
    API["HTTP API"] --> Core
    Web["Web page"] --> API
    Core --> Registry["registry.toml under a lock"]
    Core --> Probe["troll-probe"]
    Probe --> Sockets["Operating system listening sockets"]
```

| Door | Who uses it | What it does |
| --- | --- | --- |
| Command line | People and scripts | Claim, lease, check and release ports. |
| MCP server | Coding agents | Call port-management tools. |
| HTTP API | Local programs | Read the registry and make the same changes as the console. |
| Web page | People in a browser | Claim, edit and release permanent ports and apps, manage leases and stacks, set red zones and run a sweep. |

The file under a lock is the source of truth. The command line and MCP server work independently of the HTTP service.

### The web console

Open the local address printed by `troll serve`. **Applications** groups each
project's ports in one card or expandable list. Claim or lease ports, inspect
listeners, check a local web interface, and [park or reactivate](docs/guides/parking.md)
a whole application. The first park upgrades the registry to schema 4.
Upgrade all clients sharing the registry before using it.

Set API and MCP permissions independently, open Swagger UI at `/docs`, or
review [service installation](docs/guides/service-management.md). The
[console guide](docs/guides/console.md) covers both the new dashboard and
the detailed registry at `/?screen=console`.

![Applications dashboard with grouped ports, leases and listener status](docs/assets/console/applications.png)

## Chapter 6 · The troll's oath

*In which the club is strictly decorative.*

<p align="center"><img src="docs/assets/readme/oath.webp" alt="Troll hugs a locked registry book while his club rests beside it with a flower" width="260"></p>

These are troll's promises:

- **Never swing the club.** Troll never kills, stops or signals arbitrary processes. A sweep removes only a reclaimable lease from the registry; it never signals the listener. The documented exception is `troll with`, which forwards a stop signal it received unchanged to its own child, without escalation.
- **Never lose the ledger.** Registry changes use a lock and a synced temporary file. Troll publishes the first registry by hard link without creating a backup; for later changes, it writes the previous registry to the backup and renames the new registry into place. See `link(2)` and `rename(2)`.
  Troll is tested at 1,000 registry entries with a timed load and a timed locked update that adds a lease ([scale.rs](crates/troll-core/tests/scale.rs)).
- **Open the door only at home.** The service binds to `127.0.0.1`, checks every request's `Host` against an allowlist to guard against DNS rebinding, and requires a token for every change.
- **Keep secrets.** Process arguments are never shown.

## Chapter 7 · The road ahead

*In which our little guardian packs for three journeys.*

| Version | Destination |
| --- | --- |
| 0.0.x | Early development. |
| 0.1.0 | Initial Linux release (`v0.1.0`). |
| 0.2.x | Console redesign, styled human/plain CLI, 30-day history & restore, passive service/file inspection, named pools, `troll explain`, `/api/v1/snapshot`, console version badge, case-preserving red zone labels, and cross-platform refactor & QA. |
| 0.3.x | Cross-platform release supporting Linux, macOS (arm64 + x86_64), and Windows (x86_64) with zero-`unsafe` OS probes, `launchd` and Task Scheduler service installers, Windows `netsh` excluded port range enforcement, live 3-OS CI QA, crates.io publication (`troll`, `troll-core`, `troll-probe`), and 4-target prebuilt GitHub Release binaries. |
| 0.4.0 | Full **TCP + UDP** port management (Schema 3) across Linux, macOS, and Windows and all four surfaces (CLI, HTTP API, MCP, Web Console), passive read-only Docker/Podman container attribution, declarative `troll.toml` (`troll sync`) & atomic `troll env --write`, Linux ARM64 (`aarch64-linux`) release builds, automated release package manifests & crates.io publishing, and local Markdown link/anchor verification. |
| 0.5.0 | Application dashboard, background service setup, upgrades and recovery history. |
| 0.6.0 | More reliable platform scans, lease restoration, manifest sync and installer checks. Narrow layouts, labelled likely links and retryable History reads. |
| 0.7.0 | Reviewed stack renewal, filtered snapshots, strict History restore requests and localized Windows port ranges. |
| 0.8.0 | Reviewed lease and stack releases, address-specific changes and clearer app release and sweep confirmations. |

## Upgrade Troll

Starting with 0.4.3, run `troll upgrade --check` to check the latest stable
GitHub release. Run `troll upgrade` to confirm an upgrade or use
`troll upgrade --yes` for automation. Older versions need one update through
the original installer or package manager first.

Troll backs up the executable and local settings before switching versions.
It restarts a verified running service and checks the dashboard version and
health. See the [upgrade guide](docs/llm-guide-full.md#upgrade) for recovery
and package manager details.

## Quick start

Linux (`x86_64` & `arm64`), macOS (`arm64` Apple Silicon & `x86_64` Intel), and Windows (`x86_64`) are supported.

### Shell installer (Linux & macOS)

Downloads the release archive and verifies its SHA-256 checksum against `SHA256SUMS.txt` before installing to `~/.local/bin/troll` (override with `TROLL_INSTALL_DIR` or `TROLL_VERSION`):

```sh
curl -fsSL https://raw.githubusercontent.com/michelabboud/troll/main/scripts/install.sh | sh
```

### PowerShell installer (Windows)

Downloads `x86_64-windows.zip`, verifies its SHA-256 checksum, installs to `%LOCALAPPDATA%\Programs\troll\troll.exe`, and adds it to your user `PATH`:

```powershell
irm https://raw.githubusercontent.com/michelabboud/troll/main/scripts/install.ps1 | iex
```

### Homebrew (macOS & Linux)

```sh
brew tap michelabboud/troll https://github.com/michelabboud/troll
brew install michelabboud/troll/troll
```

### Install from crates.io (Linux, macOS, Windows)

```sh
cargo install troll --locked
```

### Prebuilt binaries & Winget manifests

Download the archive for your platform directly from [GitHub Releases](https://github.com/michelabboud/troll/releases/latest)
(`x86_64-linux`, `aarch64-linux`, `aarch64-macos`, `x86_64-macos`, or `x86_64-windows` + `SHA256SUMS.txt`),
verify its checksum, extract `troll` (`troll.exe` on Windows), and place it on
your `PATH`. WinGet 1.6 manifests live in [`packaging/winget/`](packaging/winget/README.md) (`winget install --manifest packaging/winget`).

> **macOS note:** `scripts/install.sh` and Homebrew clear macOS quarantine
> automatically. If you download a `.tar.gz` manually in a browser, clear it
> with `xattr -d com.apple.quarantine ./troll`.

### Build from checkout with Cargo

Install your platform's C build tools
(on Linux: `cc`/linker/libc dev files; on macOS: Xcode Command Line Tools; on
Windows: Visual Studio C++ Build Tools or MinGW). Install [rustup](https://rustup.rs/)
and put Cargo's bin directory (`~/.cargo/bin` or `%USERPROFILE%\.cargo\bin`) on
your `PATH`. From the root of a fresh checkout, rustup selects the pinned
Rust 1.98.1 toolchain.
`--locked` uses the versions in `Cargo.lock`. Cargo needs network access to
fetch the registry index and crates unless its cache already contains the
required index entries and locked crates.

Install the binary. If Cargo's install destination already contains `troll`,
verify that it is the binary you intend to update and preserve the old file if
you need it. This command installs the executable.

```sh
cargo install --path crates/troll --locked
```

On a fresh installation, run `troll init`. If you already configured troll,
use that configuration for the lease example below.

Confirm that the wizard shows the configuration, registry and state paths you
intend to use. Review the proposed ranges, service port and well-known ports
zone before applying the summary. Decline the optional background service in this
walkthrough. On a fresh installation, init looks for an unclaimed, silent
service port starting at 7201. Its suggestions and manual choices exclude
enabled zones, the configured lease range and the operating system's known
ephemeral range.
Now take a lease.

```sh
troll lease --project myapp --purpose preview --json
```

The reply contains the assigned `port` and `leased_at` at the top level.
Use that port in your application. Record both values from your own reply;
when finished, substitute them in the command below:

```sh
troll release <port> --leased-at <leased_at>
```

Replace the angle-bracketed placeholders with the actual values, without the
brackets. Releasing the lease removes its registry entry; the process using
the port keeps running. See the [command-line guide](docs/guides/command-line.md)
for claims, renewals and more. Listener probing and `troll setup service` are
supported on Linux (`/proc` + systemd), macOS (`lsof`/`sysctl`/`ps` + `launchd`),
and Windows (`netstat`/`netsh`/PowerShell CIM + Task Scheduler).

## Build from source

Rust 1.98.1 is pinned in `rust-toolchain.toml`; you also need `just`.

```sh
just ci
```

The workspace publishes three crates from this repository on crates.io:

- **[`troll`](https://crates.io/crates/troll)** ([`crates/troll/README.md`](crates/troll/README.md)) — the binary (CLI, `troll serve`, `troll mcp`, `troll init`, OS service installers).
- **[`troll-core`](https://crates.io/crates/troll-core)** ([`crates/troll-core/README.md`](crates/troll-core/README.md)) — platform-free registry model, locked store, allocations, 30-day history, drift, and sweep library.
- **[`troll-probe`](https://crates.io/crates/troll-probe)** ([`crates/troll-probe/README.md`](crates/troll-probe/README.md)) — zero-`unsafe` Linux, macOS, and Windows listener, port-range, and process-classification library.

## Documents

- [Corrections to early plans and handoffs](docs/guides/historical-corrections.md)
  explain role grouping, sample owners, integration, build cleanup and service review.
- [Illustrated tour](https://claude.ai/artifact/Y1Q8J5EuoXw7HBa9dDd79y): an interactive explainer of claims, leases and the bridge.
- [Plan](docs/plans/2026-11-29-troll-plan.md): the design and task list.
- [Feature ideas](docs/ideas/port-management-improvements.md): exploratory follow-up ideas for diagnosis, leases and local history.
- [Architecture](ARCHITECTURE.md): the shape of the code.
- [Runbook](RUNBOOK.md): service operation, recovery and teardown.
- [Command-line guide](docs/guides/command-line.md): everyday port management.
- [JSON and API reference](docs/guides/json-output.md): machine output, HTTP and MCP.
- [Console guide](docs/guides/console.md) for managing the registry from your browser.
- [Decision records](docs/adr/): decisions and alternatives considered.
- [Security](SECURITY.md): how to report a vulnerability.
- [Contributing](CONTRIBUTING.md): development and contribution guidance.

## Licence

MIT. Copyright (c) 2026 Michel Abboud. See [LICENSE](LICENSE).

## Agents

For standalone CLI and desktop skills, run `troll skills list` for detected clients or `troll skills list --all` for the full catalog. Then run `troll skills status`, `troll skills install` or `troll skills upgrade`. See the [skills guide](docs/guides/skills.md).

Before running `troll setup claude` or `troll setup codex`, review the
[five package destinations](docs/guides/json-output.md#setup-claude-and-setup-codex).
Setup writes the marketplace files locally. The two printed host commands
separately register the marketplace and install the plugin. Verify the staged
files, host, account, scope and existing registrations before either step. Troll's CLI setup leaves its registry and running service
in place. The bundled skill teaches agents when to use claims, leases and port 0.
