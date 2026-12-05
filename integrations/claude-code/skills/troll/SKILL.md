---
name: troll
description: Manage local ports, app reservations, leases and red zones with troll.
---

# Use troll for ports

Use troll when choosing, checking or managing a local port. Discover the host's actual MCP tool names and schemas; plugin tools may be namespaced.

- **Ephemeral ports.** Tests and any throwaway server that can report its assigned port bind port 0, read back the port the OS chose, and register nothing.
- **Leases.** Use a lease for a temporary process that needs its port number before it starts. Use `troll_lease` and keep the returned `port` and `leased_at` for renewal or release. Or use `troll with -- <cmd>` to lease a port and export `PORT` and `TROLL_PORT` to the child. Troll attempts to release the lease it acquired after the child exits.
- **Temporary stacks.** `troll with --group frontend,backend -- <cmd>` exports component ports and attempts to release its leases after the child exits. For a manual stack, set `group: ["frontend", "backend"]` on `troll_lease`. Before renewing or releasing, confirm the members of your stack with `troll_list` and use the returned group ID and the original holder. Pass `group` to `troll_renew` or `troll_release`, or `--group ID` to the CLI. Group release leaves all processes running.
- **Permanent claims.** Use `troll_claim` with role `app` for an application or `service` for a shared service. A service may list `container` and `used_by`. Before releasing a claim you manage, confirm it with `troll_check`, then send `claim: {port, tag}` to `troll_release`. Review any dependents before passing `force_shared: true` inside `claim`. Any process on the port keeps running.
- **New projects.** Reserve component ports together with `troll app reserve <app> --components frontend,backend,db:service` or `troll_app` with action `reserve`. Use `troll env <app>` for `PORT_<COMPONENT>` assignments. Run `troll_app` with action `show` to confirm the component you manage or every permanent member of the app, including unlabeled claims. Always send the component tag for removal or the app tag and exact name in `confirm` for whole-app release. Processes keep running.
- **Web links.** Set `--web /path` and optionally `--web-scheme http|https` on a permanent claim (`web` and `web_scheme` in MCP). Troll builds a loopback URL from the claim, storing only the scheme and path as web fields.
- **Edits.** Edit, never release and re-claim. Use `troll edit` / `troll_edit` or `troll lease-edit` / `troll_lease_edit` to keep the allocation, dependents and original claim or lease history. Read its tag with `troll_check` or `troll check`, pass it to the edit, and review a fresh read if the tag is stale. Changed contents get a fresh tag. Clear a container with `--clear-container` or `container: null` in MCP edit changes.
- **Red zones.** Use `troll zone` or `troll_zone` to block new claims, app ports and leases in excluded ranges. Before changing a zone you manage, confirm its label, ranges and state with `list`. Send its current tag for edit or removal. Enable and disable take the label alone on both the CLI and MCP, so use them in a registry where you control changes to that label; the console and the HTTP API toggle with the tag. Existing allocations stay registered and their processes keep running.
- If unsure between a lease and a claim, use a lease. If unsure whether you need the port number in advance, bind port 0.
- Before binding a fixed port, call `troll_check`. Before registering it, also confirm it is outside enabled zones with `troll_zone` and `action: "list"`. Use `troll_list` for the overview and drift.
- For a single lease, renew or release only with the port and `leased_at` from your own reply. A port lookup may show someone else's lease. If you lose your timestamp, let the lease expire. Release leaves any process on that port running.
- After a cancelled, timed-out or failed claim, renew or release call, wait for the registry lock timeout (10 seconds by default), then use `troll_check` or `troll_list` before retrying. The snapshot may precede the call reaching the lock, so a negative result leaves the outcome uncertain. Check again later.
- Retry a single-lease renew or release only with the `leased_at` you already had. A different `leased_at` identifies a replacement. Release leaves processes running.
- If a lease reply was lost, take a new lease if needed and let the unknown one expire. For a sweep, review the console preview and approve it only when you manage every lease shown. The console sends those lease identities. A CLI sweep reevaluates the whole registry, so use it only in a registry you administer after reviewing `troll sweep --dry-run`. Both forms leave claims and all processes in place.
- Never hand-write or edit a claim file or `registry.toml`; troll owns the registry.

Without MCP, use `troll lease --json` to get your own `port` and `leased_at`. Pass both to `troll renew` or `troll release`, with the timestamp in `--leased-at`. Release leaves any process on the port running. Use `troll check <port> --json` to inspect a port and `troll with -- <cmd>` to manage a child's lease.
