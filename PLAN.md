# PLAN.md — the plan that is running

## Console follow-up · 2026-12-26

Dev mode: mvp. Authorized and completed 2026-12-26 (`checkpoint/0.5.1`). One checkpoint on main.
The local console consumes agent-written claims and passive listener data.
Keep links on loopback, preserve explicit fields and make no automatic requests.
The web and browser test owners work in parallel. The coordinator integrates
the [link decision](docs/adr/0023-likely-web-links.md), checks the narrow
layouts in Chromium and runs `just ci` before checkpoint review.

## Public distribution · 2026-12-20

Repair macOS validation and the yanked Serde pins in checkpoint 0.4.6.
Before tagging, persist recovery history before removals, check live lease
restores by protocol, reject partial Windows snapshots, and bind sweep and
parking actions to the reviewed reservations. Update the pre-1.0 core restore
API to require a protocol snapshot callback.
Verify the 0.5.0 distribution on all three hosts, publish the five GitHub
archives and all three crates, then verify downloads and installation.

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
| Console redesign | `docs/plans/2026-12-04-console-redesign-plan.md` | Apply the two approved artboards to the embedded console, preserve registry actions and verify six themes | **approved 2026-12-05** · release order: v0.1.0 first (ADR 0017), **except tasks 8.2 and 8.3, which the maintainer instructed be merged into the v0.1.0 candidate on 2026-12-05 (0.0.79), against the coordinator's recommendation — ADR 0018**. That opened batch R1, which was reviewed by a deep and a mechanical seat and **ruled on 2026-12-05** on the redesign line (`docs/reviews/2026-12-05-console-redesign-R1.md` on `redesign/r1-2`). Every remaining task still follows the release. Batch E ruled 2026-12-05. **Phases 8–10 built; batches R1, R2 and R3a ruled; R3b fixes merged (task R3-F); the line merged into `main` at 0.1.1 on 2026-12-06 at the maintainer's word, after `v0.1.0`; R3 re-review held; **the redesign milestone review ran 2026-12-11 at `048373c` (`gate/0.4.0`) and does not hold** (`docs/reviews/2026-12-11-console-redesign-milestone.md`, blockers B1–B5); next: a fix round, then a fresh milestone review** | written 2026-12-04 · approved 2026-12-05 · updated 2026-12-11 |
| Troll, the port manager | `docs/plans/2026-11-29-troll-plan.md` | Design and task list for versions 0.1.0 (Linux), 0.2.0 (macOS) and 0.3.0 (Windows) | **approved 2026-11-29, running** (phases 1–2 done and reviewed: tasks 1.1–2.4, batch A ruled 2026-11-30; phase 3 done: tasks 3.1–3.4; phase 4 running: tasks 4.1–4.2 done; batch B ruled 2026-11-30 after seven fix rounds; task 4.3 done 2026-11-30 (gate G1); revision 2026-12-01 adds phase 4W, the web console with app groups (tasks 4.6–4.13, gate G3): **approved by the maintainer 2026-12-01, running**; tasks 4.6 (deep-reviewed), 4.7, 4.8, 4.9, 4.10 (deep-reviewed), 4.11 (design; gate G3 approved 2026-12-04) 4.12 (deep-reviewed) and 4.13 (docs and skills) done 2026-12-04; batch D ruled 2026-12-04 (0.0.53); the ad-hoc batch E of maintainer-requested console fixes ruled 2026-12-05 (0.0.59); task 5.1 done 2026-12-05 (0.0.60); batch F **ruled 2026-12-05 (0.0.77)** after fix rounds spanning 0.0.61–0.0.76 and twelve focused reviews, the maintainer having ruled on 2026-12-05 that it rules on source contradictions with instruction-shape findings recorded in `BACKLOG.md`, and having decided the same day that troll's docs cite the systemd, git and path-resolution manuals rather than restate them (0.0.71, and now a line in the project's `CLAUDE.md`), the ninth review having then ruled **No** on seven blocking findings that 0.0.72 fixes and the tenth **No** on eight more that 0.0.73 fixes; the maintainer having then chosen a **subtractive** round over another restating one, which 0.0.74 is: the class of sentence five rounds had found wrong — enumerating what a command leaves untouched — is removed rather than reworded, and the method is a line in the project's `CLAUDE.md`; the eleventh review then ruled **No** on nine findings — three of them facts the subtraction had removed and operators needed — all fixed at 0.0.75, and it reported the subtractive diff as cleaner than the five restating rounds; the twelfth review then ruled **No** on nine findings, of which four were introduced by 0.0.75 — all fixed at 0.0.76 — and five predate batch F, two of them errors in this plan itself, recorded for gate G2; release gate 5.2 / G2 ran 2026-12-05 and returned **No** on six blocking findings, two in source, recorded at `docs/reviews/2026-12-05-gate-G2-release-review.md`; the gate also rules that this plan needs revising in D4, D6, D8, D12, D14, D15, D17 and its threat sketch; finding 1 (the registry home) fixed at 0.0.80 under ADR 0019, finding 2 (MCP positional arrays) at 0.0.81, findings 5 (confirmed items) and 6 (published claims) at 0.0.82; the plan revised at 0.0.83 (D6 unchanged); finding 3 (importer live-in-range report) at 0.0.84; screenshot recapture at 0.0.85; batch R1 blocking findings present on `main` (release binding, palette guard) at 0.0.86; plan rows 1.3, 3.2, the rmcp note and the `If-Match` inventory revised at 0.0.87; the release-binding review follow-ups at 0.0.88; finding 4 (the 1,000-entry timing check) at 0.0.89, plan row 4.1 recording it at 0.0.90; gate G2 second run 2026-12-05 at `gate/0.0.90`: **No** on three documentation findings (the README token sentence, a changelog passage and handoffs carrying host detail), all four earlier source findings closed; fixes and the D14 planner patch at 0.0.91; the dependency audit clean at 0.0.92 after two yanked transitive crates moved to patch releases; a focused re-check of 0.0.91 answered No on two handoff sentences, removed at 0.0.93; the disputed part of finding 5 settled by the maintainer on 2026-12-06 (the model line stays); **`v0.1.0` released 2026-12-06**, with letters 4.4–4.5 still with their recipients) | written 2026-11-29 · approved 2026-11-29 · updated 2026-12-06 |
