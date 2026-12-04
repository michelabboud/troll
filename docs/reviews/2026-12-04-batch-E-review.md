# Batch E review — the console contrast, hint, ink, filter and refresh changes

**Target commit:** `4ad3a52` · **Base:** `429eaa4` · **Dev mode:** mvp · **Date:** 2026-12-04

Batch E is an ad-hoc batch, authorised directly by the maintainer outside the
plan's task list. Both reviews ran on the same pinned range, side by side, each
in its own process with a fresh context, and each wrote a cold-read note to disk
before opening anything but its brief and the diff.

| Seat | Reviewer | Effort | Reached through | Result |
|---|---|---|---|---|
| Deep (Strong tier) | Ari `gpt-6.2-sol` | xhigh | hexe, profile `ari-sol-deep` | success · 1,472,501 in / 11,597 out · 313 s |
| Mechanical | Ari `gpt-6-luna` | max | hexe, profile `ari-luna` | success · 1,290,740 in / 44,727 out · 938 s |

Claude Haiku 5.5 did not read beside the mechanical lane: for troll every lane —
development and review alike — goes to Ari through hexe, and this session only
orchestrates. The scoreboard below is Luna's alone.

**Isolation the runtime actually provided:** two separate hexe lanes on the Codex
hand, neither sharing a checkout with the other or with this session. Both were
told to read git objects only and never the working tree, which held the console
design-system work in progress. Neither lane can write to the repository, so
every check needing a build or a browser is marked *unavailable* and was run by
the coordinator on the host.

**Luna's scoreboard:** four of its five findings correspond to findings the deep
lane raised independently (its 1 and 2 to deep 3, its 3 to deep 5, its 4 to deep
1, its 5 to deep 3's token note); one is its own (the `accent-text` on
`accent-hover` pair, below). None was rejected by the validator. No instrument
failures.

## Disagreement between the two lanes, and how it was ruled

The refresh defect is **blocking** in the deep lane and **informational** in the
mechanical lane. The coordinator validated it against source and kept the deep
lane's class: the console shows "Could not open this action" after a refresh that
in fact succeeded, which is a user-visible wrong statement about the registry, on
a path the maintainer reaches by pressing a button this very batch added. A
disagreement is ruled, never averaged.

## Dispositions

| Finding | Class | Disposition |
|---|---|---|
| Deep 1 / Mech 4 — a manual refresh makes an action report a false failure | Blocking | Fixed in part. `startAction` fixed; `readForAction` **still open** — see below |
| Deep 2 — "Not listening" matches rows whose listener state is unknown | Blocking | Fixed: the filter now offers Listening, Silent and Listener unknown, and every row falls under exactly one |
| Deep 3 / Mech 2 — the contrast guard covers fewer pairs than the docs claim | Minor | Fixed in part: `accent` on `accent-soft` added; `accent-text` on `accent-hover` **still open** |
| Deep 3 / Mech 5 — the saved token note's contrast figure | Minor | Fixed: band and soft now carry their own figures |
| Deep 4 — the masthead card describes the old header | Minor | Fixed: the rule and the preview both match the shipped two controls |
| Deep 5 / Mech 3 — the source-string tests are brittle | Informational | Ink assertion strengthened to include its `> 0` comparison; the brittleness recorded in `BACKLOG.md` |
| Mech 1 — the contrast parser can miss a later override | Informational | Recorded in `BACKLOG.md`; the parser fails loudly on a non-hex value, which bounds the risk |

**The line is still stopped.** Two items above are open, and the second of them
was open because the coordinator's fix brief quoted `startAction` and not
`readForAction`, although both reviews named the latter. Batch E is not ruled.

---

## Deep review — Ari `gpt-6.2-sol` at xhigh, verbatim

**Batch E at `4ad3a52` has two blocking findings.** [Cold-read note](/home/michel/projects/troll/target/tmp/review-E-deep-coldread.md)

