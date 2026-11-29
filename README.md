# troll

**The port manager that guards the bridge: nothing crosses without paying the toll.**

`troll` owns one machine's port registry. It gives out permanent ports and
expiring leases, shows what is listening and who owns it, and takes back what
is dead. It is one Rust binary with four surfaces over one core: a command
line, an MCP server for coding agents, a local HTTP API and a web page.

> **Status: version 0.0.1, repository skeleton.** Nothing below works yet
> except `troll --version`. The plan is `docs/plans/2026-11-29-troll-plan.md`.

## Why

On the machine this was born on, the hand-kept registry held 1,232 claim
files. 2,511 ports were claimed and 24 of them were listening, while 29 ports
were listening with no claim at all. A registry nobody can trust answers
nothing. The cause was simple: every test run wrote a claim and none removed
it.

## The three tiers

| Tier | For | Lifetime |
|---|---|---|
| **Permanent** | A long-lived app, or a shared backend service such as a database | Until released |
| **Leased** | Work that must know its port before it starts: a preview link, a callback address | Expires (24 hours by default), then swept |
| **Ephemeral** | Tests and throwaway servers | Bind port 0 and register nothing |

## Platforms

Linux first. macOS and Windows follow, each as its own release.

## Build and check

```
just ci      # format check, clippy with warnings denied, tests
```

Requires Rust 1.98.1 (pinned in `rust-toolchain.toml`) and `just`.

## Documents

- `docs/plans/2026-11-29-troll-plan.md`: the design and the task list.
- `ARCHITECTURE.md`: the shape of the code.
- `docs/adr/`: decisions and the alternatives rejected.
- `SECURITY.md`: how to report a vulnerability.

## Licence

MIT. Copyright (c) 2026 Michel Abboud. See `LICENSE`.
