# 0001 — The registry file under a lock is the source of truth

> **Editorial note (2026-12-05).** The runbook's [registry recovery procedure](../../RUNBOOK.md#recover-the-registry)
> supersedes the recovery instructions in this record. The decision remains accepted.

## Context

The command line and Model Context Protocol (MCP) server must be able to
assign ports when the optional HTTP service is down. Concurrent callers
must see the same claims, and an interrupted write must leave a complete
registry available. The registry is small enough to read and validate as
one document.

## Decision

Keep one `registry.toml` in the configured registry home. The binary
resolves the home and `troll init` creates it. The core accepts that
directory as a path. The command line, MCP server, and optional HTTP
service all use the same store.

Use a separate `registry.lock` for reads and writes. Replacing
`registry.toml` changes the file behind that name, so a lock on the old
file would leave the replacement unprotected. The first store access to
a registry home creates `registry.lock`.

Under the lock, an update reads and validates the current registry,
applies the change, then validates and serializes the result. If the
serialized text matches the current file, the update returns without
writing either file. Otherwise it writes and syncs a unique temporary
file in the same directory. If a registry already exists, the update
also stages and syncs an exact copy of the bytes it read. Before
publishing either file, the store re-checks that an existing registry is
still present or that both entries are still absent for a first write.
If that check detects a change, the store aborts before publishing.

For an existing registry, the update renames the copy to
`registry.toml.bak` and syncs the directory. It then renames the staged
registry to `registry.toml` and syncs the directory again. The first
write creates `registry.toml` as a hard link to the staged file, removes
the staging name, and syncs the directory. If a registry appears before
the link is created, the first write aborts and preserves the new entry.
The store holds the lock through the final directory sync.

Reads and updates decide under the lock whether a missing registry can
start empty. Any entry at the backup path prevents initialization.
To restore or remove the backup, hold `registry.lock` or keep every
troll writer stopped for the whole recovery. An unreadable, unparseable
or invalid registry blocks the write and preserves the file and any
existing backup. The reader refuses unknown fields because a rewrite
could discard them.

## Alternatives rejected

- **A service every claim goes through.** If it is down, no caller can
  obtain a port and agents are back to guessing.
- **SQLite.** The registry is small, and a text file can be inspected
  without database tooling.
- **One file per project.** Separate files spread validation and collision
  checks across the directory. That arrangement already produced
  incompatible schemas and conflicting claims.

## Consequences

The command line and MCP can operate with the HTTP service down. The
web page and automatic sweep depend on the service. Cooperating callers
serialize access through the lock, and a caller can report a bounded lock
timeout. Returned write errors trigger best-effort staging file cleanup.
Staging files left by a process crash are ignored on read. If the final
directory sync fails, the store reports that the new registry is in place
and its durability is uncertain.

## Status

accepted 2026-11-29 (plan approval)

Partly superseded 2026-12-05 by [ADR 0019](0019-resolve-the-registry-home-once-per-transaction.md): "The core accepts that directory as a path" is replaced by resolving the home once on entry to a store operation and using the resolved path for every later step of it. Everything else above stands.
