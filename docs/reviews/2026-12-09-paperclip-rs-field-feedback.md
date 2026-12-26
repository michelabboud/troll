# Field feedback from the example-api migration session

Project names, commands and port numbers are illustrative.

Date: 2026-12-09. Troll: 0.3.1 (`troll --version`).
Consumer: an agent session migrating a TypeScript application to
Rust, running four migration
phases plus live scenario suites against both implementations.

## What earned its place

- **Permanent claims ended port guessing.** Ports 11340
  (`server`) and 11341 (`ui`) are claimed for project
  `example-api`. Before every live run the session could
  trust that anything else wanting those ports negotiates
  first, instead of probing for a lucky free port.
- **`check --json` is a complete pre-flight in one call.**
  One invocation returned the port, the `claimed` verdict,
  the permanent claim with project/service/bind/role/web
  link, empty lease and listener lists. That is exactly the
  shape an agent needs before binding: claim owner, lease
  holders, and live listeners, with a schema version field.
- **One-line lease allocation.** For the TypeScript
  comparison run: `troll lease --project example-comparison
  --purpose ts-server --json` returned port 21560 on
  127.0.0.1 with holder, timestamps, a 24-hour expiry, and a
  tag. No port picking, no config editing, nothing to
  hand-write in a registry file.
- **The LLM guide is genuinely usable.** `troll --llm-guide`
  plus the standing "prefer `--json`" rule made every command
  used here (`check`, `lease`) discoverable and scriptable
  without reading the manual first. The guide's `troll with`
  paragraph (lease + `PORT`/`TROLL_PORT` injection,
  `--heartbeat` renewal capped at `lease_max`, release on
  exit) is dense but accurate; it slowed nothing down.

## Friction, honestly

- **`lease --help` does not surface its own defaults.** The
  help lists options but not the two behaviors an agent most
  needs up front: omitting a port allocates one from the
  pool, and the default duration (24 h here, learned only
  from `expires_at` in the result JSON). One line in the
  help — "without a port, allocate from the pool; default
  lease is 24 h" — would save a probe round-trip per
  automation that leases.
- **`check` output is verbose for humans.** The JSON carries
  every historical field of a claim. For agents that is a
  feature; for a human at a terminal it is a wall. A short
  human verdict line above or instead of the JSON (already
  partially there via `verdict`) would help, but this is
  polish, not a blocker.
- **Heartbeat wording took a second read.** `--heartbeat` on
  `troll with` renews only while the child runs and is
  capped at `lease_max` from the original `leased_at`, and
  is disabled by default. Correct and safe, but the cap
  means a long-lived child can still lose its lease
  mid-flight; the guide states the cap, yet a one-line
  warning in `with --help` ("renewal cannot outlive
  `lease_max`") would make the failure mode obvious before
  someone depends on it for a multi-day server.

## Small suggestions

1. Print allocation and default-duration facts in
   `lease --help` (see above).
2. Consider a `suggested_next` field in `check --json`
   (for example `use_claimed_port`, `lease_expired`,
   `port_free_claim_available`). Agents currently re-derive
   this from `verdict` plus lists; an explicit hint removes
   a class of misreads. Optional polish only.
3. Keep the schema-versioned JSON. It made every scripted
   pre-flight in this session boring, which is the highest
   compliment for infrastructure.

## Verdict

Troll replaced three failure modes in this workflow —
silent port collisions, hand-tracked ownership, and
forgotten test servers — with explicit claims and expiring
leases. The session's standing rule became "never bind a
port troll has not accounted for," and nothing in four
phases of live runs violated it.
