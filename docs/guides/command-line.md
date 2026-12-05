# Command-line guide

Start with the [README](../../README.md#quick-start-linux) to install and
configure troll. The service is optional: these commands access the registry
directly. Use `troll --help` and a subcommand's `--help` for all options.
The [JSON reference](json-output.md) covers machine output, API and MCP shapes,
errors and exit codes.

## Claim a permanent port

Check port 8200 before claiming it. If it is registered or listening, pick
a free port and use that number for the rest of the guide. Use `myapp` as
the project name for this claim.

```sh
troll check 8200
```

Once the port is free, register it.

```sh
troll claim 8200 --project myapp --service api
troll list
```

A claim records intent. Check for listeners yourself before claiming, and
bind the socket when you start the application. For a shared service use
`--role service` and optionally `--used-by` with comma-separated project
names. Releasing a claim removes its registry entry and leaves the process
running. A service with dependents requires an explicit `--force-shared`
after reviewing them.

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
troll with --project myapp --purpose preview -- sh -c 'printf "Port %s\n" "$PORT"'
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
```

Drift compares registrations with listeners. A silent claim can be intentional;
an unregistered listener needs investigation. Expired leases on listening
ports remain overdue. A lease is reclaimable when its port is silent and
either the lease has expired or its recorded holder process has exited.
Unknown probe states are kept. Review the dry run before running the sweep,
which removes all leases that are reclaimable at execution time and leaves
every process running.

```sh
troll sweep
```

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

An app includes every permanent claim whose `project` matches the app name,
including unlabeled claims and supporting services. This exercise uses
`troll-guide-stack` so that the earlier `myapp` claim stays outside the
reservation and its eventual release. If the name is taken, use a fresh
name throughout this section. Continue once the reservation succeeds.

```sh
troll app reserve troll-guide-stack --components web,worker,cache:service
troll app list
troll app show troll-guide-stack
troll env troll-guide-stack
```

Name a supporting service by suffixing its component with `:service`. Pin a
component to a particular port with a repeatable `--port web=8300`, and set the
bind address with `--bind`. `troll env troll-guide-stack` prints the component
ports as environment assignments, ready for a shell to evaluate.

To change a reservation after the fact:

```sh
troll app add troll-guide-stack --components metrics
troll app edit troll-guide-stack web --service 'Web front end'
troll app show troll-guide-stack
```

`troll app show` prints the app tag in the header and a component tag on
each row. Confirm the `cache` row belongs to this exercise and set `CACHE_TAG`
to that row's tag. `remove` uses the component tag with `--if-tag` and releases
only that component's port. Use `--force-shared` only when a service has
dependents you have reviewed. Any process on the port keeps running.

```sh
troll app remove troll-guide-stack cache --if-tag "$CACHE_TAG"
troll app show troll-guide-stack
```

Confirm that the remaining app members are the exercise's `web`, `worker`,
and `metrics` claims. Set `APP_TAG` to the app tag from the latest header.
`release` uses that app tag with `--if-tag` and requires the exact app name
in `--confirm`. It releases every permanent claim under that project and
leaves every process running. The final check shows the earlier `myapp`
claim is still registered.

```sh
troll app release troll-guide-stack --confirm troll-guide-stack --if-tag "$APP_TAG"
troll check 8200
```

## Block a range

If you chose a different claim port, adjust the example range to include it.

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
