# HANDOFF.md

Current tape: `docs/handoffs/2026-12-05-registry-fix-paused-handoff.md` (2026-12-05).

- **Release line.** `v0.3.2` released 2026-12-06 on both GitHub Releases
  (4-target prebuilt binaries) and crates.io (`troll`, `troll-core`,
  `troll-probe`), shipping full Linux, macOS, and Windows support, interactive
  `troll init` service prompts on all three OSes, live 3-OS CI QA, and
  dedicated crates.io READMEs.
- **What shipped in `0.2.0`** (`0.1.1`–`0.1.2`): multi-screen console redesign,
  CLI human/machine styling, 30-day removal history and restore, passive service
  and directory file inspection, console state-tinted cards/list rows, Extra
  Info modal with copy buttons, App `.env` copy and multi-UI open, `troll
  explain`, `GET /api/v1/snapshot`, `[pools]`, Git worktree attribution, `troll
  serve` self-classification, and opt-in bounded `troll with --heartbeat`.