1. **Blocking — Refresh now can cancel an action before its dialog opens.** On stale data, `startAction` waits at `if (stale && !await refresh())`. If that call joins an automatic refresh, pressing **Refresh now** calls `refresh({ fresh: true })` and aborts the request the action is awaiting. The superseded request returns `false`, so the console reports “Could not open this action.” The replacement can then succeed and clear the fetch banner, leaving the action error visible and the dialog unopened. [actions.js:13](/home/michel/projects/troll/crates/troll/web/actions.js:13) · [actions.js:1194](/home/michel/projects/troll/crates/troll/web/actions.js:1194) · [app.js:177](/home/michel/projects/troll/crates/troll/web/app.js:177) · [app.js:215](/home/michel/projects/troll/crates/troll/web/app.js:215)

2. **Blocking — “Not listening” matches rows whose listener state is unknown.** The predicate uses `listener === "listening" ? listening : !listening`. The API returns `"unknown"` when unreadable scan rows make the listener state uncertain, and the approved design requires the console to distinguish that state from observed silence. An unknown member can therefore be the sole reason an app or stack appears under **Not listening**, with “Listener unknown” and “Matches filter” on the same row. [app.js:365](/home/michel/projects/troll/crates/troll/web/app.js:365) · [inspect.rs:257](/home/michel/projects/troll/crates/troll/src/commands/inspect.rs:257) · [Console design:19](/home/michel/projects/troll/docs/design/2026-12-04-console-design.md:19)

3. **Minor — The contrast guard covers fewer pairs than the documentation claims.** The accessibility page says “A test enforces this table,” but the hard-coded `let pairs = [` omits the listed `accent` on `accent-soft` pair used by links in highlighted rows. The test also reads only the shipped stylesheet, so edits to the copied tokens, component CSS, or published ratios can pass undetected. The component CSS currently matches the shipped rules. The token note already says “3.29:1 on band and soft,” whereas the light-theme calculation gives 3.50:1 on `band` and 3.29:1 on `soft`. [Accessibility table:24](/home/michel/projects/troll/docs/design/console-design-system/project/accessibility.md:24) · [Guard claim:69](/home/michel/projects/troll/docs/design/console-design-system/project/accessibility.md:69) · [web.rs:152](/home/michel/projects/troll/crates/troll/src/serve/web.rs:152) · [tokens.json:29](/home/michel/projects/troll/docs/design/console-design-system/project/tokens.json:29)

4. **Minor — The masthead guidance describes the old controls.** “Keep the right side to status plus at most one control” conflicts with the shipped **Refresh now** and **Pause refresh** buttons. The saved preview also shows only **Pause refresh**, so readers using it as a reference get the old layout. [Masthead README:34](/home/michel/projects/troll/docs/design/console-design-system/project/components/Masthead/README.md:34) · [Masthead preview:11](/home/michel/projects/troll/docs/design/console-design-system/project/components/Masthead/preview.html:11) · [index.html:25](/home/michel/projects/troll/crates/troll/web/index.html:25)

5. **Informational — The two source-string tests are brittle and miss the behavior they name.** `STYLE.contains(".field :is(.small, small), …")` fails on equivalent CSS formatting, and `SCRIPT.contains("DRIFT_INK")` fails on a rename while allowing an inverted zero-count condition. `SCRIPT.contains(&reference) || ACTIONS.contains(&reference)` can pass with an unused reference and a missing handler. The palette test has more value because it computes numerical thresholds for its listed pairs. [web.rs:197](/home/michel/projects/troll/crates/troll/src/serve/web.rs:197) · [web.rs:206](/home/michel/projects/troll/crates/troll/src/serve/web.rs:206)

The three filters form an order-independent intersection on each snapshot. `filtered` correctly drives “No matching entries,” and app and stack rendering keeps every member of a matching group and marks the matches. Red zones inherit the existing filtered view, which shows zones with at least one matching conflict. [app.js:363](/home/michel/projects/troll/crates/troll/web/app.js:363) · [app.js:415](/home/michel/projects/troll/crates/troll/web/app.js:415) · [app.js:457](/home/michel/projects/troll/crates/troll/web/app.js:457) · [app.js:639](/home/michel/projects/troll/crates/troll/web/app.js:639)

