# Batch R1 review — console redesign tasks 8.1, 8.2, 8.3, 8.4 and 8.5

**Target commit:** `d19f3e2` (branch `redesign/r1-2`) · **Base:** `c5180e8` ·
**Dev mode:** mvp · **Date:** 2026-12-05

Both reviews ran on the same pinned range, side by side, each in its own process
with a fresh context. Each wrote a cold-read note before opening the extracted
tree. Neither saw the other's findings.

| Seat | Reviewer | Effort | Reached through | Result |
|---|---|---|---|---|
| Deep (Strong tier) | Ari `gpt-6.2-sol` | xhigh | hexe, profile `ari-sol-deep` | success · 4,975,713 in / 19,989 out · 645 s |
| Mechanical | Ari `gpt-6-luna` | max | hexe, profile `ari-luna` | success · 3,738,339 in / 66,193 out · 1,575 s |

**Verdict of both seats: does not hold.** The coordinator validated every
finding below against the source at `d19f3e2`, and for the blocking ones also
against `main` at 0.0.85. Citations are plain text, repository-relative.

## Blocking

| # | Seat | Finding | Validation | Ruling |
|---|---|---|---|---|
| B1 | deep | Stack release can remove a lease missing from the confirmation. The dialog lists the stack's members. The request (`crates/troll/web/actions.js`, `openStackRelease`) sends only the group name, and `build_release_group` (`crates/troll/src/commands/registry.rs`) calls `troll_core::release_group` with no expected set, so every current member is removed. | Confirmed. Also present on `main` at 0.0.85, so it predates this batch. | Fix on `main` (task R1-B12): the stack gets a tag over its complete member set, and the delete accepts it as an optional `If-Match`, refused on mismatch. Merge `main` into the line. |
| B2 | deep | Lease release goes through after a purpose edit. The request sends the port and `leased_at` and no tag. A lease edit keeps `leased_at` and changes the lease's tag (`crates/troll-core/src/edit.rs`, `edit_lease`). | Confirmed. Also on `main`. | Fix on `main` (task R1-B12): optional `If-Match` with the lease tag, compared under the store lock. |
| B3 | deep | The palette guard's scanner (`crates/troll/src/serve/web.rs`, `css_items`) treats an unquoted `/*` as a comment opener even inside an unquoted `url(` token, which CSS Syntax Level 3 consumes as URL data. A declaration between two such URLs escapes the protected-token check. | Confirmed by reading the scanner. Also on `main`. The shipped stylesheet has no such rule. | Fix on `main` (task R1-B3): unquoted `url(` is rejected by the restricted format. |
| — | mechanical | ADR 0019's contract (resolve the registry home once per operation) is absent from the tree: `crates/troll-core/src/store.rs` still joins `self.home` at each step. | Confirmed for this branch. The fix landed on `main` at 0.0.80 (merge `8f266da`), after the line was cut. `8f266da` is not an ancestor of `d19f3e2`. | Resolved by merging `main` into the line. No new work. |

## Hardening

