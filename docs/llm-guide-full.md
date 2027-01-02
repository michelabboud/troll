# troll: full manual

troll manages permanent TCP and UDP port claims and expiring leases for one machine and reports live TCP and UDP listeners (with passive read-only Docker/Podman container attribution when proxy listeners are present).

- **Ephemeral ports.** Tests and any throwaway server that can report its assigned port bind port 0, read back the port the OS chose, and register nothing.
- **Leases.** Use a lease (or `troll with`) for a temporary process that needs its port number before it starts and must be reachable by a person or another process.
- **Permanent claims.** Make a claim as a project decision for a long-lived app or shared service.

If unsure between a lease and a claim, use a lease. If unsure whether you need the port number in advance, bind port 0.

Use troll commands to change the registry. If you are an agent and find a port held by two or more entries, report the duplicate to the maintainer. The maintainer can identify the registry and the duplicate entry to repair, preserve the registry and its backup, then repair that entry under the registry's write lock. Keep other entries and running processes in place. Permanent apps and shared services use the same registry. Set `--role service` and `--used-by` for shared services. See [release](#release) for the shared-service guard.

## Global options

`-h` or `--help` shows house help; a subcommand's `--help` shows clap help. `-V` or `--version` prints the version. `--llm-guide` prints the short embedded guide; add `--full` for this manual. Guides and help are plain text even with `--json`. `--json` before or after a command selects machine-readable output. `--color auto|always|never` and `--no-ansi-colors` (aliases `--no-color`, `--no-colors`) control ANSI color for help, tables, status text, and wizard cards. `TROLL_OUTPUT=auto|plain|human` overrides automatic mode detection. In auto mode, troll emits styled ANSI output only on an interactive terminal when `NO_COLOR` is unset or empty, `TERM` is not `dumb`, and no agent/CI marker (`CLAUDECODE`, `GEMINI_CLI`, `CURSOR_AGENT`, `CI`) is set; piped output and detected agent/CI environments receive clean raw text with zero ANSI escapes. Guides never contain colour codes.

Registry and inspection commands with `--json` return one JSON object with `schema: 1`, including on failure. Command errors include an error object on standard output and a diagnostic on standard error. `import-legacy --apply --json` is an exception. It prints the report on standard output and the apply result or any later error on standard error. `doctor` returns its report on check failure or lock timeout. `troll with` emits its JSON on standard error. Help and version are plain text. Listener probing and `setup service` support Linux, macOS, and Windows. See the [JSON output guide](guides/json-output.md) for fields, examples, and error kinds.

## claim

`troll claim <port> --project P --service S [--proto tcp|udp] [--bind ADDRESS] [--role app|service] [--container C] [--used-by P,...] [--component NAME] [--web PATH] [--web-scheme http|https] [--json]` registers a permanent claim. Protocol defaults to `tcp`, bind to `127.0.0.1`, role to `app`. TCP and UDP occupy distinct port namespaces, so the same port number can hold both a TCP and a UDP claim. Human output confirms the claim; JSON returns the entry. Holder identity comes from nonempty `TROLL_HOLDER`, then `USER`, then `unknown`.

Before choosing a new fixed port, use `troll check <port>` to confirm there
are no registrations or live listeners and `troll zone list` to check enabled
zones. Choose a free port outside those zones, the configured lease range and
the operating system's ephemeral range. See the [fixed-port check](../RUNBOOK.md#check-a-fixed-port).

Set `--component NAME` to include the port in `troll env PROJECT`. Set `--web PATH` to publish a local link in `check` and `list`. Control its scheme with `--web-scheme http|https`. The scheme defaults to `http` and the path to `/` when only a scheme is supplied. The path starts with `/`, contains only ASCII letters, digits and `._~/-`, and has at most 128 characters. Troll stores the scheme and path and builds the full URL from the claim. Links use `127.0.0.1` for IPv4 loopback and wildcard binds, and `[::1]` for IPv6 loopback and wildcard binds. Other binds omit the link.

## edit

`troll edit <port> [--proto tcp|udp] [--tag TAG] [--service S] [--role app|service] [--bind ADDRESS] [--used-by P,... | --clear-used-by] [--container C | --clear-container] [--web PATH | --no-web] [--web-scheme http|https] [--component NAME | --no-component]` edits the entry in place. Edit, never release and re-claim.

The port stays allocated throughout an edit. The original claim date, claimant and `used_by` list stay with the entry unless you edit the list. Use the tag from `troll check` to guard an edit based on an earlier read. Without `--tag`, troll reads the current tag before attempting the edit. A mismatch exits 3 and names the port. Read again and retry only if the change still makes sense. The resulting tag reflects the saved contents. Before changing a service you manage to `app`, review its claim and dependent projects with `troll check PORT --json`. Once those projects no longer use the service, clear its dependents with the reviewed tag. The claim stays allocated and its process keeps running. Changing just the web path or scheme keeps the other field when the entry has a web link.

Before clearing a container, web link or component label, confirm the claim you manage
and the field to clear with `troll check PORT --json`, then supply its reviewed tag.

## lease

For recoverable allocations pass `--request-id` with 32 random lowercase
hex digits (`request_id` on HTTP and MCP). Retry the identical request with
that ID after a lost reply. A successful replay returns the same unchanged
unexpired lease or stack. Keep the receipt files alongside the registry.

`troll lease --project P --purpose S [--proto tcp|udp] [--for DURATION] [--pid N] [--bind ADDRESS] [--pool NAME] [--group a,b,...] [--json]` reserves an available port. For a single lease, human output is the port and newline, and JSON returns the lease. Protocol defaults to `tcp` and bind to `127.0.0.1`. Duration defaults to `lease_default`, and cannot exceed `lease_max`. Pass `--pool NAME` to allocate within a named sub-range defined under `[pools]` in `config.toml`. The optional PID informs lease state; it is not signalled.

