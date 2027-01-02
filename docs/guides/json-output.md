# JSON output

Pass `--json` before or after a command to get one JSON object followed by a
newline on standard output for registry and inspection commands. Each JSON
reply has `"schema": 1`, including errors. See [`with`](#with) for its
standard-error stream.
Ports and process IDs are integers. A `bind` is an IPv4 or IPv6 address as a
string. `protocol` is `udp` for UDP entries and sockets; TCP omits the field.
TCP and UDP on the same numeric port are separate allocations.
Stored lease timestamps use RFC 3339 in UTC and end in `Z`. An empty result
set is an array with no elements. Help and version flags print plain text.

## Incomplete macOS discovery

Check `complete` before interpreting a list, drift report or either part of
a snapshot. If lsof warns or fails, `complete` is false and the optional
`incomplete_protocols` array names the affected protocols (`tcp`, `udp` or
both). The malformed row count `skipped_rows` can still be zero. Observed
listeners remain visible. Missing listeners on those protocols are unknown
and excluded from silent drift. A check or explanation cannot report a
port free on incomplete evidence. Use `troll doctor` for scan diagnostics.

## Recovering a lost write reply

For lease or stack creation, generate 16 random bytes as 32 lowercase hex
digits before the first attempt. Pass them as `request_id` to HTTP
`POST /api/v1/leases` or MCP `troll_lease`, or as `--request-id` to the CLI.
Retry the identical request with the same holder, registry, pool and ID. A
successful replay returns the original unexpired allocation, including the
original timestamps. A changed, expired or removed allocation, an abandoned
receipt or a mismatched intent is refused. Check current entries and history
before considering another request. Never reuse an ID for a new operation.

The console keeps one ID per open allocation form. Reopening starts a new
request. Receipts named `.troll-lease-<id>.receipt` contain opaque tags,
inherit ordinary file permissions and remain alongside the registry. Keep
the directory private. Preserve receipts across backups and restores.
Deleting a receipt loses duplicate protection. There is no automatic expiry
of these files. Without an ID, do not adopt a lease found after a lost reply.
For other writes, compare the current entry tag, intended fields and history
before retrying. A durability error means the change may already be visible.

## First-run setup

### `init`

`troll init --yes --json` takes the defaults on a fresh installation and
returns the configuration path, the permanent claim, the well-known ports
zone if added, and any service unit it installed. `config.status` is `written`, `kept`, or `skipped`. `claim`
is `null` or includes `status` (`created` or `reused`) and the permanent
`entry`. `zone` is `null` or an object with the added `zone` and a
`conflicts` array of existing allocations within its range. Each conflict
lists the zone `label`, the allocation `tier` (`permanent` or `lease`),
`port` and `project`. The zone covers
ports 0–1023 and uses the label `well-known`. Interactive init lists conflicts
before asking. If they change before the registry update, init returns
`ZoneConflictsChanged` (exit 3) so you can review them again. With `--yes`,
a conflict found after the preview causes init to skip adding the zone.
`service` is `null` unless unit installation was selected.
Declining to continue interactively returns `cancelled: true` and exits 0.

```json
{"schema":1,"cancelled":false,"config":{"path":"/home/demo/.config/troll/config.toml","status":"written"},"claim":{"status":"created","entry":{"port":7201,"bind":"127.0.0.1","project":"troll","service":"troll serve","claimed":"2026-11-30","claimed_by":"demo","role":"service"}},"zone":{"zone":{"label":"well-known","reason":"system ports","ports":["0-1023"],"enabled":true},"conflicts":[]},"service":null}
```

With an existing configuration and `--yes`, both `claim` and `zone` are
`null`. To install the unit without activation, follow the
[unit file review](#setup-service) before adding `--service`. With terminal
input, `--json` alone leaves prompts on standard error.
Without terminal input, it returns `Usage` and exits 2 unless `--yes` is
also present.

If the configuration changed while init was waiting for the registry lock,
init returns `ConfigChanged` (exit 3) before publishing the claim and zone.
If publishing `config.toml` fails after the registry commit, `SetupIo`
(exit 1) identifies the claim, any zone just added, and the commands to
undo the entries init created. Before using the guarded commands, verify the
registry and match each claim or zone against that invocation's report.
If a saved service port belongs to an enabled zone, interactive init names the
zone and offers a replacement.
Verify the configuration and registry, then review the old and proposed port
before accepting. The new setting leaves existing claims and running services
in place. Init `--yes` returns `InZone` (exit 3) when it checks that port.

Before accepting a wizard replacement of `config.toml`, confirm the exact file
and the registry it selects, review the diff, and preserve a copy. The
replacement retains other supported settings. A running service keeps its
startup settings.

Init refuses a lease range containing a running service port verified by
`serve.status` and listener ownership, even if the registry has no claim.
Confirming reuse of the listening port requires troll's permanent service
claim (`project: "troll"`, `service: "troll serve"`, `role: "service"`,
`bind: "127.0.0.1"`) and a matching canonical `registry_home` in the status file. If the
recorded registry differs, init refuses the listening port with `PortTaken`.
If the field is absent and the listener is on a candidate service port,
interactive init and `init --yes` exit 3 with `ServiceIdentityUnknown` without
changing configuration, claims or a unit, or activating the service. It may
create an empty registry lock file. Report the port and PID to the operator
and leave the service running. The operator can verify ownership and the
startup registry using the original launch details before following the
[runbook recovery procedure](../../RUNBOOK.md#recover-a-service-with-unknown-startup-identity).
`init --yes` keeps an existing configuration.

### `setup claude` and `setup codex`

Find the package directory before running setup. Use the setup process's
absolute `XDG_DATA_HOME` when set. Otherwise use `$HOME/.local/share` on Linux,
`$HOME/Library/Application Support` on macOS or `%APPDATA%` on Windows.
Append `troll/plugins/claude` or `troll/plugins/codex`. Verify the resolved
data location belongs to the intended account. Inspect all five paths and
their parents, preserving any local edits. Keep other writers away throughout
setup. Troll rejects symlinks in the package tree and requires existing
destination files to be regular files, even with `--force`.

| File | Claude Code path | Codex path |
|---|---|---|
| Marketplace | `.claude-plugin/marketplace.json` | `.agents/plugins/marketplace.json` |
| Plugin manifest | `integrations/claude-code/.claude-plugin/plugin.json` | `integrations/codex/.codex-plugin/plugin.json` |
| MCP config | `integrations/claude-code/.mcp.json` | `integrations/codex/.mcp.json` |
| Skill | `integrations/claude-code/skills/troll/SKILL.md` | `integrations/codex/skills/troll/SKILL.md` |
| README | `integrations/claude-code/README.md` | `integrations/codex/README.md` |

Setup can create missing directories before comparing files. Windows also
uses a `.troll-setup.lock` coordination file in the marketplace directory.
A differing regular file causes `PluginExists` (exit 3) during preflight
unless you supply `--force`. This refusal leaves all five files unchanged.
Matching files are skipped. On Unix, setup stages changes beside each file,
publishes a new file by hard link and replaces a differing file by rename.
An I/O error or a competing creation during publication can leave some
files updated. Inspect all five before retrying.

JSON returns `directory`, a `files` array with absolute `path` and `status`
(`written` or `unchanged`) per entry, and `next_commands`.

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

Output example with an abbreviated file list.

```json
{"schema":1,"directory":"/home/user/.local/share/troll/plugins/claude","files":[{"path":"/home/user/.local/share/troll/plugins/claude/.claude-plugin/marketplace.json","status":"written"}],"next_commands":["claude plugin marketplace add '/home/user/.local/share/troll/plugins/claude'","claude plugin install troll@troll-local --scope user"]}
```

### `setup service`

The service result is at the top level when running
`troll setup service --json` and nested under `service` in an init result.
It installs a systemd user unit (`systemd/user/troll.service`) on Linux, a
`launchd` user agent plist (`~/Library/LaunchAgents/io.troll.serve.plist`) on
macOS, or a Task Scheduler XML definition (`troll-serve-task.xml` in the state
directory) on Windows.
Its `status` is `written`, `unchanged`, or `updated`. Setup and init take the
first of these branches that applies, and report a status only once the write
has succeeded:

1. **Nothing at the path** — published by hard link, `written`. If an entry
   appears there first, the link fails and the result is `UnitExists`
   (exit 3).
2. **Contents equal to the current template** — kept, `unchanged`, nothing
   written. The comparison reads through a symlink, so a link whose target
   matches is kept too, and `--force` does not change this branch.
3. **A differing regular file whose bytes exactly match a 0.0.33 rendering for
   the same executable** — replaced, `updated`. A symlink never qualifies,
   because that check tests the path's own entry rather than the target it
   leads to. Either, both or neither of the two XDG assignments may appear in
   that earlier unit, and the bases that do appear must match the currently
   resolved absolute bases.
4. **Anything else** — `UnitExists` (exit 3) without `--force`; with
   `--force`, replaced and reported `written`.

So `written` covers both the first branch and the last, and an inspection or
write failing for any other reason is a `SetupIo` error with nothing
published.

Before updating or forcing a replacement, resolve the exact `troll.service`
entry under `systemd/user` in the setup process's configuration base. Use its
absolute `XDG_CONFIG_HOME` or `.config` under its absolute `HOME`. Follow
symlinked parent directories and inspect the destination entry itself. Read
its current contents, check any symlink and preserve what you need. With
`troll setup service --force`, a differing unit is replaced — by rename, at
the path itself, which is what setup chooses; `path_resolution(7)` and
`rename(2)` are where to read what that does when the entry is a symlink or a
parent directory is one.

`InvalidExecutablePath` (exit 3) means troll's own renderer refused to put
that path in a unit, before any `systemctl` command is involved. Install troll
under a plain absolute UTF-8 path without quotes,
backslashes, control characters or the glob characters `*`, `?` and `[`.
Spaces and literal percent signs are supported. An unsupported operating
system returns `Unsupported` (exit 1).

Output example. `next_commands` lists what Troll printed. Use the
[runbook activation preflight](../../RUNBOOK.md#activate-a-systemd-user-service)
before enabling or starting the service. The automatic sweep checks the whole
registry the launched process opens, removing reclaimable leases and keeping
permanent claims and leases that are active, overdue or of unknown state.

```json
{"schema":1,"path":"/home/demo/.config/systemd/user/troll.service","status":"written","next_commands":["systemctl --user daemon-reload","systemctl --user enable --now troll.service"],"activation":[]}
```

The unit pins the resolved absolute `XDG_CONFIG_HOME` and `XDG_STATE_HOME`
bases with `Environment=` lines. An unset or relative variable uses
`$HOME/.config` or `$HOME/.local/state`, respectively. The unit C-escapes
control characters, quotes and backslashes and doubles percent signs. A
value with a NUL or UTF-8 that systemd rejects, including Unicode
noncharacters, returns `SetupIo` (exit 1) before installation. When
`XDG_CONFIG_HOME` is set, the result includes a `note` explaining that the
systemd user manager reads units from its own config home and may need the
unit under `~/.config/systemd/user`.

Interactive init can offer to activate the new unit. Decline activation there
and use the [runbook activation preflight](../../RUNBOOK.md#activate-a-systemd-user-service)
for the installed unit. The sweep acts on the whole registry the service opens
and preserves permanent claims, active, overdue and unknown leases, and all
processes. If interactive init ran activation,
`activation` lists the attempted commands in order, with `command`,
`success`, `exit_code` and a human-readable `status` for each. `exit_code`
is `null` if a command cannot start or terminates by signal.
`next_commands` is empty after successful activation. An activation
failure appears in the result and init exits 0 once its files are installed.

## Permanent entries

| Field | Meaning |
|---|---|
| `port`, `bind` | Registered TCP port and bind address. |
| `project`, `service` | Project identifier and service description. |
| `claimed` | UTC calendar date of the claim, in `YYYY-MM-DD` form. |
| `claimed_by` | Person or agent who registered the claim. |
| `role` | `app` or `service`. The default is `app`. |
| `container` | Optional container name. Omitted when unset. |
| `used_by` | Projects that use the shared service. Omitted when unset or empty. |
| `component` | Optional component name within the project. |
| `web` | Optional object with the stored `scheme` and `path`. |

### `claim`

Returns the new permanent entry and its content `tag` at the top level.

```json
{"schema":1,"port":6379,"bind":"127.0.0.1","project":"shared-cache","service":"Redis","claimed":"2026-11-29","claimed_by":"admin","role":"service","container":"shared-redis","used_by":["notes-app","blog"],"tag":"<entry tag>"}
```

## Lease entries

| Field | Meaning |
|---|---|
| `port`, `bind` | Reserved TCP port and requested bind address. |
| `project`, `purpose` | Project identifier and reason for the lease. |
| `holder` | Person or agent who requested the lease. |
| `holder_pid` | Optional process ID whose liveness informs sweep. Omitted when unset. |
| `leased_at`, `expires_at` | Lease creation time and current expiration time. |
| `group`, `component` | Shared stack ID and this lease's component name. Omitted for a standalone lease. |

New claims and leases use `TROLL_HOLDER`, then `USER`, then `unknown` for the
person or agent. An empty variable is treated as unset.

### `lease`

Returns the new lease and its `tag` at the top level. In human mode the
output for a single lease is the port and a newline, suitable for command
substitution. With `--group`, JSON instead returns `group`, `group_tag`,
`contiguous` and a `leases` array of tagged entries. The `group_tag`
covers all member entry tags and is independent of their order.

Keep the `leased_at` from your own `troll lease --json` or MCP lease reply.
A port lookup shows the current lease, which may belong to someone else.
If you no longer have the timestamp, let the lease expire without renewing
or releasing it.

```json
{"schema":1,"port":20000,"bind":"127.0.0.1","project":"blog","purpose":"preview","holder":"agent@blog","holder_pid":12345,"leased_at":"2026-11-29T10:00:00Z","expires_at":"2026-11-30T10:00:00Z","tag":"<entry tag>"}
```

### `renew`

Returns the updated lease and its `tag` at the top level. `leased_at` records the original
creation time. `expires_at` is reset from the current time, with the requested
duration capped at `lease_max`. A group renewal returns `group`,
`group_tag` and `leases` with the updated member tags.

Use `troll renew --group "$GROUP" --if-tag "$GROUP_TAG"` to renew only
the reviewed stack. Copy the full `group_tag` from a current reply. The
store compares the tag under lock. Adding, removing, editing or renewing
a member makes the earlier tag stale. Re-read the stack before retrying.
Without the tag, renewal applies to the current members.

Pass `--leased-at <RFC 3339>` with the timestamp from your own lease reply
to renew only that lease. The timestamp uses the same [format](#json-endpoints)
as the HTTP and MCP APIs. A different start time returns `Changed` (exit 3).
A malformed value returns `Usage` (exit 2). Omitting the flag renews the
current lease on that port.

```json
{"schema":1,"port":20000,"bind":"127.0.0.1","project":"blog","purpose":"preview","holder":"agent@blog","holder_pid":12345,"leased_at":"2026-11-29T10:00:00Z","expires_at":"2026-11-30T15:00:00Z","tag":"<entry tag>"}
```

### `release`

Returns the removed entry at the top level. `tier` is `permanent` or `lease`
and identifies the entry fields. A service with dependents requires
`--force-shared`. Release leaves any process on the port running.

Pass `--leased-at <RFC 3339>` with the timestamp from your own lease reply
to release only that lease. It has the same format and refusal behavior as
[`renew`](#renew). To release a permanent claim you manage, verify it with
`troll check PORT --json` and pass its tag as `--if-tag TAG`. Review any dependents before
using `--force-shared`. A mismatch returns `Stale` (exit 3).

Registries written by troll 0.0.16 or earlier can hold the same port on
distinct binds. The CLI searches both tiers by default. With a port,
`--if-tag` alone selects a permanent claim. Add `--leased-at` to target
a lease using both its original timestamp and its reviewed entry tag.
Use `troll release --group "$GROUP" --if-tag "$GROUP_TAG"` to check
all members. Without a tag a stack release still targets the current group.

A reviewed entry tag can distinguish binds within a tier, port and
protocol. Unresolved multiple matches return `Ambiguous`. A changed
tag returns `Stale` before the start-time check. Review the new state
before retrying. A tag never grants authority to release a replacement.

```json
{"schema":1,"tier":"permanent","port":6379,"bind":"127.0.0.1","project":"shared-cache","service":"Redis","claimed":"2026-11-29","claimed_by":"admin","role":"service","container":"shared-redis","used_by":["notes-app","blog"]}
```

### `with`

`troll with --json -- <command...>` writes each troll diagnostic as a JSON
object with `"schema": 1`, one per line on standard error. The child inherits
standard input, standard output and standard error. Its output on standard
error can appear alongside troll's diagnostics. Automatic cleanup attempts
to release the lease or stack acquired by that invocation.

Diagnostics use a bounded queue so an unread pipe cannot stall supervision.
A `diagnostics_dropped` event carries the number lost in `count` when the
writer recovers. The final result has its own slot. Delivery is best effort
if standard error remains blocked or unavailable at shutdown. Inspect the
registry before retrying when the final result is missing.

- `started` follows a successful spawn. `lease` contains the lease fields
  above, including troll's own process ID in `holder_pid`. The child receives
  this lease's port in both `PORT` and `TROLL_PORT`.
- `finished` follows the release attempt. `port` identifies the lease.
  `status` is an object with the child's `exit_code` or the number of the
  terminating `signal`. The other field is `null`. The top-level
  `exit_code` is troll's exit code, which is the child's code or 128 plus
  its signal. `release.result` is `released`, `already_absent` if the
  original lease is gone, or `failed` with a `message` and the original
  `lease` object. Use the reported port and `leased_at` from your own invocation
  in `troll release <port> --leased-at <leased_at>`, or let the lease expire.
  The guarded release leaves any process on the
  port running. A release failure changes exit 0 to exit 1.
- Spawn failure emits `finished` with `status: null`, an `error` message,
  the release result and exit 127. A wait failure also uses `status: null`
  and an `error` message, with exit 1.
- On Unix, a SIGINT, SIGTERM or SIGHUP that troll sees at its final startup
  check cancels startup. A signal arriving around spawn can leave the child
  running under troll's supervision. To interrupt it, verify that this
  invocation is still the foreground job in the dedicated terminal where
  you started it, then press Ctrl-C there. It signals that foreground job
  and leaves unrelated jobs running. After
  allocation, cancellation emits `finished` with
  `status: null`, an `error` describing the cancellation, the release result
  and exit code 128 plus the received signal number. If allocation returned an
  error, the sole event is `startup_cancelled` with `signal` (its name),
  `exit_code` and the allocation `error` message.
- A refusal or other error before allocation emits a single object with
  `schema` and the [`error` fields](#errors-and-exit-codes). Refusal exits 3.
  `WithSetup` identifies setup failures such as installing signal handlers.
- `signal_forward_failed` reports a `signal` name and `message` if the
  operating system rejects a forward. troll keeps waiting for the child.

With `--group`, `started` and `finished` report the group ID in
`group` and a `components` array of `{component, port}` objects.
`signal_forward_failed` also includes those fields. The child gets
`TROLL_GROUP` and a `PORT_<COMPONENT>` variable per component. If group
cleanup fails, `release.leases` contains the original lease entries,
including their `leased_at` timestamps.

```json
{"schema":1,"event":"started","group":"g-7f3a1bc84e21","components":[{"component":"web","port":20000},{"component":"db","port":20001}]}
{"schema":1,"event":"finished","group":"g-7f3a1bc84e21","components":[{"component":"web","port":20000},{"component":"db","port":20001}],"status":{"exit_code":0,"signal":null},"exit_code":0,"release":{"result":"released"}}
```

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

The default project uses the nearest valid Git marker. The Git directory
must have a `HEAD` and the shared or local Git directory must contain
`objects` and `refs`. A `.git` file starts with `gitdir:` followed by a space
and the path to the Git directory. Path spaces are significant. Relative targets resolve
against the folder containing the file. The search checks the current folder
and stops before examining any ceiling above it. A ceiling equal to the
current folder is ignored. In
`GIT_CEILING_DIRECTORIES`, only absolute paths count. Symlinks are resolved
for entries before the first empty entry; later entries are compared literally.
With no marker, the default is the current folder.

```json
{"schema":1,"event":"started","lease":{"port":20000,"bind":"127.0.0.1","project":"blog","purpose":"dev-server","holder":"agent@blog","holder_pid":12345,"leased_at":"2026-11-29T10:00:00Z","expires_at":"2026-11-30T10:00:00Z"}}
{"schema":1,"event":"finished","port":20000,"status":{"exit_code":null,"signal":15},"exit_code":143,"release":{"result":"released"}}
```

## Other network namespaces on Linux

`troll namespaces --json` returns `schema`, `unreadable_processes`,
`unreadable_namespaces` and a `namespaces` array. Each namespace has
`id`, `skipped_rows`, `unreadable_rows` and `listeners`. Each listener
includes `port`, explicit `protocol` (including TCP), `bind`, `inode`,
`uid` and visible `owners` with `pid` and an optional name.
Results depend on procfs visibility. Missing observations give no assurance
that a port is free. The command neither reads nor modifies host claims.

## Listener objects

| Field | Meaning |
|---|---|
| `id` | Opaque string identifying the listening socket across observations. |
| `port`, `bind` | The socket's port and actual listening or bound address. |
| `protocol` | `udp` for a bound UDP socket; omitted for TCP. |
| `project` | Project inferred from the owner's working directory or executable, or `null` when unclassified. |
| `kind` | Classifier result, one of `ours`, `system`, `third-party` or `unknown`. |
| `owners` | All visible owners, sorted by process ID. Each object has a numeric `pid` and a `name` string or `null` when unreadable. |

Classification uses the lowest-PID visible owner. Listener kinds and projects
come from the probe and can differ across listeners attached to the same entry.

### `check`

`port` is the queried port. `--proto tcp|udp` selects the protocol (default
TCP). `permanent` and `lease` are arrays of registry entries on that port and
protocol, ordered by bind address within each tier. `listeners`
contains every observed socket on that port and protocol. `verdict` is `in use`
when at least one socket listens, `claimed` when only a registry entry exists, and
`free` when neither exists and the protocol exclusion checks succeed. All three verdicts
exit 0. An otherwise unused port inside an OS exclusion for the selected
protocol returns `OsExcluded` (exit 3), rather than a `free` reply. If that protocol’s OS
exclusions could not be read, it returns `EphemeralRange` (exit 1) instead
of `free`. Known listeners and registry entries still report `in use` or
`claimed`. A partial row with a readable
port and listening state can establish `in use` with an empty `listeners`
array. If unreadable rows prevent a verdict for a port with no known
listener, `check` reports `Probe` and exits 1.

Each registry entry includes a `tag`. Eligible permanent claims also
include a `link`. See [Entry tags and web links](#entry-tags-and-web-links).

```json
{"schema":1,"port":8123,"verdict":"in use","permanent":[],"lease":[],"listeners":[{"id":"123456","port":8123,"bind":"127.0.0.1","project":"notes-app","kind":"ours","owners":[{"pid":12345,"name":"notes"}]}]}
```

### `explain`

`troll explain PORT --json` returns `port`, `verdict`, tagged `permanent`
entries, tagged `lease` entries with their `state`, `listeners`, and a
human-readable `next_step`. Select UDP with `--proto udp`; the default is TCP.
Optional fields are `zone`, `os_excluded_range` (an inclusive `"start-end"`
string), `service_info`, and nonempty `recent_history`.

The verdict is `in use` for a known listener, `claimed` for an existing registry
entry, `excluded` for an otherwise unused port in an OS exclusion for that
protocol, and `free` otherwise. An `excluded` explanation succeeds with exit 0
and retains the range details; `check` instead refuses that port. Before
reporting `free`, explain requires a successful exclusion read for that protocol and otherwise
returns `EphemeralRange` (exit 1). A matching zone is reported separately and
does not change the verdict; `next_step` names an enabled zone or OS exclusion
before suggesting allocation.

### `list`

- `services` and `apps` contain permanent entries by role. Each row adds
  `status` and `listeners` to the entry fields.
- `leases` contains lease entries with `status`, `listeners` and `state`.
  Each stack member also includes `group_tag`, computed from every member
  in the registry snapshot before filters are applied.
- `unregistered` contains listener objects for sockets that overlap no
  registry entry. Every socket in this section is listening.

Registered rows include a `tag`. Permanent rows include `link` when a
local link can be built.

`skipped_rows` counts TCP and UDP table rows that could not be fully parsed, before
any filters are applied. `complete` is `true` when `skipped_rows` is zero and `incomplete_protocols` is absent.
With `complete: false`, `unregistered` can omit listening sockets. Human
output warns before printing the grouped sections.

An entry has `status` set to `listening` when a parsed listener overlaps its
bind on the same port and protocol. With no overlap, `status` is `unknown` if
any row was unreadable or a partially parsed socket names the entry's port and
protocol. Otherwise `status` is `silent`. `listeners` contains the matching
socket objects. Bind overlap follows the registry's rules, including
IPv4-mapped IPv6 addresses and wildcards. A socket on `::` can appear under
a claim on `127.0.0.1`, with each address shown as observed or registered.
Entries and listeners sort by numeric port, protocol, and IP address, with IPv4
before IPv6. Sockets with the same port, protocol and address sort by inode.

Lease `state` comes from the core's port-wide and process-liveness checks. It
can be `active`, `overdue` (expired with a listener), `reclaimable` (silent
after expiry or holder process exit), or `unknown` (a relevant probe failed).
The port-wide check can see a listener at another bind. For example, an
expired lease can be `overdue` while its bind's status is `silent` or `unknown`.

List includes both protocols by default; `--proto all|tcp|udp` selects them.
Unregistered UDP sockets inside the known OS ephemeral range are hidden by
default; `--include-ephemeral-udp` includes them. Registered allocations stay
visible regardless of that display setting.

`--kind ours|system|third-party` keeps sockets with that classifier result
and the entries they overlap. `--role app|service` keeps only permanent entries
of that role. Filters can be combined.

```json
{"schema":1,"complete":true,"skipped_rows":0,"services":[],"apps":[{"port":8123,"bind":"127.0.0.1","project":"notes-app","service":"web UI","claimed":"2026-11-29","claimed_by":"admin","role":"app","tag":"<entry tag>","status":"listening","listeners":[{"id":"123456","port":8123,"bind":"::","project":"notes-app","kind":"ours","owners":[{"pid":12345,"name":"notes"}]}]}],"leases":[],"unregistered":[]}
```

### `list --drift`

Returns `listening_unclaimed` (listener objects), `claimed_silent` (tagged
entries with `tier` set to `permanent` or `lease`), `leases_expiring` (tagged
lease entries), `zone_conflicts` (existing allocations in enabled zones),
and `counts` with a count for each array. Drift lists each affected
allocation once under its first matching zone.
The expiry bucket contains leases whose expiry falls within the next two
hours, including the two-hour boundary. Matching uses the registry's bind
overlap rule. `--kind` filters the unclaimed listener list. `--role` filters
permanent entries in the silent list. Leases remain visible under either filter.
Filters never change whether a socket is considered claimed. Counts describe
the filtered lists.

`skipped_rows` counts TCP and UDP table rows that could not be fully parsed. `complete`
is `true` when `skipped_rows` is zero and `incomplete_protocols` is absent. With `complete: false`, the listener
buckets and their counts reflect only parsed listeners, so `claimed_silent`
can include an entry whose bind is actually listening. Human output warns
before printing the buckets.

```json
{"schema":1,"complete":true,"skipped_rows":0,"listening_unclaimed":[],"claimed_silent":[],"leases_expiring":[],"zone_conflicts":[],"counts":{"listening_unclaimed":0,"claimed_silent":0,"leases_expiring":0,"zone_conflicts":0}}
```

### `doctor`

Returns `checks`, an ordered array of objects with `name`, `status` (`ok`,
`warning`, or `failed`) and a one-line `detail`, and `counts` with the same
unfiltered drift count names as `list --drift`. Counts are `null` if the
registry or probe could not be read. If the listener scan skips rows, the
drift-count check warns and reports how many rows were skipped. If the
registry holds the same port more than once, a warning names the port.
Without a unique selector Troll refuses to choose. Agents report the duplicate to the maintainer.
The maintainer can verify the registry path and identify the duplicate
entry to repair. Preserve the registry and its backup before repairing
that entry under its write lock. Keep other entries and running processes
in place.
A dangling registry-home link fails the registry check. Doctor leaves an absent
registry home and registry file absent.

When a legacy lease range overlaps the default app range, the `config` check
warns if troll selected a replacement for an omitted `app_range`. The same
notice appears once on standard error and JSON remains on standard output.

Warnings alone exit 0. Failed checks exit 1. If another process holds the
registry lock through the read timeout, doctor returns the full report with
`counts: null` and exits 4. An immediately busy lock during the capability
self-test produces a warning. The service row reads `serve.status` in the
[service state directory](#service). It reports `running on port P` when
the OS process probe shows a live PID with the recorded start time and the
current boot ID matches. It reports `not running` when the file is absent and
`not running (stale status file)` when the boot ID differs, the PID is dead,
or the start time differs. When the OS reports excluded TCP port blocks (such
as Windows Hyper-V / WinNAT reservations), an additional `os excluded ranges`
row checks whether any block overlaps `lease_range` or `app_range`. A malformed
or unreadable status file, an unreadable boot ID, or a process probe error
produces a warning naming `serve.status`.
Doctor leaves `serve.lock` untouched. Use `GET /healthz` to check the listener.

```json
{"schema":1,"checks":[{"name":"config","status":"ok","detail":"configuration and policy valid"}],"counts":{"listening_unclaimed":0,"claimed_silent":0,"leases_expiring":0}}
```

### `sweep`

`dry_run` is whether the command ran with `--dry-run`. `removed` lists the
reclaimable leases removed or, in a dry run, those that would be removed.
An applying CLI sweep reevaluates the whole registry. Use it only after
confirming you manage that registry and reviewing the dry run. A sweep leaves
permanent claims and all processes running.
`kept_overdue` and `kept_unknown` list the leases retained in each state.
Each array contains full lease entries sorted by port and bind.
A dry run leaves the registry and its backup unchanged. It may create
`registry.lock` in an existing registry home. A fresh registry home stays
absent after `check`, `list` or `sweep --dry-run`.

```json
{"schema":1,"dry_run":true,"removed":[{"port":20000,"bind":"127.0.0.1","project":"blog","purpose":"preview","holder":"agent@blog","leased_at":"2026-11-29T10:00:00Z","expires_at":"2026-11-30T10:00:00Z"}],"kept_overdue":[],"kept_unknown":[]}
```

### `import-legacy`

`troll import-legacy <dir> [--dry-run | --apply] --json` emits one report on
stdout. Both preview modes and `--apply` use the same report fields.

A Markdown claim file needs manual review if any line starts with at least
three backticks or tildes after leading spaces and tabs. The importer excludes
the entire file from automatic import. It reports each `- **` bullet whose port
token is a standalone decimal number in `unparseable` with its line number,
including indented bullets and numbers that are not valid ports, such as `65536`.
A token that is not a standalone number, such as `8125oops`, gets no entry of
its own. If there are no such bullets, it reports the file once as a whole. Only
ports in 1–32767 dispute other claims.

In files without a fence marker, claims are top-level bullets starting at
column 0, such as `- **PORT** — …`. The importer ignores indented bullets in
these files. Markdown claims have no release marker. In TOML and JSON, a
`status` or `state` value marks a claim as released when it starts with
`released` (case-insensitive) after leading whitespace, followed by the end
of the text or a non-alphanumeric character.

In this example, the configured lease range is 8123–8124.

```json
{
  "schema": 1,
  "permanent_candidates": [
    {
      "source": {"file": "viewer.toml", "section": "port", "entry": 1},
      "port": 8123,
      "project": "viewer",
      "service": "Viewer",
      "bind": "127.0.0.1",
      "role": "app",
      "claimed": "2026-06-13",
      "source_text": "Viewer"
    }
  ],
  "dead_claims": [
    {
      "source": {"file": "retired.json", "entry": 1},
      "port": 8124,
      "project": "retired",
      "source_text": "Old preview",
      "reason": "marked released (released)"
    }
  ],
  "live_lease_range_claims": [
    {
      "source": {"file": "viewer.toml", "section": "port", "entry": 1},
      "port": 8123,
      "project": "viewer"
    }
  ],
  "unknown_lease_range_claims": [
    {
      "source": {"file": "retired.json", "entry": 1},
      "port": 8124,
      "project": "retired",
      "listener_check_error": "listener scan was incomplete (1 unreadable rows)"
    }
  ],
  "unparseable": [],
  "conflicts": [],
  "already_registered": [],
  "skipped": [
    {"source": {"file": "README.md"}, "reason": "legacy convention document"}
  ],
  "summary": {
    "permanent_candidates": 1,
    "dead_claims": 1,
    "live_lease_range_claims": 1,
    "unknown_lease_range_claims": 1,
    "unparseable": 0,
    "conflicts": 0,
    "already_registered": 0,
    "skipped": 1
  }
}
```

- `source.file` is the filename relative to the input folder. `source.line`
  and `source.entry` are one-based when known. `source.section` names a TOML
  array or table when applicable.
- Candidate rows include the mapped claim and the source description.
  A missing date is `null`. The importer defaults the bind to loopback and
  maps `localhost` to `127.0.0.1`. A project path uses the last nonempty
  component other than `.`. A final `..` fails project validation.
  The importer uses an explicit role or a description that identifies a
  shared service to assign `service`. Other claims
  default to `app`. An optional `container` preserves the legacy value in the
  report. Apply writes it for service claims only. A recorded `process` has
  `pid` and optional `start_ticks`. The optional `process_check_error` records
  a probe error or a process field that could not be read as a decimal integer.
- `dead_claims` includes the reason and any recorded process identity.
  `unparseable` and `skipped` rows contain the source and a reason. When a file
  has a flat TOML claim, a table under one of its field names, such as `bind`, is a
  separate claim if it has its own `port` and a description field (`service`,
  `name`, `purpose`, `note`, or `notes`). Otherwise the table belongs to the
  flat claim and may invalidate it. A named TOML table outside the flat claim
  with a `port` field and no description field is skipped with a reason naming
  its table.
- `live_lease_range_claims` lists the `source`, `port` and `project` of each
  classified legacy claim whose port is inside the configured lease range and
  has a TCP listener. `unknown_lease_range_claims` uses the same fields and
  adds `listener_check_error` when the listener probe returns an error. A claim
  can appear in a lease-range list as well as its import category.
- `conflicts` has one group per port. Each group includes `port`, `reason`,
  `candidates` and a `registry` list of current allocations with `project`,
  `bind` and `service` (`null` for leases). The optional `invalid_claimants`
  list shows the source and reason for each unparseable row that still disputes
  the port. Two or more invalid legacy claimants form a conflict even when
  the `candidates` list is empty.
  `already_registered` uses the candidate shape for a matching permanent
  project and service when the port has no competing legacy claimants.
- `summary` counts entries in each list. A conflict group counts once.

After printing the report, `--apply` writes the whole eligible batch in one
locked registry update. A successful apply emits a second JSON object on
**stderr** with `schema` and `written`, an array of committed
[permanent entries](#permanent-entries). It emits `{"schema":1,"written":[]}`
when there is nothing to write. If the write fails after the report,
stderr carries the usual JSON error object, and stdout still carries the report.
Errors before a report, including mutually exclusive flags, use the regular
command error format.

## Removal history

`troll history --json` (or `history list`) returns `retention_days: 30` and
`entries`. `history show ID --json` returns one `entry`. Each history entry
identifies the removal with `id`, `kind`, `reason`, `project`, `removed_at`,
`expires_at`, and the removed `permanent` and `lease` arrays when nonempty.

`troll history restore ID --json` returns `history_id`, `kind`, `project`,
`tier` (`permanent` or `lease`), and restored tagged `entries`, alongside
`schema: 1`. The command line, HTTP API, dashboard and MCP history tool share
this result and the same restore checks.

Restore checks registry conflicts and enabled red zones for each entry's
protocol under one registry lock. Permanent claims can be restored over live
listeners. Lease restores additionally require a successful exclusion read for that protocol,
a complete listener snapshot for every affected protocol, no listener on
the restored port and protocol, and no matching OS exclusion. An exclusion
returns `OsExcluded` (exit 3); failed OS range reads or listener scans return
`Probe` (exit 1). A refusal preserves the history entry and restores none of
the group. Successful restoration removes the history entry. Leases get a
new `leased_at`, expiry based on the original duration capped by the current
maximum (or the default duration when the original was not positive), and no
`holder_pid`. An absent or expired history ID returns `HistoryNotFound`
(exit 3).

## Service

When started with `--private`, the server requires HTTP Basic authentication
for every route except `/healthz`. Use username `troll` and the per-start
password in `serve.password` in the service state directory. The API token
and origin requirements still apply. An unauthenticated private request
returns 401 with `AuthenticationRequired`. Keep credentials out of command
arguments and URLs. See [private mode](../../SECURITY.md#private-loopback-access).

Before launching `troll serve`, complete the
[startup preflight](../../RUNBOOK.md#startup-preflight) for the intended launch
environment. The automatic sweep evaluates the whole registry the process
actually opens and preserves permanent claims, active, overdue and unknown
leases, and all processes.

`troll serve [--port N] [--bind 127.0.0.1]` listens only on IPv4 loopback.
`--port` takes precedence over `service_port` in config. Pass `--port 0` to
let the operating system pick the port. Standard error announces the actual
address. With `--json`, the announcement is a JSON event.

```json
{"schema":1,"event":"listening","addr":"127.0.0.1:7201"}
```

Every request requires an exact `Host` of `127.0.0.1:<port>` or
`localhost:<port>`, using the actual bound port. On port 80, `127.0.0.1`
and `localhost` are also allowed. An absolute request target's authority
must be on the same allowlist.

Every external API `POST`, `PATCH` and `DELETE` requires exactly one `X-Troll-Token`
header with the current external API session token and one `Origin` header matching
the served HTTP origin for the request's `Host`. The port may be omitted
on either side for port 80. The two allowed hostnames are distinct origins.
External API reads reject a foreign `Origin` or a `Sec-Fetch-Site` value
other than `same-origin` or `none`. The service sends no cross-origin
resource sharing (CORS) headers.

Read the 64-character token
from `$XDG_STATE_HOME/troll/serve.token` if `XDG_STATE_HOME` is absolute,
or from `$HOME/.local/state/troll/serve.token` otherwise, using the service
process's absolute `HOME`. The service holds
an exclusive `serve.lock` in that state directory until it exits. A second
instance using the same directory retries for up to one second and exits 1
before binding or publishing a token if the lock stays busy. After acquiring
the lock and binding, startup replaces `serve.token`, then opens its log writer
and starts its logger, and then replaces `serve.status`. Each file is written
atomically with mode 0600, but the two writes are separate steps rather than
one act. The status file is a JSON object containing
`schema`, `pid`, `start_time` (a stable OS process start token: `/proc` clock
ticks on Linux, `ps -o lstart=` token on macOS, CIM `CreationDate` token on
Windows), `boot_id` (Linux `/proc/sys/kernel/random/boot_id`, macOS
`kern.bootsessionuuid`, or Windows CIM `LastBootUpTime`), the actual bound
`port`, and the canonical `registry_home` selected at startup, when it can be
resolved and represented in JSON. A missing `registry_home`, including in an
older status file, leaves the startup registry unknown. Before sending writes,
use the [service identity check](../../RUNBOOK.md#verify-the-running-service)
to match the bound address and startup registry against your intended target.
A status file from an older binary without `boot_id` produces a warning
until the service publishes a new status file.
The state directory is created with mode 0700. An existing state directory
must exclude group and other access. On graceful shutdown the service attempts
to remove `serve.status`. The token and lock files remain.

```json
{"schema":1,"pid":12345,"start_time":987654,"boot_id":"bc1e97f4-08a6-451a-b68f-2c428cdbfb80","port":7201}
```

### Browser dashboard

| Method and path | Successful reply |
|---|---|
| `GET /` | 200, `text/html; charset=utf-8` and `Cache-Control: no-store` |
| `GET /app.js` | 200, `text/javascript; charset=utf-8` |
| `GET /actions.js` | 200, `text/javascript; charset=utf-8` |
| `GET /style.css` | 200, `text/css; charset=utf-8` |

The page's `<meta name="troll-token" content="…">` holds a separate dashboard
token generated at startup. It differs from `serve.token`. The browser uses
`/dashboard/api/v1/...` for console operations and sends the dashboard token
on every request, including reads. Dashboard mutations require the exact
served `Origin`; a read may omit `Origin`, but any supplied origin must match.
The external API token cannot authorize dashboard requests, and the dashboard
token cannot authorize external API mutations. Keep both private. The page and its assets use the same `Host` allowlist as
the API. These headers apply to final responses produced by the
router, including pages, API replies and errors, and the Host guard's 403.
Responses emitted by the HTTP library before the router, such as a malformed
request line's 400 or an interim `100 Continue`, do not necessarily carry them.

| Header | Value |
|---|---|
| `Content-Security-Policy` | `default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'` |
| `X-Content-Type-Options` | `nosniff` |
| `Referrer-Policy` | `no-referrer` |
| `X-Frame-Options` | `DENY` |

### Independent API and MCP access

The dashboard controls HTTP API and MCP tool access separately:

| Setting | External HTTP API | MCP tools |
|---|---|---|
| `off` | Refuses every `/api/v1/...` request | Refuses every tool call |
| `read-only` | Allows `GET`; refuses all mutations, including `POST` previews | Allows check, list, zone list, app show, history list and history show |
| `read-write` | Allows reads and mutations with the existing guards | Allows all tools |

Both default to `read-write` when no settings file exists, preserving existing
clients. `GET /healthz` stays available with HTTP API access off. Dashboard
operations, the command line, and the automatic registry sweep operate
independently of these switches. Turning an interface off does not release
reservations, stop processes, uninstall integrations, or terminate MCP.
MCP clients launch and manage their own `troll mcp` processes.

`GET /dashboard/api/v1/access` returns:

```json
{"schema":1,"http_api":"read-write","mcp":"read-only"}
```

`PATCH /dashboard/api/v1/access` accepts both fields in one JSON object,
without `schema`. It requires the dashboard token, matching `Origin`, and
`Content-Type: application/json`; it does not require `If-Match`. Unknown,
repeated or missing fields and unknown mode names are rejected. A successful
reply has the same shape as the read. The dashboard stays usable while either
or both external interfaces are off, so settings can be restored there.

Settings are atomically written to `access-policy.json` beside `serve.token`
in the private state directory. Each HTTP request and MCP tool call reloads
the file, including calls on already-running MCP connections. A call admitted
before a settings change may still finish. The settings survive service and
client restarts. Invalid or unreadable settings fail closed with
`AccessPolicyError` (HTTP 500, or an MCP structured tool error); a denied
request returns `AccessDenied` (HTTP 403, or an MCP structured tool error,
exit code 3).

These are application access settings for the local user, not an operating
system sandbox. A process running as that user can read the dashboard token
from the page, change the state file, or invoke the unrestricted command line.
The Host, Origin and separate-token checks protect the browser boundary;
they do not isolate programs sharing the account.

### Console service observations and command plans

Service details and bounded logs are available only through dashboard-token
routes, outside the external API and its OpenAPI document:

| Method and path | Request | Successful reply |
|---|---|---|
| `GET /dashboard/api/v1/service` | — | `schema`, `platform`, the serving `console` (PID, uptime, registry and configured port), and OS `services` |
| `POST /dashboard/api/v1/service/plan` | `action`: `install`, `start`, `stop`, `restart`, `uninstall`, `enable` or `disable`; optional `manager`: `systemd`, `launchd`, `windows-task` or `windows-service` | `schema`, `action`, `manager`, `execution: "operator"`, `explanation`, `reconnect`, `prerequisites`, `commands` and definition `artifacts` |

Each observed service reports `installed`, `running` and `auto_start` as
booleans or `null` when unverified, plus its manager, identity, diagnostics,
log source, bounded log lines, and whether its PID hosts this console.
An OS query has a five-second response deadline; an unfinished observation
blocks another observation until its worker finishes. The service does not
signal or terminate that query process.

The plan route produces commands and definition contents for review and
execution in an operator's terminal. It does not install a service, run the
commands, start or stop a process, or change startup configuration. Stopping
the service serving this dashboard disconnects the browser; restart and
reconnect through the operating system. The plan response includes that
recovery guidance.

### OpenAPI reference

`GET /openapi.json` serves the bundled OpenAPI 3.0.3 document. It covers all
32 external operations, including parking, with request and response schemas,
path and query parameters, token authentication, origin requirements and
error responses. `GET /docs` serves the locally bundled Swagger interface;
`/swagger` redirects there. The documentation stays readable when HTTP API
access is off. The separate dashboard control and service routes above are
not external API operations. Mutation requests made through the reference
still require the external token from `serve.token` and a matching `Origin`.

### JSON endpoints

Send a JSON object with `Content-Type: application/json` on every `POST`
and `PATCH`. Parameters such as `charset=utf-8` are allowed. A missing
or unsupported content type returns 415, including types ending in
`+json`. Routes that deserialize JSON reject unknown and repeated body fields.
History Restore requires an empty object (`{}`). Malformed JSON, unknown
fields, arrays, null and a missing body with JSON content type return 400
before recovery begins.
The request body limit is 64 KiB (65,536 bytes), including routes that don't read a body.
An oversized body returns 413. The `GET` and `DELETE` routes below take no
body. Send `{}` for a default renewal. An empty sweep request uses the
unscoped behavior below. Durations are strings
such as `"30m"` or `"1h"`. API replies are JSON with `schema: 1`.

Every `PATCH` requires one `If-Match` header with the tag from the last
read. Claim, component, app, lease, lease group and zone deletions accept
the same header optionally. Use the app tag from `GET /api/v1/apps/{app}` or
`GET /api/v1/apps` to confirm the entire app. Send a bare tag or enclose
it in double quotes. Weak tags, wildcards, lists and repeated headers
return 400. An absent tag on `PATCH` returns 428. A stale tag returns 412.
Read the target again and review the intended change before retrying
with its current tag.

For the verified service and registry, set `TOKEN` to that instance's session
token and substitute its bound port for `<port>`. This example previews the
sweep and preserves the allocations and processes.

```sh
curl -X POST 'http://127.0.0.1:<port>/api/v1/sweep' \
  -H "Origin: http://127.0.0.1:<port>" \
  -H "X-Troll-Token: $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"dry_run":true}'
```

#### Read the registry and preview or run a sweep

| Method and path | Request | Successful reply |
|---|---|---|
| `GET /healthz` | — | 200, `{"schema":1,"status":"ok"}` |
| `GET /api/v1/snapshot` | Optional `kind`, `role`, `proto` and `include_ephemeral_udp=true` filter ports and drift as on their respective endpoints. Apps and zones remain complete. | 200, `ports`, `drift`, `apps`, and `zones` from one registry load and one listener scan |
| `GET /api/v1/ports` | Optional query filters `kind=ours\|system\|third-party`, `role=app\|service`, `proto=all\|tcp\|udp` and `include_ephemeral_udp=true` | 200, the [list](#list) object, including `complete`, `skipped_rows`, and passive `service_info` |
| `GET /api/v1/ports/{port}` | Port number in the path; optional `proto=tcp\|udp` (default TCP) | 200, the [check](#check) object with tagged entries; 409 `OsExcluded` for an otherwise unused OS-excluded port, 500 `EphemeralRange` when exclusion reads prevent a free verdict |
| `GET /api/v1/drift` | Same optional filters as `/api/v1/ports` | 200, the [drift](#list---drift) object |
| `GET /api/v1/history` | — | 200, `retention_days` (30) and `entries` removed within the last 30 days |
| `POST /api/v1/history/{id}/restore` | Empty JSON object `{}` only | 200, restored `history_id`, `kind`, `project`, `tier`, and tagged `entries` (404 `HistoryNotFound` if absent or expired, 409 on registry/listener/zone conflict or OS-excluded lease, 500 `Probe` on failed lease restore observations) |
| `POST /api/v1/sweep` | Optional boolean `dry_run` (default `false`). For a real sweep, send the dry run’s `review_tag` for an exact-set check (409 on drift), or optionally send `leases`, an array of `{port, protocol, bind, leased_at}` identities from the reviewed preview. | 200, the [sweep](#sweep) object. A scoped sweep also returns `kept`, the requested identities it skipped. |

External `GET` requests require the allowed `Host` and an access policy that
permits reads; they do not require a token or `Origin`. The corresponding
`/dashboard/api/v1/...` reads use the same handlers and port-availability
checks, require the dashboard token, and remain available when external API
access is off. `protocol` is also accepted as an alias for the `proto` query.
List and drift default to both protocols. Snapshot includes both protocols
and does not apply the list's kind, role or protocol filters.

Omitting protocol selects TCP. Send `"protocol":"udp"` for UDP leases.
A scoped sweep removes leases whose port, protocol, bind and start time match the
preview and that are still reclaimable when the registry is locked. The
`kept` array contains requested identities that were absent or no longer
reclaimable. The `kept_overdue` and `kept_unknown` arrays cover all leases
with those states. An empty `leases` array removes nothing. Omitting `leases`
sweeps all reclaimable leases at execution time. Preview with `dry_run: true`,
review which leases you manage, and send their exact `{port, protocol, bind, leased_at}`
identities in `leases` with `dry_run: false`. Use an unscoped request only if
you administer the entire selected registry and intend to remove every lease
that is reclaimable at execution. Both forms leave permanent claims and all
processes in place.

#### Register and edit permanent claims

| Method and path | Request | Successful reply |
|---|---|---|
| `POST /api/v1/claims` | Integer `port` from 1 to 65535, strings `project` and `service`. Optional strings `bind` (IP address, default `127.0.0.1`), `role` (`app` by default or `service`), `container`, `web` (path), `web_scheme` (`http` or `https`) and `component`, plus `used_by` (array of project names). | 201, the new [claim](#claim) with `tag`. Read it back for the derived `link`. |
| `PATCH /api/v1/claims/{port}` | Optional `service`, `bind`, `role`, `container`, `used_by`, `web`, `web_scheme` and `component`, with the same types as creation. Optional booleans `clear_used_by`, `no_web` and `no_component` default to `false`. | 200, the updated permanent entry with `tag` and any eligible `link`. |
| `DELETE /api/v1/claims/{port}` | Optional query `force_shared=true\|false` (default `false`). A service with dependents requires `true`. | 200, the [release](#release) object with `tier: "permanent"`. |

Before deleting a claim you manage, confirm it with `GET /api/v1/ports/{port}`
and send its tag in `If-Match`. Review any dependents before forcing a
shared-service release. Any process on the port keeps running.

A claim edit keeps the port and project fixed and leaves omitted fields
intact. Before clearing a field, confirm you manage the current claim and
review the field to clear. Send its matching boolean, or `"container": null`
for the container name, with the reviewed tag in `If-Match`. Only the `service` role accepts a
nonempty `used_by` list. Review dependent projects before clearing them in a
separate edit to change a service's role to `app`. Use the claim's port in
the same `PATCH` route to edit a component.

#### Borrow and return ports

| Method and path | Request | Successful reply |
|---|---|---|
| `POST /api/v1/leases` | Strings `project` and `purpose`. Optional string `duration`, positive integer `pid`, IP address string `bind`, string `pool` (named `[pools]` entry from `config.toml`), and `group` (array of component names). | 201, the [lease](#lease) object, or `group`, `group_tag`, `contiguous` and tagged `leases` for a stack. |
| `PATCH /api/v1/leases/{port}` | Optional strings `purpose` and `duration`. A supplied duration resets expiry from now and is capped at `lease_max`. Omit it to retain the expiry. | 200, the updated lease with `tag`. |
| `POST /api/v1/leases/{port}/renew` | Optional strings `duration` and `leased_at`. Optional `If-Match` with the reviewed lease tag. | 200, the [renew](#renew) object. |
| `DELETE /api/v1/leases/{port}` | Optional `leased_at` query parameter and optional `If-Match` with the lease's `tag`. | 200, the [release](#release) object with `tier: "lease"`. |
| `POST /api/v1/lease-groups/{group}/renew` | Optional string `duration` and optional `If-Match` with the reviewed `group_tag`. A stale tag returns 412. | 200, `group`, `group_tag` and the renewed, tagged `leases`. |
| `DELETE /api/v1/lease-groups/{group}` | Group ID in the path and optional `If-Match` with the stack's `group_tag`. | 200, `group` and the removed `leases`. |

Lease creation uses the service process's nonempty `TROLL_HOLDER`, then
`USER`, then `unknown`. Group renew and release check that holder on
every member. To change a stack member's purpose or expiry, edit the
individual lease by port. Creation returns `EphemeralRange` if the Linux
ephemeral range could not be read at startup. A single-lease deletion can
remove a lease held by any holder and leaves permanent claims intact.
To act on a specific lease, send the `leased_at` timestamp from your own
lease reply. If you no longer have it, let the lease expire without renewing
or releasing it. For group release, start with the group ID from your
own stack reply and compare its members with `GET /api/v1/ports`. The
service's current holder must match the stack's original holder.

For single-lease deletion, troll compares a supplied `If-Match` with the
lease's current `tag` before checking any supplied `leased_at`. For stack
deletion, troll compares a supplied `If-Match` with the current
`group_tag`. Read the lease tag from `GET /api/v1/ports/{port}` and the
group tag from any member row in `GET /api/v1/ports`. Troll compares
tags under the registry lock. If the supplied tag differs, troll returns
`412 Stale` and removes no leases. If the single lease is gone, troll returns
`404 NotFound` before comparing its tag. If all stack members are gone, troll
compares the supplied tag with the empty set's tag and returns `412 Stale` if
they differ.

Renew takes an RFC 3339 string in the JSON body. Delete takes it in
the query string, with `+` in a numeric offset encoded as `%2B`. The
timestamp may have a fractional second with 1–9 digits. Seconds must be
`00`–`59`, and the offset must be `Z`, `z`, or a numeric offset in `±hh:mm`
form. Every `leased_at` emitted by troll qualifies. If a renew or delete
request omits `leased_at`, the server targets whichever lease currently
occupies the port. A malformed timestamp returns 400. A mismatch in the
start-time check returns `409 Changed`.

#### Set aside ports with red zones

| Method and path | Request | Successful reply |
|---|---|---|
| `GET /api/v1/zones` | — | 200, tagged `zones`, `conflicts` and `conflict_count`. |
| `POST /api/v1/zones` | String `label` and `ports` (array of strings such as `["0-1023", "8080"]`). Optional string `reason` and boolean `enabled` (default `true`). | 201, tagged `zone` and its `conflicts`. |
| `PATCH /api/v1/zones/{label}` | Optional `ports` and `enabled` as on creation. Omit `reason` to keep it, send a string to replace it, or send `null` to clear it. | 200, tagged `zone` and its `conflicts`. |
| `DELETE /api/v1/zones/{label}` | Zone label in the path. | 200, the removed, tagged `zone` and an empty `conflicts` array. |

Each zone lists its `label`, `ports`, `enabled` state and optional `reason`.
Zone labels allow 1–64 ASCII characters from `[A-Za-z0-9._-]` (rejecting `.`
and `..` on creation); display casing is preserved while duplicate checks and
path lookups match case-insensitively on the lowercase canonical key.
A conflict names the zone `label` and affected `port`, `tier` and `project`. The list route reports an allocation once per overlapping enabled
zone in `conflicts` and counts that allocation once in `conflict_count`.
Before enabling, disabling or deleting a zone you manage, replacing its ranges or
clearing its reason, confirm its label, ranges, state and relevant fields
with `GET /api/v1/zones` and send its tag in `If-Match`. Existing allocations
stay registered and their processes keep running.

#### Reserve and manage a project's ports

| Method and path | Request | Successful reply |
|---|---|---|
| `GET /api/v1/apps` | — | 200, an `apps` array of objects with `app` (project name), `tag` and `entries` (tagged claims). |
| `GET /api/v1/apps/{app}` | Project name in the path. | 200, `app`, `tag` and `entries`. |
| `POST /api/v1/apps` | String `app` and `components` (array of names, optionally suffixed `:service`). Optional IP address string `bind` and `pins` (array of `COMPONENT=PORT` strings). | 201, `app`, the new `entries`, and `contiguous` for the automatic assignments. |
| `POST /api/v1/apps/{app}/components` | `components`, and optional `bind` and `pins`, as on reservation. The project comes from the path. | 201, `app`, the added `entries`, and `contiguous`. |
| `DELETE /api/v1/apps/{app}/components/{component}` | Optional query `force_shared=true\|false` (default `false`). A service with dependents requires `true`. | 200, `app` and an `entries` array containing the removed component. |
| `DELETE /api/v1/apps/{app}` | Required query `confirm={app}` with the exact project name. External dependents cause a refusal. | 200, `app` and the removed `entries`. |

Before supplying a pin, use `GET /api/v1/ports/{port}` and `GET /api/v1/zones`
to check for claims, leases, live listeners and enabled zones. Choose a free
port outside enabled zones, the lease range and the operating system's
ephemeral range. See the [fixed-port check](../../RUNBOOK.md#check-a-fixed-port).

Before deleting a component or app, use `GET /api/v1/apps/{app}` to confirm
you manage that component or every permanent member of the project, including
unlabeled claims. Use the component tag for component deletion and the app
tag for whole-app deletion in `If-Match`. Review a shared component's
dependents before forcing its removal. Both actions leave every process
running.

#### Park and reactivate components

Parking saves configuration and releases reservations. It never stops a
process; reactivation reserves ports without starting one. Saved components
do not reserve their former ports. See the [parking guide](parking.md) for
the full workflow and conflict rules.

| Method and path | Request | Successful reply |
|---|---|---|
| `GET /api/v1/parking` | — | 200, `saved` components with their saved reservation, ID, project, port, protocol, component and kind |
| `POST /api/v1/parking/preview` | Required `app`. Optional `action`: `park`, `reactivate` (default) or `release`; optional `scope`: `all` (default) or `claims`; optional `port`, `protocol` (`tcp` default) and saved `id` select a component | 200, `app`, `expected_tag`, `changed`, `complete`, and proposed `entries` |
| `POST /api/v1/parking/park` | Selection as above and `expected_tag` from the accepted park preview | 200, the `saved` components |
| `POST /api/v1/parking/reactivate` | Selection, `expected_tag`, and `entries` from the accepted reactivation preview; optional `confirm_replacements` (default `false`) | 200, the committed preview result |
| `POST /api/v1/parking/release` | Selection, `expected_tag` from the accepted release preview and `confirm` equal to the exact app name | 200, the `released` components |

All replies include `schema: 1`. Each preview entry carries `id`, `kind`,
`component`, `protocol`, `old_port`, proposed `port` (or `null`), and `reason`.
Copy the complete reviewed entries into reactivation. If a former port is
unavailable, review proposed replacements and explicitly confirm them.
The preview tag checks the selected registry state under the mutation lock;
a concurrent change refuses the operation instead of applying stale choices.
Changes are atomic across the selected components. Shared services with
external dependents are refused. These `POST` routes require normal external
API write access and credentials even for a preview.

#### Entry tags and web links

`tag` represents the current contents of a claim, lease, zone or app.
An app tag covers the tags of every permanent entry in the project.
Read claim and lease tags from `GET /api/v1/ports/{port}` and zone tags from
`GET /api/v1/zones`. An edit returns the resulting entry tag. Single claim
and lease releases and whole-stack release return plain removed entries.

The optional `link` in tagged permanent entries from port reads, claim
edits and app replies is derived from the stored `web.scheme` and
`web.path`. The full URL is never stored. Input `web` is a path starting
with `/`, at most 128 characters from `[A-Za-z0-9._~/-]`. The default
scheme is `http` and the default path is `/` when only a scheme is given.
The link uses `127.0.0.1` for binds of `127.0.0.1` or `0.0.0.0` and `[::1]`
for binds of `::1` or `::`. Other binds omit `link`.

#### Errors

HTTP errors use the same [error envelope](#errors-and-exit-codes) and exit
codes as the CLI where applicable.

| Status | Meaning |
|---|---|
| 400 | Usage or `InvalidRequest`, including malformed JSON, invalid proposed changes, invalid path or query parameters, or an invalid `If-Match` header |
| 401 | `Unauthorized` because the required external mutation or dashboard request token is missing, repeated or incorrect, with exit code 3 |
| 403 | `Forbidden` for a missing, repeated or disallowed `Host`, a disallowed request target authority, or a missing, disallowed or repeated mutation `Origin`; `AccessDenied` when the external API policy refuses a request, with exit code 3 |
| 404 | Missing claim, lease, stack, app, component or zone, or an unlisted route or method apart from `OPTIONS`. A valid port lookup still returns 200 when the port is free. |
| 405 | `MethodNotAllowed` for `OPTIONS`, with exit code 2 |
| 409 | Refused operation, including `PortTaken`, `InZone`, `OsExcluded`, `SharedService`, `AppHasDependents`, `ConfirmationMismatch`, `NotHolder` or `Changed`; an OS-excluded port lookup can also return this status |
| 412 | `Stale` because the supplied tag differs from the current tag, with exit code 3 |
| 413 | `PayloadTooLarge` because the body exceeds 64 KiB, with exit code 2 |
| 415 | `UnsupportedMediaType` for a missing or invalid JSON content type, with exit code 2 |
| 428 | `PreconditionRequired` because a `PATCH` lacks `If-Match`, with exit code 2 |
| 500 | Stored registry or operational failure, including `InvalidRegistry` for invalid stored fields, `RegistryParse` for unreadable TOML syntax, and `AccessPolicyError` for invalid or unreadable access settings |
| 503 | Registry lock timeout, with `Retry-After: 1` |

An automatic sweep first runs after one `sweep_interval`, which defaults to one
hour and can be at most seven days. Request logs contain method, path, status
and elapsed milliseconds. A path containing a percent sign is logged as
`[encoded path]`. The service counts dropped log lines after a write error
or queue overflow and attempts to report them when standard error resumes. SIGINT or SIGTERM
stops acceptance of new connections and gives active requests and any sweep
in progress up to 10 seconds to finish. If the deadline is reached, the service
exits 0 and makes a best-effort attempt to log the drain timeout.

## MCP

`troll mcp` uses Model Context Protocol (MCP) JSON-RPC over standard input and
output. The [independent access setting](#independent-api-and-mcp-access)
is enforced on each tool call; lifecycle negotiation and tool discovery
remain available even when tool access is off. Clients manage their own MCP
process lifetime. Standard output carries one protocol message per line. The protocol
always uses JSON and accepts `--json` with no change in behavior.

The primary version is `2026-07-28`. Send `server/discover` to read the
supported versions, capabilities, instructions and server identity. Every
request, including discovery, carries its protocol version and client
capabilities in `params._meta`.

```json
{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{},"io.modelcontextprotocol/clientInfo":{"name":"my-client","version":"1.0"}}}}
```

The discovery result lists `supportedVersions`. Modern results identify
Troll in `_meta["io.modelcontextprotocol/serverInfo"]`. Unknown inline
versions return `-32022` with `error.data.supported`, including on startup
`ping`. A modern `ping` returns method not found (`-32601`). Legacy clients
can send an unversioned startup ping or negotiate `2025-11-25` with
`initialize`. An `initialize` offering `2026-07-28` receives the legacy
counteroffer. Use `server/discover` for the newer protocol.

Keep request lines within 1 MiB including the newline. Each encoded reply
is limited to 8 MiB before the newline. Use at most 16 outstanding requests
with distinct JSON-RPC IDs. Excess concurrency returns `-32000`. A supplied
`used_by` list may contain at most 256 projects. Keep draining standard
output. A blocked write ends the stream after five seconds. If a reply is
truncated or too large, check the registry before retrying a write.

| Tool | Required arguments | Optional arguments | Reply |
|---|---|---|---|
| `troll_check` | `port` | | [Check](#check) |
| `troll_list` | | `kind`, `role`, `drift` | [List](#list) or [drift](#list---drift) |
| `troll_lease` | `project`, `purpose` | `duration`, `pid`, `bind`, `pool`, `group`, `protocol`, `request_id` | [Lease or stack](#lease) |
| `troll_renew` | `port` and `leased_at`, or `group` | `duration`, `if_tag` (group only) | Renewed lease or stack |
| `troll_release` | `port` and `leased_at`, `group`, or `claim` | `if_tag` for a lease or group | Removed lease, stack or permanent claim |
| `troll_claim` | `port`, `project`, `service` | `role`, `bind`, `container`, `used_by`, `web`, `web_scheme`, `component` | [Claim](#claim) |
| `troll_edit` | `port`, `tag`, `changes` | | Updated claim with `tag` and any eligible `link` |
| `troll_lease_edit` | `port`, `tag` | `purpose`, `duration` | Updated lease with `tag` |
| `troll_zone` | `action` and the fields for that action | | [Zones and conflicts](#set-aside-ports-with-red-zones) |
| `troll_app` | `action`, `app` and the fields for that action | | [App entries](#reserve-and-manage-a-projects-ports), or the updated claim for `edit` |
| `troll_history` | `action` (`list`, `show`, `restore`) | `id` (required for `show` and `restore`) | 30-day removal history list, single entry, or restored entries |

Use `ours`, `system` or `third-party` for `kind` and `app` or `service` for
`role`. The claim role defaults to `app`. Set the boolean `drift` to `true`
for the drift report. `duration` is a positive integer followed by `s`, `m`,
`h` or `d`, and `used_by` is an array of project names. Renew and release
of a single lease require the `leased_at` from your own lease reply. If
you no longer have it, let the lease expire. A stale timestamp returns
`Changed`. [Timestamp format](#json-endpoints)

Set `group` to an array of component names on `troll_lease` to lease a
temporary stack. Pass the returned group ID as `group` to `troll_renew`
or `troll_release` after confirming the current members of your stack with
`troll_list`. For renewal or release, pass the reviewed `group_tag` as `if_tag`. If
it changed, refresh and review the members again. Both operations use the server's holder and act on the entire stack. Group
release preserves other allocations and all processes.
For single lease release, pair `if_tag` with your original `leased_at`.
To release a permanent claim you manage, confirm it with `troll_check` and pass
`claim: {port, tag}` to `troll_release`. A release leaves all processes running.
If the service has dependents, confirm them before adding
`claim.force_shared: true`.

Before editing a lease, match the port, protocol, bind, holder, project and
`leased_at` to your own lease reply. The edit tools take the current `tag`
from `troll_check`. If you get
`Stale`, re-read before editing. The `changes` object and the steps for
reviewing fields to clear are the same as for the
[claim PATCH body](#register-and-edit-permanent-claims).

For `troll_zone`, the actions are `add`, `list`, `edit`, `enable`,
`disable` and `remove`. Supply `label` except for `list`. On `add`, pass
`ports` and optionally `reason` or `disabled: true`. Before enabling, disabling or
removing a zone you manage, replacing its ranges or clearing its reason,
use `list` to verify its label, ranges and state and review the relevant
fields. For `edit`, pass the reviewed `tag`, `ports` to replace the ranges or
`reason: null` to clear the reason. The `tag` is optional in the `remove`
request schema. Always send the reviewed tag with `remove`. **Neither `enable`
nor `disable` accepts a tag** — both take the label alone, here and on the
command line — so toggle by label only in a registry where you control changes
to that label, and otherwise use the tagged toggle through HTTP, a `PATCH` with
`If-Match`.

For `troll_app`, the actions are `reserve`, `show`, `add`, `remove`,
`edit` and `release`. For `reserve` or `add`, pass `components` and
optionally `bind` or `pins`, with the same [pin checks as HTTP](#reserve-and-manage-a-projects-ports).
For `remove` or
`edit`, pass `component`. A shared component removal accepts
`force_shared: true`. An edit requires `tag` and `changes` as for
`troll_edit`. App release also requires `confirm` with the exact app name.
The request schema makes `tag` optional for `remove` and `release`.

Before either action, use `show` and verify the component you manage or
all permanent members of the project, including unlabeled claims. Always
send the component tag for `remove` and the app tag for `release`. Review
dependent projects before forcing a shared component removal. Both actions
leave all processes running. CLI component removal, app release and zone
removal take the reviewed tag as `--if-tag TAG`.

Troll leases the lowest free port in the configured lease range and refuses a
new lease duration above the configured maximum. When you finish, release your
lease using its original `leased_at`. The process on the port keeps running.
A sweep removes expired leases whose ports are silent, and can also
reclaim a silent lease before expiry if its supplied PID has exited. Expired
leases with a listening port stay registered as overdue. To sweep leases you
manage, use the reviewed identities in the [HTTP sweep](#read-the-registry-and-preview-or-run-a-sweep).
The CLI and the service's automatic sweep reevaluate the entire selected
registry. All sweep forms leave permanent claims and all processes in place.
Renew resets expiry to now plus
the duration. It uses the configured lease duration by default and caps
the duration at the configured maximum.
A shorter duration can shorten the lease.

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
a new lease if needed and let the unknown one expire. To clean up reclaimable
leases you manage, pass the identities from a preview to the
[scoped HTTP sweep](#read-the-registry-and-preview-or-run-a-sweep). A bare
`troll sweep` reevaluates the whole registry, so use it only if you manage that
entire registry. Sweeps leave permanent claims and processes in place.

The tool result's `structuredContent` is the same JSON object as the command
line's `--json` output. The result also carries that object as JSON text in
`content`. Refusals and operational failures use `isError: true` and carry the
[CLI error envelope](#errors-and-exit-codes) in both forms, including the CLI's
exit code for the error. Invalid arguments to a known tool also use this
envelope with `InvalidRequest` and exit code 2. An unknown tool or malformed
call envelope returns JSON-RPC invalid params (`-32602`). Repeated JSON keys and explicit
`null` in `arguments`, `requestState` or `inputResponses` on a tool call
also return `-32602`. Omit optional envelope fields when unused.

## Errors and exit codes

Registry and inspection errors print a human diagnostic to standard error.
With `--json`, standard output also contains an object with `schema` and
`error`. The error's `kind` is a machine-readable name, `message` is the
diagnostic text, and `exit_code` is the process exit status. `doctor` returns
its report on check failure or lock timeout.

```json
{"schema":1,"error":{"kind":"PortTaken","message":"port 8123 is registered to 'notes-app'","exit_code":3}}
```

| Code | Meaning | Error kinds |
|---|---|---|
| 0 | Success | Successful reply with `schema`. |
| 1 | Failure | `MissingConfigHome`, `MissingStateHome`, `MissingDataHome`, `ConfigIo`, `InvalidConfig`, `RegistryHomeIo`, `RegistryIo`, `RegistryParse`, `InvalidRegistry`, `NewerSchema`, `RegistrySerialize`, `RegistryMissingBackupPresent`, `ChangedDuringUpdate`, `CommittedNotDurable`, `InvalidPolicy`, `NonPositiveDuration`, `TimestampOutOfRange`, `Probe`, `EphemeralRange`, `Json`, `Output`, `Timestamp`, `WithSetup`, `Serve`, `SetupIo`, `Unsupported`. |
| 2 | Command usage error | `Usage`, `InvalidRequest`. |
| 3 | Operation refused | `PortTaken`, `RangeExhausted`, `PoolNotFound`, `NotHolder`, `SharedService`, `ServiceHasDependents`, `NotFound`, `HistoryNotFound`, `Changed`, `Stale`, `DurationTooLong`, `Ambiguous`, `AllocationExhausted`, `InZone`, `OsExcluded`, `ZoneExists`, `ZoneNotFound`, `AppAlreadyExists`, `AppNotFound`, `ComponentNotFound`, `ConfirmationMismatch`, `AppHasDependents`, `GroupNotFound`, `ConfigChanged`, `ZoneConflictsChanged`, `ServiceIdentityUnknown`, `NoServicePort`, `UnitExists`, `InvalidExecutablePath`, `PluginExists`. |
| 4 | Registry lock deadline expired | `Locked`. |

A `CommittedNotDurable` error means the registry update took effect before
the final directory sync failed. The registry may already contain a newly
created lease or show that a release removed one. Before retrying a claim,
renew or release, read the current registry using `troll check <port> --json`.
For a lease mutation, compare the current entry to the `leased_at` you already
have. For a claim release, confirm the intended claim and use its current
tag. A release leaves processes running. If allocation failed before you received your lease reply, let the
unknown lease expire and take a new one if needed. The visible result may
not survive a crash or power loss.

`claim`, `renew` and `release` can operate without a listener probe.
`check`, `list`, `explain`, `lease`, `sweep`, `with`, `init`, `doctor` and
`setup service` are supported on Linux, macOS, and Windows. On Windows,
`netsh` excluded TCP and UDP port ranges (such as Hyper-V/WinNAT reservations)
are applied to the corresponding protocol during lease and app allocation
and lease restoration. Otherwise unused excluded ports are refused by
`check` with `OsExcluded` (exit 3) and reported by `explain` as `excluded`
with `os_excluded_range`. Doctor's `os excluded ranges` check covers TCP.

## Optional configuration

troll reads `$XDG_CONFIG_HOME/troll/config.toml` when `XDG_CONFIG_HOME` is
absolute. Otherwise it uses `$HOME/.config/troll/config.toml` on Linux,
`$HOME/Library/Application Support/troll/config.toml` on macOS, or
`%APPDATA%\troll\config.toml` on Windows. An absent entry uses the defaults. An unreadable
entry, including a dangling symlink, is a configuration read error.
Every field is optional and unknown fields are errors. This example uses the
default lease durations and allocation ranges, which you can configure.

```toml
registry_home = "/path/to/registry"
lease_default = "24h"
lease_max = "7d"
lease_range = [20000, 24999]
app_range = [10000, 19999]
service_port = 7201
sweep_interval = "1h"
project_roots = ["/path/to/projects"]
third_party = ["docker-proxy", "com.docker.*", "wslrelay", "qemu-system-*", "adb"]
```

| Field | Meaning and default |
|---|---|
| `registry_home` | Directory for `registry.toml` and `registry.lock`. Defaults to the config directory. |
| `lease_default`, `lease_max` | Default and maximum positive durations, using an integer followed by `s`, `m`, `h` or `d`. Defaults are `24h` and `7d`. |
| `lease_range` | Two integers in an array, inclusive. Defaults to `[20000, 24999]`. A known operating-system ephemeral range must be disjoint from this range. |
| `app_range` | Two integers in an array, inclusive. Defaults to `[10000, 19999]`. If omitted and the default overlaps `lease_range`, troll uses the largest free span of at least 1,000 ports outside the lease range and any known operating-system ephemeral range. The lower bound is 1024 or, on Linux, the configured `ip_unprivileged_port_start` if readable and higher. Ties go to the lowest span. If no span qualifies, set a disjoint `app_range` explicitly. |
| `service_port` | Optional port from 1 to 65535 for `troll serve`. |
| `sweep_interval` | Positive duration between automatic sweeps. Defaults to `1h`. |
| `project_roots` | Directories the classifier checks. Defaults to `$HOME/projects` when `HOME` is set. Linked Git worktrees resolve to their main repository name. |
| `third_party` | Exact executable names or prefixes ending in `*`. Defaults to the patterns shown above. |
| `[pools]` | Optional TOML table mapping pool names (`[a-z0-9_-]`) to inclusive `[start, end]` port ranges inside `lease_range`. Selected with `--pool NAME` or JSON `pool`. |

Relative `registry_home` and `project_roots` paths are resolved against the
config directory. Empty classifier arrays disable their respective rules.
On Linux, macOS, and Windows, an unreadable or malformed ephemeral port range
makes `lease` and `with` fail with `EphemeralRange` before accessing the
registry. An unavailable ephemeral range alone still permits fixed-port checks.
Failed OS exclusion reads also block allocation. For the affected protocol, `check` and `explain`
refuse a `free` verdict with `EphemeralRange`; lease restoration refuses
with `Probe`, preserving its recovery entry. `doctor` reports a failed range
check. Diagnostic commands can still report known listeners and registry
entries. The registry lock uses the store's 10-second default timeout.

## Upgrade

`troll upgrade --check --json` returns schema 1 with `current`, `latest`,
`channel`, `executable`, `status` and `restarted`. Status is `current` for
equal or newer builds and `available` for older builds. Use `--yes --json`
to apply. Success after replacement reports `upgraded` and a `backup` path.

## Manifest and environment updates

`troll sync --dry-run --json` validates the proposed registry. Existing
components must agree with the declared protocol, pinned port and any
specified metadata, including an inherited manifest bind. A conflict
requires review and an explicit edit. A dry run reserves nothing.
For a new pinned component, a failed OS exclusion lookup for its protocol
returns `Probe` in both preview and apply. An already matching pinned
component requires no new reservation.

`troll env APP --write FILE` and `troll sync --write-env FILE` update
component port variables in a dotenv file. Use plain assignments, optional
`export`, comments and single- or double-quoted values. Quoted values may
span lines. Unsupported syntax such as shell substitutions in unquoted
values can cause a refusal. The registry update in sync commits before
the separate environment-file update. If that write fails, inspect the
claims before retrying.

Container metadata is optional. Each process permits one outstanding
query per runtime and waits up to 750 ms for results across Docker and
Podman. A slow query can finish after the request returns. Only a
matching address, port and protocol with unambiguous observed metadata
can prefill a listener's container name.
