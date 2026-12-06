# HANDOFF.md

Current tape: `docs/handoffs/2026-12-05-registry-fix-paused-handoff.md` (2026-12-05).

- **Release line.** `v0.2.0` released 2026-12-06; `main` is at `0.2.8`
  (`checkpoint/0.2.8`), adding live end-to-end platform QA (`platform_qa.rs`)
  on Linux, macOS, and Windows GitHub Actions CI ahead of `v0.3.0`.
- **What shipped in `0.2.0`** (`0.1.1`–`0.1.2`): multi-screen console redesign,
  CLI human/machine styling, 30-day removal history and restore, passive service
  and directory file inspection, console state-tinted cards/list rows, Extra
  Info modal with copy buttons, App `.env` copy and multi-UI open, `troll
  explain`, `GET /api/v1/snapshot`, `[pools]`, Git worktree attribution, `troll
  serve` self-classification, and opt-in bounded `troll with --heartbeat`.
