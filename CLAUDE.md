# troll

Dev mode: mvp

The port manager for one machine: permanent claims, expiring leases, and a
live view of who listens where. One Rust binary: command line, MCP server,
HTTP API and web page over one core.

- **The plan is the authority:** `docs/plans/2026-11-29-troll-plan.md`. Read
  section 3 before changing any design decision.
- **Gate:** `just ci`. Measure host load before any build.
- **Never:** stop or signal a process from troll's code (the one exception,
  `troll with` passing a received stop signal to its own child, is ADR 0004 and
  is strict); add a dependency
  without a vetting note; put platform-specific code in `troll-core`.
- **Docs state troll's own behaviour and cite everyone else's** (maintainer's
  call, 2026-12-05). What troll writes, refuses, skips or replaces is
  first-party and belongs in the text, verifiable against source. What systemd,
  git or the kernel then does with it is cited — `systemctl(1)`,
  `systemd.unit(5)`, `git-branch(1)`, `rename(2)` and so on — not restated.
  Three review rounds in a row found a restated sentence of that kind wrong.
- **Public repository, solo maintainer:** pushes go to `main`. Nothing machine-specific or private in tracked files; local notes go in the git-ignored `CLAUDE.local.md`.
- **Licence:** MIT.
