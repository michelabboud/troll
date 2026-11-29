# 0001 — The registry file under a lock is the source of truth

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
file would leave the replacement unprotected.

Under the lock, an update reads and validates the current registry,
applies the change, then validates and serializes the result. If the
serialized text matches the current file, the update returns without
writing either file. Otherwise it writes and syncs a unique temporary
file in the same directory. If a registry
already exists, the update stages and syncs an exact copy of the bytes it
read, renames the copy to `registry.toml.bak`, and syncs the directory.
It then renames the staged registry to `registry.toml` and syncs the
directory again. The first write has no prior file to back up.

A missing registry starts empty only when the backup is also absent. If
any entry exists at the backup path, reads and updates refuse until the
operator restores the backup or deliberately removes it. An unreadable,
unparseable or invalid registry blocks the write and preserves the file
and any existing backup.
The reader refuses unknown fields because a rewrite could discard them.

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
