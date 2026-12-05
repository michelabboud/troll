# troll: agent guide

troll manages TCP port claims and leases on one machine. It also shows live listeners and their owners.

- **Ephemeral ports.** Tests and any throwaway server that can report its assigned port bind port 0, read back the port the OS chose, and register nothing.
- **Leases.** Use a lease (or `troll with`) for a temporary process that needs its port number before it starts and must be reachable by a person or another process.
- **Permanent claims.** Make a claim as a project decision for a long-lived app or shared service.

For a new project that needs several permanent ports, use `troll app reserve demo --components frontend,backend,db:service`. Run `troll env demo` for `PORT_<COMPONENT>` assignments. Use `troll with --group frontend,backend -- your-dev-stack` for a temporary stack.

If unsure between a lease and a claim, use a lease. If unsure whether you need the port number in advance, bind port 0.

Use `troll with -- your-dev-server` to lease a port and set the child's `PORT` and `TROLL_PORT`. Troll attempts to release the lease after the child exits. The child owns standard output. With `--json`, troll writes its diagnostics to standard error. Never hand-write a registry or claim file. Mark shared backend services with `--role service`, record their users with `--used-by`, and use `--force-shared` only after confirming the claim and reviewing its dependents. Ordinary apps use the default `app` role.

For manual leases, keep the `port` and `leased_at` from your own `troll lease --json` or MCP lease reply. Pass both when renewing or releasing. A port lookup can show someone else's replacement lease. If you no longer have your lease's timestamp, let it expire without renewing or releasing it. Release leaves any process on the port running.

Edit, never release and re-claim. Editing keeps the port allocated and preserves dependents and the original claim or lease history. Read the content tag with `troll check` and pass it as `--tag` to `troll edit` or `troll lease-edit` to guard against ordinary concurrent edits. If the tag is stale, read again and retry only if the edit still makes sense. Clear a container with `--clear-container` or `container: null` in MCP edit changes.

Set `--web /path` and optionally `--web-scheme http|https` on a permanent claim. Troll builds the local URL shown by `check` and `list` from the scheme, path, port and bind. The registry stores the web scheme and path.

Run `troll zone list` to see excluded ports and ranges. Enabled red zones block new claims, app allocations and leases. Existing conflicts stay allocated and appear in the report.

Model Context Protocol (MCP) tools `troll_edit` and `troll_lease_edit` require the tag from `troll_check`. Use `troll_app` to reserve and manage app components, `troll_zone` to manage red zones, and the `group` array on `troll_lease` for a temporary stack. Keep the returned group ID and pass it as `group` to `troll_renew` or `troll_release`, or as `--group` on the command line. Group actions use the holder that originally took the stack.

Before releasing a permanent claim, confirm it with `troll check` or `troll_check`. Pass its tag with `--if-tag` to `troll release` or send `claim: {port, tag}` to `troll_release`. App release accepts the app tag from `troll_app` with `action: "show"`. Component removal accepts the component's tag. These releases leave processes running. For a zone edit, give `troll_zone` the `label`, `tag` from `list`, and the `ports` or `reason` you want to change. Zone removal also accepts the tag.

Use `--json` for machine-readable results. Set `LEASE_PORT` and `LEASED_AT`
to the values from your own lease reply.

```sh
troll claim 8123 --project demo --service web --json
troll lease --project demo --purpose preview --json
troll with --project demo --purpose preview --json -- your-dev-server
troll renew "$LEASE_PORT" --leased-at "$LEASED_AT" --for 1h --json
troll release "$LEASE_PORT" --leased-at "$LEASED_AT" --json
troll check 8123 --json
troll list --drift --json
troll doctor --json
troll sweep --dry-run --json
troll serve --port 7201 --json
```

Registry command exit codes are 0 for success, 1 for failure, 2 for usage errors, 3 for refusal, and 4 for a registry lock timeout. After spawning, `troll with` normally returns the child's code. Run `troll --llm-guide --full` for the manual and see `docs/guides/json-output.md` in the troll repository for every response field.

If `troll init` or `troll init --yes` finds an older service with an unknown startup registry at a candidate port, it exits 3 (`ServiceIdentityUnknown`) without changing configuration, claims or a unit, or activating the service. It may create an empty registry lock file. In a terminal, stop the reported process (with `systemctl --user stop troll.service` if it runs as the installed unit), run interactive `troll init` and enter the reported port at the service port prompt to keep it, then start the dashboard again with the upgraded troll using its original command. If init refuses that port (for example because it is inside the lease range), restart the old dashboard with its original command and leave the port decision to the user. `init --yes` keeps an existing configuration and does not set a missing `service_port`. An agent without a terminal must leave the process running and report the refusal to the user. Init refuses the listening port when the service reports a different registry.

On Unix, SIGINT, SIGTERM or SIGHUP during startup after signal handlers are installed cancels `troll with` before spawn. It attempts to release any lease it acquired and exits with 128 plus the signal number. If release fails, run `troll release <port> --leased-at <the leased_at troll with reported>` or let the lease expire. The guarded release leaves any process on the port running.
