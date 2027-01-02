# 0034 · Optional private loopback access

## Context

On a machine shared by several accounts, any local user can load a
loopback page. In the default single-user mode it contains a dashboard
credential. Some hosts also use unauthenticated local read clients.

## Decision

Add `serve --private`. Require HTTP Basic authentication with user
`troll` and a dedicated random per-start password in `serve.password`
for all routes except the minimal health endpoint. Continue enforcing Host,
Origin, access policies and separate request tokens. Use this mode only
with a private state directory. Never pass credentials in URLs. Keep
the console's script sources fixed and use Trusted Types where available.

## Alternatives rejected

A query credential leaks to histories. Reusing the API token as the
password would expose a second capability to the browser. Switching all
existing service units silently would break unattended read clients.

## Consequences

Loopback only. HTTP Basic does not encrypt traffic. Do not forward or
proxy this service. Browsers can cache credentials until closed. A
same-account process can already read these files, so separate OS
accounts and isolated private homes remain necessary.

## Status

Accepted 2027-01-01.
