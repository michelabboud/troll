# Batch F — eleventh focused review (the subtractive round, 0.0.74)

**Date:** 2026-12-05 · **Kind:** deep, focused · **Ruling: No.**

| Seat | Model | Effort | Route | Receipt |
|---|---|---|---|---|
| Deep (Strong tier) | Ari `gpt-6.2-sol` | xhigh | hexe, profile `ari-sol-deep` | success · 7,896,997 in (7,681,664 cached) / 23,672 out · 681 s |

**Instrument failure, then a clean dispatch.** The first attempt was refused
before it started — `dispatch: not_started`, exit 6: the resource guard found
19.2 GB free against its 20 GB minimum, which was also below this machine's
disk floor. That is not a review and is not counted as one. `cargo clean`
reclaimed 11.3 GiB (29,254 files) from the project's own build output, idle and
with no process holding it; free space went to 31 GB and the same brief was
dispatched against the same pinned target.

**Target:** `ed347f8` (0.0.74) · **Base:** `b125f64` (0.0.73).

## What the review says about the method

Quoted, because it is the answer to the question the round was testing:

> The subtractive diff is cleaner than the five restating rounds. It removes
> broad assurances while preserving the release contract. It also removes three
> facts operators or agents used at the point of action. I'd expect a focused
> twelfth review to find fewer new issues once the blockers below are repaired.

## Coordinator validation — nine blocking findings, all CONFIRMED

**The three over-subtractions, which are the point of this review:**

1. **CONFIRMED.** The runbook still told operators to preserve an existing
   `config.toml` or symlink but no longer said that init reads through the link
   and publishes the replacement at that entry by rename
   (`crates/troll/src/wizard/mod.rs:502`, through
   `platform::write_setup_file`), nor that a running service keeps the settings
   it loaded at launch. Both restored; the README links there.
2. **CONFIRMED.** `EditFields` is all `Option<…>` (`crates/troll/src/mcp.rs:213`),
   so an agent may send only the fields it is changing. The deleted sentence
   carried that contract for `troll_edit` and, by reference, `troll_app`.
   Restored.
3. **CONFIRMED.** `AGENTS.md`'s "setup writes only the five files" is false at
   the filesystem level: `plugins.rs:96` creates missing parents and
   `platform.rs:164` stages a temporary file beside each destination.
   "Publishes to at most five package destinations" now, with the staging and
   parent creation stated.

**The six ordinary corrections:**