The request identity checks protect the replacement request, fetch banner, and scope update from the aborted request’s completion. Manual refresh preserves pause, and the modal prevents clicks on the masthead during submission. The new entry point uses the existing same-origin reads. I found no security regression in the range, and the production changes are confined to browser assets. [app.js:187](/home/michel/projects/troll/crates/troll/web/app.js:187) · [actions.js:46](/home/michel/projects/troll/crates/troll/web/actions.js:46) · [actions.js:147](/home/michel/projects/troll/crates/troll/web/actions.js:147) · [actions.js:1194](/home/michel/projects/troll/crates/troll/web/actions.js:1194)

**Verification.** `git diff --check` and syntax checks on both committed scripts exited 0. Independent calculations confirmed that all 22 guarded contrast pairs meet their thresholds in both themes. **Unavailable in this lane:** `just ci`, the Rust tests, and seeded browser checks for rendering, filter composition, refresh overlap, and dialog submission. The optional mocked refresh run stopped at `spawnSync git EPERM`, so the refresh finding is based on the committed source.

---

## Mechanical review — Ari `gpt-6-luna` at max effort, verbatim

No blocking or security findings. Five nonblocking findings follow.

Static review only: build and test execution was unavailable in this lane. I found no apparent asset-safety violation in the edited assets; the script tags still defer `app.js` before `actions.js`. Every row maps to exactly one listener-filter option. Registered `unknown` rows appear under **Not listening** but retain their **Listener unknown** badge. The requested [cold-read note](/home/michel/projects/troll/target/tmp/review-E-mech-coldread.md) is saved.

1. **Informational — contrast parser can miss later overrides** ([web.rs](/home/michel/projects/troll/crates/troll/src/serve/web.rs:132)). The test uses `STYLE.split_once(":root {")` and selects the first dark media block. If a later `:root` or dark media rule overrides a checked token, the test still measures the earlier value and can silently pass. Reformatting multiple declarations onto one line, or using `rgb()`/`var()` for a checked token, fails loudly because the parser expects hex; the WCAG luminance and ratio formula itself is correct.

2. **Informational — contrast coverage is not every used pair** ([web.rs](/home/michel/projects/troll/crates/troll/src/serve/web.rs:152)). The pair list omits `accent` on `accent-soft`, which the accessibility table lists, and `accent-text` on `accent-hover`, which the primary button uses on hover. Changing `--accent-hover` to a low-contrast value would not affect any tested pair, despite the changelog’s claim that the test covers every console color pair.

3. **Informational — the new source-string tests do not guard the behavior they describe** ([web.rs](/home/michel/projects/troll/crates/troll/src/serve/web.rs:197)). For example, `SCRIPT.contains("DRIFT_INK")` still passes if the class toggle is removed, and the control test’s `contains(&reference)` can pass if the filter predicate or click handler is removed while another reference to the ID remains.

4. **Informational — manual refresh can make an action preflight report a false failure** ([actions.js](/home/michel/projects/troll/crates/troll/web/actions.js:1194)). The button calls `refresh({ fresh: true })`, which aborts the prior request. If an action is awaiting that request in `startAction` or `readForAction`, its old promise resolves `false` after being superseded, and the action reports that its registry read failed even if the replacement refresh succeeds. The request identity checks prevent the old request from overwriting the snapshot or raising the global fetch-error banner.

5. **Minor — design token contrast figure conflicts with its table** ([tokens.json](/home/michel/projects/troll/docs/design/console-design-system/project/tokens.json:29)). It says `--control` is `3.29:1 on band and soft`, while the accessibility table reports `3.50:1` on band and `3.29:1` on soft.

---

## Focused re-review of the fixes — Ari `gpt-6.2-sol` at xhigh, verbatim

**Target:** `ba5b833` (the batch E fixes) · **Base for the fixes:** `4ad3a52`
· success · 787,209 in / 14,830 out · 400 s · hexe profile `ari-sol-deep`

Run under rule 3.5: a batch is ruled only once a focused review of the pinned
target plus its fix commits, at the depth of the review that found the defect,
has returned and been validated. The coordinator's gate on `ba5b833` was given
to it as evidence: 537 tests passed, 0 failed, formatting and lint clean.

**Outcome: batch E stays open.** Findings 2, 3 and 4 are resolved. Finding 1 is
**not** resolved: the bounded retry the coordinator's own brief asked for is
reachable by four successive **Refresh now** clicks, which brings the false
failure message back. The coordinator validated that against source — the loop
re-awaits three times after the initial read, so a fourth supersession leaves
`result === null` and the throw fires — and owns the defect, since the
instruction to fall back to the error message at the bound was its own.

