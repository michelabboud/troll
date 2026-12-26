# HANDOFF.md

Current work resumed on 2026-12-26 under the [platform and console plan](docs/plans/2026-12-26-platform-and-console.md).

Previous handoff: [paused at 0.5.0](docs/handoffs/2026-12-24-paused-at-0.5.0.md) (2026-12-24).

Earlier tapes: `docs/handoffs/2026-12-20-application-console.md` (2026-12-20),
`docs/handoffs/2026-12-05-registry-fix-paused-handoff.md` (2026-12-05).

- **Where we are.** `v0.5.0` is released on GitHub Releases and crates.io;
  `checkpoint/0.5.1` retains detected links with a Likely label and fixes
  narrow-screen overflow. See [the decision](docs/adr/0023-likely-web-links.md).
  The December 24 pause ended on December 26. The paperclip report remains separate.

- **Earlier release (`v0.4.0`):** released 2026-12-06 on GitHub Releases
  (5-target prebuilt binaries: Linux `x86_64`/`arm64`, macOS `arm64`/`x86_64`,
  Windows `x86_64`) and crates.io (`troll`, `troll-core`, `troll-probe`),
  shipping Schema 3 TCP + UDP port management across all three OSes and all four
  surfaces, passive read-only Docker/Podman container attribution, declarative
  `troll.toml` (`troll sync`) and atomic `troll env --write`, one-liner shell
  and PowerShell installers, Homebrew/WinGet manifests, automated release
  packaging, and `scripts/check_links.py` in `just ci`.
- **Previous release (`v0.3.2`):** cross-platform Linux, macOS, and Windows
  support, interactive `troll init` service prompts on all three OSes, live 3-OS
  CI QA, and dedicated crates.io READMEs.
- **What shipped in `0.2.0`** (`0.1.1`–`0.1.2`): multi-screen console redesign,
  CLI human/machine styling, 30-day removal history and restore, passive service
  and directory file inspection, console state-tinted cards/list rows, Extra
  Info modal with copy buttons, App `.env` copy and multi-UI open, `troll
  explain`, `GET /api/v1/snapshot`, `[pools]`, Git worktree attribution, `troll
  serve` self-classification, and opt-in bounded `troll with --heartbeat`.
