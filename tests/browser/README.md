# Console browser tests

The Linux browser job runs both suites on main pushes and pull requests,
separately from `just ci`. It builds the checkout with the locked dependencies
and sets `TROLL_BIN` to the resulting executable. The fixture PATH excludes
host container tools. The Node suite uses Playwright 1.65.2. The Python
suite uses the versions in requirements.txt. Install each client’s own
Chromium headless shell when the browser revisions differ.

## Application dashboard

With Node.js, Playwright and Chromium available, run
`TROLL_BIN=target/release/troll node tests/browser/workspace.cjs` on Linux.
Use a fresh build. The test uses its own registry, ephemeral HTTP listener
and server. It changes no real startup settings. It checks app and lease
actions, parking and release scopes, access separation, opt-in HTTP checks,
display preferences, mobile navigation, command help, a service installation
plan, the detailed registry and Swagger UI.

A controlled snapshot supplies service detection data for the detailed
registry, Info dialog and application chooser. The same test checks for
horizontal overflow in Cards and List on both detailed screens and the
application dashboard at 360 CSS pixels and at the equivalent of 200%
desktop zoom (640 × 450 CSS pixels at device scale 2). It also covers same-port
TCP/UDP identities, protocol filters and confirmation scopes, copied component
assignments, requested group tab openings, and initial and stale history
failures. Restore checks include a failed preflight with no write, changed
membership requiring review, and a successful synthetic restoration. These
controlled browser responses check presentation and request behaviour; the
core and command tests establish listener and OS exclusion rules.

## Detailed console tests

The Python tests open the detailed registry at `/?screen=console` and the
project view at `/?screen=apps`. Their reads, intercepted snapshots and
mutations use `/dashboard/api/v1/` with the fixture's dashboard token; the
external API retains its separate access policy and credentials. The snapshot
contains ports, drift, apps and zones, and parking is read separately.

Run these contributor tests on a Linux host with Python 3.10 or later,
Chromium's system libraries, and permission to bind loopback sockets. The
suite runs separately from `just ci`.

From the repository root, install the pinned test packages and Chromium
headless shell, then build the console's binary.

```sh
python3 -m venv tests/browser/.venv
tests/browser/.venv/bin/python -m pip install -r tests/browser/requirements.txt
tests/browser/.venv/bin/python -m playwright install --only-shell chromium
cargo build -p troll
```

Run the suite from the repository root.

```sh
tests/browser/.venv/bin/python -B -m unittest discover -s tests/browser -p 'test_*.py' -v
```

The fixture defaults to `target/debug/troll` relative to the repository root.
Set `TROLL_BIN` to test a binary at a different path. You can use the Python
executable from an existing environment with the same pins and browser build.

For each test the fixture creates a temporary home, XDG directories and
registry. It seeds a synthetic claim through the CLI and starts `troll serve
--port 0`. It checks the resolved directory paths before starting the CLI or
service, stops its own child, and removes its temporary directory at teardown.

