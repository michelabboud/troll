# Handoff — 2026-11-29, first commit

## State

- Branch `main`, one commit, tagged `checkpoint/0.0.1`. Public from this first commit.
- **Done:** plan task 1.1 (workspace skeleton, the documents every repository carries, the local gate). `just ci` is green.
- **Decided:** the setup wizard is vendored under MIT (ADR 0003, done in task 3.4).
- **Running:** nothing. **Installed:** nothing.

## Next

1. Task 1.2: the dependency vetting report. It needs web access.
2. Tasks 1.3 to 2.4 are batch A, sequential. Task 1.3 touches the security floor and gets its own deep review.

## Gotchas

- Tests that open sockets (1.4's process test, 1.5's self-bind test, 3.1's HTTP tests) need a sandbox that allows loopback TCP.
- `troll` never stops a process (plan D7). Keep it that way in every surface.
