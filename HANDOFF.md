# HANDOFF.md

0.10.1 released on 2027-01-02. See [release evidence](PROGRESS.md), the
[integration table](BACKLOG.md#january-2-integration--0100), [review follow-ups](BACKLOG.md#january-2-release-review--0101)
and [security dispositions](docs/security/backlog.md#january-2-defensive-work).
The affected Mac still needs a discovery, naming and claim check.

Previous handoff: [paused at 0.5.0](docs/handoffs/2026-12-24-paused-at-0.5.0.md) (2026-12-24).

Earlier tapes: `docs/handoffs/2026-12-20-application-console.md` (2026-12-20),
`docs/handoffs/2026-12-05-registry-fix-paused-handoff.md` (2026-12-05).

- **Current release.** [0.10.1](https://github.com/michelabboud/troll/releases/tag/v0.10.1) shipped from `6efd7c6`. See the [release review](docs/reviews/2027-01-02-release-0.10.1.md)
  and [changelog](CHANGELOG.md). The automated registry job skipped publication.
  The maintainer route published all three crates with `--no-verify` after the
  packaged sources matched the tag. Registry checksums matched. All five
  archives passed verification. The registry stays on schema 3.
- **Previous release.** [0.9.3](https://github.com/michelabboud/troll/releases/tag/v0.9.3) shipped from `b61fd12`. See the [release review](docs/reviews/2026-12-31-release-0.9.3.md)
  and [skills guide](docs/guides/skills.md). Use `--all` for the full report.
  The maintainer published all three packages via `cargo publish --locked`.
  Registry hashes and packaged revisions matched. All five archives passed
  verification and the Linux installer passed initial and repeat installs.
- **Previous release.** [0.9.2](https://github.com/michelabboud/troll/releases/tag/v0.9.2) shipped from `95a59c7`. See the [release review](docs/reviews/2026-12-30-release-0.9.2.md)
  and [skills guide](docs/guides/skills.md). Verify destinations before installing.
  The automated registry job skipped publication. The maintainer route published
  all three crates in dependency order after comparing the packaged sources
  to the tested commit. Cargo's duplicate build was skipped with `--no-verify`.
  All three registry checksums match the local packages.
- **Previous release.** [0.9.1](https://github.com/michelabboud/troll/releases/tag/v0.9.1) shipped from `0b92616`. See the [release review](docs/reviews/2026-12-29-release-0.9.1.md)
  and [console guide](docs/guides/console.md). Scan results lead to the
  unclaimed list. Process identification still depends on OS visibility.

- **Previous release.** [0.9.0](https://github.com/michelabboud/troll/releases/tag/v0.9.0) shipped from `011376a`. See the [release review](docs/reviews/2026-12-29-release-0.9.md)
  and [standalone skill guide](docs/guides/skills.md). Existing plugin
  registrations and registry schema 3 remain usable. Preserve allocation
  receipts with the registry. See [request IDs](docs/guides/json-output.md).

- **Previous release.** [v0.8.1](https://github.com/michelabboud/troll/releases/tag/v0.8.1) shipped from `c36e65c`.
  The [release review](docs/reviews/2026-12-29-release-0.8.1.md) covers macOS discovery and its limits.

- **Previous release.** [v0.8.0](https://github.com/michelabboud/troll/releases/tag/v0.8.0) shipped from `26e259e`.
  [Native and browser checks](https://github.com/michelabboud/troll/actions/runs/52207882691) passed. All three crates and five
  release archives were verified. The generated packaging files match
  the tracked manifests. Linux installer checks used a disposable directory.
  [Release review](docs/reviews/2026-12-28-release-0.8.md) and [backlog reassessment](BACKLOG.md#december-28-reassessment)
  cover the checks and remaining work. Existing installations can upgrade
  without changing the registry schema.

- **Previous release.** [v0.7.0](https://github.com/michelabboud/troll/releases/tag/v0.7.0) shipped from `aeaa4b7`.
  [Native CI and both browser suites](https://github.com/michelabboud/troll/actions/runs/52177819467) passed. The coordinator verified
  all five archive checksums, three crate downloads and the Homebrew and
  WinGet manifests. The Linux installer ran twice in a disposable directory.
  Existing installations are unchanged. [Review](docs/reviews/2026-12-28-release-0.7.md) covers the
  remaining limits on localized Windows evidence. History Restore clients
  must send an empty JSON object. The registry remains at schema 3.

- **Previous release.** [v0.6.0](https://github.com/michelabboud/troll/releases/tag/v0.6.0)
  shipped from `54ba415`. Five GitHub archives match the release checksums.
  All three crates are published. See [qualification](PROGRESS.md).
  Running installations were left unchanged.
  `checkpoint/0.5.1` retains detected links with a Likely label and fixes
  narrow-screen overflow. See [the decision](docs/adr/0023-likely-web-links.md).
  The December 24 pause ended on December 26. The [scenario summary](docs/reports/2026-12-26-scenario-feedback.md) uses synthetic identifiers.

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
