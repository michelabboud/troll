# Batch R2a review — console redesign tasks 9.1 and 9.2

**Target commit:** `1794a2b` (branch `redesign/r1-2`) · **Base:** `24d18e9` (batch
R1 ruled, all its fixes in) · **Dev mode:** mvp · **Date:** 2026-12-05

**Why R2a.** Batch R2 is tasks 9.1–9.5. It crossed the plan's size limit (about
2,000 changed lines) inside task 9.1: `24d18e9..1794a2b` is 2,559 lines added
and 355 deleted. Per the plan's review section, the batch is cut there. R2a is
task 9.2 (`3d6b104`), task 9.1 (`2f9057a`, its task-level deep review fix round
`a87dcdc`), their merges, and the commit adapting 9.2's tests to 9.1's DOM
(`1794a2b`). Tasks 9.3–9.5 continue as R2b, reviewed separately.

Ari's account hit its usage limit on 2026-12-05 and resets on 2026-12-11. By
Michel's word on 2026-12-05, Claude filled both seats. Each ran as its own
headless process with a fresh context, read-only except for its two output
files, and wrote a cold read before opening the tree. Neither saw the other's
findings. Both are same-family reviews: the developers were also Claude.

| Seat | Reviewer | Effort | Reached through | Result |
|---|---|---|---|---|
| Deep (Strong tier) | Claude Opus 5.5, substituting for Ari | xhigh | `claude -p` | success · 9,411,508 cached + 921,497 in / 84,284 out |
| Mechanical | Claude Sonnet 5.5, substituting for Ari | high | `claude -p` | success · 3,961,254 cached + 411,836 in / 53,460 out |

Host evidence at `1794a2b` (coordinator): `just ci` 26 suites, 561 passed, 0
failed; browser suite 44 tests OK.

**Verdict of both seats: holds.** No blocking finding. The coordinator
validated the findings below against the source at `1794a2b`. **Batch R2a is
ruled, 2026-12-05.** None blocks; all go to task R2a-F on the line, which runs
after task 9.3 because both own the web assets and the browser tests.

## Hardening

| # | Seat | Finding | Validation | Ruling |
|---|---|---|---|---|
| H1 | both | In List, `.list-view .entry:focus-within` unclips a row for any focus, so the row changes height on mousedown. A click on a control below an expanded row lands outside it and is lost; a second click can land on the row below's control. Focus returns into a row after every dialog and, since the 9.1 fix round, survives a poll. | Confirmed in `crates/troll/web/style.css` (the `:focus-within` rule) with `align-items: start`. Reasoned, not rendered. The dialog names its target and needs confirmation, so no write reaches the wrong target. | Fix: disclose without changing the height of rows above the pointer, or on keyboard focus only. Test: expand a long row, click a lower row's control, expect that row's dialog. |
| H2 | mech | After a failed refresh, `.stale :is(.panel, .group, .entry, .entries)` gives every Cards `.entries` grid a medium dashed outline in text colour: `.entries` has no border of its own. | Confirmed in `crates/troll/web/style.css`. | Fix: leave the Cards grid out of the stale rule; mirror in `bundle.css`. |
| H3 | mech | List holds a lease's facts on one ellipsized line with the expiry pills last, so "Expires within 5 minutes" or "Overdue" can be cut off until the row is focused. | Confirmed by reading the order in `crates/troll/web/app.js`; length estimated. | Fix: put the expiry state pills ahead of owners and zone links; assert in List that the pill is unclipped. |
| H4 | mech | No test fails if "Expiring soon" appears on every future lease. 9.1 narrowed the listener-filter assertion to `.entry-facts > .state-line .state`, which excludes expiry pills, and every other lease in the suite is within the window. | Confirmed in `tests/browser/test_console.py`. The code is correct. | Fix: add a lease just past two hours with no expiry pill, or assert on every `.entry-facts .state` for the 2099 leases. |
| H5 | both | The density test's assertions are bounds that cannot catch a wrong count, and in Cards `fit_at_median_height` counts visual rows, not entries, so it reads about a third of capacity. 9.5's density acceptance relies on this function. | Confirmed in `tests/browser/scale_fixture.py` and `test_scale_fixture.py`. | Fix: test `measure_density` on a synthetic DOM of known geometry (a grid and a single column) with exact figures; report `fit_at_median_height` only for one-column layouts, or scale it by entries per row. |
| H6 | mech | A zone with a long range list in the `auto` column can squeeze the zone name into a sliver of the card. | Reasoned from grid sizing; not rendered. | Fix: ranges on their own line for zones, or a capped port column; add a long-range zone to the long-values test. |

## Minor

| # | Seat | Finding | Ruling |
|---|---|---|---|
| m1 | both | `docs/reviews/2026-12-05-console-density-baseline.md` names `d77494e`, which does not contain the script; the script's table measurement now prints Cards; line 39 says the function is unchanged; line 65 promises a 9.1 repeat that was not recorded. | Fix: name `3d6b104` as the commit that reproduces the table figures, state the one-column equivalence, delete the line 65 sentence. The recorded numbers stay. |
| m2 | mech | `accessibility.md` says every entry's name includes its port; zone entries are named `zone <label>`. | Fix the sentence. |
| m3 | mech | `READ_ROWS` collects `focusKey` and nothing asserts it. | Assert it or delete it. |
| m4 | deep | The scale test's literal-text check strips bidirectional isolates from the expected side too, so dropped fixture isolates would pass; isolation at scale is unchecked. | Fix the comparison; 9.5 owns isolation at scale. |
| m5 | deep | Entry articles' names omit the bind, so the dense fixture's 14 same-port pairs of unclaimed sockets share an article name. Their Claim buttons differ. | Fix: include the bind in the entry name where it disambiguates. |
| m6 | deep | The fix round's comment ("the drift count … includes leases in every state") gives a reason the card does not follow for a reclaimable lease. | Delete the sentence. |

## Informational

- Unclaimed "Listening" is a renderer constant, as the plan specifies; the
  stricter comparison checks the label, not data.
- Cards measurements read transformed boxes (`rotateX` under `perspective`), so
  a boundary count can move by one; List is exact.
- Merge `90b9e19` carries 9.2's old-DOM tests against 9.1's DOM, so its
  browser suite fails at that commit (bisect hazard only; untagged).
- Still owed to 9.4 from the task 9.1 review: the card hover lift moves pointer
  targets, standalone leases lost their labelled region, and action names omit
  the bind.
- `docs/guides/console.md` still describes the table layout (task 10.4).
