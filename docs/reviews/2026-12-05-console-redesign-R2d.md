# Batch R2d review — console redesign task 9.5

**Target commit:** `3cce97f` (branch `lane/r2-9.5-integration`, merged into
`redesign/r1-2` as `4e54eca` with no change beyond two review documents) ·
**Base:** `bb2c427` · **Dev mode:** mvp · **Date:** 2026-12-05

**What R2d is.** Task 9.5, the acceptance matrix on the integrated binary:
tests only, the new `tests/browser/test_mutations.py`, and the
[browser check record](2026-12-05-console-redesign-browser-check.md). No web
asset or Rust source changed.

Ari's account hit its usage limit on 2026-12-05 and resets on 2026-12-11. By
Michel's word on 2026-12-05, Claude filled both seats. Each ran as its own
headless process with a fresh context, read-only except for its two output
files, and wrote a cold read before opening the tree. Neither saw the other's
findings. Both are same-family reviews: the developer was also Claude.

| Seat | Reviewer | Effort | Reached through | Result |
|---|---|---|---|---|
| Deep (Strong tier) | Claude Opus 5.5, substituting for Ari | xhigh | `claude -p` | success · 13,433,478 cached + 258,468 in / 68,273 out · 803 s |
| Mechanical | Claude Sonnet 5.5, substituting for Ari | high | `claude -p` | success · 6,620,311 cached + 336,078 in / 44,896 out · 358 s |

Host evidence at `3cce97f` (the developer): `just ci` 26 suites, 562 passed, 0
failed; browser suite 102 tests OK.

**Verdict of both seats: does not hold**, on three blocking findings. Each is
an acceptance item whose test cannot detect a regression, or that is not run
where the plan asks. Both seats found that every live test stays inside its
temporary registry home and the loopback service, and that the record holds
no host detail. Both accept the developer's three calls: a sweep asks for
one more review after a changed dry run; a replaced lease's release answers
412; 200% zoom is emulated as a 640 × 450 viewport at device scale 2. The
coordinator validated the blocking findings against the source at `3cce97f`.

**Batch R2d is not ruled.** Every row below goes to task R2cd-F with batch
R2c's rows, then both seats re-review the fixes.

## Blocking

| # | Seat | Finding | Validation | Ruling |
|---|---|---|---|---|
| B1 | deep | The plan's density row says to repeat the reachability, keyboard search-and-operate and scroll-and-focus checks with a narrow viewport and at 200% zoom. Only the reachability check runs at those sizes. | Confirmed in `tests/browser/test_views.py` (`DenseTests`): the keyboard and scroll tests use the desktop viewport only. The plan's sentence admits a narrower reading. The coordinator takes the fuller one. | Fix: run the keyboard and scroll-and-focus tests in the narrow and zoomed contexts too. |
| B2 | mech | The duplicate-listener recorders note a registration only for `window`, `document` or an element with an `id`. Eight static controls have no `id`: the two screen links, the four drift buttons, and the Cards and List buttons. A doubled Cards or List listener fails no test. | Confirmed in `tests/browser/test_console.py` (`RECORD_PAGE`) and `tests/browser/test_views.py` (`RECORD_LISTENERS`). | Fix: key each registration by node identity, in both recorders. |
| B3 | mech, deep (as Minor) | Isolation at scale compares service, purpose and unclaimed owner text. It does not compare claim and lease holders, registered rows' process owners or zone reasons, all of which carry bidirectional fixture text. | Confirmed in `test_bidirectional_text_stays_isolated_at_scale`. | Fix: build the expected set from every bidirectional fixture field the page renders. |

## Hardening

| # | Seat | Finding | Ruling |
|---|---|---|---|
| H1 | mech | The record's palette table gives System dark 133 pairs and Slate 134. The coordinator's count of the run's log agrees with the table. The test compares System dark's colours with Slate's. | Find which figure is wrong, or the reason the two counts differ. Correct the record or the test. |
| H2 | both | The record says eleven requests carry a tag; there are ten. | Fix the count. |
| H3 | both | The replaced-lease test checks only the `leased_at` query. The 412 comes from the tag check, which runs first, and the reviewed tag is not asserted. Renew sends no tag; no browser test holds a renew while the lease is replaced. | Fix: assert the held release with the reviewed tag; add a held-renew case expecting the start-time refusal; correct the README sentence. |
| H4 | mech | Reduced motion, forced colours and the keyboard dialog check at narrow size run on the Console only. | Fix: run them on both screens. |
| H5 | mech | "No clipped action" measures only controls inside `#registry-rows`. | Fix: include the static controls (sweep, drift filters, search, selects, density, theme, refresh). |
| H6 | mech | The keyboard operate test does not check which dialog opened. | Fix: assert the dialog's name holds the port or group. |
| H7 | deep | The startup-read count runs on a paused clock, so a second read scheduled by a timer is not seen. | Fix: run the clock to just under one poll interval and count again. |
| H8 | both | When `::1` cannot be bound, the link test drops its IPv6 case without reporting it, while the record cites it as live IPv6 evidence. | Fix: report the skip as a skipped subtest, and have the record say whether IPv6 ran. |

