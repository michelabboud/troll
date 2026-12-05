# 0017 — Choose the release that first carries the redesigned console

## Context

The Linux v0.1.0 plan already includes the full console delivered in phase 4W. Its release still has rollout tasks 4.4–4.5, contributor docs 5.1 and gate G2 at 5.2 to account for. The maintainer has approved the visual direction of a second console. Including it changes the release candidate, its documentation and its review evidence.

## Decision

**v0.1.0 ships the current console first; the redesign is the phase after it.** The maintainer chose this order on 2026-12-05, matching the planner's recommendation. Batch E already requires a ruling on the existing console, and 4W has browser and batch evidence. Shipping that reviewed scope gives the restyle a clean baseline and makes the release review smaller.

So: rule batch E, reconcile the rollout letters 4.4–4.5, finish contributor docs 5.1 for the current console, run 5.2/G2 and release v0.1.0. The redesign's R1 starts from a tip containing that released candidate and any G2 fixes, and its own high deep gate belongs to the release that carries it. No future version is allocated here, and D13's reserved macOS and Windows milestones are untouched.

| Order | Sequence | Consequence |
|---|---|---|
| Redesign inside v0.1.0 | Rule E. Complete the redesign and its milestone on the Linux candidate. Reconcile 4.4–4.5. Finish 5.1 against the redesigned console, then run the full 5.2 high deep release gate. The rollout letters can progress independently. | The first release shows the approved new experience and needs one final set of screenshots. A redesign blocker delays Linux v0.1.0. All browser and release evidence must refer to the integrated candidate. |
| v0.1.0 first | Rule E. Reconcile 4.4–4.5, finish 5.1 for the current console, run 5.2 and release v0.1.0. Start the redesign from a tip containing the released candidate and its fixes. Run its milestone and the high deep gate for the subsequent release that includes it. | Preserves the existing release scope. Users receive the old UI first, the console documentation changes again and there is a second verification and release cycle. |

## Alternatives rejected

Neither of the two orders is rejected at draft time. Quietly merging part of the restyle during G2 would leave the published screenshots, browser checks and high deep review describing different candidates. Both orders exclude that sequence.

## Consequences

Record the chosen order, date and release boundary when the maintainer approves the plan. The coordinator must check the rollout record before treating either letter as outstanding or complete. Neither order allocates a future version or reassigns the macOS and Windows version numbers in D13.

## Status

Accepted 2026-12-05 — the maintainer chose **v0.1.0 first** when he approved the plan. [Execution plan](../plans/2026-12-04-console-redesign-plan.md)

Partly superseded 2026-12-05 by [ADR 0018](0018-land-the-first-redesign-tasks-before-the-release.md), which records the maintainer's instruction to merge tasks 8.2 and 8.3 into the v0.1.0 candidate. The order above stands for every remaining redesign task.
