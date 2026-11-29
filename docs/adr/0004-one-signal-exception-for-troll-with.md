# 0004 — One strict signal exception: `troll with` passes stop signals to its own child

**Status:** accepted 2026-11-29 (Michel Abboud)

## Context

Plan decision D7 says troll never stops, kills or signals a process: an expired
lease whose port still listens is shown as overdue, never reclaimed by force.

Plan task 2.3 builds `troll with -- <command>`: troll leases a port, starts the
command as its own child, and releases the lease when the child exits. If a
person presses Ctrl-C, or a supervisor sends troll a stop signal, and troll exits
without passing that signal on, the child keeps running as an orphan holding the
port, and the lease that should have been released becomes overdue. The
dependency vetting report (task 1.2) recorded the conflict between D7 and 2.3.

The maintainer's decision, 2026-11-29: *"yes i allow that exception if that
means we save the host or as a security measure but this SHOULD never be used
lighty and we should be strict about it"*.

## Decision

troll signals exactly one kind of process in exactly one situation, and nothing
else, ever:

1. **Who:** only the child process that `troll with` itself spawned in this run,
   addressed through the child handle troll holds. Never a process found by
   PID, by port, by name, from the registry (`holder_pid` is never signalled),
   or from any input.
2. **What:** only a stop signal that troll itself received (SIGINT, SIGTERM,
   SIGHUP), passed on unchanged. troll never escalates on its own (no SIGKILL,
   no timer that sends a harder signal) and never originates a signal.
3. **When:** only while that child is still running, inside `troll with`. The
   HTTP API, the MCP server, the web page, the sweep and every other command
   have no code path that sends a signal.
4. **Why it is allowed:** it protects the host. Without it, an interrupted
   `troll with` leaves an orphan process holding a port.

The forwarding code lives in one function, in the binary's platform module
(never in `troll-core`), is named in `ARCHITECTURE.md`, and is covered by tests
for each rule above. Any change to it is a security-floor change and gets a
deep review of its own.

## Alternatives rejected

- **Keep D7 absolute and rely on the terminal's process-group delivery.**
  Ctrl-C in a terminal reaches the whole foreground group, but a SIGTERM from a
  supervisor, a service manager or another shell reaches troll alone. The child
  would be orphaned exactly in the unattended cases.
- **Kill the child after a grace period.** Escalating to SIGKILL is troll
  deciding to destroy someone's work. It stays forbidden; a child that ignores
  the forwarded signal keeps running and its lease becomes overdue, shown to the
  person like any other.
- **Signal processes found through the registry or a port.** That is exactly
  what D7 forbids: a PID can be reused, and the process may be someone's live
  work.

## Consequences

- Plan D7 now reads with this exception; `CLAUDE.md`, `AGENTS.md` and
  `ARCHITECTURE.md` state it.
- Task 2.3 needs a safe way to send a signal to a child on Unix. The vetted
  set does not include one; adding a crate for it (for example `nix`, with only
  its signal feature) needs its own vetting note first. `unsafe` code stays
  forbidden.
- Reviews treat any new signal-sending code outside this one function as a
  blocking finding.
