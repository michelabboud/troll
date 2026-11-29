# Architecture

*Version 0.0.1: this describes the intended shape. Each section says what exists.*

## One core, four surfaces

```
            command line      MCP server       HTTP API + web page
            (troll ...)       (troll mcp)      (troll serve)
                  \               |               /
                   +----------- troll-core ------+        troll-probe
                                  |                           |
                         registry.toml (locked)      the OS's listening sockets
```

- **`crates/troll-core`** implements the registry model, validation, claims,
  leases, and the sweep. It allocates, renews, releases, and reclaims entries
  through the locked store, which validates `registry.toml` and saves changes
  with an atomic replacement and a backup of the previous file. The core
  takes listener checks, process checks, and a clock through traits. It
  computes lease states on demand and sweeps only reclaimable leases.
- **`crates/troll-probe`** (empty; plan task 1.5): one trait, `ListenerProbe`,
  with one implementation per operating system. Linux reads `/proc`.
- **`crates/troll`** (prints its version; plan task 2.1 onward): the binary.
  clap for the command tree, axum for the service, rmcp for MCP, and the web
  page's files embedded at compile time.

## Invariants

1. **The registry file under a lock is the source of truth.** The command line
   and the MCP server call the core directly. The HTTP service is optional;
   when it is down, only the page and the automatic sweep are lost.
2. **Every write is lock, temporary file, fsync, rename**, and keeps the
   previous file as a backup.
3. **troll never stops, kills or signals a process.** An expired lease whose
   port still listens is shown as overdue, never reclaimed. **One strict
   exception (ADR 0004):** `troll with` passes a stop signal that troll itself
   received (SIGINT, SIGTERM, SIGHUP) on to the child it spawned, through its
   child handle, unchanged and never escalated. No other code path sends a
   signal.
4. **Nothing platform-specific in the core.** It goes behind a trait in
   `troll-probe` or a `platform` module in the binary.
5. **The service binds 127.0.0.1.** Every request is checked against a `Host`
   allowlist; every mutating request carries a token.

## Version

The root `VERSION` file is the single source of truth. The workspace version
in `Cargo.toml` must equal it; `crates/troll/tests/version.rs` enforces that.
