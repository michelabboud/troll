# 0008 — Serve MCP 2026-07-28 and 2025-11-25

## Context

The current Model Context Protocol (MCP) revision, `2026-07-28`, replaces
initialization with request metadata. Servers implement `server/discover`
so clients can learn the available versions, capabilities and server identity.
Claude Code and Codex clients may still use the `2025-11-25` handshake.
[MCP 2026-07-28 versioning](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning)

## Decision

Serve `2026-07-28` as the primary version and `2025-11-25` for handshake
clients. Advertise exactly these two revisions.

Use rmcp 3.12.0's `ServerHandler::supported_protocol_versions` to set the
policy. The SDK uses that list in `server/discover`, when validating inline
requests, and when negotiating `initialize`. Its default discovery handler
uses troll's tools capability and instructions, and puts troll's name and
version in `_meta["io.modelcontextprotocol/serverInfo"]`.

## Alternatives rejected

- **Advertise every rmcp version.** The `2024-11-05`, `2025-03-26` and
  `2025-06-18` revisions add compatibility obligations beyond the current
  clients' handshake revision.
- **Serve only `2026-07-28`.** Handshake clients would lack a mutually
  supported lifecycle.

## Consequences

- Except for a startup `ping` before lifecycle selection, an inline request for an unsupported version receives
  `UnsupportedProtocolVersionError` (`-32022`) with both supported versions.
  An `initialize` request offering an older version receives `2025-11-25`
  as a counteroffer. A client that cannot use it should disconnect.
- rmcp answers a `ping` before the connection selects either lifecycle,
  even before it validates request metadata. The empty reply is a liveness
  signal and leaves the lifecycle undecided.
- Once a connection starts serving inline requests, rmcp returns `-32601`
  for a versioned `ping` before calling the handler. SEP-2575 removed
  `ping` in both directions for `2026-07-28`.
  [SEP-2575](https://github.com/modelcontextprotocol/modelcontextprotocol/blob/main/seps/2575-stateless-mcp.md)

## Status

Accepted 2026-11-30 (maintainer request and coordinator ruling).
