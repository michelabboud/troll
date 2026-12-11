# Console redesign milestone — the high deep review

**Date:** 2026-12-11 · **Kind:** high deep, milestone (console redesign plan) · **Verdict: Does not hold.**
The redesign milestone does not pass at `048373c` (tag `gate/0.4.0`, version 0.4.0).

| Seat | Model | Effort | Route | Receipt |
|---|---|---|---|---|
| A, Top tier | Ari `gpt-6.2-astra` | xhigh | hexe, profile `ari-astra` | success · 11,519,906 in (10,892,032 cached) / 39,522 out · 2,026 s |
| B, Top tier | Claude Opus 5.5 | xhigh | separate headless session | success · 90 turns · 968 s |

**Astra via hexe, Opus 5.5 validating, by Michel's word 2026-10-09.** The plan
asks for independent Top-tier high deep reviews at the milestone, so this one
ran as a dual-blind pair: Astra through hexe, and a fresh Opus 5.5 session in
the Claude Top-tier seat (Fable's seats go to Opus 5.5 by the same word). The
two seats had one identical brief and no sight of each other. The coordinator
validated every finding below against source before it reached the
maintainer.

Seat B ran three read-only helper copies of its own session to share the
reading. A copy of a session is not an independent reviewer. Seat B says so in
its review and states that it re-checked every helper finding against source.
The pair is still blind with respect to each other.

**Both seats returned Does not hold.**

## Target and evidence

- **Candidate:** `048373c` on `main`, frozen as `gate/0.4.0`. The redesign
  merged into `main` at 0.1.1 (`2367e81`). Since then 0.2.0 to 0.4.0 were
  released on `main` outside the reviewed line: 21 commits, 157 files, about
  15,100 lines added, about 1,265 of them in the console
  (`crates/troll/web/`, `crates/troll/src/serve/`). No review had read them.
- **`CARGO_NET_OFFLINE=true just ci`:** 30 suites, 618 passed, 0 failed, exit 0.
- **Browser suite** (`tests/browser/`, against the freshly built binary):
  109 tests, **31 failed**, exit 1. At the 0.1.1 merge it passed 109 of 109.
  `just ci` does not run this suite. The host load was about 34 on 28 cores
  during the run. Both seats traced every failure to source, and none of them
  depends on load.

## What holds

Both seats agree, and the coordinator checked the write paths:

- Every write the page sends targets the reviewed entry with the reviewed tag.
  UDP rows pass `proto=udp` on every per-port write.
- The security floor at mvp: loopback bind, exact `Host` allowlist, same-origin
  `Origin` and the token on every change, an unchanged content security policy,
  and text-only rendering. The new History and snapshot routes sit behind the
  same guard.
- No console path stops or signals a process.
- Decision 7: every release confirmation says the process keeps running.
- The listener filter keeps its three states.

## Blocking findings, validated

| # | Finding | Seats | Coordinator ruling |
|---|---|---|---|
| B1 | **Open links on targets the plan forbids.** `detectedWebLink` (`crates/troll/web/app.js:1009-1016`) gives Open to a lease, an unregistered listener, or a claim without web fields when service detection guesses "web", and feeds Info and "Open N web UIs". The link is always `http://`, even on ports labelled HTTPS. Plan decision 4, the general plan's D16 and ADR 0012 forbid it; no record supersedes them. The negative browser tests pass only because no fixture carries `service_info`. | A5, B1 | **Confirmed**, read at `app.js:1009-1016` and plan decision 4. Blocking: a required plan-conformance item. |
| B2 | **Page-wide horizontal scroll at 360 px and 200% zoom**, both screens, both layouts. The service badge is `white-space: nowrap` (`style.css:553-561`) and carries the claim's whole service description; the screen navigation gained a third link in a row that cannot wrap (`index.html:51-55`). Fails the "Density and access" row and undoes the ruled R2d B1. | A6, B2 | **Confirmed** in source; the browser suite measures 320–600 px of overflow in all 16 subtests. Blocking. |
| B3 | **Sweep identity ignores the protocol.** The page sends `{port, bind, leased_at}`, the handler denies extra fields, and the core removes the first reclaimable lease matching that triple (`crates/troll-core/src/sweep.rs:97-105`). A TCP and a UDP lease on one port, bind and creation instant cannot be told apart, so a confirmed sweep can remove a lease the operator did not review. The UDP plan requires sweep keyed by `(port, protocol, bind)` (`docs/plans/2026-12-06-udp-and-v04-plan.md:11`). | A1 (blocking), B13 (hardening) | **Confirmed** at `sweep.rs:105`. Ruled **blocking**: it is a destructive write outside its reviewed scope, and it breaks an explicit line of the approved UDP plan. The trigger needs equal creation instants, which one stack take covering both protocols on one port can produce. |
| B4 | **A removal commits before its recovery record is written.** `Store::update_and_record_history` (`crates/troll-core/src/store.rs:180-209`) publishes the registry, then reads, parses and replaces the history file. An unreadable or newer-schema history file, or an I/O failure there, returns an error to the caller after the removal has committed, with no History item to restore from. README and CHANGELOG call the operation atomic. | A2 | **Confirmed** at `store.rs:196-206`: the history read happens after `self.write`. Ruled **blocking**: it is a data-path defect (rule 7.4) on the core store, and a published atomicity claim the code does not keep. The restore direction (`update_with_history`, `store.rs:211-233`) reads history first; a failure between its two writes leaves the history item in place, and a second restore is refused as taken, so it loses nothing. |
| B5 | **Restore gives a fresh lease on a port something already listens on.** `apply_restore` (`crates/troll-core/src/history.rs:285-322`) checks registry holdings and enabled zones only, never the listener probe, and issues a new lease time and expiry. A normal take skips listening ports. The dialog says "Troll checks that every port is free" (`actions.js:1270`). | A12, B11 (copy only) | **Confirmed** at `history.rs:285-322`. Ruled **blocking**: the restored lease breaks the allocation invariant that a lease is never issued on a port in use, under copy that promises the opposite. |

## Seat findings ruled non-blocking

| Finding | Seats | Ruling |
|---|---|---|
| Stale browser assertions abort hidden checks: the palette suite stops before every dialog contrast check in all eight configurations; exact-class and button-count assertions stop three Views tests early. No browser coverage for History, Restore, Info, the protocol filter, UDP rows, detected links, Copy .env or Open all. | A11 (blocking), B3 | Confirmed. **Must be fixed in the same round as B1–B5**, because the next milestone run needs the full rendered palette inventory; a test defect alone does not block the product. |
| Lease drift button lost its noun ("Expiring within 2 h"); two Claim buttons share a name for a TCP and a UDP socket on one port and bind; UDP release scope sentence prints the port without `/udp`. | A9 (blocking), B5, B8 | Confirmed. Fix with the round. |
| New copies of registry and scan text lack directional isolation (service badge, container image, Info). | A8 (blocking), B7 | Confirmed. No attack story at mvp (display order only, by an author who already writes the registry). Fix with the round: the acceptance row asks for isolation. |
| Cube wordmark replaced by a flat SVG; summary controls sit below their values; design-system cards (Masthead, ActionsMenu, Button, Field) no longer match the page. | A10 (blocking), B6, B17 | Confirmed. **Maintainer's decision:** restore the approved design, or record the revised visual decision in the plan and the design system. |
| Lease card turns warning-coloured for the whole two-hour window; the meter is still correct. | A, B4 | Confirmed. Fix with the round. |
| Stack renew sends no member-set tag, and Restore can now add a member between review and renew. | A3 (blocking) | Mechanism confirmed (`api.rs:600-617`, `lease.rs:405-425`). Ruled **non-blocking**: renew only extends expiry, and the R3a ruling already separated renew from the protected stack release. Backlog. |
| An old edit can apply to an identically re-created claim, because equal contents give equal tags. | A4 (blocking) | Pre-existing and deliberate (ADR 0010). Ruled **non-blocking, pre-existing**. Backlog. |
| On macOS and Windows a failed socket scan for one family or protocol can become a fresh Silent row, and on Windows a reclaimable live lease. | A7 (blocking) | **Plausible, not validated here.** It is platform probe code outside the console, released at 0.3.0 without review. Routed to a deep review of the 0.2–0.4 platform work. |
| History screen swallows read failures, miscounts matches, and keeps dead filters. | A14, B9 | Confirmed. Fix with the round. |
| "Open N web UIs" always reports 0 opened (`noopener` makes `window.open` return `null`). | A22, B10 | Confirmed. Fix with the round. |
| Search matches the protocol word and fields the entry never shows. | B12 | Confirmed. Backlog. |
| Container lookup has no timeout and runs on every console read; Claim prefill can name the wrong container. | A15, A19, B14 | Plausible. Backlog, with the platform review. |
| Token-free `GET /api/v1/ports` now returns executables, working directories and project file names. | B15 | Confirmed. Security backlog (mvp: other local users out of scope). |
| Info turns missing observations into process facts; snapshot endpoint ignores its filters; Restore body unchecked and its field name differs from the guide; retried allocation can commit twice (pre-existing); legacy multi-bind rows offered actions the API refuses. | A13, A16–A18 | Plausible to confirmed. Backlog. |
| Published claims contradicted: `docs/guides/console.md`, `README.md:217`, `ARCHITECTURE.md:141-156,168-169`, `docs/guides/json-output.md`, `CHANGELOG.md:294`. | A20, B16 | Confirmed (coordinator re-read the README and ARCHITECTURE passages). Fix with the round. |
| The post-0.1.1 console features (History and Restore, Info, Copy .env, Open all, badges, state accents, version pill, new mark) have no plan row or decision record. | B19, A (scope) | Confirmed. Detected links need an ADR if they are kept (B1). |
| `docs/reviews/2026-12-09-paperclip-rs-field-feedback.md` names a local checkout path and quotes records from a real run. | A21 | Confirmed: the public-repository rule. Replace with synthetic examples. |

## What the next milestone run needs

1. B1–B5 fixed, with tests: Open only from a valid permanent web field
   (or an ADR superseding ADR 0012); no page-wide overflow at 360 px and 200%
   zoom; protocol in the sweep identity end to end; the history file read and
   checked before the registry is published; Restore refusing a listening port
   and saying what it checks.
2. The browser suite green, with the stale assertions fixed and browser
   coverage for the post-0.1.1 controls, including a same-port TCP/UDP pair and
   fixtures that carry `service_info`.
3. The full eight-configuration palette measurements at the new candidate.
4. The maintainer's decision on the wordmark, then the design system and docs
   reconciled to the chosen binary.
5. A new frozen candidate and a fresh dual-blind milestone review.

Separately, the 0.2–0.4 platform work (macOS and Windows probes, UDP,
container attribution, `troll sync`) has had no review; finding A7 is the
first evidence from it.

The seats' full reviews are kept outside the repository with the review
folders.
