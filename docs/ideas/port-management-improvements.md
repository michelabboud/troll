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

## 5. Labeled restricted ports and ranges

Add a deny policy that is separate from permanent claims and reservations:

- A claim says Troll reserves a port for a named app or service; a restriction says Troll must not allocate or claim this port space because another system or local policy needs it.
- Let users configure individual ports or ranges, each with a label and optional reason (for example, `legacy VPN` or `shared database cluster`).
- Apply restrictions consistently to new permanent claims, leases, and Troll's own service-port selection. Explain the matching label in errors and diagnostics.
- Keep showing listeners found inside a restricted range; the rule affects Troll's choices, not the OS, and must not hide observed activity.
- Add platform-derived safeguards where the OS reports explicit excluded/reserved ranges. Continue checking the OS ephemeral range for lease-pool overlap. A Troll default deny rule for ports 0–1023 may be useful, but describe it as Troll policy: the IANA system-port range is not a guarantee that every OS has blocked every port in it.

## 6. Local claim history

Consider a `troll history` view for recent claims, renewals, releases and sweep decisions. This could make port conflicts easier to diagnose after the current registry state has changed.

Decide whether history is an append-only local event log, how it is bounded and rotated, and what metadata is safe to retain. Do not store secrets, command arguments or unnecessary process details. History should remain diagnostic; the registry remains authoritative.
