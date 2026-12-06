# ADR 0020: UDP Protocol Support and Unconnected-Socket Filtering

- **Date:** 2026-12-06
- **Status:** Accepted
- **Context:** `troll` initially tracked TCP ports only (`registry.toml` schema 1–2). Services such as DNS (`53/udp`), QUIC/HTTP3 (`443/udp`), WireGuard (`51820/udp`), StatsD (`8125/udp`), and WebRTC/game servers bind UDP ports, sometimes on the same port number as a TCP service.

## Decision

1. **Separate TCP and UDP namespaces (`Protocol::Tcp | Protocol::Udp`):**
   - Permanent claims, leases, and history entries carry `protocol` (default `tcp`, omitted in TOML when `tcp`).
   - Allocation conflict checks, optimistic tags, and live-listener matching key on `(port, protocol, bind)` so a port number can be claimed independently on TCP and UDP.
   - `registry.toml` raises `SCHEMA_VERSION` from `2` to `3`. Schema 1 and 2 registries deserialize as `Protocol::Tcp` and upgrade to schema 3 on the next write (`.bak` preserves the previous file).
   - Red zones (`[[zone]]`) carry an optional `protocol` (`None` blocks both TCP and UDP by default).
   - OS excluded ranges (Windows `netsh`) track TCP and UDP exclusions separately.
2. **Unconnected-only UDP probing and ephemeral noise filtering:**
   - UDP has no `LISTEN` state. Every OS probe filters UDP sockets to bound, unconnected server sockets only:
     - **Linux:** `/proc/net/udp` & `/proc/net/udp6` rows with state `07` (`CLOSE`) and zero remote address/port.
     - **macOS:** `lsof -nP -iUDP -F pcuftn` rows without a `->` remote peer.
     - **Windows:** `netstat -ano -p UDP` / `UDPv6` rows with foreign address `*:*`.
   - Claimed or leased UDP ports always match live UDP sockets regardless of port number. Unregistered UDP sockets inside the OS ephemeral range are excluded from `list` and `drift` by default (opt-in via `--include-ephemeral-udp`) to prevent transient browser/DNS client sockets from drowning out real services.

## Consequences

- Existing TCP-only CLI, HTTP API, MCP, and `registry.toml` schema 1–2 callers continue working unchanged (`protocol` defaults to `tcp`).
- Zero `unsafe` code and zero new Cargo dependencies are introduced; `troll-core` remains 100% platform-free.