Keep the `leased_at` from your own `troll lease --json` or MCP lease reply for renew or release. A port lookup shows the current lease, which may belong to someone else. If you no longer have your lease's timestamp, let it expire without renewing or releasing it.

With `--group`, troll acquires one port per component in one update. Human output prints `PORT_<COMPONENT>=N` assignments on standard output and the group ID on standard error. JSON returns the `group` ID, `leases`, and whether the ports are `contiguous`. Keep the returned ID and member list for the [group release check](#release).

## lease-edit

`troll lease-edit <port> [--proto tcp|udp] [--tag TAG] [--purpose P] [--for DURATION]` edits a lease in place, preserving its original `leased_at` and holder. `--for` resets expiry from now, capped at `lease_max`. Omit it to keep the existing expiry. `--expires-in` is an alias for `--for`. Compare the current `troll check PORT --json` lease to your own lease reply, including port, protocol, bind, project, holder and `leased_at`. Leave an unverifiable lease alone. Review its purpose and expiry and pass its current tag with `--tag`. Repeat the comparison after a stale result.

## renew

`troll renew <port> [--proto tcp|udp] [--for DURATION] [--leased-at <RFC 3339>] [--json]` resets a lease's expiry from now. Human output confirms its new expiry; JSON returns the updated lease.

## release

`troll release <port> [--proto tcp|udp] [--force-shared] [--leased-at <RFC 3339>] [--if-tag TAG] [--json]` removes a claim or lease and leaves any process on the port running. Any local user of the account can release a claim. A service listing dependents requires `--force-shared`. Human output confirms removal, and JSON returns the removed entry and tier. Use the lease tag with the original `--leased-at` to release only the reviewed lease. A tag can select one bind. Multiple unresolved matches are refused.

## history

`troll history [list | show <ID> | restore <ID>] [--json]` inspects and restores apps, permanent claims, components, leases, and lease groups removed within the last 30 days. Removed entries are written to `history.toml` under `registry.lock` and pruned automatically after 30 days. `troll history restore <ID>` restores all ports of the entry atomically under the lock after checking that every port is free and outside enabled red zones.

For either command, `--leased-at` limits the operation to the lease with that exact start time. Pass the timestamp from your own lease reply. A different start time returns `Changed` (exit 3), and a malformed timestamp returns `Usage` (exit 2). The flag uses the same [RFC 3339 format](guides/json-output.md#json-endpoints) as the HTTP and MCP APIs. If omitted, renew acts on the current lease. CLI release searches both tiers by default. To release a permanent claim you manage, first confirm the claim and its dependents with `troll check PORT --json` and pass its current tag with `--if-tag`. Review any dependent projects before adding `--force-shared`. Any process on the port keeps running.

Use `troll renew --group ID [--for DURATION] [--if-tag GROUP_TAG]` or `troll release --group ID [--if-tag GROUP_TAG]` with the ID from your stack's lease reply to act on the whole group under the original holder. Compare the group's current members in `troll list --json` with your own stack before acting. Group release leaves every process running. Group renew applies the same default duration and maximum as single renew. Supply either a port or a group ID. `--leased-at` and `--force-shared` are for individual ports.

## with

`troll with [--project P] [--purpose S] [--proto tcp|udp] [--for DURATION] [--heartbeat] [--group a,b,...] [--json] -- <command...>` leases an available port before starting the command and makes the port available to it as `PORT` and `TROLL_PORT`. The child inherits all three standard streams. troll sends its diagnostics to standard error, as one JSON object per line when `--json` is set. The JSON guide describes the [lifecycle events](guides/json-output.md#with). Pass `--heartbeat` to renew the lease periodically while the child runs; renewals never extend past `lease_max` from the original lease start time.

Use `troll with --group frontend,backend -- your-dev-stack` for a temporary stack. It exports one variable per component, such as `PORT_FRONTEND` and `PORT_BACKEND`, plus `TROLL_GROUP`. When the child exits, Troll attempts to release the leases that invocation acquired.

The project defaults to the nearest Git marker or to the current folder if none is found. A `.git` file must point to an existing Git directory via `gitdir:`. Troll checks for `HEAD` there and for `objects` and `refs` under the Git directory or its shared `commondir`. Path spaces are significant. The search checks the current folder and stops before examining any ceiling above it. A ceiling equal to the current folder is ignored. Only absolute ceilings count, and symlinks are resolved for entries before the first empty entry; later entries are compared literally. troll uses the folder's basename, lowercases ASCII letters, replaces characters outside `[a-z0-9._-]` with hyphens and limits it to 64 characters. The purpose defaults to the command's basename, with control characters replaced by spaces and a limit of 120 characters. Missing basenames default to `unknown`. The holder uses `TROLL_HOLDER`, then `USER`, then `unknown`. The lease uses `lease_default` and tracks troll's own process ID.

On GNU/Linux use glibc 2.24 or later. Choose a known executable or specify
the interpreter explicitly for scripts. Older glibc versions may hand a file
without an interpreter line to the shell. Troll does not probe the libc version.
On Linux the supervisor checks the inherited signal mask when procfs permits
it. A detected block on SIGINT, SIGTERM or SIGHUP prevents allocation.
Configure the launcher to leave all three signals unblocked.

Keep reading standard error. Supervision queues diagnostics separately, so
some can be lost if the reader stalls. The child still shares standard error
and can block on its own writes. When an allocation is visible but its
durability is uncertain, Troll skips launch and attempts to release that
allocation by identity. Inspect the registry before retrying.

On Unix, a SIGINT, SIGTERM or SIGHUP that troll sees at its final startup check cancels startup. On cancellation, troll attempts to release any lease it acquired and exits with 128 plus the received signal number. A signal arriving around spawn can leave the child running under troll's supervision. To interrupt it, verify that your own `troll with` invocation is still the foreground job in its dedicated terminal, then press Ctrl-C there. This signals that foreground job and leaves unrelated jobs running. Once started, troll waits for the child and attempts to release its lease after exit. It forwards SIGTERM to its own child. It also forwards SIGINT and SIGHUP when outside the terminal's foreground group. With terminal input in the foreground, Ctrl-C reaches the child through the terminal. Troll forwards received signals unchanged, without escalation. The command exits with the child's exit code or 128 plus its terminating signal. A lease refusal exits 3 before spawn. A spawn error triggers a lease release attempt and exits 127.

A release failure prints the original lease's port, bind, holder, holder PID and lease time. The JSON `finished` event includes the original lease in `release.lease` when `release.result` is `failed`. Use the port and `leased_at` reported by your own invocation in `troll release <port> --leased-at <leased_at>`, or let the lease expire. The guarded release leaves any process on the port running. A release failure changes a successful child exit to exit 1 and preserves any nonzero exit.

## namespaces

On Linux, `troll namespaces [--json]` explicitly requests a read-only view of
visible network namespaces outside the host view. Visibility depends on
process permissions. Results stay separate from host listener enrichment
and allocation decisions. The command creates no claims.

## check

`troll check <port> [--proto tcp|udp] [--json]` reports claims, leases and observed listeners for the selected protocol (default `tcp`). The verdict is `free`, `claimed`, or `in use`. Human output describes the verdict and entries, and JSON contains the verdict and arrays. Each entry reports its tag. Eligible permanent claims also include a local `link` in JSON and human output. All three verdicts exit 0. A partially readable listener may establish `in use` with no listener details. If unreadable rows prevent a verdict for a port with no known listener, the command reports `Probe` and exits 1.

## explain

`troll explain <port> [--proto tcp|udp] [--json]` combines registry state, live listeners (with passive container attribution when present), detected service identity, process files, matching red zones, any operating-system excluded port range (`os_excluded_range`, e.g., Windows Hyper-V/WinNAT TCP/UDP blocks), 30-day removal history for that port, and a recommended next step into one view. It exits 0 for free, claimed, and in-use ports.

## list

`troll list [--proto all|tcp|udp] [--include-ephemeral-udp] [--kind ours|system|third-party] [--role app|service] [--drift] [--json]` groups services, apps, leases and unregistered listeners. Human output is a table, and JSON contains the grouped rows and listeners. `--proto` defaults to `all`. Unregistered ephemeral-range UDP sockets are hidden by default to avoid noise from DNS/QUIC clients; pass `--include-ephemeral-udp` to show them (claimed or leased UDP ports are always shown). Kind filters listeners and matching entries, and role filters permanent entries. A row's bind status is `unknown` when no parsed listener overlaps it and the scan has unreadable rows or a partial listener on its port. A lease whose required port check fails has state `unknown`.

`--drift` shows unclaimed listeners, silent claims and leases whose expiry falls within the next two hours. Its kind filter applies to unclaimed listeners, and its role filter applies to silent permanent entries. Leases remain visible under either filter. Counts describe the filtered lists.

Registry entries include their tags and any eligible local web links. Both forms warn on an incomplete scan and report `complete` and `skipped_rows` in JSON. `skipped_rows` counts malformed TCP table rows before filters. When it is nonzero, `complete` is `false` and the listener lists can omit sockets.

## zone

Red zones reserve ports in troll's allocation policy. They do not change the system or firewall. Use these commands to manage them.

- `troll zone add LABEL --ports 0-1023,8080 [--proto tcp|udp] [--reason R] [--disabled]`
- `troll zone list`
- `troll zone enable LABEL` or `troll zone disable LABEL`
- `troll zone edit LABEL [--ports 0-1023,8080] [--proto tcp|udp | --all-protos] [--reason R | --no-reason]`
- `troll zone remove LABEL [--if-tag TAG]` removes a named policy entry.

Before enabling, disabling or removing a zone you manage, replacing its ranges or
clearing its reason, use `troll zone list --json` to confirm its label,
ranges, state and relevant fields. Always send the reviewed tag with
`--if-tag` for removal. CLI edits and toggles take the label without a tag.
Where another writer may change that label, use the console's tagged edit
or toggle. These changes leave existing allocations and processes
in place.

A zone accepts single port numbers and inclusive ranges. Zone labels allow 1–64 ASCII characters from `[A-Za-z0-9._-]` (rejecting `.` and `..` on creation); display casing is preserved while duplicate checks and lookups match case-insensitively on the lowercase canonical key. An enabled zone blocks new claims, app allocations and leases on those ports. A refusal for a specified port names the zone. The results show conflicts with existing claims and leases, which stay allocated. Use `troll list --drift` or `troll doctor` to see those conflicts again.

## app

An app groups all permanent entries under the same project name, including older claims without a component label. Before choosing a pin, use the [fixed-port check](../RUNBOOK.md#check-a-fixed-port) to review allocations and live listeners with `troll check <port>` and enabled zones with `troll zone list`. Choose a free port outside enabled zones, the lease range and the operating system's ephemeral range.

For a new project needing several permanent ports, use `troll app reserve demo --components frontend,backend,pgdb:service,dns:service/udp [--port backend=8100] [--bind ADDRESS]`. Names are 1–32 lowercase ASCII letters, digits or hyphens. The `:service` suffix sets the role, and an optional `/tcp` or `/udp` suffix sets the protocol (default `tcp`). Each `--port COMPONENT=PORT` pins one component. The app reservation rechecks allocations and enabled zones for pins under the registry write lock. Troll reserves every component together and reports whether the automatically assigned ports are contiguous. The default app range is 10000–19999.

- `troll app list` and `troll app show APP` show project membership with tags for the app and each member.
- `troll app add APP --components ...` adds ports using the same allocation options.
- `troll app edit APP COMPONENT [edit options]` edits the matching permanent entry using the same tag rules as `edit`.
- `troll app remove APP COMPONENT [--force-shared] [--if-tag TAG]` releases one component and leaves any process on its port running. Use `troll app show` to confirm the component you manage, review any dependents before forcing, and always send its tag.
- `troll app release APP --confirm APP [--if-tag TAG]` releases the entire app when the names match and there are no external dependents. Confirm you manage every member shown by `troll app show`, including unlabeled members, and always send the app tag. All processes keep running.

## parking

Use `troll parking list` to see saved components. Parking frees reservations
and retains component definitions without touching listeners. The first save
requires registry schema 4. Upgrade all registry writers first.

Run `troll parking preview APP --action park --json` and review every entry.
Use `troll parking park APP --expected-tag TAG` with that receipt. To restore,
save the JSON output of `troll parking preview APP --action reactivate --json`
to a new private file and review it before `troll parking reactivate APP
--preview FILE`. Only add `--confirm-replacements` after reviewing changed
ports. Release removes active and saved components. Preview with
`--action release`, then pass `--expected-tag TAG --confirm APP` to
`troll parking release APP`. Repeat the same selection flags at both steps.
Use `--scope claims` to exclude leases, or `--id ID` for a saved component.

## env

`troll env APP [--write PATH]` prints `PORT_<COMPONENT>=N` assignments for a shell or `.env` file. Component names become uppercase and hyphens become underscores. With `--write PATH`, Troll atomically updates matching `PORT_<COMPONENT>=...` lines in place (preserving comments, blank lines, `export ` prefixes, CRLF endings, and unrelated variables), appends any missing entries, and refuses symlinks or directories. With `--json`, `variables` contains the name and port pairs (plus `written` when `--write` is used). Entries without a component are reported on standard error.

## sync

`troll sync [--file PATH] [--dry-run] [--write-env PATH] [--json]` reads a declarative `troll.toml` manifest (defaulting to `./troll.toml`) and idempotently reserves any missing components for its declared `app` in one atomic locked update. Existing components matching the manifest's protocol (and optional pinned `port`) are kept; mismatched pins or protocols are refused cleanly without touching existing claims or running processes. With `--dry-run`, Troll previews what would be created or kept without modifying the registry. With `--write-env PATH` (outside `--dry-run`), Troll also writes or updates `PORT_<COMPONENT>=N` lines into the target `.env` file atomically.

A `troll.toml` manifest declares `app`, an optional default `bind`, and a `[ports.<component>]` table where each component accepts optional `role` (`app` or `service`), `proto` (`tcp` or `udp`), `port`, `service`, `bind`, `container`, `used_by`, `web`, and `web_scheme`.

## sweep

`troll sweep [--dry-run] [--json]` removes reclaimable leases. A dry run previews them and preserves the registry and backup. It may create a lock file in an existing home. `check`, `list` and `sweep --dry-run` leave a missing registry home absent. Human output lists removed or prospective ports and retained overdue or unknown leases, and JSON returns the corresponding entries. Before an applying CLI sweep, verify that you manage the entire selected registry and review the dry run. The CLI reevaluates all leases when it runs. Use the console or the [HTTP sweep](guides/json-output.md#read-the-registry-and-preview-or-run-a-sweep) with the reviewed identities to limit the scope. All forms leave permanent claims and processes in place.

## init

`troll init [--yes [--service]] [--json]` confirms the configuration, registry and state locations, proposes an inclusive lease range of 20000–24999 on a fresh install, and claims the dashboard port as a permanent service entry for project `troll` and service `troll serve`. It looks for an unclaimed, silent service port starting at 7201 on a fresh registry. Both suggestions and manual choices exclude enabled zones, the configured lease range and the known operating-system ephemeral range. Port 7201 is only a default suggestion. If searching from the configured port reaches 65535 without a candidate, the search continues from 7201 through the lower ports it has yet to check. If the search finds no candidate, interactive init prompts for a manual port and a fresh `--yes` init returns `NoServicePort`.

Init detects a running service when `serve.status` in the selected state home matches the current boot, process start time, listener PID and port. It refuses to include that port in a lease range even when the port has no claim. Reusing the listening port requires troll's permanent service claim (`project: "troll"`, `service: "troll serve"`, `role: "service"`, `bind: "127.0.0.1"`) and a recorded `registry_home` that matches the canonical path of the selected registry. A recorded `registry_home` for a different registry causes init to refuse the listening port.

If a verified service has no recorded `registry_home` and is listening on the configured port, an existing service claim, or a port init would select, both interactive init and `init --yes` return `ServiceIdentityUnknown` (exit 3). Init may create an empty registry lock file. Report the port and PID to the operator and leave the service running. The operator can verify ownership and startup registry from the original launch details before following the [runbook recovery procedure](../RUNBOOK.md#recover-a-service-with-unknown-startup-identity). `init --yes` keeps an existing configuration.

Before accepting a wizard replacement of `config.toml`, verify the exact file and its registry, review the proposed changes and keep a copy. The wizard writes the new configuration after the final confirmation. It retains the other supported settings, and a running service keeps its startup settings.

If the saved service port is inside an enabled zone, the wizard names the zone and offers a replacement. Review the saved and proposed ports for the verified configuration and registry before accepting. `init --yes` returns `InZone` when it checks that port. If a config edit is detected before the registry update is published, init returns `ConfigChanged` without publishing the claim or zone. If saving the configuration fails after the registry update, init returns `SetupIo` and reports guarded undo commands for entries it created. Before using them, verify the registry and the claim or zone against that invocation's report. The commands leave other entries and all processes in place.

Use `--yes` for defaults without a terminal. It keeps an existing `config.toml` byte for byte and skips registry changes. Adding `--service` also installs the user unit. Before using either install path on an existing unit, review it as described under [setup](#setup). Decline the interactive wizard's activation prompt and use the [runbook activation preflight](../RUNBOOK.md#activate-a-systemd-user-service) for the installed unit. The automatic sweep evaluates the whole registry the process actually opens and preserves permanent claims, active, overdue and unknown leases, and all processes. If the wizard ran activation, a systemctl failure is reported with its status and the installed configuration is usable. Interactive prompts go to standard error. `--json` alone still requires terminal input.

## skills

Use `troll skills status --json` for clients on PATH without launching them.
Use `troll skills list --all --json` for the full catalog including exports.
Filter by `detected`. The display flag `--all` keeps automatic writes scoped
to detected clients. The selector `--host all` also targets absent clients. `troll skills install` installs standalone skills for detected
hosts. `troll skills upgrade` updates older managed copies. Select
`--host codex` or `--host claude` for one client. Restart the host session.
Existing plugin registrations and MCP settings remain untouched.

## setup

`troll setup service [--force] [--json]` installs a user background service definition for `troll serve`:
- **Linux**: `systemd/user/troll.service` under the setup process's absolute `XDG_CONFIG_HOME`, or `.config` under its absolute `HOME`. Setup returns `InvalidExecutablePath` (exit 3) for executable paths containing quotes, backslashes, control characters or the glob characters `*`, `?` and `[`. Spaces and literal percent signs are supported.
- **macOS**: `~/Library/LaunchAgents/io.troll.serve.plist` (XML property list with `RunAtLoad`, `KeepAlive` on non-zero exit, and optional `XDG_CONFIG_HOME`/`XDG_STATE_HOME` environment entries), printing `launchctl bootstrap gui/$(id -u) ...`.
- **Windows**: `troll-serve-task.xml` in troll's state directory (`%LOCALAPPDATA%\troll` or `$XDG_STATE_HOME/troll`) with `LeastPrivilege`, `LogonTrigger`, and `RestartOnFailure`, printing `schtasks /Create /TN troll-serve /XML ...` and `schtasks /Run /TN troll-serve`.

The unit installed by setup or init pins the resolved absolute `XDG_CONFIG_HOME` and `XDG_STATE_HOME` bases with `Environment=` lines. When the corresponding variable is unset or relative, the assignment uses `$HOME/.config` or `$HOME/.local/state`. The unit C-escapes control characters, quotes and backslashes and doubles percent signs. A value with a NUL or UTF-8 that systemd rejects, including Unicode noncharacters, returns `SetupIo` (exit 1). When `XDG_CONFIG_HOME` is set, setup includes a `note` in the human and JSON results. The systemd user manager reads units from its own config home, so it may need the unit under `~/.config/systemd/user`.

Setup and init take the first branch that applies, and report a status only once the write succeeded. Nothing at the path: published by hard link, `written`, and `UnitExists` if an entry appears there first. Contents equal to the current template: kept, `unchanged`, nothing written — the comparison reads through a symlink, so a matching link is kept too, and `--force` does not change this branch. A differing **regular** file whose bytes exactly match a 0.0.33 rendering for the same executable: replaced, `updated`; a symlink never qualifies, because the check tests the path's own entry rather than the target, and in that earlier unit either, both or neither XDG assignment may appear while those that do must match the currently resolved absolute bases. Anything else: `UnitExists` (exit 3) without `--force`, replaced and reported `written` with it. So `written` covers the first branch and the last, and any other inspection or write failure is `SetupIo` with nothing published.

Before updating or using `troll setup service --force`, resolve the exact unit path above, following any symlinked parent directories. Inspect the destination entry and its contents, including any symlink, and preserve what you need. A forced replacement writes the generated unit at that path, by rename; `path_resolution(7)` and `rename(2)` are where to read what that does when the entry is a symlink or a parent directory is one.

Example command strings printed by setup are `systemctl --user daemon-reload` and `systemctl --user enable --now troll.service`. A manager reload affects all user units. Review that scope with the [runbook activation preflight](../RUNBOOK.md#activate-a-systemd-user-service) before reloading, enabling or starting the unit. The automatic sweep evaluates the whole registry the launched process opens and preserves permanent claims, active, overdue and unknown leases, and all processes.

Use `troll setup claude [--force] [--json]` or `troll setup codex [--force] [--json]`
for a local plugin marketplace.

Find the package directory before running setup. Use the setup process's
absolute `XDG_DATA_HOME` when set. Otherwise use `$HOME/.local/share` on Linux,
`$HOME/Library/Application Support` on macOS or `%APPDATA%` on Windows.
Append `troll/plugins/claude` or `troll/plugins/codex`. Verify the resolved
data location belongs to the intended account. Inspect all five paths and
their parents, preserving any local edits. Keep other writers away throughout
setup. Troll rejects symlinks in the package tree and requires existing
destination files to be regular files, even with `--force`.

Use the [package path table](guides/json-output.md#setup-claude-and-setup-codex)
for the selected host. Setup can create missing directories and stage files
next to their destinations. A differing file causes `PluginExists` (exit 3)
at preflight unless you specify `--force`. Matching files stay unchanged.
A later failure during publication can leave a partial package.

Setup itself leaves host registrations alone. Check the reported directory
and all five files again before using the printed commands. Confirm the
host account and configuration scope. Inspect existing registrations for
`troll-local` and `troll@troll-local`. If either points elsewhere, stop and
resolve the name conflict without replacing someone else's registration.

The first host command adds the local marketplace to the host's sources.
Confirm it points to the reviewed directory before the second command,
which installs the plugin and makes its skill and MCP configuration available
to that host. Preserve other registrations and running services. Verify that
the host's PATH resolves `troll` to the intended binary and that it selects
your registry. Start a fresh host session to use the plugin.

## upgrade

Run `troll upgrade --check --json` to compare the installed version with the
latest stable GitHub release without changing files. Use `troll upgrade` for
interactive confirmation or `troll upgrade --yes` for unattended installation.
A newer local build stays in place. Use `--standalone` only for a manually
installed user binary outside the usual install directory.

Homebrew and Cargo installations use their own package managers. Cargo
installs the matching crates.io version, including for a local path install.
Standalone installs require curl, tar and a SHA-256 tool. The release must be
available through the selected channel. The CLI saves the executable and
available configuration and registry files under the Troll state directory
in `upgrades/`. Keep these private. Only a verified active service restarts.
Refresh dashboard sessions afterwards. If activation fails, Troll attempts
to restore the old executable and service. Registry files remain untouched.
Check the error for recovery instructions if Cargo metadata differs or a
newer Homebrew keg remains installed.

## doctor

`troll doctor [--json]` checks configuration, ranges (including OS-excluded TCP port blocks when present), registry, locking, hard links, listener probe, service state and drift counts. The service row reads `serve.status` without opening `serve.lock`. It reports `running on port P` when the current boot ID matches and the OS process probe confirms a live PID with the recorded start time, `not running` when the file is absent, and `not running (stale status file)` when the boot ID differs, the PID is dead, or the start time differs. An unreadable or malformed file, an unreadable boot ID, or a process probe error produces a warning naming `serve.status`.

Doctor warns about duplicate port numbers and drift counts computed from partial scans. An immediately busy lock during the registry locking self-test produces a warning. Warnings alone exit 0. Failed checks exit 1. A registry read that times out waiting for the lock exits 4 after printing the full report.

## import-legacy

Run `troll import-legacy <dir> [--dry-run | --apply] [--json]` to preview or
import a folder of old claims. The default is a dry run. It scans the files
directly in the folder and supports TOML claim arrays, flat records, named
tables, Markdown port bullets and JSON harness records. It skips `README.md`
and reports unreadable files and malformed rows with their source locations.

In fence-free Markdown, claims are column-0 `- **PORT** — …` bullets.
Indented bullets are ignored. A code-fence marker excludes the whole file from
automatic import. Each bullet whose port token is a standalone decimal number
gets its own unparseable entry, even if the number is not a valid port, such as
`65536`. A token that is not a standalone number, such as `8125oops`, gets no
entry of its own. A fenced file with no such bullet is reported once as a whole.
Only ports in 1–32767 dispute other claims.

A port in 1–32767 can be a permanent candidate. The report lists released
claims, ports at or above 32768 and claims with a dead or reused recorded
process ID as dead. If the process probe cannot establish liveness, the
candidate carries the probe error for review. Duplicate candidates for one
port form a conflict. An invalid row with a readable port for a live claim
appears under `invalid_claimants` and withholds the port when there is at
least one valid candidate on the port or there are at least two invalid
claimants. A single invalid row without a valid legacy candidate is listed
only as unparseable, even if the port has an existing registry entry, and
apply writes nothing for that row. With a single valid candidate and no
invalid claimant, an existing permanent entry with the same project and
service is reported as already registered. Other allocations on that port
are conflicts.

The report also lists classified legacy claims whose port has a TCP listener
inside the configured lease range (`live_lease_range_claims`). If the listener
check fails for an in-range port, the report lists the claim under
`unknown_lease_range_claims` with the probe error. These entries can also
appear in their original import categories.

Review the report before using `--apply`. It writes all eligible candidates in
one locked update, preserving recorded calendar dates and using today's UTC
date when missing. If an allocation or validation check fails under the lock,
the whole batch is refused. Keep the registry home outside the legacy folder.
The command leaves the legacy files untouched. A preview leaves the registry
and its backup intact. The store may create its coordination lock in an
existing registry home.

With `--json`, the report goes to stdout and the apply result goes to stderr.
[Report fields and examples](guides/json-output.md#import-legacy)

## serve

Open the local root for Applications or `/docs` for Swagger UI. External HTTP
and MCP access each have an independent off, read-only or read-write policy.
The dashboard uses its own token. Use the external token for API clients.


Before launching `troll serve`, complete the [startup preflight](../RUNBOOK.md#startup-preflight) for the intended launch environment. The automatic sweep evaluates the whole registry the process actually opens every `sweep_interval` (default one hour, maximum seven days). It preserves permanent claims, active, overdue and unknown leases, and all processes.

`troll serve [--port N] [--bind 127.0.0.1] [--json]` serves the [browser console](guides/console.md) at `GET /` and the local HTTP API. The service uses `service_port` from the config when `--port` is omitted. Pass `--port 0` for an operating-system-assigned port. Only one service can run per state directory. The bound address is announced on standard error, as a `listening` event with `--json`. Use `GET /healthz` to check the verified listener. When standard error stalls and the log queue fills, the service drops ordinary log lines and reports how many when output resumes. SIGINT and SIGTERM allow up to 10 seconds for graceful shutdown.

After acquiring `serve.lock` and binding, the service atomically writes `serve.status` in the resolved state directory (`$XDG_STATE_HOME/troll` when absolute, or `$HOME/.local/state/troll` on Linux, `$HOME/Library/Application Support/troll` on macOS, `%LOCALAPPDATA%\troll` on Windows). It writes private JSON (mode 0600 on Unix) with `schema: 1`, `pid`, `start_time` (OS process start token from `/proc` on Linux, `ps` on macOS, or CIM on Windows), `boot_id` (Linux `boot_id`, macOS `kern.bootsessionuuid`, or Windows CIM `LastBootUpTime`), the actual bound `port`, and the canonical `registry_home` selected at startup, when troll can both resolve and represent that path. `registry_home` is optional in the payload and can be absent from a status file written by any version, not only an older one: resolution can fail along the path, and a path that resolves but is not valid UTF-8 cannot go into JSON and is omitted too. An absent field means the startup registry is unknown, whatever wrote the file, and the unknown-identity guidance applies to a current service as much as an old one. A status file from an older binary without `boot_id` produces a warning until the service publishes a new status file. The service attempts to remove the file on graceful shutdown.

`POST`, `PATCH` and `DELETE` require exactly one `X-Troll-Token` header with the token from `$XDG_STATE_HOME/troll/serve.token` or `$HOME/.local/state/troll/serve.token`. Every write also requires one `Origin: http://127.0.0.1:<port>` header. Use `Origin: http://localhost:<port>` if the request's `Host` is `localhost`. Send `POST` and `PATCH` bodies as `application/json` within 64 KiB. Every `PATCH` requires the current entry tag in `If-Match`. A stale tag returns 412. For guarded single-lease renew or release, use the RFC 3339 `leased_at` from your own lease reply. Send it in the JSON body on renew and in the query on delete, encoding `+` as `%2B`. A mismatch in the start-time check returns `409 Changed`.

Single-lease deletion accepts optional `If-Match` with the lease's `tag`.
Stack deletion accepts optional `If-Match` with the `group_tag` from a
stack member row in `GET /api/v1/ports`. Troll compares the supplied tag
under the registry lock and returns `412 Stale` on a mismatch. The group
tag covers every member's entry tag. [Service API reference](guides/json-output.md#service)

To preview a sweep, verify the [running service and registry](../RUNBOOK.md#verify-the-running-service), set `TOKEN` to its session token and substitute its bound port for `<port>`. This preview preserves the allocations and processes.

```sh
curl -X POST 'http://127.0.0.1:<port>/api/v1/sweep' \
  -H 'Origin: http://127.0.0.1:<port>' \
  -H "X-Troll-Token: $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"dry_run":true}'
```

## mcp

Identify the client profile, account and configuration scope before adding a
Model Context Protocol server. Inspect existing `troll` entries in every
scope the client loads, including project settings and plugins. Reuse a
matching registration. Resolve a conflicting one before continuing.

Verify the executable path and version in the client's environment. Resolve
its configuration directory, `config.toml` and `registry_home` and compare
them with the registry you intend to manage. Check the client holder identity.
For a JSON client, merge only the `troll` entry into `mcpServers`, preserving
other entries and live services. Use the verified absolute path instead of
`troll` if the client's PATH is uncertain. The argument list selects standard
input and output.

```json
{"mcpServers":{"troll":{"command":"troll","args":["mcp"]}}}
```

The server works directly against the registry. Use a separate stable
allocation request ID for recovery. Omit unused tool envelope fields and
avoid repeated JSON keys.

Keep request lines within 1 MiB including the newline. Each encoded reply
is limited to 8 MiB before the newline. Use at most 16 outstanding requests
with distinct JSON-RPC IDs. Excess concurrency returns `-32000`. A supplied
`used_by` list may contain at most 256 projects. Keep draining standard
output. A blocked write ends the stream after five seconds. If a reply is
truncated or too large, check the registry before retrying a write.

Troll serves MCP `2026-07-28` and `2025-11-25`. For `2026-07-28`, send
`server/discover` to read supported versions, capabilities and server
identity. Every request carries the version and client capabilities in
`params._meta`. Clients using `2025-11-25` start with `initialize`.

- `troll_check` shows registry entries and live listeners for one port. Call it before binding a fixed port.
- `troll_list` shows the port inventory. Pass `drift: true` to see differences between the registry and live listeners.
- `troll_lease` picks the lowest free port in the configured lease range (or named `[pools]` sub-range when `pool` is supplied). When done, release the lease using its original `leased_at`. A new lease duration above the configured maximum is refused. A sweep reclaims silent expired leases and can reclaim a silent lease earlier if its supplied PID has exited. An expired lease on a listening port stays overdue. Release and sweep leave all processes running. Tests bind port 0 and never lease.
- `troll_renew` sets expiry to now plus the duration, which defaults to the configured lease duration and is capped at the configured maximum. A shorter duration can shorten a lease.
- `troll_release` releases a lease, a temporary stack or a permanent claim and leaves all processes running. Use the original lease reply for lease or stack identity as described below. Pass `if_tag` with the reviewed lease tag or stack group_tag. For claims use `claim.tag`. Confirm a permanent claim you manage with `troll_check` and pass `claim: {port, tag}`. A shared service also requires `force_shared: true` inside `claim` after you confirm its dependents.
- `troll_claim` registers a fixed port for a project's long-lived service or app. It accepts `component`, `web` (a path), and `web_scheme`.
- `troll_edit` accepts a `port`, its `tag`, and a `changes` object. Fields are `service`, `role`, `bind`, `used_by`, `clear_used_by`, `container`, `web` (a path), `web_scheme`, `no_web`, `component` and `no_component`. Every field is optional: send only the ones you are changing, and the rest of the claim is left as it is. The port and project are fixed. Before clearing a field, confirm your claim and its current value with `troll_check`. Send the reviewed tag with the change, using `container: null` for the container name.
- `troll_lease_edit` accepts a `port`, its `tag`, and optional `purpose` and `duration`. Match the lease to your original reply as described in [lease-edit](#lease-edit) before sending the current tag.
- `troll_zone` takes an `action` of `add`, `list`, `edit`, `enable`, `disable` or `remove`. Supply `label` except for `list`. For `add`, supply a `ports` array of strings such as `["0-1023", "8080"]` and optionally `reason` and `disabled`. Before changing a zone you manage, confirm its label, ranges and state with `list`. For `edit`, send its current `tag` and the replacement `ports` or `reason`. Pass `reason: null` to clear the confirmed zone's reason. Always send the reviewed tag for removal. Neither `enable` nor `disable` accepts a tag — both take the label alone, here and on the command line — so toggle by label only where you control changes to that label, and otherwise use the console or the HTTP API, which toggle with the tag. These changes leave existing allocations and processes in place.
- `troll_app` takes an `app` name and an `action` of `reserve`, `show`, `add`, `remove`, `edit` or `release`. For `reserve` and `add`, supply a `components` array and optionally `bind` and a `pins` array of `COMPONENT=PORT` strings. Follow the [app pin checks](#app), using `troll_check` for allocations and listeners and `troll_zone` with `action: "list"` for zones. For `remove` or `edit`, supply `component`. An edit requires `tag` and a `changes` object as in `troll_edit`. Before `remove` or `release`, use `show` to confirm the component you manage or every permanent member of the project, including unlabeled claims. Always send the reviewed component or app `tag`, respectively. For `release`, also repeat the app name in `confirm`. For a shared removal, review dependents before using `force_shared`. Both actions leave processes running.
- `troll_history` takes an `action` of `list`, `show` or `restore` (plus `id` for `show` and `restore`) to inspect or atomically restore claims, components, apps, leases, and stacks removed within the last 30 days. Restore refuses if any port is taken or inside an enabled red zone.

Set `group` on `troll_lease` to an array of component names for a temporary stack. Before a group action, use `troll_list` to confirm the current members match your stack. Pass its returned ID as `group` to `troll_renew` or `troll_release`. Both act on every member under the server’s holder. Release leaves all processes running. For an edit, read the entry's tag with `troll_check` first. On a stale tag, read again and retry only if the change still makes sense. Edit, never release and re-claim.

Renewing or releasing a single lease requires `port` and the `leased_at` from your own lease reply. A port
lookup shows the current lease, which may be a replacement. If you no longer
have the timestamp, let the lease expire without renewing or releasing it.
Troll checks for cancellation while waiting for the registry lock, after
acquiring it and before publication. Once publication starts, cancellation
cannot roll back a write or guarantee a reply. After cancellation, a timeout
or a lost response, check the current allocation with `troll_check` or use
`troll_list` if the port is unknown. Check again if the outcome is uncertain.
For lease or stack creation with a `request_id`, retry only with the same
arguments and the original ID. For renewal or release of a single lease,
keep the original `leased_at`. Compare the current target and reviewed tag
before retrying other changes. Leave replacement entries alone.

If a lease reply was lost without a request ID, do not renew or release any lease you find. Take
a new lease if needed and let the unknown one expire. For cleanup, use the
[scoped sweep or whole-registry procedure](#sweep). Sweeps leave permanent
claims and processes in place.

Invalid arguments to a known tool return `isError: true` with the CLI error
envelope, kind `InvalidRequest` and exit code 2, in both structured and text
content. Unknown tools and malformed call envelopes return JSON-RPC `-32602`. The rmcp SDK decodes explicit `arguments: null` and inline `requestState: null` or `inputResponses: null` as omission, so such a spec-invalid call envelope reaches the tool instead; for example, `troll_list` answers and `troll_check` returns an `InvalidRequest` tool error.

[Tool arguments and JSON replies](guides/json-output.md#mcp)

## Configuration and files

The optional configuration is `$XDG_CONFIG_HOME/troll/config.toml` when `XDG_CONFIG_HOME` is absolute. Otherwise troll uses `$HOME/.config/troll/config.toml` and requires an absolute `HOME`. An absent entry uses defaults. An unreadable entry, including a dangling symlink, or an unknown field causes an error. The following fields are available.

| Field | Default and meaning |
| --- | --- |
| `registry_home` | Config home; directory containing `registry.toml` and `registry.lock`. |
| `lease_default` | `24h`; default lease duration. |
| `lease_max` | `7d`; maximum lease duration. |
| `lease_range` | `[20000, 24999]`, inclusive, disjoint from the OS ephemeral range when known. |
| `app_range` | `[10000, 19999]`, inclusive, disjoint from the lease and OS ephemeral ranges. |
| `service_port` | No default. Written by `troll init` and used by `troll serve` when `--port` is omitted. |
| `sweep_interval` | `1h`, maximum `7d`. Interval between automatic sweeps. |
| `project_roots` | `$HOME/projects` when `HOME` is set. |
| `third_party` | `docker-proxy`, `com.docker.*`, `wslrelay`, `qemu-system-*`, `adb`. |
| `[pools]` | Optional table mapping pool names (`a-z`, `0-9`, `-`, `_`) to inclusive `[start, end]` ranges inside `lease_range`. |

If `app_range` is omitted and the default overlaps `lease_range`, troll uses the largest free span of at least 1,000 ports outside the lease range and any known operating-system ephemeral range. The lower bound is 1024 or, on Linux, the configured `ip_unprivileged_port_start` if readable and higher. Ties go to the lowest span. It reports the selected range on standard error and in `troll doctor`. If no span qualifies, set a disjoint `app_range` explicitly. An explicit range can include ports below 1024 if it passes the overlap checks. An explicit overlapping `app_range` is a startup error. If only low ports remain, keeping the saved lease range in interactive `troll init` can end the wizard before the app-range prompt. Review and back up the active `config.toml`, set an explicit disjoint `app_range` there, then run `troll doctor`. Check that your account can bind those ports.

Durations are positive integers followed by `s`, `m`, `h` or `d`. Relative `registry_home` and `project_roots` paths resolve against config home. Empty classifier arrays disable those rules. Registry changes use a lock; the first write creates no backup, and later changes write the previous registry to the backup. The lock timeout is 10 seconds. On Linux, macOS, and Windows, `lease`, `with`, and app allocation commands fail with `EphemeralRange` before accessing the registry if the OS ephemeral port range cannot be read or parsed. `doctor` reports a failed range check.

## Lease states and listener kinds

An unexpired lease with no recorded holder PID, or with a live recorded PID,
is `active` without a listener probe. For an expired lease or an unexpired
lease whose recorded PID has exited, Troll checks the port. A silent port
makes the lease `reclaimable`. A listening port leaves it `active` before
expiry and `overdue` afterward. The `unknown` state means a required probe
failed. Sweep removes only reclaimable leases and leaves every process running.

The classifier reports `ours` for a process under a configured project root (resolving linked Git worktrees to their main repository name) or for `troll serve`'s own verified listener (`project: "troll"`), `third-party` for a configured executable pattern, `system` when no owner is visible or its UID belongs to another user, and `unknown` when classification is not established. It uses the lowest-PID visible owner, checking project paths before executable names. Passive service identification enriches listener and registry rows with service category, name, web-UI hint, and service-directory manifest/config files without active network probing or reading `.env` or command-line arguments.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success. |
| 1 | Failure. |
| 2 | Usage error. |
| 3 | Operation refused. |
| 4 | Registry lock timeout. |
