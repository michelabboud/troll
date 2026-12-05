# HANDOFF.md

Current tape: `docs/handoffs/2026-12-05-registry-fix-paused-handoff.md` (2026-12-05).

- **Release line.** Version 0.0.93 on `main`; the dependency audit is clean. The second run of release gate
  G2 (`gate/0.0.90`) returned No on three documentation findings and closed
  all four earlier source findings; 0.0.91 fixes the three
  (`docs/reviews/2026-12-05-gate-G2-second-run.md`), and 0.0.93 the residue a
  focused re-check found. Next: a second focused re-check, the `v0.1.0` version commit and the tag.
- **Decision owed by the maintainer:** finding 5's disputed authorship line
  in `docs/reports/2026-11-30-task-3.2-browser-check.md`.
- **The console redesign continues on its own line**, `redesign/r1-2`. Batches
  R1 and R2a (tasks 9.1 and 9.2) are ruled; task 9.3 is built and in its
  task-level review; the R2a fix task follows it. Nothing on that line merges
  into the v0.1.0 candidate without the maintainer's word.
