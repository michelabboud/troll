# Batch R3a review — console redesign tasks 10.4, 10.2 and R2-F2

**Target commit:** `2264015` (branch `redesign/r1-2`) · **Base:** `82811e5`
(batches R2c and R2d ruled) · **Dev mode:** mvp · **Date:** 2026-12-06

**What R3a is.** Batch R3 (tasks 10.1–10.5) came to about 3,700 changed
lines, over the plan's size limit, so it is reviewed in two parts at the same
time. R3a holds task 10.4 (the public guide, the architecture page's Web page
section and the two screenshots; merged as `081d3bf`, with the BACKLOG
follow-up `28ae06a`), task 10.2 (the Masthead, MetricTile, RegistryPanel,
StateBadge and Cover cards; merged as `b625f2e`) and task R2-F2 (the fixes for
the R2c and R2d re-review rows; merged as `2264015`). R3b is
[the other part](2026-12-06-console-redesign-R3b.md).

Ari's account hit its usage limit on 2026-12-05 and resets on 2026-12-11. By
Michel's word on 2026-12-05, Claude filled both seats. Each ran as its own
headless process with a fresh context, read-only except for its two output
files, and wrote a cold read before opening the tree. Neither saw the other's
findings. Both are same-family reviews: the developers were also Claude.

| Seat | Reviewer | Effort | Reached through | Result |
|---|---|---|---|---|
| Deep (Strong tier) | Claude Opus 5.5, substituting for Ari | xhigh | `claude -p` | success · 16,203,291 cached + 555,498 in / 80,266 out · 1,007 s |
| Mechanical | Claude Sonnet 5.5, substituting for Ari | high | `claude -p` | success · 10,325,334 cached + 593,985 in / 71,555 out · 658 s |

Host evidence at `2264015` (the R2-F2 developer): `just ci` 26 suites, 562
passed, 0 failed; browser suite 107 tests OK. Tasks 10.4 and 10.2 changed no
product code or test.

**Verdict of both seats: holds.** No blocking finding. Every acceptance item of
rows 10.4 and 10.2 is present, every R2-F2 row is closed in the test, and both
screenshots hold synthetic data only. The coordinator validated the findings
below against the source at `2264015`.

**Batch R3a is ruled, 2026-12-06.** None of the findings blocks. All go to task
R3-F on the line, with batch R3b's rows, and both seats re-review the fixes.

## Hardening

| # | Seat | Finding | Ruling |
|---|---|---|---|
| H1 | both | Both screenshots show **Claimed silent 2** while four entries in them are **Silent** (two claims, two leases). The drift read counts claims and leases (`crates/troll-core/src/drift.rs`), as the guide says. `docs/assets/README.md` says the counts were set to match the rows. | Set the capture's drift data to the rows shown and recapture both pictures, with new SHA-256 lines in `docs/assets/README.md`. |
| H2 | deep | The R2c RH1 ruling asked to confirm the List actions check by narrowing the column once. No tracked record shows that run. | The R2-F2 developer ran it (the test failed with the column narrowed and passed once restored). State that run in the browser check record. |
| H3 | mech | `ARCHITECTURE.md` says each write carries what the person reviewed. A stack renew sends no tag or `If-Match`; a zone enable sends `If-Match` and is not in the list. | State what each write sends, as `actions.js` does, or delete the general sentence. |

## Minor

