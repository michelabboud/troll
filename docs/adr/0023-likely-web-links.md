# 0023 — Label inferred local web links as Likely

## Context

A developer may want to open a temporary preview before writing a claim.
The listener snapshot can suggest a web service, but it cannot tell us
whether the service speaks HTTP, uses TLS or serves a page at the root.

## Decision

Keep the console shortcut and label it **Likely** wherever the user can
open it. A group action that includes a guess must disclose that too.
Use it only when passive service detection reports a web service on a
listening TCP port (1–65535). A claim or lease must report listening in
the current snapshot. An unregistered row represents an observed listener.

Build an HTTP link to `/` on the observed port. Map `127.0.0.1` and
`0.0.0.0` to `127.0.0.1`, and `::1` and `::` to `[::1]`. Other binds
get no shortcut. Ignore service names when constructing the URL. Keep
new tabs isolated with `noopener noreferrer`.

Claim web fields always take precedence. Even if those fields cannot
produce a valid link, skip the guess. Keep the explicit HTTP check in
[ADR 0021](0021-application-console.md) separate. Rendering or refreshing
the page never checks the suggested destination.

## Alternatives rejected

- Removing all guesses would hide temporary previews from the console.
- Presenting a guess as configured or verified would overstate the evidence.
- Checking every listener automatically would send traffic to local services
  without the operator choosing to contact them.

## Consequences

A click can reach a different program if the port changes hands, or fail
if the service expects HTTPS or a different path. Configure a claim to
specify the scheme and path. This decision changes no stored data or
command-line output.

## Status

Accepted 2026-12-26. Supersedes the configured-only restriction in
[ADR 0012](0012-build-web-links-from-claim-fields.md), D16 and console
redesign decision 4. All validation rules for configured links remain.
