# Park and reactivate application components

Parking saves a component's settings and preferred port while releasing its
reservation. It never stops a process, closes a listener, changes a firewall or
updates application configuration files. A listener that remains on the old
number is still visible as an unclaimed listener.

An application is identified by its `project` name. The `claims` scope includes
permanent claims only; `all` includes permanent claims and leases. A single
component can be selected by its original `port` and `protocol`. Use a saved
component's `id` when several saved components have the same preferred number.

Permanent metadata, component names, web settings, dependency declarations,
lease holders and lease groups survive parking. On reactivation a lease starts
again with its saved duration, capped by the current maximum lease duration.
Its old process ID is cleared because it does not identify a newly started
process.

## Command line workflow

The command line uses the same core operations and preconditions as HTTP. It
remains available when the optional HTTP service or its external access is off.
Every command supports `--json`; plain text is the default. Start by reviewing
what is active, then apply the exact tag from that preview:

```sh
troll parking preview orchard --action park --scope claims
troll parking park orchard --scope claims --expected-tag <reviewed-tag>
troll parking list orchard
```

`parking list` without an application name shows all saved components. Parking
requires `--expected-tag`; it never silently refreshes a stale selection. To
reactivate, save the JSON preview to a new local file and use that receipt:

```sh
troll parking preview orchard --scope claims --json > orchard-reactivation.json
troll parking reactivate orchard --scope claims --preview orchard-reactivation.json
```

If the preview proposes replacement numbers, review its `entries` and add
`--confirm-replacements` when applying it. The receipt contains the complete
allocation and selection tag. Reactivation rejects stale data, changed
assignments, incomplete allocations, malformed receipts and receipts larger than
64 KiB. Application names must match the receipt. Neither the receipt nor a
confirmation flag overrides the core's current availability checks.

Release also requires the reviewed tag and an exact application-name confirmation:

```sh
troll parking preview orchard --action release --scope all
troll parking release orchard --scope all --expected-tag <reviewed-tag> --confirm orchard
```

All application actions accept `--scope all|claims`, `--port N --proto tcp|udp`,
and `--id SAVED_ID`. Copy the same target flags from preview to apply. `all` is
the default scope; reactivation is the default preview action. A text preview
prints the selection tag and proposed numbers. Use a JSON preview file for a
reactivation receipt. The CLI never stops a process or edits application files.

## HTTP workflow

Every response carries the normal output `schema` value. The routes use the
same host, origin, token and external-access controls as other HTTP operations.
The dashboard uses its dashboard namespace and credential. The examples below
show the external namespace; they require write access and an authenticated
same-origin request.

1. Preview the selected operation:

   ```http
   POST /api/v1/parking/preview
   Content-Type: application/json

   {"app":"orchard","scope":"all","action":"park"}
   ```

   `action` is `park`, `reactivate` (the default), or `release`. A preview returns
   `app`, `expected_tag`, `changed`, `complete`, and `entries`. Each entry carries
   its `id`, `kind` (`claim` or `lease`), optional component name, protocol,
   `old_port`, proposed `port`, and reason. A preview never changes registry
   contents. Park previews select active reservations. Release previews select
   both active and saved components. Reactivation previews select saved
   components only.

2. Park exactly the reviewed selection:

   ```http
   POST /api/v1/parking/park
   Content-Type: application/json

   {"app":"orchard","scope":"all","expected_tag":"<preview tag>"}
   ```

   The response contains `saved` rows, including the stable saved ID and full
   original reservation metadata. `GET /api/v1/parking` lists these rows across
   applications. Parking a shared service is refused while another project is
   listed in its dependencies; the whole selection stays unchanged.

3. Preview `reactivate` with the same application and scope. Send the returned
   `expected_tag` and the entire `entries` array to reserve the reviewed numbers:

   ```http
   POST /api/v1/parking/reactivate
   Content-Type: application/json

   {
     "app":"orchard",
     "scope":"all",
     "expected_tag":"<reactivation preview tag>",
     "entries":[{
       "id":"saved-claim-example",
       "kind":"claim",
       "component":"web",
       "protocol":"tcp",
       "old_port":10000,
       "port":10001,
       "reason":"Still listening"
     }],
     "confirm_replacements":true
   }
   ```

   Replace the illustrative entry above with the actual JSON objects from the
   preview. `confirm_replacements` is required to be `true`
   whenever any proposed port differs from its original number. If all original
   numbers remain available it may be omitted. A response with `complete:false`
   cannot be applied. No part of an incomplete allocation is reserved.

4. To remove components instead, preview `release` and submit the reviewed tag
   with the exact application name:

   ```http
   POST /api/v1/parking/release
   Content-Type: application/json

   {"app":"orchard","scope":"all","expected_tag":"<release tag>","confirm":"orchard"}
   ```

   Release removes active reservations and saved metadata in the selected
   scope. The response contains `released` rows. Removed reservations enter the
   existing 30-day history as individual claim or lease records; restoring a
   history item uses the usual conflict and zone checks.

For one saved component, add `"id":"<saved ID>"` to both its preview and apply
requests. For one port, add `"port":10000,"protocol":"tcp"`. Protocol defaults
to TCP for a port selector. Without a port selector, an application scope spans
both protocols. Keep the target fields identical between preview and apply.

## Allocation and concurrent changes

Reactivation first considers every original port. Only after preserving all
available originals does it allocate substitutes. TCP and UDP are independent
namespaces. Reservations, enabled red zones, operating-system exclusions and
listeners are unavailable. Failed or incomplete listener inspection prevents
allocation.

Substitutes for permanent claims come from the configured application range;
an original explicit claim may be reclaimed outside that range when it is
available. Leases stay in their current configured lease pool. Existing leases
do not persist a pool label, so parking infers the narrowest named pool
containing their original port, with lexical ordering for an equal-size tie.
When no named pool matches, the default lease range is used. A missing saved
pool is an explicit error; it never silently falls back to another pool.

The apply operation recomputes availability and checks the saved selection while
holding the registry writer lock. Changed metadata, membership, assignment or
reason makes the preview stale and rejects the entire operation. Reopen the
preview and review it again. A listener can still start after an operating-system
scan; registry reservations coordinate troll writers and do not hold sockets on
behalf of applications.

Replacement numbers change reservations only. Update dependent application
configuration before starting services on new numbers. An existing listener
continues using its original number.

## Persistence and compatibility

Saved components live in `registry.toml` alongside active reservations and zones.
They do not participate in allocation ownership or duplicate-port checks. Moving
between active and saved state is one atomic registry replacement under the
existing lock, with the normal previous-file backup.

Ordinary writes retain registry schema 3. The first write that persists saved
components upgrades that registry to schema 4; later writes retain schema 4 even
when no saved components remain. Older troll binaries reject schema 4 instead of
silently discarding saved state. Existing schema 1, 2 and 3 files stay readable.
The HTTP output schema remains independent of the registry-file schema.
