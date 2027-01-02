# Runbook

Troll's command line and MCP server use the registry directly. The optional
local service provides the HTTP API, browser console and automatic sweep.
See the [command-line guide](docs/guides/command-line.md), [console guide](docs/guides/console.md)
and [HTTP and MCP reference](docs/guides/json-output.md#service).
When revising a procedure, include the
[prior review checks](docs/guides/historical-corrections.md#reviewing-installation-changes)
in the review brief and verify each one against the revised instructions.

## Start and stop

Run `troll init` for first-time setup. Review the configuration,
registry, state directory and proposed changes before applying them. If init
offers to replace an existing `config.toml`, verify its path and registry,
review the proposed changes. Init keeps a symlink when reading but refuses
to replace one. For a regular file, the replacement preserves the displaced
file at the reported backup path. If a concurrent save is detected, compare
both files before retrying. A Windows replacement briefly leaves the path
vacant. If restoration fails, use the reported recovery directory. A registry
commit can precede a failed config save. Inspect the reported claim and zone
before making any further changes.

The service resolves its registry directory at startup and keeps using that
path if an alias changes. Restart it to select a different registry.
Interactive Linux activation checks the loaded unit path, installed contents,
reload status and absence of overrides before enabling the service.

The wizard's unit question is **Background service — write a systemd user unit
for troll serve?**, and it reads the same whether or not a unit is already
installed, so work through the
[unit file review](docs/guides/json-output.md#setup-service) *before* you
answer it rather than waiting to be told an existing unit is there. Answering
no means no unit is written or upgraded. The separate **Enable the service
now** question governs only enablement and startup, so answering no there does
not spare the unit file. Every answer is a plan until the final
**Summary — apply these settings?** confirmation, which gates all of it: no
there and nothing is written, no claim is made and no unit is installed. The
one thing an earlier step leaves behind is `registry.lock`, created by reading
an existing registry. A yes to the unit and a yes to the summary leaves the
unit written, upgraded, or kept unchanged — unchanged when the installed unit
already matches what troll generates now — and init reports which. Decline
activation, then use the preflight below before starting in a dedicated
terminal or [as a systemd user service](#activate-a-systemd-user-service).

### Startup preflight

Before enabling, starting or restarting Troll, establish the environment the
new process will receive. For a foreground launch, check the exported
variables in the intended terminal and any overrides in the launch command.
For systemd, use the effective unit settings checked below.

1. Resolve the configuration and state directories independently. Troll uses
   each of `XDG_CONFIG_HOME` and `XDG_STATE_HOME` only if its value is absolute,
   then appends `troll`. If either is unset or relative, Troll falls back to:
   - **Linux:** `$HOME/.config/troll` and `$HOME/.local/state/troll` (requiring
     an absolute `HOME`).
   - **macOS:** `$HOME/Library/Application Support/troll` (requiring an absolute
     `HOME`).
   - **Windows:** `%APPDATA%\troll` (config/data) and `%LOCALAPPDATA%\troll`
     (state, falling back to `%APPDATA%\troll`).
   If the fallback is needed and the platform base variable is unset or
   relative, startup fails with a missing-home error.
2. Read `config.toml` in the resolved configuration directory. Resolve its
   `registry_home` relative to that directory if needed and follow symlinks.
   If the file or field is absent, the configuration directory is the registry.
   Confirm the path is stable, you administer the whole registry, and the
   state directory belongs to this installation. Startup replaces any
   `serve.token` in that verified state directory, and then, as a separate
   write, any `serve.status`.
3. Keep activation pending if you cannot establish the effective environment,
   state directory or registry. The automatic sweep starts after one full
   interval and reevaluates the whole registry the process actually opens.
   It removes reclaimable leases and preserves permanent claims, leases that
   are active, overdue or of unknown state, and all processes.

### Start or stop in a dedicated terminal

After the [startup preflight](#startup-preflight), start the foreground service.

```sh
troll serve
```

Open the loopback address printed on standard error in a browser. To stop the
foreground service you started, confirm that `troll serve` is still the
foreground job in that dedicated terminal, then press Ctrl+C there. This stops
that instance's API, console and automatic sweep. The service allows up to ten
seconds to drain active work, including a sweep in progress, after SIGINT or
SIGTERM.

### Activate a systemd user service

For a new unit, use the [unit file review](docs/guides/json-output.md#setup-service)
to verify the destination, then run `troll setup service` and note the path
it prints. If a unit is already installed, identify the intended file from your
installation records. For a running unit, use the [startup identity check](#verify-the-running-service)
before opening its console.

**Review the whole user manager before a reload.** A daemon reload reruns
generators and rereads all user unit definitions, drop-ins and dependencies.
It can pick up unrelated pending edits. Check the manager's unit search paths,
pending changes and generator inputs with the account owner, including changes
outside the Troll directory. This also applies to wizard activation and to
automatic reloads during enablement or disablement. If the wider effects are
unknown, keep the definition on disk and leave activation pending.

Once the reload is in scope, inspect the loaded definition before enabling or
starting Troll. Read the following output privately because it can include
environment values.

```sh
systemctl --user daemon-reload
systemctl --user cat troll.service
systemctl --user show troll.service -p LoadState -p FragmentPath -p DropInPaths \
  -p ExecStart -p ExecStartPre -p ExecStartPost -p ExecReload -p ExecStop \
  -p ExecStopPost -p Requires -p Wants -p BindsTo -p PartOf -p After \
  -p WantedBy -p RequiredBy -p BoundBy -p ConsistsOf -p ConflictedBy \
  -p Environment -p UnsetEnvironment -p NeedDaemonReload
```

The second line of properties is the reverse direction: a relation another
unit declares toward `troll.service`, and an install link in a `.wants/` or
`.requires/` directory, belong to the effective unit without appearing in the
file Troll wrote. Read them here rather than from the fragment.

Read `EnvironmentFile=` directives from the `systemctl --user cat` output
above, which includes the drop-ins, rather than from `systemctl show`. Check
which properties `show` reports and how it treats a name that is not among
them in `systemctl(1)` before writing any check against it: a check written
against a property that does not exist cannot fail.

Require `LoadState=loaded` and `NeedDaemonReload=no`. Confirm that
`FragmentPath` resolves to the intended file and the loaded unit runs the
intended Troll binary with `serve`. The manager can load a file from a
different configuration directory than the shell used for setup. Use
`systemctl --user show-environment` to check inherited values privately.
Read the fragment and drop-ins for `Environment=`, `EnvironmentFile=` and
`UnsetEnvironment=`. Inspect the contents of the effective environment files.
Work out the resulting environment using the precedence and reset rules in
`systemd.exec(5)`, which is where the order these directives combine in is
defined. Account for any other launch settings that
affect the environment or path resolution. Establish the actual `HOME`,
`XDG_CONFIG_HOME` and `XDG_STATE_HOME` the launched process will receive.
Use those values and the [startup preflight](#startup-preflight) to resolve
`registry_home` and confirm the target. Keep activation pending if any of this
is uncertain.

Establish the unit's full effect before enabling or starting it. `enable` and
`start` act on the unit the manager has loaded, drop-ins included, and what
each directive in that unit does is defined by systemd rather than by Troll:
see `systemctl(1)` for what those two commands do, `systemd.unit(5)` for the
`[Install]` section and the dependency directives, and `systemd.service(5)`
for the `Exec*=` hooks. The effective unit is wider than the fragment Troll
wrote — drop-ins, install links in a `.wants/` or `.requires/` directory, and
relations other units declare toward this one all take part in it, and none of
them is in the file — so this procedure establishes the part Troll can vouch
for, the unit Troll itself writes, and then asks you to account for every
difference between that and what the manager reports.

**What Troll writes.** The template is the whole of the unit's `[Service]`
and `[Install]`: one `ExecStart` running the Troll binary with `serve`,
`Restart=on-failure`, an `Environment=` assignment for each of
`XDG_CONFIG_HOME` and `XDG_STATE_HOME` — a unit Troll generates today always
carries both — and `WantedBy=default.target`. It declares no `ExecStartPre=`,
`ExecStartPost=`, `ExecReload=`, `ExecStop=` or `ExecStopPost=` hook, no
`Requires=`, `Wants=`, `BindsTo=` or `PartOf=` relation, and no
`[Install] Also=`. Some older renderings Troll still recognises carry one of
the two `Environment=` assignments, or neither.

**What Troll does about an entry already at the unit path**, in the order it
decides, taking the first branch that applies:

1. **Nothing there** — the unit is published by hard link and reported
   `written`. If something appears at the path first, that link fails and the
   result is `UnitExists`.
2. **Contents equal to the current template** — kept, reported `unchanged`,
   nothing written. The comparison reads *through* a symlink, so a link whose
   target matches is kept too, and `--force` does not change this branch,
   because it is decided before force is consulted.
3. **A regular file whose bytes exactly match one of the earlier renderings
   Troll recognises** — replaced by rename and reported `updated`. A symlink
   never reaches this branch even when its target matches a rendering, because
   this check tests the path's own entry rather than what it leads to.
4. **Anything else** — `UnitExists` without `--force`; with `--force`,
   replaced by rename and reported `written`.

A status is reported only after the write succeeded; an inspection or write
that fails for another reason is a `SetupIo` error and nothing is published.

**Compare, then account for every difference.** Compare the properties printed
above against what Troll writes. If anything is added — a hook, a dependency
directive, an `[Install]` entry beyond `WantedBy=default.target`, an install
link the file does not declare, or a reverse relation from another unit —
this procedure has not established what `enable`
and `start` would do on your installation, and the scope is yours to
establish: look each addition up in the manual that defines it, read any
command a hook runs and establish as whom it runs, and resolve the units named
by any dependency or `[Install]` directive. Write down what those additions
enable, start and touch, treat that as the scope of the two commands below,
and keep activation pending until every addition is accounted for.

For a unit whose reported properties match what Troll writes, in both
directions, run `systemctl --user enable troll.service` if you want automatic
startup for this unit, recheck the loaded unit and launch settings, then run
`systemctl --user start troll.service`. What each command does to a unit in
that state is what `systemctl(1)` documents — read it there — and
`systemd.unit(5)` covers how the `[Install]` section and the relations you
printed take effect. What the launched process does to Troll's own state is
the paragraph below.

**A start that actually launches a new process replaces two state files, in
order and not together.** Having bound its listener, the process generates a
fresh session token and overwrites the token file; it then opens its log
writer and starts its logger, and only after that overwrites `serve.status`.
Each write is atomic on its own; the pair is not. A launch that fails before
it binds reaches neither write, and one that fails in between leaves the new
token with no matching status.

**Replacing the token file is not a revocation.** A running service validates
requests against the token it holds in memory from its own startup. Read the
new token from the new file rather than reusing an old one, and to end a
session, stop the service rather than editing its state.

Use the [startup identity check](#verify-the-running-service) to establish
whether a service is running; these two files' timestamps do not establish it.
Keep the verified paths and effective configuration stable for future
automatic launches, including after reboot or a service failure. Check them
again before changing the settings of an enabled unit or starting it manually.
For a restart, also verify the running target using the
[stop procedure](#stop-a-systemd-user-service).

**Sweeping is not a one-off at launch:** the service keeps sweeping on its
configured interval, the first one a full interval after startup. Each
registry operation resolves the configured path once, when the operation
starts, rather than holding the directory opened at startup.

### Stop a systemd user service

Use the [generated-unit scope check](#verify-the-generated-unit-for-stop-or-disable)
first. Match its current `MainPID` to the PID from the
[startup identity check](#verify-the-running-service). If the startup registry
is unknown, use the [legacy recovery path](#recover-a-service-with-unknown-startup-identity).
A sweep already in progress can finish while the service drains.

```sh
systemctl --user stop troll.service
systemctl --user status troll.service
```

### Verify the generated unit for stop or disable

This procedure covers the stock `troll.service` generated for your
installation by `troll setup service` or `troll init`. Confirm you administer
it. Read the loaded unit and compare its fragment path and contents with your
installation record. Inspect the effective stop settings and control group.

```sh
systemctl --user cat troll.service
systemctl --user show troll.service -p LoadState -p ActiveState -p NeedDaemonReload \
  -p FragmentPath -p DropInPaths -p ExecStart -p ExecStop -p ExecStopPost \
  -p PartOf -p BindsTo -p ConsistsOf -p BoundBy -p ConflictedBy \
  -p MainPID -p ControlGroup
```

Require `LoadState=loaded` and `NeedDaemonReload=no`. For a running unit,
use `systemd-cgls` on the reported `ControlGroup` to inspect the full subtree
and confirm it contains only the identified Troll service. Check that no
relationship extends the operation to other units — in both directions, which
is what the second line of properties above is for; `systemd.unit(5)` states
which relations propagate a stop and which do not. If the unit is
transitioning between states, wait for a stable state and check it again.
A unit you did not generate, or one with drop-ins,
stop hooks such as `ExecStop`, an `[Install] Also=` entry or other processes
in its control group, requires the operator to establish its actual stop and
disable scope separately before acting.

### Rehearse the user service in isolation

Use a disposable Linux account with its own user manager, a private home,
a test registry and no existing Troll units or clients. A temporary
`XDG_CONFIG_HOME` alone still leaves the live user manager in scope.
Use an isolated machine or virtual machine when a separate manager is unavailable.

1. Confirm the active account, manager, home, installed executable and empty
   registry. Record the prior unit status and the chosen port. Follow the
   startup preflight and decline wizard activation.
2. Follow the activation procedure above. Verify the loaded fragment, enabled
   state, running PID, private registry and service health against that account.
3. Follow the stop procedure above. Verify the unit is inactive, its PID is
   gone and its listener has closed. An inactive unit can make `status` exit
   nonzero. Check the reported state.
4. Follow [teardown](#teardown) to disable the test unit. Confirm it reports
   disabled before any removal. Retain the command outcomes and paths privately.
   A restart during an upgrade covers only one part of this rehearsal.

## Ports and state

Init checks the registry, enabled red zones, configured lease range, known
operating-system ephemeral range and live listeners before choosing its port,
then rechecks when committing. Both suggestions and manual service-port
choices exclude enabled zones and those two ranges. The saved `service_port`
is used by `troll serve` unless `--port` overrides it. `--port 0` requests an
operating-system-assigned port without creating a permanent
registry claim. The service binds only IPv4 loopback. Claiming a port records
an allocation; it does not bind a socket or stop another process from binding.

### Check a fixed port

Before choosing a new fixed port for a permanent claim, app pin or manual
service port, run `troll check <port>` in the intended registry and require a
`free` verdict, with no claim, lease or live listener. Review `troll zone list`
and stay outside every enabled zone. Also stay outside the configured
`lease_range` and the operating system's ephemeral range (and any OS-excluded
TCP port ranges on Windows). To inspect the ephemeral range manually: on Linux,
read `/proc/sys/net/ipv4/ip_local_port_range`; on macOS, run
`sysctl net.inet.ip.portrange.first net.inet.ip.portrange.last`; on Windows,
run `netsh int ipv4 show dynamicport tcp` and
`netsh int ipv4 show excludedportrange protocol=tcp`. The listener check is a
snapshot.
See [configuration](docs/guides/json-output.md#optional-configuration)
for paths, ranges and defaults.

The [startup preflight](#startup-preflight) gives the configuration, registry
and state path rules. Preserve the registry, backups and configuration when
troubleshooting. Keep the service's session token private, including its file,
page source and request headers.

## Verify the running service

1. Run `troll doctor` using the configuration and state directories you
   intend to use. The service row reports `running on port P` when the
   status file's boot ID and process start time match the live PID.
2. Read `serve.status` under that Troll state directory. Confirm its `port`
   matches the port reported by `doctor`, and use `troll check <port> --json`
   to confirm the loopback listener has the recorded `pid`.
3. Compare the status file's `registry_home` with the canonical path of your
   intended registry to identify the registry selected at startup. Resolve
   relative `registry_home` values from the Troll configuration directory and
   follow symlinks. The default registry is that configuration directory.
   Troll can resolve an existing ancestor and append missing path components.
   The field can be absent in older status files or if Troll cannot
   canonicalize or represent the path. If the path matches, use the bound address
   `http://127.0.0.1:<port>/` from the status file. A `--port` override can
   make it different from `service_port` in `config.toml`.

The service pins the resolved path at startup. Do not move or replace the
resolved directory itself while the service runs. The CLI and new MCP
sessions resolve the current configuration independently.

If any check is inconclusive or the registry differs, ask the operator which
instance serves your registry. Independent instances require distinct state
directories. For a unit, `systemctl --user show troll.service -p MainPID -p FragmentPath`
helps match the unit to the verified instance. A listener or lock by itself
gives no evidence of authority to stop the service.

## After a reboot

Check `systemctl --user status troll.service` if installed, then use the
service identity check above before opening its actual bound address. Before
manually starting a service that did not come up, repeat the
[startup preflight](#startup-preflight) for its launch path, which also states
what the automatic sweep removes and keeps. Run
`troll list --drift` to inspect unclaimed listeners and silent claims. A
silent claim may belong to an application that has yet to start. If a sweep
is needed, preview it in the verified console and confirm only when you
manage all previewed leases. The console limits the sweep to those identities,
and removes an approved lease only while it is still reclaimable.
The first automatic sweep waits one full interval (one hour by default).

## Failure modes

- **No service port configured:** follow the interactive init instructions
  under [Start and stop](#start-and-stop), or choose an available override
  with the [fixed-port check](#check-a-fixed-port). Complete the
  [startup preflight](#startup-preflight) before `troll serve --port <port>`.
  `troll init --yes` keeps an existing configuration byte for byte, including
  one without a service port. On a fresh installation, it writes the defaults
  and claims a service port.
- **`could not bind the loopback listener: Address already in use`:** another
  listener occupies the address. Inspect it with `troll check <port>`. For a
  foreground start, use the [fixed-port check](#check-a-fixed-port) for
  another port. To keep the original port, report the collision to the
  listener's operator and wait until the address is free. Before either
  retry, repeat the [startup preflight](#startup-preflight) for the intended
  launch. Its automatic sweep evaluates the whole registry it opens and
  preserves permanent claims, active, overdue and unknown leases, and all
  processes. The existing listener stays under its operator's control.
- **`another troll serve is already running for state directory`:** run the
  service identity check above. Use the actual bound address only if the
  running instance serves the intended registry. A different port still
  uses the same state-directory lock. To replace an instance you administer,
  match the job or unit to the verified instance. Follow the applicable
  [stop procedure](#start-and-stop), then run the
  [startup preflight](#startup-preflight) for the replacement. If ownership or the startup
  registry is uncertain, coordinate with the operator.
- **Init reports an unknown running service identity:** give its reported PID
  and port to the service operator. See [legacy service recovery](#recover-a-service-with-unknown-startup-identity).
- **Console rejects a change after a service restart:** reload the page for the
  verified instance. Check the address and preserve any draft you need before
  reloading. The reload replaces the page's session and leaves registry entries
  and services alone. See [stale edit recovery](docs/guides/console.md#recover-a-stale-edit-or-refresh).
- **Probe, configuration, registry or lock error:** run `troll doctor`; consult
  its diagnostic and the [error reference](docs/guides/json-output.md#errors-and-exit-codes).
  See [registry recovery](#recover-the-registry) for a missing or damaged
  registry with a backup. If an update reports `CommittedNotDurable`, reread
  before retrying because the change may already have taken effect.
- **Lease range overlaps the OS ephemeral range:** verify which `config.toml`
  and registry the installation uses. Review the current `lease_range` and
  choose a disjoint range in interactive init or edit that setting in the
  verified file, then rerun `troll doctor`. Editing the range preserves
  existing allocations and processes. For a later launch, use the
  [startup preflight](#startup-preflight) to verify the sweep's scope.

### Recover a service with unknown startup identity

1. As the operator, use the original launch records to match the reported
   port and PID to your instance. Establish the startup registry and state
   directory from the launch command, environment and configuration used at
   startup. Current unit contents alone cannot recover the original registry
   if the setup has changed since launch. If you cannot establish ownership
   and the intended startup registry, leave the service running.
2. For a foreground instance, match the live listener PID and original
   launch to the foreground job in the terminal where you started it, then
   press Ctrl+C there. For a user unit, complete the
   [generated-unit scope check](#verify-the-generated-unit-for-stop-or-disable).
   Match the current `MainPID` to the live listener PID and the verified
   process from your launch records. Then run `systemctl --user stop troll.service`
   and check its status. The registry, CLI, MCP and unrelated processes stay
   available. The stock unit remains installed with its enablement intact.
   A sweep in progress can finish during shutdown.
3. Follow the interactive init instructions under [Start and stop](#start-and-stop)
   against the verified registry. To keep the reported port, confirm it has
   no live listener and is either unallocated or still has this installation's
   matching permanent service claim. Review the enabled zones and both port
   ranges. Decline activation in the wizard. Relaunch
   using the [startup preflight](#startup-preflight) and the applicable start
   procedure. If init refuses the port, investigate and reuse the original
   launch settings only after the same preflight. The automatic sweep
   evaluates the whole registry the process opens and preserves permanent
   claims, active, overdue and unknown leases, and all processes.

### Recover the registry

1. Use the configuration of the installation you administer to resolve the
   exact registry directory. Identify its `registry.toml`, `registry.toml.bak`
   and `registry.lock`. Confirm the primary is missing or damaged and the
   backup is a regular file belonging to that registry.
2. Identify the writers that use this directory, including CLI jobs, MCP
   clients and any service with an automatic sweep. Arrange for their
   operators to pause writes for the full recovery. If you stop a service
   you administer, verify its instance and follow the applicable stop
   procedure above. Other registries and application processes stay available.
3. Preserve copies of the backup and any existing primary in a separate
   private directory. If the primary path is a symlink, preserve the link
   and verify its target. Validate the backup by placing a copy at
   `registry.toml` in a fresh scratch Troll configuration directory with
   its own absolute `XDG_CONFIG_HOME` and `XDG_STATE_HOME`. Run `troll list --json`
   with those paths and review the entries. If the validation fails or the
   entries are unexpected, keep the original files for investigation.
4. After confirming the path and what entries the restore will bring back,
   stage a copy of the validated backup next to the intended primary and
   atomically rename it to `registry.toml` while writes remain paused.
   This replaces the primary directory entry. Read the restored registry with
   `troll list --json` before resuming writers. Apply the
   [startup preflight](#startup-preflight) if resuming the automatic sweep
   requires starting a stopped service. Which registry each sweep evaluates is
   the per-operation rule in the
   [sweep note](#activate-a-systemd-user-service).

## Teardown

For a systemd installation, complete the
[generated-unit scope check](#verify-the-generated-unit-for-stop-or-disable)
before teardown. If the unit is running, match its `MainPID` and registry
with the [running-service identity check](#verify-the-running-service) or with
the original launch records as described in step 1 of
[legacy recovery](#recover-a-service-with-unknown-startup-identity). Inspect
the user manager's enablement links to the verified fragment, including any
links added manually. Confirm the links belong to this installation and that
disabling them is in scope.
Check the [user manager reload scope](#activate-a-systemd-user-service)
before disabling the unit. Then stop that unit and turn off automatic startup.

```sh
systemctl --user disable --now troll.service
```

Graceful shutdown can finish a sweep
already in progress and attempts to clear the service's own `serve.status`.
For a foreground instance, follow the
[dedicated-terminal stop procedure](#start-or-stop-in-a-dedicated-terminal).
To uninstall the unit file, first confirm the unit is inactive and disabled.
Verify that the exact path reported by setup is your regular generated unit
file and matches the reviewed `FragmentPath` and contents. Before removing it,
repeat the [user manager scope review](#activate-a-systemd-user-service).
Only after accounting for other pending changes, remove the verified file
and run `systemctl --user daemon-reload`.

If you also intend to retire the service claim, confirm the CLI resolves the
registry in your installation record. Read the saved `service_port` from
that installation's verified `config.toml` and run `troll check <port> --json`.
Match the permanent entry against the installation record, including its port,
`project: "troll"`, `service: "troll serve"`, `role: "service"` and
`bind: "127.0.0.1"`. Confirm no other installation relies on the claim.
Then copy the reviewed tag and run `troll release <port> --if-tag <tag>` with
that port and tag. If the expected claim is absent or the tag is stale,
leave the current entry in place. Other allocations and all processes remain
in place after release.
