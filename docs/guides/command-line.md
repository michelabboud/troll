# Command-line guide

Start with the [README](../../README.md#quick-start-linux) to install and
configure troll. The service is optional: these commands access the registry
directly. Use `troll --help` and a subcommand's `--help` for all options.
The [JSON reference](json-output.md) covers machine output, API and MCP shapes,
errors and exit codes.

## Claim a permanent port

Check a port, then register it for a project:

```sh
troll check 8200
troll claim 8200 --project myapp --service api
troll list
```

Choose another port if it is registered or listening. A claim records intent;
it does not bind the socket, and claim itself does not check for a listener.
Start your application separately. For a shared service use `--role service`
and optionally `--used-by` with comma-separated project names. Releasing a
claim removes its registry entry and leaves the process running. A service
with dependents requires an explicit `--force-shared` after reviewing them.

## Take and renew a lease

```sh
troll lease --project myapp --purpose preview --for 2h --json
```

Use the returned `port` in your application and save `leased_at`.
To renew or release that exact lease, substitute those values without angle
brackets:

```sh
troll renew <port> --leased-at <leased_at> --for 2h
troll release <port> --leased-at <leased_at>
```

Release removes the registry entry; the process keeps running. The start time
guards against acting on a replacement lease. If the reply is lost, take a new
lease if needed and let the unknown one expire. The default lease is 24 hours,
maximum seven days, unless configured otherwise. Renew resets expiry from now;
a shorter duration can shorten the lease. A lease reserves a registry entry,
not an OS socket.

## Run a child with a lease

```sh
troll with --project myapp --purpose preview -- sh -c 'printf "Port: %s\\n" "$PORT"'
```

Troll sets `PORT` and `TROLL_PORT`, runs the child with inherited standard
streams and attempts to release its lease after the child exits. Replace the
example with your application's command. For a temporary stack, use
`--group frontend,backend`; the child receives `PORT_FRONTEND` and
`PORT_BACKEND`. Troll never signals arbitrary processes. Its one exception
is passing a received stop signal to its own child without escalation.

## See drift and sweep

```sh
troll list --drift
troll sweep --dry-run
troll sweep
```

Drift compares registrations with listeners. A silent claim can be intentional;
an unregistered listener needs investigation. Review the dry run before
sweeping. Expired leases on listening ports remain overdue; silent expired
leases and silent leases whose recorded holder process has exited can be
reclaimed. Unknown probe states are kept. Sweeping removes registry entries;
processes keep running.

## Edit an entry

```sh
troll edit 8200 --service 'API preview'
troll check 8200
```

Editing preserves the allocation and its original claim date. To guard an edit
against a change since you inspected it, pass `--tag` with the tag from your
own check. If stale, reread and review before retrying. Use `troll lease-edit`
for a lease's purpose or expiry; the original lease start time stays the same.

## Reserve an app's ports together

An app is a project's components holding their ports as one group:

```sh
troll app reserve myapp --components web,worker,cache:service
troll app list
troll app show myapp
troll env myapp
```

Name a supporting service by suffixing its component with `:service`. Pin a
component to a particular port with a repeatable `--port web=8300`, and set the
bind address with `--bind`. `troll env myapp` prints the component ports as
environment assignments, ready for a shell to evaluate.

To change a reservation after the fact:

```sh
troll app add myapp --components metrics
troll app edit myapp web --service 'Web front end'
troll app remove myapp cache --force-shared
troll app release myapp --confirm myapp
```

`remove` releases one component's port and needs `--force-shared` only for a
service other projects depend on, after reviewing them. `release` gives up
every port in the app and requires the app's name typed again in `--confirm`.
Both accept `--if-tag` to refuse the change if the entry moved since you read
it. Releasing an app's ports removes registry entries and leaves every process
running.

## Block a range

```sh
troll zone add maintenance --ports 8200-8205 --reason 'Reserved for maintenance'
troll zone list
troll zone disable maintenance
troll zone remove maintenance
```

An enabled red zone excludes ports from new allocations and init's service-port
selection. Existing entries remain allocated and are reported as conflicts;
adding a zone does not stop their processes. Disabling or removing a zone
changes the policy, not existing entries. See the [console guide](console.md)
for the equivalent browser workflows.
