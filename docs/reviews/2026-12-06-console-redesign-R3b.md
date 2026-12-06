# Batch R3b review — console redesign tasks 10.1, 10.3 and 10.5

**Target commit:** `b03c20c` (branch `redesign/r1-2`) · **Base:** `2264015` ·
**Dev mode:** mvp · **Date:** 2026-12-06

**What R3b is.** The second part of batch R3, reviewed at the same time as
[R3a](2026-12-06-console-redesign-R3a.md): task 10.1 (the ActionsMenu, Button,
ActionDialog, Field, Inset and Banner cards; merged as `f4261ae`), task 10.3
(the design-system record; merged as `6367316`) and task 10.5 (the fresh-reader
walkthrough, four guide fixes, the
[acceptance record](2026-12-06-console-redesign-acceptance.md) and the BACKLOG
reconciliation; merged as `b03c20c`).

Ari's account hit its usage limit on 2026-12-05 and resets on 2026-12-11. By
Michel's word on 2026-12-05, Claude filled both seats. Each ran as its own
headless process with a fresh context, read-only except for its two output
files, and wrote a cold read before opening the tree. Neither saw the other's
findings. Both are same-family reviews: the developers were also Claude.

| Seat | Reviewer | Effort | Reached through | Result |
|---|---|---|---|---|
| Deep (Strong tier) | Claude Opus 5.5, substituting for Ari | xhigh | `claude -p` | success · 17,345,519 cached + 519,086 in / 75,323 out · 936 s |
| Mechanical | Claude Sonnet 5.5, substituting for Ari | high | `claude -p` | success · 10,721,089 cached + 661,566 in / 91,735 out · 769 s |

No product code or test changed in this range. The last full run on the same
product and test files: `just ci` 26 suites, 562 passed; browser suite 107
tests OK.

**Verdict of both seats: does not hold.** The deep seat finds one blocking
finding; the mechanical seat finds the same one and a second. Both seats find
that the decision-7 text, the design-system record's checks, `bundle.css`
parity, the public images and the four guide fixes in their registry-facing
parts hold. The coordinator validated both blocking findings against the
source at `b03c20c`.

**Batch R3b is not ruled.** Every row below goes to task R3-F with batch R3a's
rows, and both seats then re-review the fixes.

## Blocking

| # | Seat | Finding | Validation | Ruling |
|---|---|---|---|---|
| B1 | both | Row 10.5 asks a reader using only the guide to open an eligible claim: a claim with valid web fields, opened with **Open**. The reader's brief turned the task into opening the edit form, on a fixture claim with no web fields, so guide steps 1 and 2 were never walked. The record discloses this and cites the automated link tests, which test the page, not the guide. | Confirmed in the acceptance record's walkthrough table and note. The brief was the coordinator's. | Run a fresh guide-only reader step: register a claim with web fields through the page and open it with **Open**. Add it to the walkthrough table and remove the row from "Items without evidence". |
| B2 | mech; deep as Minor | The ActionsMenu preview's first entry is a single claim named by its project with **Open**, **Edit** and **Release**. The page always gives a single claim **Add components** (`permanentEntry` in `crates/troll/web/app.js`), and adds the link text whenever **Open** is present. The lease entry has no expiry block, the `shared-two` entry has no `Claimed by` note, and the List half lacks the `shared-two` entry the card says both layouts share. | Confirmed against `permanentEntry` and the lease entry builder. | Make every preview entry one the page can render, in both layouts, from the same markup. |

## Hardening

| # | Seat | Finding | Ruling |
|---|---|---|---|
| H1 | mech | The BACKLOG row for the release race (batch R1 Ri1) is closed on three browser tests: a shared service, an app and a replaced lease. No browser test changes a stack's membership under a confirmed **Release stack**, or edits a lease's purpose under a confirmed **Release lease**, the two blocking findings of batch R1. | Add the two cases to `LiveConcurrencyTests` (assert the 412 and what the page then shows), or list them under "Items without evidence" and narrow the row. |

## Minor

