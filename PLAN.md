# Troll plans

## Reliability backlog · 2027-01-01

Released 2027-01-02 as [0.10.1](https://github.com/michelabboud/troll/releases/tag/v0.10.1). See [verification and limits](docs/reviews/2027-01-02-backlog.md) and the [release review](docs/reviews/2027-01-02-release-0.10.1.md). Scope is the 49 remaining
rows from the December reassessment and 12 open security entries. Preserve
historical artifacts and distinguish shipped fixes from conditional checks.
See [ADR 0033](docs/adr/0033-write-and-transport-boundaries.md).

Threats include concurrent local writers, late cancellation, misleading
listener identities, stalled pipes and unintended disclosure of credentials.
Keep the single-account boundary, no process control beyond ADR 0004, no
changes to live services, registry or client registrations.

1. Store worker covers lock admission, publication and regression tests.
   MCP worker covers frame validation, limits, delivery and cancellation.
   Coordinator integrates init, recovery and supervised children.
2. Console worker covers display, drift and recovery. Coordinator covers
   probe behavior, HTTP, setup, CLI and guidance. Verify each historical
   row against current behavior before changing it.
3. Validate on disposable homes with focused checks, browser fixtures,
   independent review and locked two-job `just ci`. Track outstanding
   native checks separately, including discovery on the affected Mac.
   Budget 8 GiB for a shared disposable build and keep receipts under logs.


## Skills output · 2026-12-31

Dev mode: mvp. Tasks run back to back. Completed 2026-12-31. See [0.9.3](https://github.com/michelabboud/troll/releases/tag/v0.9.3) and the [release review](docs/reviews/2026-12-31-release-0.9.3.md).

Threat sketch. A display option must never expand write access. Check PATH
without launching clients. Escape untrusted text for terminals, preserve raw
machine fields and keep explicit offline targets. No new dependencies.

The coordinator owns filtering and terminal output. A separate worker covers
CLI tests and reports by message. Integrate the tests locally, check a real
terminal and pipes, run `just ci` and review the checkpoint.

## Standalone skill hosts · 2026-12-30

Dev mode: mvp. Tasks run back to back. Completed 2026-12-30. See [0.9.2](https://github.com/michelabboud/troll/releases/tag/v0.9.2) and the [release review](docs/reviews/2026-12-30-release-0.9.2.md).

Threat sketch. A misleading launcher, path override or link could redirect
a local install or damage personal guidance. Never execute clients. Validate
absolute paths, retain link and edit guards and require explicit workspace
selection. No credentials, network, agent settings or registry access.

One integration task. Independent research agents report host contracts by
message (coordinator checks docs directly if unavailable). The coordinator
owns the CLI catalog, installer, guide and tests per [decision 0032](docs/adr/0032-skill-hosts.md).
Check isolated homes, shared upgrades and failures, then run `just ci`
and independent review before pushing the checkpoint.

## [Troll 0.9.1 · discovery and recovery](docs/plans/2026-12-29-troll-0.9.1.md)

Completed 2026-12-29. See [0.9.1](https://github.com/michelabboud/troll/releases/tag/v0.9.1) and the [release review](docs/reviews/2026-12-29-release-0.9.1.md).

## [Troll 0.9.0 · integrations and reliable writes](docs/plans/2026-12-29-troll-0.9.md)

Completed 2026-12-29. See [0.9.0](https://github.com/michelabboud/troll/releases/tag/v0.9.0) and the [release review](docs/reviews/2026-12-29-release-0.9.md).

## 0.8.1 macOS discovery fix

Keep strict allocation checks. Show partial listener evidence and editable registry rows when macOS scans fail, with unknown status for missing observations. Resolve visible launchd labels once per observation. Test a 0.4.x registry with degraded scans and guarded edits, then run the repository gate.

## [Troll 0.8.0 reliability](docs/plans/2026-12-28-troll-0.8.md)

Completed 2026-12-28. [Release 0.8.0](https://github.com/michelabboud/troll/releases/tag/v0.8.0) and [review](docs/reviews/2026-12-28-release-0.8.md).

## [Troll 0.7.0 reliability and automation](docs/plans/2026-12-27-troll-0.7.md)

Completed 2026-12-28. [Release 0.7.0](https://github.com/michelabboud/troll/releases/tag/v0.7.0) and [review](docs/reviews/2026-12-28-release-0.7.md).

## [Platform reliability and console qualification](docs/plans/2026-12-26-platform-and-console.md)

Completed 2026-12-26 · [release 0.6.0](https://github.com/michelabboud/troll/releases/tag/v0.6.0).
The 0.5.2 reliability checkpoint reconciles historical status and records
[post-0.1.1 console coverage](docs/plans/2026-12-26-platform-and-console.md#post-011-console-feature-coverage).
The [console milestone](docs/reviews/2026-12-26-console-acceptance.md) and [native CI](https://github.com/michelabboud/troll/actions/runs/51961300875) passed.

## Console follow-up · 2026-12-26

Dev mode: mvp. Authorized and completed 2026-12-26 (`checkpoint/0.5.1`). One checkpoint on main.
The console labels inferred loopback links **Likely**, preserves configured
web fields and makes no automatic requests to inferred destinations under
the [link decision](docs/adr/0023-likely-web-links.md). The
[checkpoint review](docs/reviews/2026-12-26-console-links-and-reflow.md)
records Chromium reflow and link checks plus `just ci`; it does not settle
the full console milestone.

## Public distribution · released 2026-12-20

The [0.5.0 release record](CHANGELOG.md#050--2026-12-20) combines checkpoints
0.4.2–0.4.6. GitHub archives and the three crates were published as `v0.5.0`;
[PROGRESS.md](PROGRESS.md) records publication separately from native service
and upgrade qualification. Recovery history is saved before removals, lease
restore checks a protocol-specific listener snapshot, and sweep approval
includes the protocol. The 0.6.0 release rejects incomplete Windows listener scans and
protocol-specific exclusion checks during lease recovery.

## Console parity · implemented 2026-12-20

Implement the [remaining v10 comparison items](docs/reports/2026-12-20-console-comparison.md)
in 0.4.5. Keep real permissions, lifecycle review, Swagger UI and registry
actions. Exercise both responsive layouts against isolated fixture data.

## About and console comparison · implemented 2026-12-20

Restore the approved v10 About layout with live version and upgrade controls.
Restore grouped Web interfaces with app actions, port controls and checks.
Compare all remaining pages at desktop and phone widths, retaining working
service and API controls. Record remaining differences by page.

## Managed upgrade · implemented 2026-12-20

Implement the approved CLI upgrade with stable-version lookup, package ownership
checks, a private binary and registry backup, named service manager restart,
health verification and recovery. Reject stale or ambiguous identity, arbitrary
download sources and automatic downgrades. Verify in isolated test homes.
See [ADR 0022](docs/adr/0022-managed-upgrade.md).

## Application console · implemented 2026-12-20

MVP threat sketch. Protect local registry, service identity and session credentials
against stale writes, unrelated sites and accidental external disclosure. Only
the trusted local account administers Troll. Avoid remote assets and process
control. Keep dashboard actions independent of integration policy.

- Integrate app cards, grouped lists, existing actions, themes, tools and About.
- Store parked components under lock, recheck replacements, retain shared-use checks.
- Separate HTTP and MCP access, embed offline API documentation and service guidance.
- Verify in disposable registries, run just ci and build the binary. Existing
  installations and real reservations stay untouched. See ADR 0021.


| Plan | Path | What | Status | Dates |
|---|---|---|---|---|
| UDP support & v0.4.0 enhancements | `docs/plans/2026-12-06-udp-and-v04-plan.md` | Schema 3 UDP protocol support across core/probe/CLI/HTTP/MCP/web, read-only container attribution, `troll.toml` sync & `env --write`, Linux ARM64, automated release pipeline, link checker, and 3-OS UDP QA | **released 2026-12-06 (`v0.4.0`)** | written 2026-12-06 · approved 2026-12-06 · released 2026-12-06 |
| Cross-platform port (macOS & Windows) | `docs/plans/2026-12-06-cross-platform-plan.md` | Separate platform modules, make store/setup portable, add macOS & Windows probes/installers, and add 3-OS CI/release workflows | **released 2026-12-06 (`v0.3.0` / `v0.3.2` on GitHub Releases & crates.io, verified across Linux, macOS, and Windows CI + live QA)** | written 2026-12-06 · approved 2026-12-06 · released 2026-12-06 |
| Console redesign | `docs/plans/2026-12-04-console-redesign-plan.md` | Six themes, Cards/List, Console and Apps, guarded registry actions and browser acceptance | **accepted 2026-12-26**. Phases 8–10 merged into `main` at 0.1.1 on 2026-12-06 after `v0.1.0` (early partial merges: ADR 0018). The [2026-12-11 milestone review](docs/reviews/2026-12-11-console-redesign-milestone.md) failed at `048373c` (`gate/0.4.0`). B3–B5 were fixed in 0.5.0; B1–B2 were addressed at `checkpoint/0.5.1` with ADR 0023 and Chromium coverage. The [fresh review and rendered checks](docs/reviews/2026-12-26-console-acceptance.md) closed the milestone. | written 2026-12-04 · authorized 2026-12-05 · updated 2026-12-26 |
| Troll, the port manager | `docs/plans/2026-11-29-troll-plan.md` | Founding design, Linux core/CLI/HTTP/MCP, agent integration and subsequent platform phases | **Linux release done 2026-12-06 (`v0.1.0`)**. The early phase and release-gate chronology remains in [PROGRESS.md](PROGRESS.md) and the plan. macOS/Windows and UDP followed under the two plans above; the application console and managed upgrade shipped in `v0.5.0` on 2026-12-20. The original running-phase wording is historical, not the current execution state. The 0.6.0 plan closed on December 26. The 0.7.0 plan covers the next reliability batch; outreach tasks 4.4–4.5 retain their recorded recipient status. | written 2026-11-29 · authorized 2026-11-29 · updated 2026-12-26 |
