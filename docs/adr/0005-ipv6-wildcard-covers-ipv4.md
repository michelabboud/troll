# 0005 — The IPv6 wildcard covers IPv4

## Context

On Linux with the default `bindv6only = 0`, a listener bound to `::`
can accept both IPv6 and IPv4 connections. A per-family rule could
approve two allocations on the same port that cannot both listen.

## Decision

Compare addresses in canonical form, so an IPv4-mapped IPv6 address is
compared as IPv4. On the same port, equal addresses overlap, a wildcard
overlaps every address in its family, and `::` overlaps every address in
both families. Apply the same rule to permanent claims and leases. Keep
the originally supplied addresses in the registry.

## Alternatives rejected

- **Per-family wildcards only.** The old rule misses a real collision on
  default Linux.
- **Read `bindv6only` at runtime.** This would put platform behaviour in
  the core and make registry validity depend on the host's setting.

## Consequences

The same registry validates consistently across hosts. The rule also
reserves the IPv4 port when a host or application configures its `::`
listener to accept only IPv6.

## Status

accepted 2026-11-29 (coordinator ruling on review finding I1)
