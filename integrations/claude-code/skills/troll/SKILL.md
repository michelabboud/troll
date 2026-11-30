---
name: troll
description: Manage local ports, claims and leases with troll when a process needs a port.
---

# Use troll for ports

Use troll when choosing, checking or managing a local port. Discover the host's actual MCP tool names and schemas; plugin tools may be namespaced.

- **Tests:** bind port 0 and let the operating system choose. Never lease or claim a test port.
- **Temporary reachable process:** use `troll_lease`, renew with `troll_renew` while needed, and finish with `troll_release`. Alternatively run `troll with -- <cmd>`: it leases a port, exports `PORT` and `TROLL_PORT` to the child, and releases it on exit.
- **Long-lived app or shared service:** use `troll_claim` for a permanent claim as a project decision. Prefer a lease when unsure. Set role `app` for an application or `service` for a shared service; a service may list `container` and `used_by`.
- Before binding a fixed port, call `troll_check`. Use `troll_list` for the overview and drift.
- Renewing or releasing a lease requires its `leased_at`, from the lease reply, `troll_check`, or `troll_list`.
- After a cancelled, timed-out or failed call, wait for the registry lock timeout (10 seconds by default), then read the port with `troll_check` or `troll_list` before retrying. A negative snapshot is uncertain: the call may still reach the lock later. Check again later and prefer renewing or releasing a lease found there to issuing a second lease.
- Never hand-write or edit a claim file or `registry.toml`; troll owns the registry.

Without MCP, use `troll lease --json`, `troll check --json`, and `troll with -- <cmd>`; consult `troll --help` for arguments and other commands.
