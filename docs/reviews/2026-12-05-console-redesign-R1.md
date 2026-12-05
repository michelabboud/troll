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
