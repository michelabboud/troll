# Security

## Reporting a vulnerability

Open a private security advisory on this repository (Security, then
"Report a vulnerability"). Please do not open a public issue for a
vulnerability.

## Supported versions

Only the latest release is supported.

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

## Private loopback access

Start a foreground instance with `troll serve --private --port 0` in its
own configured environment. Check the printed loopback address. Use username
`troll` and the current password from `serve.password` beside `serve.token`
in the private Troll state directory. The password rotates at each private
start. Never paste it into URLs, issue reports or command arguments. Close
the browser session when done. Basic authentication is for loopback only.

All routes except `/healthz` require this login in private mode. Existing
write tokens, origin checks and access policy still apply. Clients doing
read-only status checks also need a login for protected routes. Default
mode remains for single-user machines. Keep state and configuration private
to the OS account. Use separate accounts for mutually untrusted clients.
[Decision 0034](docs/adr/0034-private-loopback.md) explains the boundary.
