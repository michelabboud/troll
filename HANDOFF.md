# HANDOFF.md

Current tape: `docs/handoffs/2026-12-05-registry-fix-paused-handoff.md` (2026-12-05).

- **Work on this repository is paused at the maintainer's word, 2026-12-05.**
  Version 0.0.79 on `main`; last green gate 541 passed, 0 failed. Nothing is
  left running.
- **Gate G2's registry defect has a decided fix and an implementation, not yet
  validated.** ADR 0019 (resolve the home once per store operation) is on
  `main`. The code is on the pushed branch `lane/g2-1-registry-home` at
  `04594ad`: no session has read it against source, and the full gate has not
  run on it. It is not on `main` and must not be merged before both happen.
- **Next, when work resumes:** validate and gate that branch, amend three
  runbook sentences, close the task as 0.0.80, then G2 findings 2–6 and a fresh
  gate before `v0.1.0`. The six findings in full are in
  `docs/handoffs/2026-12-05-gate-G2-failed-handoff.md`.