| # | Seat | Finding | Ruling |
|---|---|---|---|
| m1 | both | The ActionDialog card says the release-dialog test opens six kinds; it loops over five, the shared service among them. The plain claim is in `test_live_page_guards_and_claim_release`. | Fix the sentences. |
| m2 | both | The guide says a claim's edit title names the service description; a component's names the component and port. | Scope the sentence or name both forms. |
| m3 | both | "It leaves the saved entry and other forms alone." and "Closing it leaves the registry alone." say what is left untouched. | Delete both sentences. |
| m4 | both | The Button card says no two write controls on a page share a name; an open BACKLOG row records two `SO_REUSEPORT` sockets sharing a **Claim** name. | Delete the claim, or name the exception and cite the row. |
| m5 | both | The ActionsMenu card says every project header has **Add components**; a project with only leases has no header buttons. | Fix the sentence. |
| m6 | both | The ActionsMenu card says every button on an entry is `[data-write]`; for the zones `.` and `..` the attribute is removed. | Name the exception. |
| m7 | deep | The Field card says `reportValidity()` runs first; in `submitAction` it runs after the preflight read and the checks. | Fix the order or delete the sentence. |
| m8 | deep | The ActionDialog card says a 401 shows the server's message in the access inset; the inset has fixed text. | Fix the row. |
| m9 | both | The ActionDialog release table omits the dependents sentence and *Used by* list for a component with dependents. | Add the case. |
| m10 | mech | The acceptance record and BACKLOG say all three release-race tests assert a required review; the replaced-lease test asserts the "target is gone" status and a disabled button. | Fix the sentence. |
| m11 | mech | The Button card says every control on an entry is built by `writeButton`; **Open** and *Show in Apps* are not. | Fix the sentence. |
| m12 | mech | The Button card says `.action-label` is hidden in List; the rule is scoped to entry actions, and group headers keep their labels. | Scope the sentence. |
| m13 | mech | The ActionsMenu card's shared-port naming paragraph overstates (*Add components* names no bind; edit dialogs have no scope sentence) and calls the Button card's examples the full list. | Fix or delete the overstated parts. |
| m14 | both | The Inset status table omits statuses the page sets, including the recovery status the guide quotes. | Add them. |
| m15 | mech | The design-system README says generating `style.css` from `tokens.json` is a backlog item; there is no such row. | Delete the clause. |
| m16 | mech | The brand book says an empty state always says what the thing is and how to make one; three do not. | Delete "always" or the sentence. |
| m17 | mech | The brand book says the rack scales with the root font size; its slabs are in pixels. | Fix the sentence. |
| m18 | mech | `.match` is described as "matches your search"; it marks a grouped entry matching any active filter. | Fix the description in the brand book and `tokens.json`. |
| m19 | both | The brand book says the Button card lists every `ICONS` glyph; `cards` and `list` are missing. | Add them. |
| m20 | mech | `tokens.json` names "a zone in a group header"; red zones have no group header. | Fix the heading. |

## Informational

These are small and go to task R3-F as fixes: `tokens.json` says row notes are
always muted (a matched note uses `--text`); its `accent` uses omit the
checkbox `accent-color`; the Button preview draws *Leases* as `h3` (the page
uses `h2`); the Inset preview's access inset lacks `id="dialog-access"`; the
design-system README says every preview's first line has a subtitle (the
Cover's has none) and lists a Python test among the offline Rust tests.

Not acted on: the reader's setup did not come from the guide (row 10.5
provides the disposable registry); rows 10.1 and 10.3 have no `CHANGELOG.md`
entry (documentation records); `design-system.json` records its last change at
midnight; the maintainer's name in `design-system.json` predates this range.

## Re-review of the fixes — 2026-12-06

**Target commit:** `9fbcef4` (task R3-F, merged into `redesign/r1-2` as
`a2f8bf1` with no other change, then into `main` at 0.1.1) · **Base:** `b03c20c`

One re-review covered the fixes for both batches R3a and R3b. Claude filled
both seats, by Michel's word on 2026-12-05, each in its own headless process
with a fresh context, read-only except for its two output files. Neither saw
the other's findings.

| Seat | Reviewer | Effort | Reached through | Result |
|---|---|---|---|---|
| Deep (Strong tier) | Claude Opus 5.5, substituting for Ari | xhigh | `claude -p` | success · 17,227,838 cached + 243,312 in / 58,881 out · 696 s |
| Mechanical | Claude Sonnet 5.5, substituting for Ari | high | `claude -p` | success · 4,208,605 cached + 436,966 in / 42,976 out · 406 s |

Host evidence at `9fbcef4` (the developer): `just ci` 26 suites, 562 passed,
0 failed; browser suite 109 tests OK. After the merge into `main`: `just ci` 27
suites, 564 passed, 0 failed; browser suite 109 tests OK.

**Verdict of both seats: holds.** Every blocking and hardening row of R3a and
R3b is closed, and each new concurrency test fails on the regression it names.

**Batch R3b is ruled, 2026-12-06.** The rows below were validated against
the source at `9fbcef4`; they are listed once, in the
[R3a record](2026-12-06-console-redesign-R3a.md#re-review-of-the-fixes--2026-12-06),
and go to task R3-F2. None blocks.