## Minor

| # | Seat | Finding | Ruling |
|---|---|---|---|
| m1 | both | The record's density sentence names only rows-only as one short for unregistered listeners; median height is also 10 against 11. | Fix the sentence. |
| m2 | deep | The Row 2 preface says every write test compares the request Chromium sent; the guard test sends from Python. | Fix the sentence. |
| m3 | deep | Two assertions would print the live session token on failure. | Compare as a boolean. |
| m4 | deep | The scroll-and-focus test does not assert the focus key exists, so `None == None` passes with focus lost. | Assert it is present. |
| m5 | deep | The "last entry" locator is resolved again after the search and is the last lease, not the page's last entry. | Pin the target by name before the search, and use the page's last entry or say why the last lease stands in. |
| m6 | deep | The sweep's second review is pinned as expected. It comes from the preview taking its scope from rows read before the dry run. | Keep the test. BACKLOG for the product change. |
| m7 | both | The link test's polls are not awaited. | Wait for the refresh timestamp to change. |
| m8 | both | `tests/browser/README.md` says no element has a listener registered twice. | Corrected by B2's fix. |
| m9 | mech | The narrow-row check compares boxes, not overflow inside a row. | Add `scrollHeight <= clientHeight + 1`. |
| m10 | mech | `submit` takes the first write; only the claim lifecycle counts writes. | Count writes in each lifecycle test. |

## Informational

- For red zones the table baseline is 0 / 1 / 1, so the List floor cannot
  fail there. The plan's rule allows it.
- List rows measure about 2.7 lines at the computed line height, not the
  plan's "two-line entries"; the count rule holds, and the record reports it.
- The sweep row's valid guard request carries no leases, so for that row only
  the status code proves the guard.

## Re-review of the fixes — 2026-12-05

**Target commit:** `41c608b` (task R2cd-F, merged into `redesign/r1-2` as
`3644280` with no other change) · **Base:** `be7ee05`

One re-review covered the fixes for both batches R2c and R2d. Claude filled
both seats, by Michel's word on 2026-12-05, each in its own headless process
with a fresh context, read-only except for its two output files. Neither saw
the other's findings.

| Seat | Reviewer | Effort | Reached through | Result |
|---|---|---|---|---|
| Deep (Strong tier) | Claude Opus 5.5, substituting for Ari | xhigh | `claude -p` | success · 12,100,356 cached + 243,150 in / 60,719 out · 675 s |
| Mechanical | Claude Sonnet 5.5, substituting for Ari | high | `claude -p` | success · 4,683,863 cached + 472,873 in / 53,065 out · 469 s |

Host evidence at `41c608b` (the developer): `just ci` 26 suites, 562 passed,
0 failed; browser suite 107 tests OK.

**Verdict of both seats: holds.** Every blocking row is closed, and each
strengthened test fails on the regression its row describes. Both seats
accept the developer's calls.
The deep seat finds every R2d row closed. The mechanical seat finds m2
partly closed (row Rm1 below).

**Batch R2d is ruled, 2026-12-05.** The findings below were validated against
the source at `41c608b`. None blocks, and all go to task R2-F2 on the line.

| # | Seat | Finding | Ruling |
|---|---|---|---|
| Rm1 | mech | The browser check record's Row 2 preface says every page-driven write test compares the full request and reads back with `troll list --json`; several listed tests compare less or read back over HTTP. | Scope the sentence to the tests that use `assert_write`, or delete it. |
| Rm2 | deep | The keyboard test operates the last lease, not the last unregistered socket, whose Claim form is prefilled with its port and bind. | Add the last unregistered socket as a third keyboard target, asserting the prefilled fields and focus return. |
| Rm3 | both | The record's "Product failures" sentence names `bb2c427`; the header reports the R2cd-F run. | Name the run the record reports. |
| Rm4 | both | The record describes the task 9.5 run's untracked log (the merged line). | Delete the clause. |

Informational: the startup-read check waits a fixed 0.5 s after running the
clock, so a late extra read on a slow host would make it pass, not flake;
the listener recorder sees only node and window targets.
