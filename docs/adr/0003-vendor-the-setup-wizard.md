# 0003 — The setup wizard is vendored, not a dependency

**Status:** accepted 2026-11-29 (Michel)

## Context

`troll init` is built on Michel's setup wizard library, `setup-wizard-core`
(`github.com/michelabboud/rust-setup-wizard`, tag `v0.1.4`). That repository
is private and its licence is proprietary, all rights reserved. Troll is MIT
and is public. A git dependency on a private repository means nobody
but Michel could build a public troll.

## Decision

Michel, the sole copyright holder of the library, on 2026-11-29: "the setup
wizard is mine and I approve the use of it, just copy the code you need to
troll repo".

Plan task 3.4 copies only the modules `troll init` uses into
`crates/troll/vendor/setup-wizard/`. The copy is released under this
repository's MIT licence by that grant. A `PROVENANCE.md` beside it records
the source URL, the tag, the commit, the files taken and this grant. The
upstream repository and its licence are unchanged.

## Alternatives rejected

- **Make `rust-setup-wizard` public under MIT.** Cleaner for reuse, but it
  publishes a whole library he has not asked to publish; his word was to copy.
- **Keep a git dependency on the private repository.** Breaks every public
  build.
- **Write a new wizard for troll.** Duplicates working, tested code and
  drifts from the house wizard look.

## Consequences

- A public build needs nothing private.
- The vendored copy does not follow upstream on its own. A fix upstream is
  brought in by re-vendoring from a named tag, never by editing in place, and
  `PROVENANCE.md` is updated in the same commit.
- The grant covers the copied files in this repository only.
