# Batch R2c review — console redesign task 9.4

**Target commit:** `bb2c427` (branch `redesign/r1-2`) · **Base:** `5ce450e` ·
**Dev mode:** mvp · **Date:** 2026-12-05

**What R2c is.** Task 9.4, search, summaries and responsive styling (`5896be7`,
merged as `bb2c427`), with four leftovers from earlier reviews. Tasks 9.4 and
9.5 together came to about 3,000 changed lines, over the plan's size limit, so
9.5 is batch R2d, reviewed at the same time.

Ari's account hit its usage limit on 2026-12-05 and resets on 2026-12-11. By
Michel's word on 2026-12-05, Claude filled both seats. Each ran as its own
headless process with a fresh context, read-only except for its two output
files, and wrote a cold read before opening the tree. Neither saw the other's
findings. Both are same-family reviews: the developer was also Claude.

| Seat | Reviewer | Effort | Reached through | Result |
|---|---|---|---|---|
| Deep (Strong tier) | Claude Opus 5.5, substituting for Ari | xhigh | `claude -p` | success · 15,652,680 cached + 290,843 in / 74,461 out · 884 s |
| Mechanical | Claude Sonnet 5.5, substituting for Ari | high | `claude -p` | success · 4,362,253 cached + 306,277 in / 54,689 out · 431 s |

Host evidence at `5896be7` (the developer, same tree as `bb2c427`): `just ci` 26
suites, 562 passed, 0 failed; browser suite 79 tests OK.

**Verdicts: the deep seat holds; the mechanical seat does not hold**, on two
blocking findings. Both are tests that cannot detect a regression in a row 9.4
acceptance item. The product code does what the row asks. The coordinator
validated both against the source at `bb2c427`. Both seats accept every call
the developer made: the four summary tiles with the drift buttons inside them,
the listening count as distinct socket ids, the matched count, the search term
rules, the shadow-only card lift and the fixed List actions column.

**Batch R2c is not ruled.** Every row below goes to task R2cd-F, which also
carries batch R2d's rows. It runs after task R2b-F, which owns the same test
files. Both seats then re-review the fixes.

## Blocking

| # | Seat | Finding | Validation | Ruling |
|---|---|---|---|---|
| B1 | mech | No test fails if search stops matching project or component. Every project and component query in the search test is also satisfied by a service name (`beacon`, `worker`). | Confirmed in `tests/browser/test_views.py` (`test_search_matches_port_service_owner_project_component_and_process`). | Fix: add queries only the project field and only the component field can satisfy. |
| B2 | mech | The composition test never selects the System process kind, and the synthetic registry has no system socket. | Confirmed: no `system` in `tests/browser/test_views.py`. | Fix: give the test a system listener and add the kind to the pairs. |

## Hardening

| # | Seat | Finding | Ruling |
|---|---|---|---|
| H1 | both | The composition test compares only the matched ids with the intersection of the single filters; the shown rows and the summary are compared only between the two orders. `tests/browser/README.md` says all three are compared. | Fix: assert the summary's number equals the intersection's size. |
| H2 | both | `test_standalone_leases_have_a_labelled_region_on_both_screens` never opens Apps. On Apps, two projects with standalone leases give two regions with the same name. | Fix: name the region with its project on Apps, as batch R2b ruled for Claims and Leases, and assert it on Apps. |
| H3 | mech | The bind-in-dialog assertion is satisfied by the dialog title, so deleting the bind from either release sentence passes. | Fix: assert on the description or scope sentence. |
| H4 | both | The last focus-walk assertion reads the drift buttons from the DOM, not from the Tab stops. | Fix: assert the walk reached a Claimed silent stop. |

## Minor

| # | Seat | Finding | Ruling |
|---|---|---|---|
| m1 | deep | The Listening now tile's note "N of them hold no claim" comes from `/ports`, while the Listening unclaimed button under it counts from `/drift`, a separate scan. | Delete the note. |
| m2 | both | The shared-port name checks cannot fail at the base: the synthetic fixture's claims on 41060 belong to different projects, and the dense fixture shares ports only between unclaimed sockets. | Add a second lease on 41060 with another bind; correct the `DenseTests` comment. |
| m3 | both | Component dialog titles ("Edit web", "Remove component web") carry no port or bind. | Put the port label in the component titles. |
| m4 | both | The Zone conflicts tile is shorter than its neighbours (reasoned from CSS). | Fix: stretch the tile to its row. |
| m5 | deep | The List test cannot see an action clipped inside the fixed actions column. | Assert `scrollWidth <= clientWidth` for every List `.entry-actions`. |
| m6 | both | `accessibility.md` says cards lift on hover with a transform transition; the lift is a shadow only. | Fix the sentence. |
| m7 | both | Test text that overstates: a "no new read" comment where Refresh now reads; an assertion that compares the page with itself; an `all(...)` that is true over an empty list; the forced-colours test selecting `.stat` and `.entry` and asserting nothing for them; the urgency ink following the page's own class. | Fix each assertion or delete the comment. |
| m8 | mech | Zone conflict links omit the bind: one project holding two binds of a port in a red zone gives two links with the same text. | Add the bind where the port is shared. |

## Informational

- On a port held by two allocations, the core refuses Edit and Release
  ("more than one entry matches port N"); the page names the two entries
  apart. BACKLOG.
- Zone rows count as context rows in the match summary, by design.
- The bind is not searched, and a port matches as a substring ("80" matches
  8080).
- The Masthead and MetricTile previews still use the old markup; task 10.2
  owns them.
