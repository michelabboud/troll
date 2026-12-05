# HANDOFF.md

Current tape: `docs/handoffs/2026-12-05-registry-fix-paused-handoff.md` (2026-12-05).

- **Work resumed at the maintainer's word, 2026-12-05.** Version 0.0.87 on
  `main`; last host gate 26 suites, 558 passed, 0 failed. Findings 1, 2, 5
  (confirmed items) and 6 fixed (0.0.80–0.0.82). The
  tape's "paused" status and its G2-1 steps are done: the fix is validated,
  gated and merged (ADR 0019); finding 1 is fixed, not yet ruled.
- **Next on the release line:** finding 3 fixed at 0.0.84, the screenshots
  recaptured at 0.0.85; finding 4 (the maintainer's call), the plan revision (applied
  at 0.0.83), a fresh gate, then `v0.1.0`. The six findings in full are in
  `docs/handoffs/2026-12-05-gate-G2-failed-handoff.md`.
- **The console redesign continues on its own line**, `redesign/r1-2`, cut
  from `main` at `25b1b52`, at the maintainer's go of 2026-12-05. Task 8.1
  (browser test tooling) is with a Strong-tier development lane on
  `lane/r1-8.1`. Nothing on that line merges into the v0.1.0 candidate
  without the maintainer's word.
