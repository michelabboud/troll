---
name: troll
description: Manage local ports, claims and leases with troll when a process needs a port.
---

# Use troll for ports

Use troll when choosing, checking or managing a local port. Discover the host's actual MCP tool names and schemas; plugin tools may be namespaced.

- **Ephemeral ports.** Tests and any throwaway server that can report its assigned port bind port 0, read back the port the OS chose, and register nothing.
- **Leases.** Use a lease for a temporary process that needs its port number before it starts and must be reachable by a person or another process. Use `troll_lease`, renew with `troll_renew`, and finish with `troll_release`. Or use `troll with -- <cmd>` to lease a port, export `PORT` and `TROLL_PORT` to the child, and release it on exit.
- **Permanent claims.** Make a claim as a project decision for a long-lived app or shared service. Use `troll_claim` with role `app` for an application or `service` for a shared service. A service may list `container` and `used_by`.
- If unsure between a lease and a claim, use a lease. If unsure whether you need the port number in advance, bind port 0.
- Before binding a fixed port, call `troll_check`. Use `troll_list` for the overview and drift.
- Renew or release only with the `leased_at` from your own lease reply. A port lookup shows the current lease, which may be someone else's. If you no longer have your lease's timestamp, let it expire without renewing or releasing it.
- After a cancelled, timed-out or failed claim, renew or release call, wait for the registry lock timeout (10 seconds by default), then use `troll_check` or `troll_list` before retrying. The snapshot may precede the call reaching the lock, so a negative result leaves the outcome uncertain. Check again later.
- Retry a renew or release only with the `leased_at` you already had. A different `leased_at` on that port identifies a replacement. Leave it alone.
- If a lease reply was lost, do not renew or release any lease you find. Take a new lease if needed and let the unknown one expire. `troll sweep` reclaims expired leases whose ports are silent.
- Never hand-write or edit a claim file or `registry.toml`; troll owns the registry.

Without MCP, use `troll lease --json` to get your own `leased_at`. Pass it as `--leased-at` to `troll renew` or `troll release`. Use `troll check --json` to inspect a port and `troll with -- <cmd>` to manage a child's lease automatically.
