# Port-management improvement ideas

These are proposals for discussion, not implemented behavior or changes to the approved plan. They should preserve Troll's core safety rules: do not stop arbitrary processes, never reclaim a lease while its port is still listening, and keep the registry as the source of truth.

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

For `troll serve` (the HTTP API and dashboard), consider using 7201 as the preferred port because `TROL` maps to `7201` in leetspeak. IANA has assigned 7201 to DLIP, so this would be a local, loopback-only preference rather than a claim that Troll owns the global assignment. Check the host before claiming it; if it is unavailable, choose another free port and tell the user.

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