Findings 7 and 8 are new. The coordinator recomputed finding 7's figures
independently and confirms them: `muted` on `accent-soft` is 5.7231:1 light and
5.6812:1 dark, so the accessibility page's claim that the weakest pair is 5.88:1
is wrong. `text` on `soft` measures 14.1468:1 light and 12.3719:1 dark.

Round three addresses findings 1, 6, 7 and 8. Finding 5 is accepted as recorded.

**Keep batch E open.** At `ba5b833`, four successive **Refresh now** clicks can still make an action report a failed registry read while the newest read succeeds.

1. **Not resolved — Blocking. Manual refresh can still report a false action failure.** `refreshForAction` counts the initial read plus three replacements, then returns `result === true`. In a mocked run of the committed scripts, one and three replacements let the action open. Four replacements left the dialog closed and displayed “Could not open this action: the registry could not be refreshed.” The newest read then succeeded and cleared the fetch banner. The masthead button stays enabled during this preflight. [actions.js:6](/home/michel/projects/troll/crates/troll/web/actions.js:6) · [actions.js:1203](/home/michel/projects/troll/crates/troll/web/actions.js:1203)

   The loop is bounded. `if (request !== refreshRequest) return null` means the request that just returned `null` has already lost ownership. JavaScript reads `refreshRequest` and `.promise` synchronously before yielding at `await`. Replacement aborts the captured request, and each fetch and body read has a 10-second abort timer. On normal completion, the current read sets `stale` before `finally` clears `refreshRequest`, so `!stale` reflects the completed result. **Pause refresh** can also clear a cancelled automatic read, leaving the previous `stale` value. With a stale snapshot, this preserves the existing failure message on cancellation. [app.js:116](/home/michel/projects/troll/crates/troll/web/app.js:116) · [app.js:177](/home/michel/projects/troll/crates/troll/web/app.js:177) · [app.js:225](/home/michel/projects/troll/crates/troll/web/app.js:225) · [actions.js:1209](/home/michel/projects/troll/crates/troll/web/actions.js:1209)

   The automatic cycle, page Retry and post-success refresh discard the return value. The `CommittedNotDurable` branch still treats a falsy result as a refresh failure, but its fresh read runs inside the modal, where the masthead is inert and automatic polling joins the current read. `recoverFromRefusal` and `reloadConfirmation` inherit `readForAction`’s helper, while `reloadPatchTarget` uses a separate entity read. A failed preflight still installs `session.recover`. Clicking **Retry read** clears that callback before invoking it, and another failure can install it again. I found no additional reachable supersession error in these callers. [app.js:235](/home/michel/projects/troll/crates/troll/web/app.js:235) · [actions.js:226](/home/michel/projects/troll/crates/troll/web/actions.js:226) · [actions.js:261](/home/michel/projects/troll/crates/troll/web/actions.js:261) · [actions.js:318](/home/michel/projects/troll/crates/troll/web/actions.js:318) · [actions.js:387](/home/michel/projects/troll/crates/troll/web/actions.js:387)

2. **Resolved — Listener state.** `listener === "all" || listener === state` gives permanent claims and leases exactly one state. Missing, null and unexpected statuses map to **Listener unknown**. Unregistered rows map to **Listening** because they are observed sockets, and their table has no listener-state pill. The three select labels match the registered-row pills, with **Any listener state** clearing this filter. The predicate selected exactly one state in all 18 mocked tier/status cases. `filtered` still drives “No matching entries,” and apps and stacks use `rows.some(...)` for visibility, then render every member and mark each match. Red zones remain visible when a conflict matches. [app.js:363](/home/michel/projects/troll/crates/troll/web/app.js:363) · [app.js:416](/home/michel/projects/troll/crates/troll/web/app.js:416) · [app.js:498](/home/michel/projects/troll/crates/troll/web/app.js:498) · [app.js:539](/home/michel/projects/troll/crates/troll/web/app.js:539) · [index.html:62](/home/michel/projects/troll/crates/troll/web/index.html:62)

