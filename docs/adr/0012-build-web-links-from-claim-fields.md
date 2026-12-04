# 0012 — Build web links from permanent claim fields

## Context

A permanent claim can describe a local application with a web page.
Agents write claims, so a URL supplied verbatim could send a console user
to an unrelated host or invoke an unsafe scheme.

## Decision

A permanent claim can store an optional `web` field containing an HTTP or
HTTPS scheme and an absolute path. The scheme defaults to HTTP and the path
to `/`. The store requires a leading slash, limits the path to 128
characters, and accepts only ASCII letters, digits, and `._~/-`.

The page builds the origin from the validated scheme, port and bind. Use
`127.0.0.1` for a bind of `127.0.0.1` or `0.0.0.0`, and `[::1]` for a
bind of `::1` or `::`. Other binds produce no link.
Append the path to the complete origin so a path beginning with two
slashes stays on that origin. Open the link in a new tab with
`rel="noopener noreferrer"`.

## Alternatives rejected

- **Store a free-form URL.** A claim could supply a script scheme or an
  off-host destination.
- **Probe ports over HTTP.** A status view would send requests to other
  programs on the machine.

## Consequences

Claims can describe local web pages with an explicit scheme and path.
Reading the registry does not contact those pages.

## Status

Accepted 2026-12-01 (D16).
