# troll: agent guide

troll manages TCP port claims and leases on one machine. It also shows live listeners and their owners.

- **Ephemeral ports.** Tests and any throwaway server that can report its assigned port bind port 0, read back the port the OS chose, and register nothing.
- **Leases.** Use a lease (or `troll with`) for a temporary process that needs its port number before it starts and must be reachable by a person or another process.
- **Permanent claims.** Make a claim as a project decision for a long-lived app or shared service.

If unsure between a lease and a claim, use a lease. If unsure whether you need the port number in advance, bind port 0.

Use `troll with -- your-dev-server` to lease a port, set the child's `PORT` and `TROLL_PORT`, and release the lease after the child exits. The child owns standard output. With `--json`, troll writes its diagnostics to standard error. Never hand-write a registry or claim file. Mark shared backend services with `--role service`, record their users with `--used-by`, and release a service with dependents only when appropriate using `--force-shared`. Ordinary apps use the default `app` role.

For manual leases, keep the `leased_at` from your own `troll lease --json` or MCP lease reply. Pass it when renewing or releasing. A port lookup can show someone else's replacement lease. If you no longer have your lease's timestamp, let it expire without renewing or releasing it.

Use `--json` for machine-readable results (examples use illustrative ports):

```sh
troll claim 8123 --project demo --service web --json
troll lease --project demo --purpose preview --json
troll with --project demo --purpose preview --json -- your-dev-server
troll renew 20000 --leased-at "$LEASED_AT" --for 1h --json
troll release 20000 --leased-at "$LEASED_AT" --json
troll check 8123 --json
troll list --drift --json
troll doctor --json
troll sweep --dry-run --json
troll serve --port 8123 --json
```

Registry command exit codes are 0 for success, 1 for failure, 2 for usage errors, 3 for refusal, and 4 for a registry lock timeout. After spawning, `troll with` normally returns the child's code. Run `troll --llm-guide --full` for the manual and see `docs/guides/json-output.md` in the troll repository for every response field.

If interactive `troll init` reports that a running service's startup registry is unknown, it keeps the configured service port and existing claim. Restart the service with `systemctl --user restart troll.service` and rerun `troll init` to verify its registry. Init refuses the listening port when the service reports a different registry.

On Unix, SIGINT, SIGTERM or SIGHUP during startup after signal handlers are installed cancels `troll with` before spawn. It releases any lease it acquired and exits with 128 plus the signal number. If release fails, run `troll release <port> --leased-at <the leased_at troll with reported>` or let the lease expire.
