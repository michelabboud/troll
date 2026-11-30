# troll: agent guide

troll manages TCP port claims and leases on one machine. It also shows live listeners and their owners.

Choose the right ticket: permanent claims are for long-lived apps and shared services; leases expire and are for ports needed before startup; tests bind port 0 and let the OS choose, without registering anything.

Use `troll with -- your-dev-server` to lease a port, set the child's `PORT` and `TROLL_PORT`, and release the lease after the child exits. The child owns standard output. With `--json`, troll writes its diagnostics to standard error. Never hand-write a registry or claim file. Mark shared backend services with `--role service`, record their users with `--used-by`, and release a service with dependents only when appropriate using `--force-shared`. Ordinary apps use the default `app` role.

Use `--json` for machine-readable results (examples use illustrative ports):

```sh
troll claim 8123 --project demo --service web --json
troll lease --project demo --purpose preview --json
troll with --project demo --purpose preview --json -- your-dev-server
troll renew 20000 --for 1h --json
troll release 20000 --json
troll check 8123 --json
troll list --drift --json
troll doctor --json
troll sweep --dry-run --json
troll serve --port 8123 --json
```

Registry command exit codes are 0 for success, 1 for failure, 2 for usage errors, 3 for refusal, and 4 for a registry lock timeout. After spawning, `troll with` normally returns the child's code. Run `troll --llm-guide --full` for the manual and see `docs/guides/json-output.md` in the troll repository for every response field.

On Unix, SIGINT, SIGTERM or SIGHUP during startup after signal handlers are installed cancels `troll with` before spawn. It releases any lease it acquired and exits with 128 plus the signal number. If release fails, troll reports the original lease's identity. Check with `troll check <port> --json` that the lease identity still matches before releasing it.