`LiveConsoleTests` uses un-intercepted requests to verify the HTTP guards, CSP,
and cancellation and confirmation of a seeded claim's release.
`LiveReleaseTests` also seeds app components, a shared service, a lease and a
stack through the CLI. It checks each dialog's visible and accessible scope,
registry bytes after cancellation, and the live app, lease and stack releases.
It adds a dependent through the CLI while the shared-service dialog is open.
`RouteControlledConsoleTests` holds or fails reads through Playwright and
advances the page clock through polling ticks. Successful preflight reads in
these timing tests reach the fixture service. The release `DELETE` in the
held-submit test reaches the fixture service, and Playwright answers the one in
the durability-error test with a `500`. The listener filter and endpoint join
use synthetic API responses. `PaletteTests` measures the shipped palettes,
answers one release `DELETE` with a synthetic `200` to render the success
banner, and checks in forced-colours mode that a pressed filter label is
underlined. It also measures the current-screen and screen links, the
**Show in Apps** link and the project headings on the Apps screen.
`SyntheticViewTests` in `test_views.py` answers every
read with a synthetic registry and checks the Cards / List switch: node
identity, focus, stored value and zero requests across a switch, each tier's
entry and action names, Open links, long values in both layouts, lease meters
and expiry text, and keyboard focus after a poll, a closed dialog and a removed
target. In List it checks that a focused row's disclosed values leave the
rows below in place, so a click on a lower row's control opens that row's
dialog on both screens, that a lease's urgency pill comes ahead of its owners
and zone links, and that a stale page outlines no Cards grid. It also checks
that a lease just over two hours out has no expiry pill. It checks a live history deep link and released-claim restoration. On the Apps
screen it checks the `/?screen=apps` deep link, fragment
targets, Back and Forward, keyboard switching without requests, one routing
call per traversal, project sections with claims and leases, the Release app
scope and its absence on a lease-only project, the group filter's context and
match marks, the stack, component, project and zone jumps between screens,
rows present in only one of the snapshot's ports and apps portions, density and
focus, project names such as `rows` against the page's static IDs, filters
kept when a fragment names a removed entry, and Back under an open dialog. `SearchTests`, `SummaryTests` and `PresentationTests` in the same file cover
the search box and the page's summary tiles. Search matches port, service or
purpose, project, component, stack, claim owner or lease holder and process
name, with every term required, and is checked on both screens. A test applies
every pair of search, drift filter, process kind (System included) and
listener state in both orders, checks that both orders give the same shown
rows, marked matches and match summary, and compares the marked matches and
the number in the match summary with the intersection of the single filters;
another checks that **Any listener state** clears only the listener state. The loading, incomplete-scan,
stale, retry, empty and filtered-empty states are checked with a search
typed. `SummaryTests` measures the five-minute urgency apart from the two-hour
drift count (a lease at four minutes and one at ninety), the zero-count ink,
and the top and bottom of the Zone conflicts tile against the tiles in its row.
`PresentationTests` checks that a card and its controls do not move under the
pointer on hover, that reduced motion leaves no transform, transition or
animation, that controls keep text contrast, an edge and a focus outline in
forced-colours mode, that every Tab stop on the Console and Apps screens shows
focus, that List rows share a height and column positions with no horizontal
overflow at three widths, that no node, with or without an id, has a listener
for one event type registered twice, that the new controls work after two
polls and in a paused tab, that the standalone leases are a labelled region on
the Console and a group inside each project's Leases group on the Apps screen,
that action and dialog names and the release and edit dialogs' sentences
include the bind on a shared port, that zone conflict links include the bind
on a shared port, and that **Release app** is offered only for a project in the
apps read. `DenseTests` checks on the dense registry that no two write buttons
share an accessible name on either screen. It measures the Cards and List
layouts at the baseline's viewport and font size and compares each List
section with the table figures in the density baseline, allowing one entry
fewer. At a 360 px wide viewport and at 200% zoom it checks, on both screens
and in both layouts, that every control, in the registry and on the page
(search, filters, selects, layout, theme, refresh and sweep), fits inside the
viewport and inside every ancestor that clips it, that no focusable element is
invisible, that every control has a name and that the page has no horizontal
overflow; in List it checks that rows do not overlap, that no row's content
overflows it, that names, notes, facts, binds and zone ranges are not cut, and
that a focused row draws no focus panel. It reaches the skip link and a
release dialog by keyboard there on both screens, and repeats the layout
checks on both screens with reduced motion and forced colours. At the
baseline's viewport, at 360 px and at 200% zoom it searches for the last lease
and for a middle stack and operates each by keyboard, checking the name of
the dialog that opens, and keeps focus and scroll position across a refresh.
It checks that every bidirectional text the dense fixture puts in a field the
page renders (service or purpose, claim owner, lease holder, process owner
and zone reason), with its own isolates and overrides, is in an isolated
element on both screens. `LiveInstallationTests` in `test_console.py` loads both screens from the
live service with the poll clock paused and checks the page and asset headers
the browser receives, that every request stays on the service's origin and
none is a font, that the snapshot and parking reads are each made once with the clock run
to one millisecond before the first poll and once more at the poll, that no
node has a listener for one event type registered twice, that no CSP violation, console error or browser
dialog occurs, that no element anywhere in the document, the open dialog
included, has a `style` or `on*` attribute, and that a seeded claim with
markup and one with bidirectional text each render as text in an isolated
element. `LivePollingTests` keeps an edit dialog open over two polls while
the claim is changed from the command line and checks that the input node,
draft, focus and selection survive; the save that follows answers `412`, the
dialog shows the change and resumes only after **Review draft on current
version**. It checks that an edit of a component replaced at the same port is
refused with `412`, and that a refused connection keeps stale rows until
**Retry**. `LiveLinkTests` claims two listening sockets with a web path,
one of them on `::1`, leaves a third unclaimed, renders both screens in both
layouts over polls and checks that no socket received a connection and no
request left the service's origin. When `::1` cannot be bound, the IPv6 link
check is reported as a skipped subtest.

