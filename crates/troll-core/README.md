# troll-core

Platform-free core library for [`troll`](https://crates.io/crates/troll): registry data model, file-locked atomic store, permanent claims, expiring leases, named pools, apps, red zones, 30-day removal history, drift comparison, and sweep engine.

> Looking for the CLI, web console, or MCP server? Install the binary crate instead:
>
> ```sh
> cargo install troll --locked
> ```

## What `troll-core` provides

- **Zero platform-specific code, zero networking, zero terminal I/O, zero `unsafe`:** every OS interaction (listener checks, process checks, clock) enters through traits (`ListenerCheck`, `ProcessCheck`, `Clock`).
- **Locked atomic store (`Store`):** coordinates writers with `registry.lock`, validates schema and invariants before writing, publishes the first registry via hard link, and rotates `registry.toml.bak` before atomic rename on updates (with `Store::without_dir_sync` for filesystems that do not support unprivileged directory fsync).
- **Port allocations & policy (`Policy`):**
  - Permanent TCP and UDP claims (`Protocol::Tcp` / `Protocol::Udp`, Schema 3, `Role::App` and shared `Role::Service` with dependents and optimistic content tags).
  - Expiring TCP and UDP leases, temporary lease groups/stacks, and named `[pools]`.
  - Multi-component app reservations (`reserve_app`, `reserve_app_proto`, `add_components`, `add_components_proto`, `remove_component`, `release_app`).
  - Red zones (protocol-agnostic or scoped to TCP/UDP) with case-preserving labels (`[A-Za-z0-9._-]`) and lowercase canonical keys.
  - Operating-system excluded TCP & UDP port ranges (`Policy::excluded_ranges`, `Policy::excluded_udp_ranges`, `Refused::OsExcluded`).
- **30-day removal history (`history.toml`):** records removed claims, components, apps, leases, and stacks under the same lock for atomic restoration.
- **Drift & sweep:** computes `listening_unclaimed`, `claimed_silent`, `leases_expiring`, and `zone_conflicts`, and sweeps only reclaimable leases without ever signalling processes.

## Workspace crates

- **[`troll`](https://crates.io/crates/troll)** — CLI, `troll serve` HTTP API + embedded web console, `troll mcp` stdio server, setup wizard, and OS service installers.
- **[`troll-core`](https://crates.io/crates/troll-core)** *(this crate)* — platform-free registry model, locked store, allocations, history, drift, and sweep logic.
- **[`troll-probe`](https://crates.io/crates/troll-probe)** — read-only OS listener, ephemeral/excluded range, process liveness, and owner-classification probe for Linux, macOS, and Windows.

## Documentation

- [GitHub repository](https://github.com/michelabboud/troll)
- [Architecture](https://github.com/michelabboud/troll/blob/main/ARCHITECTURE.md)
- [JSON, HTTP & MCP reference](https://github.com/michelabboud/troll/blob/main/docs/guides/json-output.md)

## Licence

MIT — see [LICENSE](https://github.com/michelabboud/troll/blob/main/LICENSE).