3. **Resolved — Contrast table coverage.** The Rust guard and the accessibility table name the same 24 pairs. I recomputed every published value from the shipped CSS and matched all 48 figures to two decimal places. `accent-text` on `accent-hover` measures **9.3662:1 light** and **9.7933:1 dark**. Actual stylesheet coverage is wider than the table, as finding 7 shows. [web.rs:152](/home/michel/projects/troll/crates/troll/src/serve/web.rs:152) · [accessibility.md:12](/home/michel/projects/troll/docs/design/console-design-system/project/accessibility.md:12)

4. **Resolved — Recorded design-system discrepancies.** The Masthead card and preview now show the timestamp, **Refresh now** and **Pause refresh**, in shipped order. The `control` note correctly gives **3.41:1** on canvas, **3.69:1** on surface, **3.50:1** on band and **3.29:1** on soft in the light theme. The card still has a separate startup timing error, in finding 8. [Masthead card](/home/michel/projects/troll/docs/design/console-design-system/project/components/Masthead/README.md:34) · [Masthead preview](/home/michel/projects/troll/docs/design/console-design-system/project/components/Masthead/preview.html:9) · [index.html:23](/home/michel/projects/troll/crates/troll/web/index.html:23) · [tokens.json:29](/home/michel/projects/troll/docs/design/console-design-system/project/tokens.json:29)

5. **Not resolved — Informational. The asset tests still depend on source strings.** Requiring the toggle statement with `snapshot.drift.counts[key] > 0` is a narrow net improvement. It catches a direct inversion that `contains("DRIFT_INK")` would miss, at the cost of failing on equivalent reformatting. The control check still accepts any occurrence of an ID in either script. Both backlog entries accurately record the remaining gaps, including the palette parser’s inability to see later overrides. [web.rs:132](/home/michel/projects/troll/crates/troll/src/serve/web.rs:132) · [web.rs:199](/home/michel/projects/troll/crates/troll/src/serve/web.rs:199) · [BACKLOG.md:67](/home/michel/projects/troll/BACKLOG.md:67)

6. **Minor — The 0.0.56 changelog overstates refresh recovery.** “Now follow whichever read actually finishes” promises behavior the four-read cap does not deliver. The other 0.0.56 claims hold for the recorded fixes, and the published 0.0.55 entry was preserved. [CHANGELOG.md:12](/home/michel/projects/troll/CHANGELOG.md:12)

7. **Minor — The accessibility prose overstates contrast coverage.** A pressed summary tile combines `.metric-label { color: var(--muted); }` with `background: var(--accent-soft)`. That unguarded pair measures **5.72:1 light** and **5.68:1 dark**, below the prose’s claimed weakest value of 5.88:1. Secondary-button hover also uses an unguarded `text` on `soft` pair. Both pass 4.5:1 today, but either can regress without the palette test failing. [accessibility.md:8](/home/michel/projects/troll/docs/design/console-design-system/project/accessibility.md:8) · [accessibility.md:70](/home/michel/projects/troll/docs/design/console-design-system/project/accessibility.md:70) · [style.css:105](/home/michel/projects/troll/crates/troll/web/style.css:105) · [style.css:130](/home/michel/projects/troll/crates/troll/web/style.css:130) · [style.css:232](/home/michel/projects/troll/crates/troll/web/style.css:232)

8. **Minor — The Masthead card misstates when Pause becomes available.** It says the button is enabled “once the first snapshot lands.” Startup runs `refreshToggle.disabled = false` before `void refresh()`, so the operator can pause the automatic cycle before any snapshot arrives. [Masthead card](/home/michel/projects/troll/docs/design/console-design-system/project/components/Masthead/README.md:19) · [actions.js:1236](/home/michel/projects/troll/crates/troll/web/actions.js:1236)

**Scope and version.** Production changes are confined to the console assets. The Rust change is test-only, and the range contains no core, HTTP route, registry or dependency changes. `VERSION`, the workspace version, all three workspace entries in `Cargo.lock` and the three versioned plugin manifests agree on `0.0.56`.

