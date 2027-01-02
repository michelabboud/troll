# Command-line guide

Start with the [README](../../README.md#quick-start) to install and
configure troll. The service is optional: these commands access the registry
directly. Use `troll --help` and a subcommand's `--help` for all options.
The [JSON reference](json-output.md) covers machine output, API and MCP shapes,
errors and exit codes.

## Claim a permanent port

Use a dedicated shell and a private registry for this walkthrough. The sweep
later in the guide acts on that registry. Your usual configuration and state
remain in their existing directories.

```sh
guide_home=$(mktemp -d /tmp/troll-guide.XXXXXXXXXX) &&
export XDG_CONFIG_HOME="$guide_home/config" XDG_STATE_HOME="$guide_home/state" &&
troll init --yes
```

Set `CLAIM_PORT` to 8200 to start. Use `troll check` to confirm that it has
no claim, lease or live listener, and `troll zone list` to rule out enabled
zones, including the default `well-known` zone covering 0–1023. Check it is
outside the configured lease range and operating system's ephemeral range
using the [fixed-port check](../../RUNBOOK.md#check-a-fixed-port). If any
check rules out 8200, set `CLAIM_PORT` to another number and repeat them.

```sh
CLAIM_PORT=8200
troll check "$CLAIM_PORT"
troll zone list
```

Once the checks pass, register the port under `myapp`. Continue only after
the claim succeeds, and keep `CLAIM_PORT` set for the rest of the guide.

```sh
troll claim "$CLAIM_PORT" --project myapp --service api
troll list
```

A claim records intent. Check for listeners yourself before claiming, and
bind the socket when you start the application. For a shared service use
`--role service` and optionally `--used-by` with comma-separated project
names. To release a shared claim you manage, confirm its current permanent
entry and dependents with `troll check <port> --json`, then pass its tag in
`--if-tag`. A service with dependents also requires `--force-shared`.
Releasing a claim leaves the process on its port running.

## Take and renew a lease

```sh
troll lease --project myapp --purpose preview --for 2h --json
```

Use the returned `port` in your application and save `leased_at`.
Pass `--pool NAME` to allocate within a named sub-range defined under `[pools]`
in `config.toml`.
Before an optional edit, run `troll check <port> --json` for your returned
port. Match the port, protocol, bind, holder, project and `leased_at` to your
own lease reply. If they differ or the reply is missing, leave the lease
alone. Review the current purpose and expiry and copy that lease's tag into
`LEASE_TAG`. Use `troll lease-edit <port> --tag "$LEASE_TAG" --purpose 'Review'`
to change its purpose. A stale tag requires a fresh comparison.

To renew or release that exact lease, substitute your original port and
timestamp without angle brackets:

```sh
troll renew <port> --leased-at <leased_at> --for 2h
troll release <port> --leased-at <leased_at>
```

Release removes the registry entry; the process keeps running. The start time
guards against acting on a replacement lease. If you supplied `--request-id`, [retry the identical request](json-output.md#recovering-a-lost-write-reply) with that ID after a lost reply. Without an ID, take a new
lease if needed and let the unknown one expire. The default lease is 24 hours,
maximum seven days, unless configured otherwise. Renew resets expiry from now;
a shorter duration can shorten the lease. A lease reserves a registry entry,
not an OS socket.

## Run a child with a lease

```sh
troll with --project myapp --purpose preview -- sh -c 'printf "Port %s\n" "$PORT"'
```

Troll sets `PORT` and `TROLL_PORT`, runs the child with inherited standard
streams and attempts to release the lease it acquired after the child exits.
Other allocations and unrelated processes stay in place. Use your own
application's command for a real launch. Pass `--for DURATION` to set lease
length, `--pool NAME` to allocate from a configured pool, or `--heartbeat` to
periodically renew the lease while the child runs (strictly capped at
`lease_max` from the original `leased_at`, disabled by default). For a temporary
stack, use `--group frontend,backend`; the child receives `PORT_FRONTEND` and
`PORT_BACKEND`. Troll never signals arbitrary processes. Its one exception
is passing a received stop signal to its own child without escalation.

## Inspect other network namespaces on Linux

Use `troll namespaces` to see other visible network namespaces and their
listeners. Run `troll namespaces --json` for [the observation details](json-output.md#other-network-namespaces-on-linux).
The results depend on visibility in procfs. An internal port and a host
publication can differ. Use `troll check` on the host to inspect its own
port before making any host claim.

## Explain a port and restore from 30-day history

Use `troll explain <port>` for a single-command diagnosis combining claims,
leases, live listeners, passively detected service identity and directory
files, matching red zones, recent 30-day history for that port, and a suggested
next step:

```sh
troll explain "$CLAIM_PORT"
```

When a permanent claim, app, component, lease or stack is released (or a lease
is swept), Troll records it in `history.toml` under `registry.lock` for 30
days. List, inspect, or atomically restore a removed entry when all of its
ports are free and outside enabled red zones:

```sh
troll history list
troll history show <ID>
troll history restore <ID>
```

Interactive terminals receive styled ANSI tables and status badges; piped
output, `NO_COLOR`, `TERM=dumb`, `--no-ansi-colors`, `TROLL_OUTPUT=plain`,
`--json`, and detected AI/CI environments automatically receive clean plain
text.

## See drift and sweep

Confirm this shell still selects the walkthrough's private registry. The dry
run previews its leases and preserves the registry entries, backup and all
processes.

```sh
troll list --drift
troll sweep --dry-run
```

Drift compares registrations with listeners. A silent claim can be intentional;
an unregistered listener needs investigation. Expired leases on listening
ports remain overdue. A lease is reclaimable when its port is silent and
either the lease has expired or its recorded holder process has exited.
Unknown probe states are kept. In the private registry created for this
guide, review the preview and confirm that only your own exercises use the
selected registry before running the sweep. The CLI reevaluates every lease at
execution time and can remove a lease that became reclaimable after the
preview. Permanent claims and all processes are left alone. For a shared
registry, use the [console sweep](console.md#sweep-reclaimable-leases) to
approve specific leases you manage.

```sh
troll sweep
```

## Preview a legacy import

`troll import-legacy <dir>` previews the import report. **Live listeners in
the lease range** lists legacy claims whose port is inside the configured
lease range and has a TCP listener. **Unknown listener state in the lease
range** lists in-range claims whose listener check returned an error, with
the error text. Both sections show the claim's source, port and project. The
same claim can also appear in its import category.

The [JSON reference](json-output.md#import-legacy) shows the report fields.

## Edit an entry

```sh
troll check "$CLAIM_PORT" --json
```

Match the permanent entry to the `myapp` claim you created above. Check the
bind, protocol, claimant and current service. Set `CLAIM_TAG` to that entry's
tag. Leave an unexpected row alone.

```sh
troll edit "$CLAIM_PORT" --tag "$CLAIM_TAG" --service 'API preview'
troll check "$CLAIM_PORT"
```

Editing preserves the allocation and its original claim date. To guard an edit
against a change since you inspected it, pass `--tag` with the tag from your
own check. If stale, reread and review before retrying. Use `troll lease-edit`
for a lease's purpose or expiry; the original lease start time stays the same.

## Reserve an app's ports together

An app includes every permanent claim whose `project` matches the app name,
including unlabeled claims and supporting services. This exercise uses
`troll-guide-stack` so that the earlier `myapp` claim stays outside the
reservation and its eventual release. Check `troll app list` and set
`APP` to an unused project name. If the reservation is refused because the
name was taken, choose a fresh name and retry. Continue once it succeeds.

```sh
APP=troll-guide-stack
troll app list
```

```sh
troll app reserve "$APP" --components web,worker,cache:service
troll app show "$APP"
troll env "$APP"
```

Name a supporting service by suffixing its component with `:service`. Before
pinning a port, use `troll check <port>` for allocations and live listeners
and `troll zone list` for enabled zones. Choose a free port outside enabled
zones, the configured lease range and the operating system's ephemeral range.
See the [fixed-port check](../../RUNBOOK.md#check-a-fixed-port). Set
`PIN_PORT` to the port that check cleared, then use the repeatable flag
`--port web="$PIN_PORT"` to pin that port to a component. The
app reservation checks enabled zones and existing allocations again under the
registry write lock. Set the bind address with `--bind`. `troll env "$APP"`
prints the component ports as environment assignments.

To change a reservation after the fact:

```sh
troll app add "$APP" --components metrics
troll app show "$APP"
```

Compare the `web` component, port and bind with the reservation you made.
Review its current description and set `WEB_TAG` to the component's own tag.
The header tag covers the entire app.

```sh
troll app edit "$APP" web --tag "$WEB_TAG" --service 'Web front end'
troll app show "$APP"
```

`troll app show` prints the app tag in the header and a component tag on
each row. Confirm the `cache` row belongs to this exercise and set `CACHE_TAG`
to that row's tag. `remove` uses the component tag with `--if-tag` and releases
only that component's port. Use `--force-shared` only when a service has
dependents you have reviewed. Any process on the port keeps running.

```sh
troll app remove "$APP" cache --if-tag "$CACHE_TAG"
troll app show "$APP"
```

Confirm that the remaining app members are the exercise's `web`, `worker`,
and `metrics` claims. Set `APP_TAG` to the app tag from the latest header.
`release` uses that app tag with `--if-tag` and requires the exact app name
in `--confirm`. It releases every permanent claim under that project and
leaves every process running. The final check shows the earlier `myapp`
claim is still registered.

```sh
troll app release "$APP" --confirm "$APP" --if-tag "$APP_TAG"
troll check "$CLAIM_PORT"
```

## Block a range

Set `ZONE` to `maintenance` and check the list for that label, including
disabled zones. If it exists, set `ZONE` to an unused label and keep the
existing zone. Add a temporary zone over your claim's port. If the label
was taken before the add reached the registry, choose another and retry.
Continue only after your own add succeeds.

```sh
ZONE=maintenance
troll zone list
```

```sh
troll zone add "$ZONE" --ports "$CLAIM_PORT" --reason 'Guide maintenance exercise'
troll zone list --json
```

An enabled red zone excludes ports from new allocations and init's service-port
selection. Zone labels allow 1–64 ASCII characters from `[A-Za-z0-9._-]`
(rejecting `.` and `..`), preserve display case, and match case-insensitively
on their lowercase canonical key. The claim remains allocated and appears as a
conflict. Review the zone's label, port and reason in the list and confirm it
is the one you added.
In this private registry, disable by label. Both disabling and removing the
zone leave existing entries allocated and their processes running.

```sh
troll zone disable "$ZONE"
troll zone list --json
```

Confirm the same zone is now disabled and set `ZONE_TAG` to its current `tag`.
Use the new tag because disabling changes the contents. If a tag is stale,
inspect the current zone before deciding whether to retry.

```sh
troll zone remove "$ZONE" --if-tag "$ZONE_TAG"
troll check "$CLAIM_PORT"
```

The final check still shows `myapp`. For zones in a shared registry, the
[console](console.md#block-a-port-or-range-with-a-red-zone) binds disable and
remove to the zone contents you reviewed.
