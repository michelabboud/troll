# PLAN.md — the plan that is running

## [Platform reliability and console qualification](docs/plans/2026-12-26-platform-and-console.md)

Running · written and authorized 2026-12-26 · updated 2026-12-26 · target 0.6.0.
The 0.5.2 reliability checkpoint reconciles historical status and records
[post-0.1.1 console coverage](docs/plans/2026-12-26-platform-and-console.md#post-011-console-feature-coverage).
Platform qualification, the fresh console milestone review and release reviews
remain work in this running plan.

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
includes the protocol. Partial Windows listener reports and excluded-range
restore checks remain qualification work in the running 0.6.0 plan. Publication
does not settle the failed 2026-12-11 console milestone review.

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
| Console redesign | `docs/plans/2026-12-04-console-redesign-plan.md` | Six themes, Cards/List, Console and Apps, guarded registry actions and browser acceptance | **implemented; milestone qualification pending**. Phases 8–10 merged into `main` at 0.1.1 on 2026-12-06 after `v0.1.0` (early partial merges: ADR 0018). The [2026-12-11 milestone review](docs/reviews/2026-12-11-console-redesign-milestone.md) failed at `048373c` (`gate/0.4.0`). B3–B5 were fixed in 0.5.0; B1–B2 were addressed at `checkpoint/0.5.1` with ADR 0023 and Chromium coverage. The running 0.6.0 plan owns remaining findings and a fresh milestone review; these fixes are not a passing milestone verdict. | written 2026-12-04 · authorized 2026-12-05 · updated 2026-12-26 |
| Troll, the port manager | `docs/plans/2026-11-29-troll-plan.md` | Founding design, Linux core/CLI/HTTP/MCP, agent integration and subsequent platform phases | **Linux release done 2026-12-06 (`v0.1.0`)**. The early phase and release-gate chronology remains in [PROGRESS.md](PROGRESS.md) and the plan. macOS/Windows and UDP followed under the two plans above; the application console and managed upgrade shipped in `v0.5.0` on 2026-12-20. The original running-phase wording is historical, not the current execution state. Outstanding findings and qualification now belong to the running 0.6.0 plan; outreach tasks 4.4–4.5 retain their recorded recipient status. | written 2026-11-29 · authorized 2026-11-29 · updated 2026-12-26 |
