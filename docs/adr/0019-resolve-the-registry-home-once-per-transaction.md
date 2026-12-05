# 0019 — Resolve the registry home once per store transaction

Supersedes one sentence of [ADR 0001](0001-file-under-lock-is-the-source-of-truth.md).

## Context

Gate 5.2 / G2 found this on 2026-12-05, reading source rather than
documentation. Record:
[the G2 review](../reviews/2026-12-05-gate-G2-release-review.md).

`Store::update` (`crates/troll-core/src/store.rs:119`) takes the lock and then
builds the registry and backup paths as strings from the configured home:

```rust
let _lock = self.acquire_lock()?;
let path = self.home.join(REGISTRY_FILE);
let backup = self.home.join(BACKUP_FILE);
```

`self.home` is then re-resolved by the filesystem at every later step of the
same transaction — the home metadata check and the lock path in
`acquire_lock` (`:139`, `:150`), the directory handle opened for syncing
(`:241`), each staged temporary file (`:244`, `:252`), and each publish
(`:258`, `:273`, `:277`). `Store::load` (`:94`) joins the same way: it takes
the lock at `:103` and joins the home twice at `:105`.

The guard that is supposed to catch interference, `check_update_state`
(`:329`), compares only whether an entry is present and whether it
`is_file()`. It records no device and no inode, so a second home that already
holds a registry and a backup satisfies it.

A symlink on the path repointed after the transaction began therefore sends the
staged files, the backup replacement and the registry replacement into a
different directory, overwriting that directory's own `registry.toml` and
`registry.toml.bak`. The lock does not help: `registry.lock` is itself named
under the home, so the two directories have two different locks.

ADR 0001 says "The core accepts that directory as a path." That is the sentence
this record changes.

## Decision

**A store operation resolves the registry home once, on entry, and performs
every subsequent step of that operation on the resolved absolute path.** The
maintainer chose this on 2026-12-05 over binding the transaction to a directory
handle.

The order is fixed, because it is the whole of the guarantee:

1. Resolve the configured home to an absolute path with no unresolved symlink
   component, which also establishes that it exists and is a directory.
2. Open and take `registry.lock` under the resolved path.
3. Read, stage, replace and sync using the resolved path for the rest of the
   operation. Nothing after step 1 reads the configured home again.

This applies to `Store::update` and `Store::load` alike.

## Alternatives rejected

- **Bind the transaction to a directory handle** and publish with `openat`,
  `renameat` and `linkat` relative to it. This is the stronger fix: a handle
  keeps pointing at the same directory whatever happens to the path. It is
  rejected here because it needs a vetted third-party dependency and a
  platform seam, and this project forbids platform-specific code in
  `troll-core` (the project's `CLAUDE.md`). Resolution by path uses only
  `std::fs`, so no dependency is added and no seam appears. The maintainer's
  call, and the reason this record states plainly what the weaker fix does not
  buy.
- **Compare device and inode in `check_update_state`.** That would detect a
  repointed home and abort, turning a silent cross-directory write into
  `ChangedDuringUpdate`. It is a detection, not a fix: the operation still
  resolves the path repeatedly, and a repoint between the final check and the
  rename is unaddressed. Worth adding later as defence in depth; not the
  decision.
- **Refuse a registry home that contains a symlink component.** It breaks
  legitimate layouts — a home under a symlinked home directory, or a
  deliberately linked state directory — and the runbook documents repointing
  as a working technique.

## Consequences

- **What this guarantees:** within one store operation, every filesystem step
  acts on the directory resolved at step 1. A symlink repointed after an
  operation begins no longer redirects that operation's staging, backup
  replacement or registry replacement.
- **What this does not guarantee:** the resolved value is a path, not a handle.
  An actor able to swap a path component between step 1 and a later step can
  still redirect that step, and two processes that resolve the home at
  different times can still take two different `registry.lock` files and fail
  to exclude each other. Closing those needs the directory-handle fix above.
- **Which path appears in an error is constrained by existing tests, not open
  to preference.** A failure to *resolve* the home keeps the spelling the
  operator configured: `store_tests.rs:962` asserts the error path equals the
  configured home, and `crates/troll/tests/commands.rs:1600` requires the CLI
  message to name `registry-link`, the symlink itself rather than its target.
  Filesystem errors raised *after* resolution report the resolved path, which
  is the directory that actually failed.
- **Resolution becomes per operation, not per access.** Two published sentences
  describe the old behaviour and are corrected with this change:
  `RUNBOOK.md:21` and `RUNBOOK.md:216`, both of which say every registry access
  resolves the configured path again. The sweep note's point still holds for a
  *service*, which re-reads the path on each access by starting a new
  operation; what changes is that one operation no longer re-resolves inside
  itself.
- A long-running service still picks up a repointed home between operations, so
  the runbook's technique of redirecting a later sweep by moving a symlink is
  unaffected.
- `Store::load`'s existing behaviour of reading an absent home as empty before
  taking the lock (`:94`) is unchanged; step 1 replaces the inspection it
  already does.

## Status

Accepted 2026-12-05 — the maintainer's decision, "canonicalise once", after the
G2 gate. Implemented in task G2-1. [Plan](../plans/2026-11-29-troll-plan.md)
