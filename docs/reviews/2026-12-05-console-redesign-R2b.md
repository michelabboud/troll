# Batch R2b review — console redesign task 9.3 and the R2a fixes

**Target commit:** `5ce450e` (branch `redesign/r1-2`) · **Base:** `feb7660` (batch
R2a ruled) · **Dev mode:** mvp · **Date:** 2026-12-05

**What R2b is.** Batch R2 (tasks 9.1–9.5) is cut at the plan's size limit
(about 2,000 changed lines). Tasks 9.3 and 9.4 together come to about 2,500
lines, so R2b ends after 9.3. It holds task 9.3 (`bd2a690`), its task-level
deep-review fix round (`c6392d9`), their merge (`f0f3e4a`), and task R2a-F
(`4a39738`, merged as `5ce450e`), the fixes for the
[R2a ruling](2026-12-05-console-redesign-R2a.md). Tasks 9.4 and 9.5 are batch
R2c.

Ari's account hit its usage limit on 2026-12-05 and resets on 2026-12-11. By
Michel's word on 2026-12-05, Claude filled both seats. Each ran as its own
headless process with a fresh context, read-only except for its two output
files, and wrote a cold read before opening the tree. Neither saw the other's
findings. Both are same-family reviews: the developers were also Claude.

| Seat | Reviewer | Effort | Reached through | Result |
|---|---|---|---|---|
| Deep (Strong tier) | Claude Opus 5.5, substituting for Ari | xhigh | `claude -p` | success · 9,981,003 cached + 349,663 in / 94,146 out · 1,061 s |
| Mechanical | Claude Sonnet 5.5, substituting for Ari | high | `claude -p` | success · 3,861,516 cached + 350,529 in / 57,620 out · 450 s |

Host evidence at `4a39738` (the R2a-F developer, same tree as `5ce450e`):
`just ci` 26 suites, 562 passed, 0 failed; browser suite 58 tests OK.

**Verdict of both seats: holds.** No blocking finding. The coordinator
validated the findings below against the source at `5ce450e`.

**The R2a rows.** The deep seat finds all twelve closed. The mechanical seat
finds eleven closed and H3 partly closed (row RH3 below). Both accept the
developer's two calls: in List a focused row keeps its height and shows its
values on a panel over the rows below, with full values on screens narrower
than 47rem; and the median-height density figure is reported for one-column
layouts only.

**Batch R2b is ruled, 2026-12-05.** None of the findings blocks. They go to
task R2b-F on the line, which runs after task 9.5 because both own
`tests/browser/test_views.py`.

## Hardening

| # | Seat | Finding | Validation | Ruling |
|---|---|---|---|---|
| RH1 | both | A focused stack or app group heading has no focus key. The next poll replaces it, and focus falls to the surrounding section heading ("Leases" or "Apps"). Show in Apps and fragments land on these headings. | Confirmed in `crates/troll/web/app.js` (`groupPanel`, `restoreFocus`). The jump tests run on a paused clock and never poll. | Fix: give group headings a focus key on both screens. Test: poll after the stack jump and assert that focus is on the same heading. |
| RH2 | both | `.bind` has no `overflow-wrap`. A long IPv6 bind widens the Cards port column and narrows the name. In focused List it does not wrap and paints into the title column. | Confirmed in `crates/troll/web/style.css`. | Fix: `overflow-wrap: anywhere` on `.bind`, mirrored in `bundle.css`. Add a long-bind entry to the long-values test in both layouts. |
| RH3 | mech | At List widths just above 47rem, the listener pills ("Listening", "Zone conflict") still come before the expiry pills on the one clipped line, so the urgency pill can be cut off. The code comment says it cannot be. | Confirmed by reading the order. The widths are estimated. | Fix: keep the urgency pill visible at the narrowest List width. Test it there with a zone conflict and a lease under five minutes. Make the comment true or delete it. |
| RH4 | mech | No test covers the narrow-screen List rule (`block-size: auto` and full values below 47rem). | Confirmed: no browser test sets a viewport below 1280 px. | Fix: a narrow-viewport case. If task 9.5's narrow-viewport row covers this rule, the row is closed by 9.5. |

## Minor

| # | Seat | Finding | Ruling |
|---|---|---|---|
| Rm1 | both | Back or Forward from a static control or heading on the screen being hidden leaves focus on the body, not the main region: `restoreFocus` treats the hidden node as still present. | Fix: treat a node inside `[hidden]` as gone. Test it from a static Console button. |
| Rm2 | deep | Release app and Add components have different focus keys on the two screens, so focus does not follow the same action across Back. | Fix: one key per project for app-wide actions on both screens. |
| Rm3 | both | The accessible name of Show in Apps ("Show orchard in Apps and local ports") does not contain its visible label (WCAG 2.5.3). | Fix: start the name with the visible words. |
| Rm4 | deep | Every project's Claims and Leases parts are regions with the same two names. | Fix: name each part with its project, or make the parts groups that are not landmarks. |
| Rm5 | both | `CHANGELOG.md` says a fragment that names no rendered entry leaves the filters unchanged. The code clears them for an entry hidden by a filter. | Fix the sentence. |
| Rm6 | both | The Apps empty state names Claim port, Reserve app and Take lease, which are on the Console only. | Delete the second sentence. |
| Rm7 | deep | The density baseline cites `zoneRow`, which no longer exists at the target. | Delete the parenthesis. |
| — | both | The Console offers Release app for a project that the apps read does not list yet. | Already fixed by task 9.4 (`bb2c427`), which gates it as the Apps screen does. |

## Informational

- Two sockets on the same port and the same bind (`SO_REUSEPORT`) still
  share an entry name and a Claim button name. BACKLOG.
- On Apps, Release app on a single shared service is refused by the server
  after the typed confirmation, and the dialog does not preview the
  dependents the way the claim dialog does. This predates the batch.
  BACKLOG.
- A fragment target set before a failed first load is revealed at the first
  successful refresh.
- At a 14 px root a List row is about 55.7 px, so List fits 10 entries in the
  600 px density area, against 11 for the table's Unregistered section. This
  is computed, not measured. Task 9.5 measures it against the acceptance row.
- The Rust ID-prefix test covers the builders that exist today. A builder
  with a new prefix would pass it unseen.