| # | Seat | Finding | Validation | Ruling |
|---|---|---|---|---|
| H1 | both | The browser tests open, cancel and confirm only the claim release. Component, shared-service, app, lease and stack dialogs, the app's wrong-then-correct typing and a dependent added during preflight are untested in the browser. No assertion checks the no-signal wording. | Confirmed: `tests/browser/test_console.py` drives the claim dialog only. Task 8.2's acceptance in `docs/plans/2026-12-04-console-redesign-plan.md` asks for all six open-and-cancel scenarios. | Fix in task R1-F (the line's fix task): browser cases for the other five release dialogs, the wording, the typing and the preflight change. This closes an acceptance gap. |
| H2 | deep | Release dialogs leave `#dialog-description` empty, and the dialog is described by that element. The no-signal warning sits in a separate scope paragraph that is not part of the accessible description. | Confirmed: `crates/troll/web/index.html` sets `aria-describedby="dialog-description"`, and the release specs in `actions.js` give no `description`. | Fix in task R1-F. |
| H3 | deep | The rendered-colour test measures computed `color` and has no forced-colours case. A transparent text fill or a lost forced-colours underline would pass. | Confirmed as a coverage limit. Nothing ships wrong today. | Fix in task R1-F: sample the text fill, and add one forced-colours case for the pressed filter button. |
| H4 | deep | The denied-storage tests accept any nonempty refresh timestamp after Refresh now, including the one already shown. | Confirmed in `tests/browser/test_theme.py`. | Fix in task R1-F: assert a new read and a changed timestamp. |

## Minor

| # | Seat | Finding | Validation | Ruling |
|---|---|---|---|---|
| M1 | deep | The 0.0.79 changelog entry points maintainers at the archived canvas table instead of the checked table in `docs/design/console-design-system/project/accessibility.md`. Its ADR 0019 remarks are covered by the mechanical seat's blocking row. | Confirmed for the changelog pointer. | Fix in task R1-F with a dated correction line. The released entry's text stays as it was. |
| m1 | mechanical | A failure to open an action is written into `#action-result`, which always carries `banner success` and its green indicator. | Confirmed: `index.html` line 92 and `startAction` in `actions.js`. | Fix in task R1-F: the result banner takes a failure state for failures. |

## Order of work

1. Tasks R1-B12 and R1-B3 on `main`, released as one version once both pass the
   host gate.
2. `main` merged into `redesign/r1-2`, with the browser suite run on the merge.
3. Task R1-F on the line, then a re-review of the fixes by both seats on the
   new pinned range.

The line is not ruled until that re-review holds.

## Re-review of the fixes — 2026-12-05

**Target commit:** `9d62909` (the line after `main` at 0.0.86 was merged in, and
task R1-F) · **Base:** `d19f3e2`

Ari's account hit its usage limit on 2026-12-05 and resets on 2026-12-11. By
Michel's word on 2026-12-05, Claude filled both seats. Each ran as its own
headless process with a fresh context, read-only except for its two output
files. Neither saw the other's findings.

| Seat | Reviewer | Effort | Reached through | Result |
|---|---|---|---|---|
| Deep (Strong tier) | Claude Opus 5.5, substituting for Ari | xhigh | `claude -p` | success · 11,454,781 in / 53,450 out · 676 s |
| Mechanical | Claude Sonnet 5.5, substituting for Ari | high | `claude -p` | success · 3,183,385 in / 38,128 out · 282 s |

**Verdict of both seats: holds.** Both find every ruled row fixed and correct,
except H3, which both call partly closed: the text fill is sampled on the
release confirmation button only. The record's ruling did not name a scope,
so the coordinator rules H3 met as written and fixes the remaining gap below.

**Batch R1 is ruled, 2026-12-05.** The findings below were validated against
the source at `9d62909`. None blocks the batch, and all go to task R1-F2 on
the line.

| # | Seat | Finding | Validation | Ruling |
|---|---|---|---|---|
| RH1 | both | Every text sample except the confirmation button still reads `color`, so a transparent text fill elsewhere passes. | Confirmed in `tests/browser/test_palettes.py`. | Fix: the `text` sample reads the text fill as its ink. |
| RH2 | deep | The m1 fix replaced the palette run's only sample of the success banner's green edge (`live` on `surface`). That pair is still listed as "Success banner indicator" in `docs/design/console-design-system/project/accessibility.md`. | Confirmed: the diff swaps that sample for the error banner's. | Fix: render a success banner with a routed reply and sample its edge. |
| RH3 | mechanical | The release summary is never asserted visible, while `tests/browser/README.md` says the tests check it. | Confirmed. `to_have_text` and `to_have_accessible_description` accept hidden content. | Fix: assert visibility. |
| RH4 | mechanical | Except in the stack test, the listed targets and the dialog titles are unasserted. | Confirmed. | Fix: assert each app port in the list, and each dialog's accessible name. |
| Rm1 | both | The changelog's correction line does not say it corrects the 0.0.79 entry or which path it replaces. | Confirmed. | Fix: reword it as a dated correction to 0.0.79. |
| Rm2 | deep | `tests/browser/README.md` says the confirmed releases in `RouteControlledConsoleTests` reach the service, but the durability test's `DELETE` is answered by Playwright. The README also omits the forced-colours case. | Confirmed. | Fix the README. |
| Rm3 | mechanical | `ends_with_url_identifier` (`crates/troll/src/serve/web.rs`) treats the `-` of `<!--` as part of a longer name. CSS treats `<!--` as its own token, so an unquoted `url(` right after it is not rejected. | Confirmed by reading. The shipped stylesheet contains no `<!--`. | Fix: the restricted format rejects `<!--`, and `-->` too. |
| Rm4 | both | The line's `Unreleased` changelog lacks the user-visible R1-F changes: the release dialogs' accessible description, and the failure banner. | Confirmed. | Entries are written when the line merges into `main`, together with 8.1, 8.4 and 8.5. |
| Ri1 | both | No browser test drives the release race end to end. The header tests and the server tests cover it between them. | Agreed. | BACKLOG. |
| Ri2 | both | `#action-result` keeps `role="status"` for failures, where the design system's Banner says `role="alert"`. This predates batch R1. | Confirmed. | BACKLOG, for the accessibility pass. |
