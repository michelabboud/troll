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
- **Public repository, solo maintainer:** pushes go to `main`. Nothing machine-specific or private in tracked files; local notes go in the git-ignored `CLAUDE.local.md`.
- **Licence:** MIT.

## Using troll from an agent

Install `troll` on the host's PATH. Run `troll setup claude` or
`troll setup codex`, which writes a package under its own data directory and
prints two host commands. Before running either printed command, work through
the [plugin package review](docs/guides/json-output.md#setup-claude-and-setup-codex):
it resolves the exact directory setup wrote to, and it establishes that the
marketplace `troll-local` and the plugin `troll@troll-local` name that package
and not another registration already under those names. Setup writes only the
five files that review lists, and once those five are resolved through every
parent symlink and shown to land inside the package you intend, the other
host's package, every other marketplace and plugin, the rest of the host's
configuration and all running services stay as they are. Until they are
resolved, those files are not established as being outside the run's reach —
a symlinked parent redirects the destinations beneath it, under the same
names. Then restart the agent session and select the
bundled `troll` skill. The plugin sources are in `integrations/claude-code/`
and `integrations/codex/`.
