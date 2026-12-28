# 0026 — Selecting a reviewed allocation

Accepted 2026-12-28. Multiple addresses may share a port and protocol.
Use the existing opaque entry tag, which covers the bind, to select a
unique row in the requested tier under the registry lock. Never fall back
to another row after a stale tag. Preserve holder, original start time,
dependency and history checks. Untagged ambiguous requests remain refused.

The CLI combines --if-tag with --leased-at for a lease or --group for
a stack. A port and --if-tag alone still target a permanent claim.
MCP uses if_tag for a lease or group and keeps claim.tag for a claim.
HTTP uses If-Match, including optional support on single lease renewal.
The console sends the tag for the allocation the user reviewed.
This supersedes the ambiguous mutation rule in [ADR 0007](0007-one-entry-per-port-number.md)
only when one reviewed tag identifies a unique entry. Keep the current
allocation policy and registry format. Tags detect ordinary concurrent
changes. They are neither credentials nor a guarantee of continuity
after an identical re-creation.
