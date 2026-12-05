# Runbook

Troll's command line and MCP server use the registry directly. The optional
local service provides the HTTP API, browser console and automatic sweep.
See the [command-line guide](docs/guides/command-line.md), [console guide](docs/guides/console.md)
and [HTTP and MCP reference](docs/guides/json-output.md#service).

## Start and stop

On Linux, run `troll init` once and follow its prompts. It writes the
configuration and claims a service port, starting its search at 7201 on a
fresh installation. It can also offer to install and activate a systemd user
service. To run in a dedicated terminal instead, confirm the selected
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

For a systemd user service, check the unit and its startup configuration if
one is already installed. If it is running, use the identity check below
to match its registry before opening the console. For a new installation,
install the unit and follow the printed commands:

```sh
troll setup service
systemctl --user daemon-reload
systemctl --user enable --now troll.service
```

Setup writes the unit. Before stopping it, use the service identity check
below and confirm the unit's `MainPID` is the verified PID. Inspect the unit
and its drop-ins with `systemctl --user cat troll.service` and confirm you
administer this installation. `stop` leaves the unit enabled if it was
enabled, and leaves the registry, CLI, MCP and application processes available.

```sh
systemctl --user stop troll.service
systemctl --user status troll.service
```

Use `systemctl --user start troll.service` to start it again. A running
service keeps its startup configuration until restarted. If the user manager
cannot find the unit, check the location reported by setup against the user
manager's configuration directory.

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
   intend to use. Continue if its service row says `running on port P`.
2. Read `serve.status` under that Troll state directory. Confirm its `port`
   matches the live port from `doctor`, and use `troll check <port> --json`
   to confirm the loopback listener has the recorded `pid`.
3. Compare the status file's `registry_home` with the canonical path of your
   intended registry. Resolve relative `registry_home` values from the Troll
   configuration directory and follow symlinks. The default registry is that
   configuration directory. If the path matches, use the bound address
   `http://127.0.0.1:<port>/` from the status file. A `--port` override can
   make it different from `service_port` in `config.toml`.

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
  and port to the service operator. The operator can use their original
  launch details to verify the running job or unit and its startup registry
  independently. If they confirm it is their instance on the intended
  registry, they can stop it as described above, run interactive init with the
  reported port, and relaunch their service. The registry and applications
  stay available during the restart. If the port is refused, they can restart
  the original service using its recorded launch details and investigate.
- **Console rejects a change after a service restart:** reload the page for the
  current session. A stale edit requires rereading the entry and reviewing the
  draft. The console guide covers the recovery steps.
- **Probe, configuration, registry or lock error:** run `troll doctor`; consult
  its diagnostic and the [error reference](docs/guides/json-output.md#errors-and-exit-codes).
  Do not replace a registry with its backup without first inspecting and
  preserving both. If an update reports `CommittedNotDurable`, reread before
  retrying: the change may already have taken effect.
- **Lease range overlaps the OS ephemeral range:** choose a disjoint range in
  interactive init or configuration, then rerun `troll doctor`.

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