4. **CONFIRMED.** Two different summaries of which registry a sweep evaluates
   (`RUNBOOK.md` recovery section, the acceptance plan's step 5), both
   superseded by the per-access rule; they point at it now. The short agent
   guide framed `ServiceIdentityUnknown` as an older-service case, when
   `serve/status.rs:130` omits `registry_home` for any version that cannot
   resolve or represent the path.
5. **CONFIRMED, and a security claim.** The plan's threat sketch said a
   non-loopback bind is refused "unless a token is configured".
   `validate_bind` (`serve/mod.rs:69`) rejects every address but
   `Ipv4Addr::LOCALHOST`, unconditionally, and runs before any token exists —
   so the sketch described an exception the code does not have. It also claimed
   the API exposes process paths; `OwnerOutput` (`output.rs:297-308`) carries
   `pid` and `name` only. Both corrected, as rule 14.8 requires of a sketch
   found wrong.
6. **CONFIRMED, and the one worth naming.** The 0.0.74 entry overstated its own
   round in exactly the way that round existed to stop. "Troll never signals or
   stops a process" is absolute and contradicts ADR 0004 — `troll with`
   forwards a stop signal it received to its own child — which the project's own
   `CLAUDE.md` states. Its "once per document" claim about the sweep contract
   was also false: two in the runbook, three in each guide. Those repetitions
   are now described rather than claimed away, on the same reasoning that keeps
   the release contract at every point of use. The 40-line figure is the
   documentation; with the entry it is one line.
7. **CONFIRMED.** The cleanup note's `find … -maxdepth 2` cannot show what sits
   deeper in a Cargo output directory. Recursive now.
8. **CONFIRMED.** The console handoff named the maintainer's local build and
   review routing, and the browser report named that lane's sandbox. Both say
   what they are without naming the setup.
9. **CONFIRMED.** The redesign plan pointed at `PLAN.md` for the rollout
   letters that `PROGRESS.md` tracks, and the index row carried a stale date.

**Recorded, not fixed:** both tracked console screenshots keep the capture
host's **Listening unclaimed** count. The correct fix is a fresh capture
against a fixture registry with synthetic listener data — the service running
and a rebuild — so it is a task, and a `BACKLOG.md` row.

**Minor, accepted in part.** The review lists surviving members of the deleted
class in the command-line and console guides, the README's plugin section and
four runbook passages. Those are the next subtraction's targets rather than
this round's: this round restored facts and corrected claims, and mixing a
second deletion pass into it would reproduce the failure mode both rounds
exist to stop.

## Reviewer's report, verbatim

**No. Batch F does not rule on source contradictions at `ed347f8`.** The subtractive diff is cleaner than the five restating rounds. It removes broad assurances while preserving the release contract. It also removes three facts operators or agents used at the point of action. I’d expect a focused twelfth review to find fewer new issues once the blockers below are repaired.

## Blocking findings

1. **Interactive init lost two facts operators need before replacing configuration.** The runbook still says to preserve an existing `config.toml` or symlink, but no longer explains that init reads through the symlink and publishes the replacement at the `config.toml` entry by rename. It also drops the fact that a running service keeps the settings it loaded at launch. The JSON init section still explains the latter, but the README’s nearby links lead to startup preflight and unit-file review. State both behaviors in the runbook’s init paragraph and link there from the README. This also gives operators a place to distinguish startup settings from registry paths resolved on each access. [RUNBOOK.md:12](https://github.com/michelabboud/troll/blob/ed347f8/RUNBOOK.md#L12) · [README.md:117](https://github.com/michelabboud/troll/blob/ed347f8/README.md#L117) · [Config read:19](https://github.com/michelabboud/troll/blob/ed347f8/crates/troll/src/wizard/config.rs#L19) · [Config publication:502](https://github.com/michelabboud/troll/blob/ed347f8/crates/troll/src/wizard/mod.rs#L502) · [Service startup:38](https://github.com/michelabboud/troll/blob/ed347f8/crates/troll/src/serve/mod.rs#L38)

2. **The full guide drops the omitted-field contract from MCP edits.** The `troll_edit` entry lists fields and clearing operations but no longer tells the agent it can send only the fields it wants to change. That also affects `troll_app` edits, which refer back to this entry. The JSON guide preserves the rule through its link to the claim `PATCH` body. Restore the one sentence about omitted fields at the MCP entry. [Full guide:251](https://github.com/michelabboud/troll/blob/ed347f8/docs/llm-guide-full.md#L251) · [Full guide:254](https://github.com/michelabboud/troll/blob/ed347f8/docs/llm-guide-full.md#L254) · [JSON guide:945](https://github.com/michelabboud/troll/blob/ed347f8/docs/guides/json-output.md#L945) · [MCP edit fields:213](https://github.com/michelabboud/troll/blob/ed347f8/crates/troll/src/mcp.rs#L213)

3. **Plugin setup conflates package destinations with filesystem writes.** `AGENTS.md` says setup writes only five files. The publisher creates a staging file beside each changed destination, and setup can create parent directories. Both guides also say earlier entries *have* been written when publication returns `PluginExists`. That failure can occur on the first publication or after skipped entries. Say that setup publishes to at most five package destinations and that a publication failure *can* follow earlier writes. In the path instructions, distinguish the resolved parent and final entry used for publication from the referent read during preflight. Both plugin READMEs retain the parent-symlink check. [AGENTS.md:27](https://github.com/michelabboud/troll/blob/ed347f8/AGENTS.md#L27) · [JSON guide:77](https://github.com/michelabboud/troll/blob/ed347f8/docs/guides/json-output.md#L77) · [Full guide:153](https://github.com/michelabboud/troll/blob/ed347f8/docs/llm-guide-full.md#L153) · [Plugin setup:73](https://github.com/michelabboud/troll/blob/ed347f8/crates/troll/src/setup/plugins.rs#L73) · [Publisher:164](https://github.com/michelabboud/troll/blob/ed347f8/crates/troll/src/platform.rs#L164)

4. **Registry identity is still described inconsistently.** The recovery runbook says the sweep evaluates “the verified registry,” and the acceptance plan says it evaluates the registry “that launch opens.” The store resolves the configured path on each access, as the runbook already explains. Replace both summaries with a reference to that rule. The short agent guide also presents `ServiceIdentityUnknown` as an older-service case. A current service can omit `registry_home` when resolution or UTF-8 representation fails. Apply the same recovery instruction to any verified service with the field absent. [RUNBOOK.md:421](https://github.com/michelabboud/troll/blob/ed347f8/RUNBOOK.md#L421) · [Plan:319](https://github.com/michelabboud/troll/blob/ed347f8/docs/plans/2026-11-29-troll-plan.md#L319) · [Path resolution rule](https://github.com/michelabboud/troll/blob/ed347f8/RUNBOOK.md#L297) · [Short guide:66](https://github.com/michelabboud/troll/blob/ed347f8/docs/llm-guide.md#L66) · [Status publisher:130](https://github.com/michelabboud/troll/blob/ed347f8/crates/troll/src/serve/status.rs#L130)

5. **The superseding cleanup inventory still misses files.** The console handoff correctly rejects `git status` as an inventory, then offers `find … -maxdepth 2` as evidence that the entire Cargo output directory contains only regenerable files. Deeper contents are absent from that listing. Require a recursive inventory of the resolved directory before the cleanup step. [Console handoff:188](https://github.com/michelabboud/troll/blob/ed347f8/docs/handoffs/2026-12-01-console-phase-start.md#L188)

6. **Tracked material still exposes host and local coordination details.** Both console screenshots crop the real listener rows but retain the capture host’s **Listening unclaimed** count. The capture commit confirms the distinction between the demo registry and real listeners. Replace both images with captures using synthetic listener data as well as synthetic claims. The console handoff also names the maintainer’s local build and review routing, and the browser report describes that lane’s sandbox capabilities. Keep generic roles and the fact that the browser check ran on the host. [README.md:211](https://github.com/michelabboud/troll/blob/ed347f8/README.md#L211) · [Dark capture](https://github.com/michelabboud/troll/blob/ed347f8/docs/assets/console/console-dark.png) · [Capture commit](https://github.com/michelabboud/troll/commit/9cf7316) · [Console handoff:23](https://github.com/michelabboud/troll/blob/ed347f8/docs/handoffs/2026-12-01-console-phase-start.md#L23) · [Browser report:9](https://github.com/michelabboud/troll/blob/ed347f8/docs/reports/2026-11-30-task-3.2-browser-check.md#L9)

7. **The main plan describes an unsupported bind exception.** Its threat sketch says a configured token can permit a non-loopback bind. `validate_bind` accepts only IPv4 loopback, and it runs before token generation. The same sketch says the API exposes process paths. Listener replies expose owner names and process IDs. Correct both claims in the threat sketch. [Plan:25](https://github.com/michelabboud/troll/blob/ed347f8/docs/plans/2026-11-29-troll-plan.md#L25) · [Plan:30](https://github.com/michelabboud/troll/blob/ed347f8/docs/plans/2026-11-29-troll-plan.md#L30) · [Bind validation:69](https://github.com/michelabboud/troll/blob/ed347f8/crates/troll/src/serve/mod.rs#L69) · [Owner output:297](https://github.com/michelabboud/troll/blob/ed347f8/crates/troll/src/output.rs#L297)

8. **The new changelog overstates what survived and what was removed.** Its universal no-signal claim contradicts `troll with` forwarding a received stop signal to its own child. State the release contract directly. The entry also claims one sweep-scope statement per document, but the runbook still has four automatic-sweep scope statements and the JSON and full guides each have three. Replace the repeated summaries with links to one statement per document, or describe the actual reduction. The 40-line reduction applies when the new changelog entry is excluded. [CHANGELOG.md:8](https://github.com/michelabboud/troll/blob/ed347f8/CHANGELOG.md#L8) · [CHANGELOG.md:22](https://github.com/michelabboud/troll/blob/ed347f8/CHANGELOG.md#L22) · [Signal boundary decision:23](https://github.com/michelabboud/troll/blob/ed347f8/docs/adr/0004-one-signal-exception-for-troll-with.md#L23) · [Runbook example:338](https://github.com/michelabboud/troll/blob/ed347f8/RUNBOOK.md#L338) · [JSON guide example:199](https://github.com/michelabboud/troll/blob/ed347f8/docs/guides/json-output.md#L199) · [Full guide example:151](https://github.com/michelabboud/troll/blob/ed347f8/docs/llm-guide-full.md#L151)

9. **Two status references still disagree with the plan index.** The redesign plan says `PLAN.md` lists the letters as next. The index records that they are with their recipients and names review eleven as next. The index also retains a December 4 update date on the row changed in this December 5 commit. Point the redesign plan to the live status record and correct the date. [Redesign plan:43](https://github.com/michelabboud/troll/blob/ed347f8/docs/plans/2026-12-04-console-redesign-plan.md#L43) · [PLAN.md:6](https://github.com/michelabboud/troll/blob/ed347f8/PLAN.md#L6) · [PROGRESS.md:22](https://github.com/michelabboud/troll/blob/ed347f8/PROGRESS.md#L22)

## Minor findings

- **The deleted sentence class survives in several operational passages.** The README’s plugin setup still promises registry and service preservation. The command-line and console guides still enumerate what `with` leaves alone. The runbook has similar catalogues for reload, range changes, stop, restore and teardown. The handoff repeats one for Cargo cleanup. Delete the catalogues where the adjacent action already defines the scope, and keep the explicit release guarantee. [README.md:318](https://github.com/michelabboud/troll/blob/ed347f8/README.md#L318) · [Command-line guide:80](https://github.com/michelabboud/troll/blob/ed347f8/docs/guides/command-line.md#L80) · [Console guide:174](https://github.com/michelabboud/troll/blob/ed347f8/docs/guides/console.md#L174) · [RUNBOOK.md:353](https://github.com/michelabboud/troll/blob/ed347f8/RUNBOOK.md#L353) · [RUNBOOK.md:381](https://github.com/michelabboud/troll/blob/ed347f8/RUNBOOK.md#L381) · [RUNBOOK.md:416](https://github.com/michelabboud/troll/blob/ed347f8/RUNBOOK.md#L416) · [RUNBOOK.md:458](https://github.com/michelabboud/troll/blob/ed347f8/RUNBOOK.md#L458) · [Console handoff:203](https://github.com/michelabboud/troll/blob/ed347f8/docs/handoffs/2026-12-01-console-phase-start.md#L203)
- **The guides still carry the same surplus assurances around init, zone transitions and release retries.** Keep the narrow facts about existing zone conflicts, lease-only release and processes continuing after release. Delete the extra claims about unrelated allocations and extend the retry sentence about processes only as far as release. [JSON guide:50](https://github.com/michelabboud/troll/blob/ed347f8/docs/guides/json-output.md#L50) · [JSON guide:796](https://github.com/michelabboud/troll/blob/ed347f8/docs/guides/json-output.md#L796) · [JSON guide:1000](https://github.com/michelabboud/troll/blob/ed347f8/docs/guides/json-output.md#L1000) · [Full guide:102](https://github.com/michelabboud/troll/blob/ed347f8/docs/llm-guide-full.md#L102) · [Full guide:137](https://github.com/michelabboud/troll/blob/ed347f8/docs/llm-guide-full.md#L137) · [Full guide:268](https://github.com/michelabboud/troll/blob/ed347f8/docs/llm-guide-full.md#L268)

The explicitly kept release, dry-run, legacy-import, lease-only and sweep contracts survive. The four unit branches, nine wizard prompt sites, separate startup writes, in-memory token check and zone tag rules also held on source inspection. The two bundled skills have the same Git blob, and the embedded-package test compares each embedded copy with its tracked source. I reviewed pinned Git objects and used the reported gate and link-check results. I did not rerun either. [Embedded-package test](https://github.com/michelabboud/troll/blob/ed347f8/crates/troll/src/setup/plugins.rs#L170)

**Shortest path to yes:** restore the three operational facts in findings 1–2, then correct the plugin, registry, inventory, disclosure, plan and release-record findings. The remaining survivor sentences are minor.