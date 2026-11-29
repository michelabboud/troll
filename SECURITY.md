# Security

## Reporting a vulnerability

Open a private security advisory on this repository (Security, then
"Report a vulnerability"). Please do not open a public issue for a
vulnerability.

## Supported versions

Only the latest release is supported. Before 0.1.0 there is no release.

## Scope

In scope: the `troll` binary, its HTTP service and web page, its MCP server,
and the registry file it writes.

`troll` trusts the local user who runs it. It does not trust a web page open
in that user's browser. The service binds 127.0.0.1, checks the `Host` header
of every request, and requires a token on every request that changes
anything.

Out of scope: an attacker who already runs code as the same user, and other
local users on a shared machine before 1.0 (tracked as hardening in
`docs/security/backlog.md`).