**Verification.** `git diff --check`, syntax checks on both pinned scripts, the mocked JavaScript checks and the independent palette calculation passed. **Unavailable in this lane** were `just ci`, the Rust tests, formatting and lint checks, and live-browser checks for click timing, modal recovery, grouped rendering and visual contrast. The coordinator reported 537 tests, zero failures, and clean formatting and lint on `ba5b833`.

The [cold-read note](/home/michel/projects/troll/target/tmp/review-E-refix-coldread.md) was saved before opening other review material. I ran `git check-ignore` on the note path, which can consult worktree ignore rules. All review evidence came from the pinned Git objects.

---

## Second focused re-review — Ari `gpt-6.2-sol` at xhigh, verbatim

**Target:** `f91da0e` (round three, 0.0.57) · **Base:** `ba5b833` (round two)
· success · 1,532,935 in / 13,746 out · 394 s · hexe profile `ari-sol-deep`

**Outcome: batch E still cannot be ruled.** The refresh defect survives a third
fix. The fallback added in round three — `Boolean(snapshot) && !stale` at the
retry bound — is useless in the case it was written for, because at the bound
the newest read is still *pending*, so `stale` is still true and the fallback
returns false. The reviewer reproduced the failure at both `ba5b833` and
`f91da0e`: one or three rapid clicks open the dialog correctly, four or twelve
leave it closed with a stale error on screen while the newest read succeeds.

Everything else recorded against batch E is resolved: the listener filter (72
predicate assertions), the contrast pairs added in rounds two and three (52
values recomputed and matched), the Masthead card, and the token note.

Two claims still overstate the code, and the coordinator confirmed both
independently. The 0.0.57 changelog says repeated clicks can no longer make an
action report a read failure, which the fourth-click sequence disproves. The
accessibility page says a colour cannot be changed into a contrast failure
without the build saying so, which is not true of a hand-maintained pair list
read by a parser that sees only the first `:root` and the first dark block; the
reviewer named three more unguarded pairs, measured by the coordinator at
`warning` on `accent-soft` 5.93 light / 7.87 dark, `danger` on `accent-soft`
6.15 / 7.17, and `danger` on `soft` 6.31 / 8.52.

**Why this keeps happening, recorded so it stops.** Every one of the three
failed rounds was caused by the coordinator's brief prescribing a mechanism:
round one named only `startAction`; round two was told to bound the loop and
report failure at the bound; round three was told what the fallback should be.
Round four is dispatched to the Strong tier (`ari-sol-deep`) with the
requirement and the evidence only, explicit latitude to move where supersession
is handled, and permission to conclude that the defect should be accepted and
recorded rather than forced.

1. **Not resolved · Blocking. The fourth Refresh now click still causes a false failure.** `startAction` enters the preflight through `if (stale && !await refreshForAction())`. If four successive clicks supersede the four awaited reads, `if (result === null) result = Boolean(snapshot) && !stale` still returns `false`. The last successful snapshot is still marked stale while the newest read is pending. In mocked runs at both `ba5b833` and `f91da0e`, three replacements let the dialog open after the read succeeded. With four or twelve clicks, the preflight exited on click four and the dialog stayed closed. The newest read then succeeded and cleared the fetch banner, while “Could not open this action” remained. The loop is bounded at four awaits, and each fetch and body read has a 10-second abort timer. [actions.js:6](/home/michel/projects/troll/crates/troll/web/actions.js:6) · [actions.js:23](/home/michel/projects/troll/crates/troll/web/actions.js:23) · [app.js:116](/home/michel/projects/troll/crates/troll/web/app.js:116) · [app.js:196](/home/michel/projects/troll/crates/troll/web/app.js:196)

   **Pause and submit.** `stale` records a failed read, so Pause can cancel an automatic read and leave an older snapshot with `stale === false`. The opener then skips preflight entirely. I verified that behavior on both commits. During submit, `readForAction` starts a `fresh: true` read. The modal makes the masthead inert, automatic polls join the current request, and the pending controls prevent another dialog action from replacing it. A successful read calls `updateOpenScope()` before returning, and submit then checks `if (session.scopeChanged) return`. The mocked submit sent no write when the scope changed or the read failed. I found no reachable silent submit or scope-review bypass introduced by the fallback. [actions.js:56](/home/michel/projects/troll/crates/troll/web/actions.js:56) · [actions.js:157](/home/michel/projects/troll/crates/troll/web/actions.js:157) · [actions.js:208](/home/michel/projects/troll/crates/troll/web/actions.js:208) · [actions.js:262](/home/michel/projects/troll/crates/troll/web/actions.js:262) · [actions.js:1205](/home/michel/projects/troll/crates/troll/web/actions.js:1205)