`test_mutations.py` drives every write the console offers against the live
service and compares the request Chromium sent (method, route, query,
`If-Match`, token, Origin and JSON body) with the API handler, then reads the
result with `troll ... --json`. `LiveWriteTests` covers claim create, edit and
release; app reserve, add components, remove component and release; lease
take, edit, renew and release, including the meter after renewal; stack take,
renew and release; zone add, edit, disable, enable and remove; and a claim of
a listening socket, which still accepts a connection afterwards. Each of these
tests counts the writes the page sent.
`LiveConcurrencyTests` holds a write at the browser boundary, changes the
registry from the command line and releases the write. A dependent added to a
shared service and a component added to an app each get `412` and leave the
registry file as the command line left it; the dialog keeps its confirmation
disabled until **Review updated details**, and the release that follows sends
the current tag. A release held while its lease is released and leased again
at the same port sends the reviewed tag and start time and gets `412`; a renew
held the same way sends the reviewed start time, and no tag, and gets `409`.
Both keep the new lease. `LiveSweepTests` cancels a preview without
a write, then holds the sweep while one reviewed lease is released and a new
reclaimable lease appears: the sweep removes only the reviewed lease still
present and reports the other as skipped. It also checks that a change found
by the registry read or by the second preview disables **Run sweep** until the
updated preview is reviewed. `LiveGuardTests` sends each write route's valid
request with one guard changed (no token, a wrong token, no Origin, a foreign
Origin, no `If-Match` where the handler requires one, a stale `If-Match` where
the request carries one), checks the status and that the registry file is
byte-identical, then sends the valid request and checks it succeeds. It also
serves the page with a wrong dashboard token and checks that its initial
snapshot read gets `401`, the write controls stay disabled, and no write is
sent. A separate test rejects a release after valid reads and checks that
the `401` disables further writes and changes nothing.

`LiveSummaryTests` compares the four
drift counts on the page with `troll list --drift --json` on the same live
registry. `LiveViewTests` releases the seeded claim from List through the live
service. `LiveAppsTests` adds a lease to the seeded app, releases the app from
the Apps screen and reads back that its claims are gone and its lease remains.

`scale_fixture.py` seeds a registry through the CLI in the same isolated
environment: a `small` case of 15 port entries and a `dense` case of 120. They
hold app components, single claims, services (one shared by 12 projects),
leases, stacks of one and several members, overlapping red zones, and
synthetic hostile, long and bidirectional text. `with running_scale_troll(DENSE)
as (troll, expected)` yields the fixture and a plain dict of expected counts,
entries and states. `open_scale_console(page, troll, expected)` serves the
fixture's controlled listener view (including unknown status and the
unregistered sockets) through a route-controlled `/dashboard/api/v1/snapshot` response; the registry rows themselves come from the service.
`test_scale_fixture.py` checks the expectations against the API and the served
page: it counts the `article.entry` nodes in each section, reads each entry's
port, bind and listener state, checks the zone entries and the app and stack
`article.group` panels, checks that no two entries share an accessible name,
and counts whole entries in the density measurement in Cards and in List.
`DensityMeasurementGeometryTests` runs the measurement on a page of fixed
geometry, a three-column grid and a single column, and compares every figure
exactly. `python tests/browser/scale_fixture.py` prints the density measurement
of the Cards view for the dense case as JSON; with the argument `List` it
measures the List view. The
[density baseline](../../docs/reviews/2026-12-05-console-density-baseline.md)
records the same measurement taken on the earlier table layout.

[Dependency vetting](../../docs/reports/console-browser-test-tooling.md) · [Batch E ruling](../../docs/reviews/2026-12-04-batch-E-review.md#the-ruling--batch-e-is-ruled-2026-12-05)
