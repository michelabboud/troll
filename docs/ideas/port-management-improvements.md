# Port-management improvement ideas

These are proposals for discussion, except where noted, not changes to the approved plan. They should preserve Troll's core safety rules: do not stop arbitrary processes, never reclaim a lease while its port is still listening, and keep the registry as the source of truth.

## 1. `troll explain <port>`

Give a concise, read-only explanation of a port's state:

- whether Troll has a permanent claim or lease, including lease expiry and overdue status;
- what listener information Troll can see and any uncertainty in the probe;
- why the port cannot be claimed or leased, with a safe next step.

Before adding this command, compare it with `check`, `list` and `doctor` so it earns its own place instead of repeating them. It must not kill, signal or otherwise alter the listener.

## 2. Optional bounded lease renewal

Consider an explicit opt-in heartbeat for a lease holder that needs a port throughout a long-running task.

- Keep renewal disabled by default.
- Require proof from the current lease holder and preserve the existing lease identity checks.
- Enforce a hard maximum lifetime measured from the original lease start; renewal must not create an endless lease.
- An expired lease whose port is still listening remains overdue and must never be reclaimed.

The design should make the maximum lifetime visible and define what happens when the heartbeat stops. It must not weaken the existing seven-day maximum without a separate design review.

## 3. Preferred port for the local service

The preferred service port was implemented in 0.0.42 ([ADR 0009](../adr/0009-default-service-port-7201.md)).

For `troll serve` (the HTTP API and dashboard), 7201 is preferred because `TROL` maps to `7201` in leetspeak. IANA has assigned 7201 to DLIP, so this is a local, loopback-only preference rather than a claim that Troll owns the global assignment. Before claiming it, check allocations and listeners with `troll check 7201` and enabled zones with `troll zone list`. A service port must also sit outside the configured lease range and outside the range the operating system hands out by itself, which is what `troll init` excludes when it suggests one. If needed, choose another port that clears all four and tell the user. The claim that `troll init` attempts determines whether the port can be registered.

Persist the actual selected port in `config.toml` and in Troll's permanent registry claim. On later starts, use that saved port so the address stays stable. If that saved port is occupied, fail clearly and explain how to resolve it rather than silently moving the service. Clarify how an explicit `--port` override interacts with the saved setting. Keep the current stdio MCP transport for clients that launch Troll as a subprocess; it needs no TCP port. If HTTP MCP is added, prefer mounting its endpoint (for example, `/mcp`) on the same `troll serve` listener as the dashboard and API, provided the existing loopback binding, Host/Origin validation and authentication protections apply to that route too. This keeps one configured port for all local HTTP surfaces.

## 4. Named service-family pools

Consider optional, user-configurable port pools for groups of similar services, so parallel worktrees can get nearby, predictable ports without hard-coding a catalog of every application and version.

- Define named ranges inside Troll's configured lease range (for example, a Redis pool and a PostgreSQL pool; exact ranges are user choices).
- Allocate each lease uniquely from its selected pool, while preserving normal lease expiry, ownership and release rules.
- Keep ephemeral port 0 as the simplest choice when a test can discover the assigned port dynamically.
- Treat a pool or port label as allocation metadata, never as proof of which program is listening; the live probe remains authoritative for observed listeners.

## 5. Troll-only red zones

A red zone is a Troll-owned deny policy: it tells Troll what port space not to allocate or claim. It does not change OS configuration, firewall rules or other programs' behavior.

- Support multiple named zones. Each zone has a label, optional reason, and one or more individual ports or ranges.
- Let users enable or disable each zone independently. While enabled, Troll must avoid the zone for permanent claims, leases, and its own service-port selection; disabling it only permits future Troll actions after the normal listener checks.
- Do not release claims, stop listeners or hide observed activity when a zone is enabled or disabled. If a zone overlaps an existing Troll claim or lease, report the conflict and require the user to resolve it explicitly.
- Show the matching zone label in allocation refusals and diagnostics, while continuing to show any listener found there.
- A built-in Troll policy for ports 0–1023 can be considered as a default zone; it must be described as Troll policy, never as an OS restriction. Custom zones remain independently configurable.

## 6. Local claim history

Consider a `troll history` view for recent claims, renewals, releases and sweep decisions. This could make port conflicts easier to diagnose after the current registry state has changed.

Decide whether history is an append-only local event log, how it is bounded and rotated, and what metadata is safe to retain. Do not store secrets, command arguments or unnecessary process details. History should remain diagnostic; the registry remains authoritative.

## 7. Port groups

Consider allocating several roles together for a task that needs multiple ports.

- A lease request such as `troll lease --group web,api,db` allocates all ports under one lock, all or nothing, with a shared group id.
- Renew and release can address the whole group by its id; each port remains an ordinary lease with its own identity checks.
- `troll with --group web,api,db -- <command>` exports one variable per role (`PORT_WEB`, `PORT_API`, `PORT_DB`) and, when the command exits, attempts to release the leases that same invocation took. It is an attempt, not a guarantee: a lease it cannot release expires on its own. Leases and claims it did not take, every other allocation in the registry, and every process on the machine are left alone — `troll with` never stops or signals anything but its own child (ADR 0004).
- Permanent claims already group by project; a project-wide release, previewed before it acts, covers removing them together. **This shipped as `troll app release <app>`**, not the `troll release --project P` sketched here: an app *is* the project group (ADR 0013).

  The shipped command does not preview, though, so establish the members yourself first: run `troll app show <app>` and read every permanent entry it lists, because the release takes all of them. It then requires the app name typed back with `--confirm`, and it refuses while any member is listed as used by another project. The app's tag is checked only when you pass `--if-tag`, so pass the tag you just reviewed — without it, the command does not notice that the app changed between your review and the release. It removes those registry entries and nothing else: leases, other projects' claims, red zones, the configuration and every listening process stay exactly as they were.
- There is no enabled or disabled state: a lease exists or it does not; renew and release cover its lifecycle.

Adding a group id to leases changes the storage schema and needs a decision record and a plan revision before it is built. Pools (section 4) decide which range a port comes from; groups decide how many ports arrive together. The two compose.