2. **Resolved for the two recorded contrast pairs.** The test and table name the same 26 pairs. All 52 values recomputed from the shipped stylesheet match at the published precision. `muted` on `accent-soft` is **5.7231:1 light / 5.6812:1 dark**, and `text` on `soft` is **14.1468:1 light / 12.3719:1 dark**. The corrected weakest-text-pair sentence is accurate for the shipped palette. Coverage gaps remain in item 5. [web.rs:152](/home/michel/projects/troll/crates/troll/src/serve/web.rs:152) · [accessibility.md:8](/home/michel/projects/troll/docs/design/console-design-system/project/accessibility.md:8)

3. **Resolved.** The Masthead card matches startup. The HTML ships Pause disabled, then `refreshToggle.disabled = false` runs before `void refresh()`. The operator can pause polling before the first snapshot arrives. [index.html:26](/home/michel/projects/troll/crates/troll/web/index.html:26) · [actions.js:1237](/home/michel/projects/troll/crates/troll/web/actions.js:1237) · [Masthead README.md:19](/home/michel/projects/troll/docs/design/console-design-system/project/components/Masthead/README.md:19)

4. **Not resolved · Minor.** The edited 0.0.56 sentence accurately describes both callers using a helper that follows up to three replacement reads. The 0.0.57 contrast claim is accurate. Its refresh claim that repeated clicks “can no longer make an action report a read failure” overstates the fix. The fourth-click sequence still leaves a persistent error after the registry refresh succeeds. [CHANGELOG.md:5](/home/michel/projects/troll/CHANGELOG.md:5) · [CHANGELOG.md:15](/home/michel/projects/troll/CHANGELOG.md:15)

5. **New finding · Minor. The accessibility page overstates the contrast guard.** It says, “A colour cannot be changed into a contrast failure without the build saying so.” A positive count on the pressed expiring-leases tile combines `.expire-ink { color: var(--warning); }` with `background: var(--accent-soft)`. That unguarded pair currently measures **5.93:1 light / 7.87:1 dark**. The pressed conflict count also uses unguarded `danger` on `accent-soft`, and hovered danger buttons use unguarded `danger` on `soft`. Those pairs currently pass, but the guard can miss a regression in them. [accessibility.md:72](/home/michel/projects/troll/docs/design/console-design-system/project/accessibility.md:72) · [style.css:107](/home/michel/projects/troll/crates/troll/web/style.css:107) · [style.css:130](/home/michel/projects/troll/crates/troll/web/style.css:130) · [style.css:232](/home/michel/projects/troll/crates/troll/web/style.css:232)

6. **Remaining record and scope.** The listener fix remains resolved, with 72 predicate assertions passing. The Masthead layout and token-note corrections remain resolved. The source-string assertions and the palette parser’s later-override blind spot remain open as accepted informational backlog items. The round-three range touches no core code, HTTP routes, registry logic, or dependencies. `VERSION`, the workspace version, the three workspace lockfile entries, and the three versioned plugin manifests all agree on `0.0.57`. [app.js:363](/home/michel/projects/troll/crates/troll/web/app.js:363) · [BACKLOG.md:67](/home/michel/projects/troll/BACKLOG.md:67) · [VERSION](/home/michel/projects/troll/VERSION)

7. **Verification.** The pinned diff check, both JavaScript syntax checks, mocked refresh and submit checks, listener predicate assertions, and palette recomputation ran. **Unavailable in this lane** were `just ci`, Rust tests, `cargo fmt --check`, `cargo clippy -D warnings`, and live-browser checks for click timing, modal interaction, and rendered contrast. The coordinator reported 537 passing tests across 26 suites, zero failures, and clean formatting and lint on `f91da0e`. [Cold-read note](/home/michel/projects/troll/target/tmp/review-E-refix2-coldread.md)

**Batch E cannot be ruled. The refresh blocker remains open.**
