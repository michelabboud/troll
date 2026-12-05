# Runbook

Troll's command line and MCP server use the registry directly. The optional
local service provides the HTTP API, browser console and automatic sweep.
See the [command-line guide](docs/guides/command-line.md), [console guide](docs/guides/console.md)
and [HTTP and MCP reference](docs/guides/json-output.md#service).

## Start and stop

On Linux, run `troll init` for first-time setup. Review the configuration,
registry, state directory and proposed changes before applying them. If init
offers to replace an existing `config.toml`, verify its path and registry,
review the proposed changes, and preserve the existing file or symlink before
confirming. The replacement retains other supported settings and leaves any
symlink target intact. A running service keeps its startup settings.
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
   then appends `troll`. If either is unset or relative, Troll uses the
   **launched process's own `HOME`** and appends `.config/troll` or
   `.local/state/troll`, respectively. If the fallback is needed and `HOME`
   is unset or relative, startup fails with a missing-home error.
2. Read `config.toml` in the resolved configuration directory. Resolve its
   `registry_home` relative to that directory if needed and follow symlinks.
   If the file or field is absent, the configuration directory is the registry.
   Confirm the path is stable, you administer the whole registry, and the
   state directory belongs to this installation. A successful startup replaces
   any `serve.token` and then any `serve.status` in that verified state
   directory, as two separate writes; a startup that fails between them leaves
   the new token beside the previous status. Other installations' state stays
   in place.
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
that instance's API, console and automatic sweep. The registry, command line,
MCP and unrelated processes remain available. The service allows up to ten
seconds to drain active work, including a sweep in progress, after SIGINT or
SIGTERM.

### Activate a systemd user service

For a new unit, use the [unit file review](docs/guides/json-output.md#setup-service)
to verify the destination, then run `troll setup service` and note the path
it prints. If a unit is already installed, identify the intended file from your
installation records. For a running unit, use the [startup identity check](#verify-the-running-service)
before opening its console.

Before enabling or starting the unit, reload the user manager and inspect
the fragment, drop-ins and effective launch settings it reports:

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

**When Troll replaces an existing unit**, in the order Troll decides it:

1. **Contents matching the current template are kept**, reported `unchanged`,
   and not rewritten. This is read through a symlink, so a link whose target
   matches is also left alone — and `--force` does not change that, because
   the decision is reached before the force branch.
2. **An automatic upgrade needs a regular file at the path** whose bytes
   exactly match one of the renderings Troll recognises. A symlink never
   qualifies, even when its target matches a rendering, because this check
   tests the path's own entry rather than what it leads to.
3. **Anything else is refused with `UnitExists`** unless you force it, and a
   forced replacement is written by rename at that path.

Resembling the template is therefore not evidence that Troll wrote the file,
and a symlink at the unit path behaves differently from a file at every step
above.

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
that state is what `systemctl(1)` documents — read it there, rather than
inferring it from Troll's template, and read `systemd.unit(5)` for how the
`[Install]` section and the relations you printed take effect. Troll's own
half is narrow and does hold: nothing Troll puts in the unit touches the unit
file, the drop-ins, Troll's configuration or the registry's contents. What the
launched process does to Troll's own state is the paragraph below. A
customized unit carries no such assurance, because a hook does whatever its
command does.

**A start that actually launches a new process replaces two state files, in
order and not together.** Having bound its listener, the process generates a
fresh session token and overwrites the token file; it then opens its log
writer and starts its logger, and only after that overwrites `serve.status`.
Any token a previously running instance handed out stops working the moment
the token file is replaced, so close an open console page and read the new
token from the new file rather than reusing the old one. **Two consequences of
the order:** a startup that fails after the token write but before the status
write — a log writer that cannot be opened, for instance — leaves the new
token beside the stale status, so treat a token newer than `serve.status` as a
failed launch rather than a running one; and a launch that fails before it
binds reaches neither write. Whether a given `start` launches a new process at
all is a question for `systemctl(1)` and the unit's current state, not for
Troll. Keep the verified paths and effective
configuration stable
for future automatic launches, including after reboot or a service failure.
Check them again before changing the settings of an enabled unit or starting
it manually. For a restart, also verify the running target using the
[stop procedure](#stop-a-systemd-user-service). A running process keeps its
startup configuration. Every sweep uses the registry the launch opened,
preserving permanent claims, active, overdue and unknown leases, and all
processes. Sweeping is not a one-off at launch: the service keeps sweeping on
its configured interval, the first one a full interval after startup, so a
reclaimable lease can be removed at any point while the service runs.

### Stop a systemd user service

Use the [generated-unit scope check](#verify-the-generated-unit-for-stop-or-disable)
first. Match its current `MainPID` to the PID from the
[startup identity check](#verify-the-running-service). If the startup registry
is unknown, use the [legacy recovery path](#recover-a-service-with-unknown-startup-identity).
Stopping the verified stock unit leaves its enablement, the registry, CLI,
MCP and application processes in place. A sweep already in progress can
finish while the service drains.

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
`lease_range` and the operating system's ephemeral range. On Linux, read the
inclusive endpoints in `/proc/sys/net/ipv4/ip_local_port_range` in the network
namespace that will use the port. A claim or pin records an allocation. The
listener check is a snapshot, and the application still has to bind its own
socket. See [configuration](docs/guides/json-output.md#optional-configuration)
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

The canonical path in `serve.status` is sampled at startup. The store reopens
the configured path on each access. Mutations and automatic sweeps depend on
that path still resolving to the intended registry, including through any
symlinks. Verify that the configured path is stable before making changes or
leaving the automatic sweep running.

If any check is inconclusive or the registry differs, ask the operator which
instance serves your registry. Independent instances require distinct state
directories. For a unit, `systemctl --user show troll.service -p MainPID -p FragmentPath`
helps match the unit to the verified instance. A listener or lock by itself
gives no evidence of authority to stop the service.

## After a reboot

Check `systemctl --user status troll.service` if installed, then use the
service identity check above before opening its actual bound address. Before
manually starting a service that did not come up, repeat the
[startup preflight](#startup-preflight) for its launch path. The automatic
sweep will act on the whole registry it opens and preserve permanent claims,
active, overdue and unknown leases, and all processes. Run
`troll list --drift` to inspect unclaimed listeners and silent claims. A
silent claim may belong to an application that has yet to start. If a sweep
is needed, preview it in the verified console and confirm only when you
manage all previewed leases. The console limits the sweep to those identities.
Permanent claims, unapproved leases and all processes stay in place.
Approved leases are removed only while still reclaimable.
The first automatic sweep waits one full interval (one hour by default).

## Failure modes

- **No service port configured:** follow the interactive init instructions
  under [Start and stop](#start-and-stop), or choose an available override
  with the [fixed-port check](#check-a-fixed-port). Complete the
  [startup preflight](#startup-preflight) before `troll serve --port <port>`.
  The automatic sweep evaluates the whole registry it opens and preserves
  permanent claims, active, overdue and unknown leases, and all processes.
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
  [startup preflight](#startup-preflight) for the replacement. The registry
  remains available during the change. The next automatic sweep evaluates the
  whole registry the new process opens and preserves permanent claims, active,
  overdue and unknown leases, and all processes. If ownership or the startup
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
   This replaces the primary directory entry. The backup, preserved copies,
   any old primary symlink target, lock file and other registries remain in
   place. Read the restored registry with `troll list --json` before resuming
   writers. Apply the [startup preflight](#startup-preflight) if resuming the
   automatic sweep requires starting a stopped service. The sweep evaluates
   the verified registry and preserves permanent claims, active, overdue and
   unknown leases, and all processes.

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
Then stop that unit and turn off its automatic startup.

```sh
systemctl --user disable --now troll.service
```

The registry, configuration, state directory, binary, plugins, other units and
application processes remain available. Graceful shutdown can finish a sweep
already in progress and attempts to clear the service's own `serve.status`.
For a foreground instance, follow the
[dedicated-terminal stop procedure](#start-or-stop-in-a-dedicated-terminal).
To uninstall the unit file, first confirm the unit is inactive and disabled.
Verify that the exact path reported by setup is your regular generated unit
file and matches the reviewed `FragmentPath` and contents. Remove that file,
then run `systemctl --user daemon-reload`. Other unit files, the registry,
configuration, state directory, binary and plugins stay in place.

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
