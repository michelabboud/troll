<p align="center"><img src="../assets/troll-hero.png" alt="A friendly troll with a big wooden club guarding a stone bridge marked PORTS in front of a small castle" width="720"></p>

# troll

> **Archived snapshot, 2026-11-29.** This is kept as a record of what the
> README said, not as guidance. Its examples are superseded by the current
> [README](../../README.md) and the [command-line guide](../guides/command-line.md);
> two of them — a server bound to every interface, and a port released without
> establishing which entry is there — were corrected after the batch F review on
> 2026-12-05, and the figures in the opening paragraph were made illustrative
> the same day rather than describing a real machine. Follow the current
> documents, not this page.

The port manager that guards the bridge: nothing crosses without paying the toll.

> **Status: early development.** Nothing works yet beyond `troll --version`. See the [plan](../plans/2026-11-29-troll-plan.md).

## The problem

On a machine shared by coding agents and development servers, everyone needs ports. Claims get written by hand, but nobody remembers to release them. The list grows stale, and port collisions follow. In illustrative figures: around a thousand claim files listing roughly twice as many ports, only a couple of dozen of which are listening; a few dozen further ports listening without a claim.

## How troll fixes it

troll is planned as one Rust binary that manages ports on one machine using three tiers:

| Tier | When to use it | Lifetime |
| --- | --- | --- |
| Permanent | A long-lived app or shared service | Until released |
| Leased | Work that must know its port before it starts | Expires, then can be swept when safe |
| Ephemeral | Tests and throwaway servers | Bind port 0; register nothing |

Binding port 0 asks the operating system to choose an available port.

```mermaid
flowchart TD
    Start["Process needs a port"] --> Long{"Long-lived app or shared service?"}
    Long -- Yes --> Permanent["Permanent claim"]
    Long -- No --> Known{"Must know the port before it starts?"}
    Known -- Yes --> Lease["Lease"]
    Known -- No --> Ephemeral["Bind port 0"]
```

A shared backend service, such as a database or cache, is claimed once with the projects that use it. Only its owner releases it.

## A quick look

These commands are planned; they do not work yet.

```sh
troll lease --project demo --purpose preview  # Reserve a port that expires
troll with -- sh -c 'python3 -m http.server "$PORT"'  # Run with a leased port
troll check 20017                             # Check a port
troll list                                    # List ports and their owners
troll release 20017                           # Release a claim or lease
troll sweep                                   # Remove reclaimable leases
```

## Leases never kill anything

```mermaid
stateDiagram-v2
    active --> overdue: Expired and still listening
    active --> reclaimable: Expired and silent
    active --> reclaimable: Holder dead and port silent
    overdue --> reclaimable: Port goes silent
    reclaimable --> swept: Sweep
```

troll will never stop or kill a process. An overdue lease is shown, never reclaimed while its port is still listening. The one exception is strict: when you press Ctrl-C on `troll with`, troll passes that stop signal on to the command it started, so no orphan keeps holding the port.

## Four ways in, one core

Model Context Protocol (MCP) lets applications provide tools to coding agents.

```mermaid
flowchart LR
    CLI["Command line"] --> Core["troll-core"]
    MCP["MCP server"] --> Core
    API["HTTP API"] --> Core
    Web["Web page"] --> API
    Core --> Registry["registry.toml under a file lock"]
    Core --> Probe["troll-probe"]
    Probe --> Sockets["Operating system listening sockets"]
```

- **Command line:** claim, lease, check and release ports from a terminal.
- **MCP server:** lets coding agents such as Claude Code and Codex use troll.
- **HTTP API:** gives local programs access to port information and lease actions.
- **Web page:** shows ports and lets you release a lease or run a sweep.

The registry file under a lock is the source of truth, so the command line and MCP server can still get ports when the HTTP service is down.

## Safe by default

The planned service will:

- Bind to `127.0.0.1` only, keeping it on the local machine.
- Check every request's `Host` against an allowlist to prevent DNS rebinding, a way a hostile web page can reach local services.
- Require a token for every request that changes data.
- Never show process arguments, which can carry secrets.

## Platforms

Linux comes first in 0.1.0, followed by macOS in 0.2.0 and Windows in 0.3.0.

## Build from source

Rust 1.98.1 is pinned in `rust-toolchain.toml`; you also need `just`.

```sh
just ci
```

## Documents

- [Plan](../plans/2026-11-29-troll-plan.md): the design and task list.
- [Architecture](../../ARCHITECTURE.md): the shape of the code.
- [Decision records](../adr/): decisions and alternatives considered.
- [Security](../../SECURITY.md): how to report a vulnerability.
- [Contributing](../../CONTRIBUTING.md): development and contribution guidance.

## Licence

MIT. Copyright (c) 2026 Michel Abboud. See [LICENSE](../../LICENSE).
