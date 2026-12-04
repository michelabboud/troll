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
