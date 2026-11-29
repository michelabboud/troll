# 0006 — Signal forwarding and the terminal

## Context

[ADR 0004](0004-one-signal-exception-for-troll-with.md) allows
`troll with` to pass on a received stop signal to its own child. The child
inherits troll's process group and standard input. The terminal delivers
signals to the foreground group, while supervisors can address troll alone.

## Decision

Forward SIGTERM whenever the child is still running. Forward SIGINT and
SIGHUP only when troll is outside the terminal's foreground process group.
This includes runs with standard input redirected from a non-terminal. Each
received signal is eligible for one unchanged send to the child. troll waits
for its child to exit before releasing the lease.

## Alternatives rejected

1. Forward every received signal. A terminal Ctrl-C would reach the child
   twice. Many development servers treat the second interrupt as force-quit.
2. Give the child its own process group. The child would receive SIGTTIN
   when trying to read from the terminal as a background job, breaking
   interactive development servers.
3. Inspect the signal sender through `siginfo`. Tokio's safe API does not
   expose it. This would require unsafe code or another dependency.

## Consequences

A directed `kill -INT <troll pid>` while troll is the foreground job leaves
the child running. troll continues to wait, and pressing Ctrl-C delivers
SIGINT to the foreground group. Phase 7 must verify child waiting and lease
release on Windows when the listener probe is available. Non-Unix platforms
have no forwarding implementation.

## Status

accepted 2026-11-30 (coordinator ruling under ADR 0004)
