---
name: troll
description: Manage local ports, app reservations, leases and red zones with troll.
---

# Use troll for ports

Use troll when choosing, checking or managing a local port. Discover the host's actual MCP tool names and schemas; plugin tools may be namespaced.

- **Ephemeral ports.** Tests and any throwaway server that can report its assigned port bind port 0, read back the port the OS chose, and register nothing.
- **Leases.** Use a lease for a temporary process that needs its port number before it starts and must be reachable by a person or another process. Use `troll_lease`, renew with `troll_renew`, and finish with `troll_release`. Or use `troll with -- <cmd>` to lease a port, export `PORT` and `TROLL_PORT` to the child, and release it on exit.
- **Temporary stacks.** Use `troll with --group frontend,backend -- <cmd>` to export component ports and release them at child exit. For a manual stack, set `group: ["frontend", "backend"]` on `troll_lease` and pass the returned ID as `group` to `troll_renew` or `troll_release`. Use the original holder for either action. The CLI accepts `--group ID`.
- **Permanent claims.** Make a claim as a project decision for a long-lived app or shared service. Use `troll_claim` with role `app` for an application or `service` for a shared service. A service may list `container` and `used_by`. Release a permanent claim with `troll_release` and `claim: {port, tag}` from `troll_check`. If it has dependents, review them before passing `force_shared: true` inside `claim`.
- **New projects.** Reserve component ports together with `troll app reserve <app> --components frontend,backend,db:service` or `troll_app` with action `reserve`. Use `troll env <app>` for `PORT_<COMPONENT>` assignments. Use the app or component tag from `troll_app show` to guard app release or component removal.
- **Web links.** Set `--web /path` and optionally `--web-scheme http|https` on a permanent claim (`web` and `web_scheme` in MCP). Troll builds a loopback URL from the claim, storing only the scheme and path as web fields.
- **Edits.** Edit, never release and re-claim. Use `troll edit` / `troll_edit` or `troll lease-edit` / `troll_lease_edit` to keep the allocation, dependents and original claim or lease history. Read its tag with `troll_check` or `troll check`, pass it to the edit, and review a fresh read if the tag is stale. Changed contents get a fresh tag. Clear a container with `--clear-container` or `container: null` in MCP edit changes.
- **Red zones.** Use `troll zone` or `troll_zone` to block new claims, app ports and leases in excluded ranges. Conflicting claims and leases stay allocated and appear in the zone report. For `troll_zone` with `action: "edit"`, pass the `label`, `tag` from `list`, and the updated `ports` or `reason`. Use the tag to guard zone removal.
- If unsure between a lease and a claim, use a lease. If unsure whether you need the port number in advance, bind port 0.
- Before binding a fixed port, call `troll_check`. Use `troll_list` for the overview and drift.
- For a single lease, renew or release only with the `leased_at` from your own reply. A port lookup may show someone else's lease. If you lose your timestamp, let the lease expire.
- After a cancelled, timed-out or failed claim, renew or release call, wait for the registry lock timeout (10 seconds by default), then use `troll_check` or `troll_list` before retrying. The snapshot may precede the call reaching the lock, so a negative result leaves the outcome uncertain. Check again later.
- Retry a single-lease renew or release only with the `leased_at` you already had. A different `leased_at` on that port identifies a replacement. Leave it alone.
- If a lease reply was lost, do not renew or release any lease you find. Take a new lease if needed and let the unknown one expire. `troll sweep` reclaims expired leases whose ports are silent.
- Never hand-write or edit a claim file or `registry.toml`; troll owns the registry.

Without MCP, use `troll lease --json` to get your own `leased_at`. Pass it as `--leased-at` to `troll renew` or `troll release`. Use `troll check --json` to inspect a port and `troll with -- <cmd>` to manage a child's lease automatically.
