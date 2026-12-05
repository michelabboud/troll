# Console browser tests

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
that a lease just over two hours out has no expiry pill. On the Apps screen it checks the `/?screen=apps` deep link, fragment
targets, Back and Forward, keyboard switching without requests, one routing
call per traversal, project sections with claims and leases, the Release app
scope and its absence on a lease-only project, the group filter's context and
match marks, the stack, component, project and zone jumps between screens,
rows present in only one of the `/ports` and `/apps` reads, density and
focus, project names such as `rows` against the page's static IDs, filters
kept when a fragment names a removed entry, and Back under an open dialog. `SearchTests`, `SummaryTests` and `PresentationTests` in the same file cover
the search box and the page's summary tiles. Search matches port, service or
purpose, project, component, stack, claim owner or lease holder and process
name, with every term required, and is checked on both screens. A test applies
every pair of search, drift filter, process kind and listener state in both
orders and compares the shown rows, the marked matches and the match summary
with the intersection of the single filters; another checks that **Any
listener state** clears only the listener state. The loading, incomplete-scan,
stale, retry, empty and filtered-empty states are checked with a search
typed. `SummaryTests` measures the five-minute urgency apart from the two-hour
drift count (a lease at four minutes and one at ninety), and the zero-count ink.
`PresentationTests` checks that a card and its controls do not move under the
pointer on hover, that reduced motion leaves no transform, transition or
animation, that controls keep text contrast, an edge and a focus outline in
forced-colours mode, that every Tab stop on the Console and Apps screens shows
focus, that List rows share a height and column positions with no horizontal
overflow at three widths, that no listener is registered twice and the new
controls work after two polls and in a paused tab, that the standalone leases
have a labelled region, that action and dialog names include the bind on a
shared port, and that **Release app** is offered only for a project in the
apps read. `DenseTests` checks on the dense registry that no two write buttons
share an accessible name on either screen. `LiveSummaryTests` compares the four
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
unregistered sockets) through route-controlled `/api/v1/ports` and
`/api/v1/drift` reads; the registry rows themselves come from the service.
`test_scale_fixture.py` checks the expectations against the API and the served
page: it counts the `article.entry` nodes in each section, reads each entry's
port, bind and listener state, checks the zone entries and the app and stack
`article.group` panels, checks that no two entries share an accessible name,
and counts whole entries in the density measurement in Cards and in List.
`DensityMeasurementGeometryTests` runs the measurement on a page of fixed
geometry, a three-column grid and a single column, and compares every figure
exactly. `python tests/browser/scale_fixture.py` prints the density measurement
of the default Cards view for the dense case as JSON. The
[density baseline](../../docs/reviews/2026-12-05-console-density-baseline.md)
records the same measurement taken on the earlier table layout.

[Dependency vetting](../../docs/reports/console-browser-test-tooling.md) · [Batch E ruling](../../docs/reviews/2026-12-04-batch-E-review.md#the-ruling--batch-e-is-ruled-2026-12-05)