| # | Seat | Finding | Ruling |
|---|---|---|---|
| m1 | both | The RegistryPanel card says the preview leaves `target` and `rel` off; its Open links carry `rel`. | Say the preview leaves `target` off. |
| m2 | both | The MetricTile card converts 47rem to 658px at the page's root size; a rem in a media query does not use the root size. | Delete the parenthesis. |
| m3 | deep | `ARCHITECTURE.md` writes the claim edit route as `PATCH /api/v1/claims`; it is `/api/v1/claims/{port}`. | Fix the path. |
| m4 | deep | The guide says a leases-only project has a **Claims** group; the page builds only the parts a project has. | Fix the sentence. |
| m5 | deep | The guide says **Listening unclaimed** filters to sockets with no claim; a lease also covers a socket. | Say "no claim or lease". |
| m6 | deep | The Masthead card says pausing aborts a read the timer started; it also aborts one a visibility change started. | Fix the sentence. |
| m7 | both | The guide restates how the browser scopes and clears local storage. | Keep troll's own facts (the two keys, what each holds, how each resets) and delete the restatement. |
| m8 | deep | "No registry data, search text, draft or token is stored." and "The service, other tabs and any open form stay active" list what is left untouched. | Delete both sentences. |
| m9 | deep | The guide quotes the stale-data banner without the error message the page puts between its two sentences. | Quote the first sentence only, or mark the middle part. |
| m10 | both | The guide's **Red zones** row says every listed zone blocks new allocations; disabled zones are listed too and block nothing. | Fix the sentence. |
| m11 | both | `ARCHITECTURE.md` says registry text is set as text nodes; it is also set as attribute and property values. | Say it is set as text or as attribute values, never parsed as HTML. |
| m12 | mech | Preview lease entries are named `frontend on port 42020`; the page names a lease entry `<name> lease on port N`. | Match the page. |
| m13 | mech | The RegistryPanel card says every registry string renders through `<bdi class="isolated-text">`; several do not (bind, link target, zone ranges, expiry time). | Scope the sentence to what does, or delete it. |
| m14 | mech | The StateBadge card calls the pills the only place the stylesheet spends colour on meaning. | Delete the claim. |
| m15 | mech | The StateBadge card says a lease more than two hours out has no pill; **Reclaimable** and **Lease state unknown** show at any distance. | Fix the sentence. |
| m16 | mech | The StateBadge card cites `test_lease_expiry_and_meter_edges` for recalculation after a renew; that test never renews. | Cite the renew test in `tests/browser/test_mutations.py`. |
| m17 | mech | `docs/assets/README.md` says the masthead shows the only address; bind addresses and link URLs are visible (all synthetic). | Delete the sentence. |
| m18 | mech | The guide calls the zone conflicts count's colour "warning"; it is the danger colour. | Fix the word. |
| m19 | both | The guide's lease timing table omits that **Expiring soon** and the warm meter are withheld from overdue and reclaimable leases. | Add the condition. |
| m20 | mech | The BACKLOG row about the README "Web page" row says it still holds a narrower description; `README.md` already lists leases, stacks, red zones and sweep. | Correct the row to what the README lacks, or close it if nothing does. |
| m21 | mech | The browser check record says the List actions check covers every List row; the test loads the Console only. | Say Console. |

## Informational

- The page says "The target is gone. Your draft is still in the form." to a
  confirmation, which has no draft. Product copy, outside this batch. BACKLOG.
- The Cover preview uses `var()` in SVG presentation attributes. Task R3-F
  renders it once and records whether the colours resolve.
- The RegistryPanel card does not mention the **No conflicts** note.
- `docs/assets/README.md` keeps the capture settings and a data summary, not
  the synthetic data itself, so H1's counts could not be re-checked from the
  tree.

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

**Batch R3a stays ruled.** The rows below were validated against the source
at `9fbcef4`. None blocks; all go to task R3-F2, shared with R3b.

| # | Seat | Finding | Ruling |
|---|---|---|---|
| Rm1 | both | The ActionsMenu card's shared-port paragraph says an *Open* link's name ends with the bind; `openLink` puts the bind before "(opens in a new tab)". The next sentence says every release or removal dialog names the bind; the app, stack and zone dialogs do not. | Delete *Open* from the list; scope or delete the dialog sentence. |
| Rm2 | both | The Cover preview render that the R3a ruling assigned is not recorded in the tree. The R3-F developer rendered it: from a file URL its `var()` fills compute to black and strokes to none, because `bundle.css` defines no palette (the host supplies it, as for every preview); with Daylight's values supplied every `var()` resolves in Chromium. | Record that result in the acceptance record. |
| Rm3 | mech | `tokens.json`'s `caption` note says a matching entry's row notes take text; only a grouped entry takes `.match`. | Scope it to grouped entries. |
| Rm4 | mech | The Inset card's "outcome is uncertain" row omits that an edit whose reloaded entry changed or is gone shows the compare or gone status instead. | Add the exceptions. |
| Rm5 | mech | The Button card says a shared port's control names end with the bind, after an example (*Add components to orchard*) that takes no bind. | Scope the sentence or delete it. |

Informational: the first reader's row is still titled "Open an eligible claim
and edit it" though that reader did not use **Open** (rename it); the
narrowed-column run sits under the browser check record's "Product failures"
heading (move it under its own heading); the RegistryPanel card does not
mention a zone's **No conflicts** note.
