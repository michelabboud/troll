# 0018 — Land the first two redesign tasks before the v0.1.0 release

Supersedes part of [ADR 0017](0017-console-redesign-release-order.md).

## Context

ADR 0017 chose the release order on 2026-12-05: v0.1.0 ships the current
console, and the redesign's R1 line starts from a tip containing that released
candidate. It also named one sequence that both of its options excluded —
merging part of the restyle while gate 5.2 / G2 was outstanding — because the
published screenshots, the browser checks and the high deep review would then
describe different candidates.

Later the same day, after G2 returned No, the maintainer instructed that the
two completed redesign lanes be merged into `main`:

- `lane/r1-8.2` — every release confirmation names its target and says that
  anything listening keeps running (decision 7 conformance).
- `lane/r1-8.3` — the six approved palettes and the test module that measures
  them against WCAG 2.x and checks the published measurement table.

The coordinator recommended holding both until after the release, for three
reasons: no review had read the code, ADR 0017 put the phase after v0.1.0, and
the release candidate had just failed its gate. The maintainer was given that
recommendation and chose the merge.

## Decision

**Tasks 8.2 and 8.3 are part of the v0.1.0 candidate.** They were merged into
`main` on 2026-12-05 as true merge commits at version 0.0.79. ADR 0017's
release order stands for every remaining redesign task: phases 8–10 beyond
these two still follow the release.

ADR 0017 is not edited. This ADR records the exception, its date, its author
and its scope, and supersedes only the sentence excluding an early partial
merge.

## Alternatives rejected

- **Hold the lanes until after v0.1.0**, as ADR 0017 decided and the
  coordinator recommended. Rejected by the maintainer.
- **Edit ADR 0017 to permit the early merge.** Forbidden: an accepted decision
  record is superseded, never rewritten, so the order that was actually chosen
  on 2026-12-05 stays readable.
- **Leave `main` contradicting an accepted ADR without a record.** Rejected: a
  decision log is worth reading only while it matches the tree.

## Consequences

- `docs/assets/console/console-light.png` and `console-dark.png` were captured
  on 2026-12-04, before the palette change of 2026-12-05. They are published in
  `docs/guides/console.md`. Both need recapturing against the merged
  stylesheet; the task needs `troll serve` against a fixture registry, so it is
  a task of its own and is recorded in `BACKLOG.md`.
- Batch R1 is open and unruled on the release line with these two tasks in it.
  Both owe the task-level deep review the redesign plan specifies, and the
  batch owes its mechanical and deep review.
- Gate 5.2 / G2 must run against a tip that includes this code. The G2 review
  of 2026-12-05 read the candidate before the merge.
- The six palettes ship behind `data-theme` with no picker in the page yet. The
  stylesheet selects the slate palette under `@media (prefers-color-scheme:
  dark)` for `:root:not([data-theme])`, and a light palette otherwise. ADR 0015
  decides where an explicit choice is stored; the picker is a later task.
- `redesign/r1` and the two lane branches remain cut at `307bcfa`, inside batch
  F. The remaining redesign work needs a line cut from the current `main`.

## Status

Accepted 2026-12-05 — the maintainer's instruction, against the coordinator's
recorded recommendation. [Execution plan](../plans/2026-12-04-console-redesign-plan.md)
