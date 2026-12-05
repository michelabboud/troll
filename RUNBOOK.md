# Runbook

Troll's command line and MCP server use the registry directly. The optional
local service provides the HTTP API, browser console and automatic sweep.
See the [command-line guide](docs/guides/command-line.md), [console guide](docs/guides/console.md)
and [HTTP and MCP reference](docs/guides/json-output.md#service).

## Start and stop

On Linux, run `troll init` once and follow its prompts. It writes the
configuration and claims a service port, starting its search at 7201 on a
fresh installation. It
can also offer to install and activate a systemd user service. To run in a
terminal instead:

```sh
troll serve
```

Open the loopback address printed on standard error in a browser. The console
is part of this service; closing the browser does not stop it. Press Ctrl+C
in the service terminal to stop both the API and console. The command line
and MCP remain available. The service handles SIGINT and SIGTERM with a
graceful shutdown, allowing up to ten seconds for draining.

For a systemd user service, install the unit and follow the printed commands:

```sh
troll setup service
systemctl --user daemon-reload
systemctl --user enable --now troll.service
```

Setup writes the unit but does not activate it. To stop it temporarily and
check its state:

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
Before claiming another port, use `troll check <port>` and choose an available
port. See [configuration](docs/guides/json-output.md#optional-configuration)
for paths, ranges and defaults.

`XDG_CONFIG_HOME` selects the configuration base directory. Troll reads
`troll/config.toml` under it, with `~/.config/troll/` as the default Troll
configuration directory. `XDG_STATE_HOME` selects the service state base
directory, with `~/.local/state/troll/` as the default Troll state directory.
`registry_home` in `config.toml` selects the registry directory, which
defaults to the Troll configuration directory. Preserve the registry,
backups and configuration when troubleshooting. Keep the service's session
token private, including its file, page source and request headers.

## After a reboot

Check `systemctl --user status troll.service` if installed, then run
`troll doctor` and `troll list --drift`. Open the service's configured
loopback address if it is running. Investigate unclaimed listeners and silent
claims; a silent claim may simply belong to an application that has not yet
started. Check leases before sweeping: an expired listening lease is overdue
and stays registered. A sweep removes only reclaimable leases and leaves
processes running. The service's first automatic sweep waits one full interval
(one hour by default).

## Failure modes

- **No service port configured:** run interactive `troll init`, or provide
  `troll serve --port <port>`. `troll init --yes` keeps an existing
  configuration unchanged, so it will not add a service port to one that lacks
  it. On a fresh installation, where no configuration exists at all, `--yes`
  writes the defaults and does claim a service port.
- **`could not bind the loopback listener: Address already in use`:** another
  listener occupies the address. Inspect it with `troll check <port>`. For a
  foreground start, check another port and use `troll serve --port <free-port>`
  once you find an available one. To keep the original port, arrange for the
  listener's owner to free it before retrying. Troll cannot stop that listener
  for you.
- **`another troll serve is already running for state directory`:** use the
  existing instance. To replace an instance you own, stop it with Ctrl+C in
  its own foreground terminal or with `systemctl --user stop troll.service`
  if that instance is your user service, then start the replacement. For an
  instance owned by someone else, coordinate with its owner. The running
  instance holds the state-directory lock regardless of the requested port.
- **Init reports an unknown running service identity:** confirm you own the
  reported Troll service before stopping it yourself. Run interactive init
  and enter its port, then start it again. If the port is refused, restore the
  original service command and investigate the conflict. If the service
  belongs to someone else, coordinate with its owner.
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

For a systemd installation, stop and disable the user service:

```sh
systemctl --user disable --now troll.service
```

For a foreground service, stop it in its own terminal with Ctrl+C. Remove the
installed unit only after checking its reported path and contents. Its default
location is `~/.config/systemd/user/troll.service`; setup reports the actual
location. After removal, run `systemctl --user daemon-reload`. The registry, configuration, service state, installed binary
and plugin installations remain until you explicitly remove them. If the
service's registry claim is no longer needed, use its saved `service_port`
from `config.toml` and run `troll check <port> --json`. Confirm the entry is a
permanent claim for project `troll`, service `troll serve`, with role `service`.
Copy its tag and run `troll release <port> --if-tag <tag>` with the actual port
and tag. If the expected claim is absent or the tag is stale, leave any
replacement entry alone. A release leaves any process on the port running.
Review and preserve any state you need before deleting it.
