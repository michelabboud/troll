# 0009 — Suggest 7201 for the local service port

## Context

Troll needs a convenient starting point when init suggests its service port.
The previous suggestion, 8123, is also the default for common local tools such
as Home Assistant, making collisions more likely. The number 7201 reads like
"TROL". IANA assigns 7201/tcp to DLIP; this decision is a loopback-only local
preference, not a claim on that assignment.

## Decision

On a fresh registry, init starts searching at 7201 for an unclaimed, silent
port outside the lease and ephemeral ranges. It continues searching when that
port is unavailable. Explicit `--port` and configured `service_port` values
continue to take precedence. Existing configurations keep their saved
`service_port`.

## Alternatives rejected

- **Require a fixed port.** A busy port must not stop init; the search needs
  to find an available alternative.
- **Keep 8123 as the suggestion.** Other common local tools use it by default,
  increasing the chance of a collision.

## Consequences

New installations suggest 7201 when it is free, while occupied or reserved
ports are skipped. Existing installations retain their saved service port.

## Status

Accepted 2026-11-30 (maintainer decision).
