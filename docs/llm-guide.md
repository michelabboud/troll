# troll: agent guide

troll manages TCP port claims and leases on one machine. It also shows live listeners and their owners.

Choose the right ticket: permanent claims are for long-lived apps and shared services; leases expire and are for ports needed before startup; tests bind port 0 and let the OS choose, without registering anything.

For a development server, lease a port and release it when finished. `troll with` will manage that lifetime in task 2.3; it is not built yet. Never hand-write a registry or claim file. Mark shared backend services with `--role service`, record their users with `--used-by`, and release a service with dependents only when appropriate using `--force-shared`; ordinary apps use the default `app` role.

Use `--json` for machine-readable results (examples use illustrative ports):

```sh
troll claim 8123 --project demo --service web --json
troll lease --project demo --purpose preview --json
troll renew 20000 --for 1h --json
troll release 20000 --json
troll check 8123 --json
troll list --json
troll sweep --dry-run --json
```

Exit codes: 0 success, 1 failure, 2 usage error, 3 refused, 4 registry lock timeout. Run `troll --llm-guide --full` for the manual and `docs/guides/json-output.md` in the troll repository for every response field.
