# 0011 — Store red zones in registry schema 2

## Context

The console needs a shared record of port ranges reserved by troll policy.
The registry also needs fields for web links, app components and temporary
lease groups.

## Decision

Store red zones as `[[zone]]` entries in `registry.toml`. Each zone has a
unique label, optional reason, one or more port numbers or inclusive
ranges, and an enabled flag. Use registry schema 2 for zones, permanent
`web` and `component` fields, and lease `component` and `group` fields.

Read a schema-1 registry without rewriting it. Reject schema-2 fields in a
file marked schema 1. On a successful update, write schema 2 and keep the
original bytes in the backup. The registry format and the JSON response
envelopes have independent schema versions.

## Alternatives rejected

- **Keep zones in configuration.** Zone edits would sit outside the lock
  that protects the claims and leases they affect.
- **Implement zones as firewall rules.** Troll reserves ports for its
  callers and has no authority over another program's network access.

## Consequences

All callers can read the same zone policy. Later allocation checks can use
it inside the registry lock. Turning on a zone can expose a conflict with
an existing entry, which stays in the registry. Older troll versions
refuse a registry after its first schema-2 write.

## Status

Accepted 2026-12-01 (D15, D17).
