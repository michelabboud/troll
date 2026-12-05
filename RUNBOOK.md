# Runbook

Troll's command line and MCP server use the registry directly. The optional
local service provides the HTTP API, browser console and automatic sweep.
See the [command-line guide](docs/guides/command-line.md), [console guide](docs/guides/console.md)
and [HTTP and MCP reference](docs/guides/json-output.md#service).

## Start and stop

On Linux, run `troll init` once and follow its prompts. It writes the
configuration and claims a service port, starting its search at 7201 on a
fresh installation. It can also offer to install and activate a systemd user
service. Decline activation in the wizard so you can check what the user
manager will launch. To run in a dedicated terminal, confirm the selected
configuration points to the registry you administer. This service will sweep
all reclaimable leases in that registry on its configured interval. Permanent
claims and processes stay in place.

```sh
troll serve
```

Open the loopback address printed on standard error in a browser. To stop the
foreground service you started, confirm that `troll serve` is still the
foreground job in that dedicated terminal, then press Ctrl+C there. This stops
the API, console and automatic sweep. The registry, command line, MCP and
application processes remain available. The service allows up to ten seconds
to drain active work after SIGINT or SIGTERM.

### Activate a systemd user service

For a new installation, run `troll setup service` and note the unit file path
it prints. If a unit is already installed, identify the intended file from your
installation records. For a running unit, use the [startup identity check](#verify-the-running-service)
before opening its console.

Before enabling or starting the unit, reload the user manager and inspect
the fragment, drop-ins and effective launch settings it reports:

```sh
systemctl --user daemon-reload
systemctl --user cat troll.service
systemctl --user show troll.service -p LoadState -p FragmentPath -p DropInPaths \
  -p ExecStart -p Environment -p UnsetEnvironment -p NeedDaemonReload
```

`systemctl show` has no property for environment files, and it answers an
unknown property name with no output and a success status, so a check written
against one cannot fail. Read `EnvironmentFile=` directives from the
`systemctl --user cat` output above, which includes the drop-ins.

Require `LoadState=loaded` and `NeedDaemonReload=no`. Confirm that
`FragmentPath` resolves to the intended file and the loaded unit runs the
intended Troll binary with `serve`. The manager can load a file from a
different configuration directory than the shell used for setup. Resolve
the effective `XDG_CONFIG_HOME` and `XDG_STATE_HOME` after
drop-ins, environment files and overrides. If either value is inherited,
check it in the user manager's environment with `systemctl --user show-environment`.
If unset or relative, Troll uses the service user's home directory defaults
below. Read the resulting `troll/config.toml` and resolve `registry_home` to the
stable registry path you administer. Check that the effective state directory
is the intended one. The automatic sweep will revisit that whole registry and
remove any reclaimable leases at each configured interval. Activate only
after those settings match and you administer the whole registry.

Use `systemctl --user enable troll.service` to enable automatic startup. Recheck
the loaded unit and launch settings before running
`systemctl --user start troll.service`. Repeat the checks before any later
start or restart, and when changing settings for an enabled unit. A running
process keeps its startup configuration. Its next launch reads the settings
in effect at that time. Resolve any mismatch before activation.

### Stop a systemd user service

Confirm you administer the installation. Inspect the unit and its drop-ins
with `systemctl --user cat troll.service`, then match its `MainPID` to the PID
from the [startup identity check](#verify-the-running-service). If the startup
registry is unknown, use the [legacy recovery path](#recover-a-service-with-unknown-startup-identity).
Stopping leaves the unit's enablement, the registry, CLI, MCP and application
processes in place.

```sh
systemctl --user stop troll.service
systemctl --user status troll.service
```

## Ports and state

Init checks the registry, enabled red zones, lease range, OS ephemeral range
and listeners before choosing its port, then rechecks when
committing. The saved `service_port` is used by `troll serve` unless `--port`
overrides it. `--port 0` requests an OS-selected port; it is not a permanent
registry claim. The service binds only IPv4 loopback. Claiming a port records
an allocation; it does not bind a socket or stop another process from binding.
Before claiming another port, use `troll check <port>` and `troll zone list`.
Choose one that is free and outside every enabled zone. See
[configuration](docs/guides/json-output.md#optional-configuration)
for paths, ranges and defaults.

`XDG_CONFIG_HOME` selects the configuration base directory. Troll reads
`troll/config.toml` under it, with `~/.config/troll/` as the default Troll
configuration directory. `XDG_STATE_HOME` selects the service state base
directory, with `~/.local/state/troll/` as the default Troll state directory.
`registry_home` in `config.toml` selects the registry directory, which
defaults to the Troll configuration directory. Preserve the registry,
backups and configuration when troubleshooting. Keep the service's session
token private, including its file, page source and request headers.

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
service identity check above before opening its actual bound address. Run
`troll list --drift` to inspect unclaimed listeners and silent claims. A
silent claim may belong to an application that has yet to start. If a sweep
is needed, preview it in the verified console and confirm only when you
manage all previewed leases. The console limits the sweep to those identities.
Overdue listening leases, permanent claims and all processes stay in place.
The first automatic sweep waits one full interval (one hour by default).

## Failure modes

- **No service port configured:** run interactive `troll init`, or provide
  `troll serve --port <port>`. `troll init --yes` keeps an existing
  configuration unchanged, so it will not add a service port to one that lacks
  it. On a fresh installation, where no configuration exists at all, `--yes`
  writes the defaults and does claim a service port.
- **`could not bind the loopback listener: Address already in use`:** another
  listener occupies the address. Inspect it with `troll check <port>`. For a
  foreground start, check another port and use `troll serve --port <free-port>`
  once you find an available one. To keep the original port, report the
  collision to the listener's operator and retry once the address is free.
  The listener stays under its operator's control.
- **`another troll serve is already running for state directory`:** run the
  service identity check above. Use the actual bound address only if the
  running instance serves the intended registry. A different port still
  uses the same state-directory lock. To replace an instance you administer,
  use the applicable foreground or user-unit procedure under Start and stop
  after matching the job or unit to that instance. The registry and application
  processes stay in place. If ownership or the startup registry is uncertain,
  coordinate with the operator.
- **Init reports an unknown running service identity:** give its reported PID
  and port to the service operator. See [legacy service recovery](#recover-a-service-with-unknown-startup-identity).
- **Console rejects a change after a service restart:** reload the page for the
  current session. A stale edit requires rereading the entry and reviewing the
  draft. The console guide covers the recovery steps.
- **Probe, configuration, registry or lock error:** run `troll doctor`; consult
  its diagnostic and the [error reference](docs/guides/json-output.md#errors-and-exit-codes).
  See [registry recovery](#recover-the-registry) for a missing or damaged
  registry with a backup. If an update reports `CommittedNotDurable`, reread
  before retrying because the change may already have taken effect.
- **Lease range overlaps the OS ephemeral range:** choose a disjoint range in
  interactive init or configuration, then rerun `troll doctor`.

### Recover a service with unknown startup identity

1. As the operator, use the original launch records to match the reported
   port and PID to your instance. Establish the startup registry and state
   directory from the launch command, environment and configuration used at
   startup. Current unit contents alone cannot recover the original registry
   if the setup has changed since launch. If you cannot establish ownership
   and the intended startup registry, leave the service running.
2. For a foreground instance, match the live listener PID and original
   launch to the job in the terminal where you started it, then press Ctrl+C
   there. For a user unit, use
   `systemctl --user show troll.service -p MainPID -p FragmentPath`. Confirm the
   unit is the one in your launch records, that its current `MainPID` is the
   identified listener PID and that the same process is still running. Then
   run `systemctl --user stop troll.service` and check its status. This path
   uses the launch records for registry identity. The registry, CLI, MCP and
   application processes remain available.
3. Run interactive `troll init` against the verified registry and enter the
   reported port to keep it. Decline activation in the wizard. Relaunch
   using the applicable [start procedure](#start-and-stop), including checking
   the effective startup settings for a unit. If init refuses the port,
   investigate and use the original launch settings if you can verify those
   settings still point to your intended registry and state directory.

### Recover the registry

1. Use the configuration of the installation you administer to resolve the
   exact registry directory. Identify its `registry.toml`, `registry.toml.bak`
   and `registry.lock`. Confirm the primary is missing or damaged and the
   backup is a regular file belonging to that registry.
2. Identify the writers that use this directory, including CLI jobs, MCP
   clients and any service with an automatic sweep. Arrange for their
   operators to pause writes for the full recovery. If you stop a service
   you administer, verify its instance and follow the applicable stop
   procedure above. Leave other registries and application processes running.
3. Preserve copies of the backup and any existing primary in a separate
   private directory. Validate the backup by placing a copy at
   `registry.toml` in a separate scratch Troll configuration directory with
   its own `XDG_CONFIG_HOME` and `XDG_STATE_HOME`. Run `troll list --json`
   with those paths and review the entries. If the validation fails or the
   entries are unexpected, keep the original files for investigation.
4. After confirming the path and what entries the restore will bring back,
   stage a copy of the validated backup next to the intended primary and
   atomically rename it to `registry.toml` while writes remain paused. Leave
   `registry.toml.bak` and the preserved copies intact. Read the restored
   registry with `troll list --json` before resuming writers.

## Teardown

For a systemd installation you administer, inspect the loaded unit with
`systemctl --user cat troll.service` and `systemctl --user show troll.service -p MainPID -p FragmentPath`.
Confirm the file, startup command and configuration belong to your Troll
installation. If the unit is running, also match its `MainPID` and registry
using the service identity check above. Then stop it and turn off startup:

```sh
systemctl --user disable --now troll.service
```

The registry, configuration, state, binary, plugins and application processes
remain available. For a foreground instance, follow the dedicated-terminal
stop procedure above. To uninstall the unit file, confirm the exact file
reported by setup is yours and matches `FragmentPath` and the contents you
reviewed. Remove that unit file and run `systemctl --user daemon-reload`.
The registry, configuration, state, binary and plugins stay in place.

If you also intend to retire this installation's service claim, use its saved
`service_port` from the verified `config.toml` and run `troll check <port> --json`.
Confirm it is your installation's permanent claim for project `troll`,
service `troll serve`, with role `service`.
Copy its tag and run `troll release <port> --if-tag <tag>` with the actual port
and tag. If the expected claim is absent or the tag is stale, leave any
replacement entry alone. A release leaves any process on the port running.
