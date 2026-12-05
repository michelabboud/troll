# HANDOFF.md

Current tape: `docs/handoffs/2026-12-05-gate-G2-failed-handoff.md` (2026-12-05).

- **Version 0.0.79 on `main`, pushed, gate green** — 26 suites, 541 passed,
  0 failed. Batches A–F are all ruled; batch F closed on 2026-12-05 after
  twelve focused rounds, on the maintainer's bar of source contradictions.
- **The v0.1.0 release gate (5.2 / G2) ran and returned No.** Six blocking
  findings, two of them defects in source: the registry store re-resolves its
  configured home at every step of a transaction, so a symlink repointed
  mid-write publishes one home's bytes over another home's primary and backup;
  and three nested MCP fields accept a positional array where they advertise an
  object, including the force flag on permanent release. Nothing is fixed yet
  and no `v*` tag exists. Record:
  `docs/reviews/2026-12-05-gate-G2-release-review.md`.
- **Console tasks 8.2 and 8.3 were then merged into the candidate** at the
  maintainer's instruction, against the coordinator's recommendation (ADR
  0018). That opens **batch R1, unruled**, with both tasks in it and no review
  having read either, and it makes the two published console screenshots stale.
- **Next:** the maintainer's decision on how to fix the registry defect, then
  the five remaining findings, the plan revisions for D4, D6, D8, D12, D14, D15
  and D17, batch R1's owed reviews, a fresh gate, and only then `v0.1.0`. The
  earlier console-phase tape is
  `docs/handoffs/2026-12-01-console-phase-start.md`.
