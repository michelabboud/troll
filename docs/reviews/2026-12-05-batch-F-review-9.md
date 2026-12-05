# Batch F — ninth focused review (rounds 0.0.70 and 0.0.71)

**Date:** 2026-12-05 · **Kind:** deep, focused · **Ruling: No.**

| Seat | Model | Effort | Route | Receipt |
|---|---|---|---|---|
| Deep (Strong tier) | Ari `gpt-6.2-sol` | xhigh | hexe, profile `ari-sol-deep` | success · 4,049,208 in (3,874,304 cached) / 15,546 out · 433 s |

Single reviewer, by the maintainer's standing word: every troll lane, development
and review, runs on the Ari hand through hexe; Claude orchestrates and validates.
The coordinator checked every finding against source before acting on it.

**Target:** `b938c61` (0.0.71) · **Base:** `67aa886`, the tip the eighth review
read. The brief asked the question the maintainer's ruling set — does anything
contradict source? — and carried forward every correction rounds four through
eight established, so a fix round could not silently revert one.

## Coordinator validation — all seven blocking findings CONFIRMED

1. **CONFIRMED — the symlink case of unit replacement was wrong in both
   halves.** `Unit::change()` reads `symlink_metadata` for the entry but
   `metadata` and `fs::read` for the comparison
   (`crates/troll/src/setup/mod.rs:136-149`), so a symlink whose target
   matches the current template returns `Unchanged` at `:151` — and the
   `force` branch at `:163` is never reached, so `--force` cannot replace it.
   The upgrade check at `:154` tests `entry.is_file()`, so a symlink never
   upgrades even when its target matches a known rendering. The runbook had
   said a symlink to a rendering is refused with `UnitExists` unless forced.
   Fixed in the runbook and both guides, stated in decision order.

2. **CONFIRMED — the startup guarantee confused binding with publication.**
   `crates/troll/src/serve/mod.rs` binds at `:103`, writes the token at
   `:110-112`, opens the log writer at `:113`, starts the logger at `:115`,
   and writes the status at `:117`. A failure at `:113` or `:115` leaves the
   new token beside the previous status. Fixed, with the diagnostic
   consequence stated.

3. **CONFIRMED — `PluginExists` is conditional on `--force`.** The preflight
   condition is `exists && !unchanged && !force`
   (`crates/troll/src/setup/plugins.rs:87`), inside the loop that checks all
   five destinations before any write. Both guides stated the refusal without
   the condition; `AGENTS.md` promised the other packages stay in place
   without the resolved-path qualification. Fixed, and the duplicated
   skip/hard-link/rename sentence in the JSON guide collapsed into one
   statement rather than two that could drift apart.

4. **CONFIRMED — a status listing is not an inventory.**
   `git status --short --ignored --untracked-files=all` reports what differs
   plus untracked and ignored entries; a clean tracked file appears in none of
   it. The console handoff asked a reader to list tracked files with it. The
   backlog had already recorded the limitation, which makes this a repeat.
   Fixed with a two-step inventory.

5. **CONFIRMED — two changelog overclaims.** The 0.0.71 entry said both
   systemd property lists gained the same five properties; the stop list
   gained a different five. The 0.0.70 entry claimed corrections to the 0.0.67
   and 0.0.68 entries that its own diff never made. Both corrected, and the
   two older entries corrected for the residual "fourth question" wording and
   0.0.68's claim that 0.0.69 closed the seventh review's findings.

6. **CONFIRMED — the state records disagreed.** `PLAN.md` ended the fix range
   at 0.0.71 while `HANDOFF.md` and `PROGRESS.md` ended it at 0.0.70 and
   described 0.0.71 separately; all three called nine backlog rows
   instruction-shape where eight are and one is a source follow-up. Separately,
   ADR 0017 has the redesign starting from a tip containing the released
   candidate, while `redesign/r1` was cut at `307bcfa`, before it. All
   reconciled; the ADR discrepancy is stated in the handoff and recorded for
   the maintainer, because rule 4.2 forbids editing a decided ADR.

7. **CONFIRMED — and the most serious.** Local review-lane bindings were still
   in tracked public files: the console redesign plan named three hexe profiles,
   one with its effort, and the console handoff carried a private routing order
   and named reviewer models outside `docs/reviews/`. The project's own
   `CLAUDE.md` forbids machine-specific detail in tracked files. The eighth
   review found this class in `HANDOFF.md` and the coordinator removed one
   instance while leaving two files untouched, then recorded a backlog row
   whose own description of them was false. Fixed by stating tiers and seats;
   the bindings are in the maintainer's ignored notes.

**Minor, accepted in part.** The review notes that some third-party mechanics
survive the citation rewrite — effective systemd dependencies, what worktree
removal takes, parent-symlink redirection, port-zero assignment. These are kept
deliberately where the mechanic *is* the reason for an operator instruction,
which is what makes the instruction followable; the manual is cited beside each.
The one item in that list that was a first-party error, `InvalidExecutablePath`
attributed to systemd rather than to troll's own renderer
(`crates/troll/src/setup/mod.rs:171-180`), was promoted to the fixed set.

**Informational, verified by the reviewer against source:** the wizard's nine
prompt sites with five conditional and the summary last; `registry.lock`
creation on a registry read; both `Environment=` assignments in a current unit;
label-only zone toggles on both surfaces; the tag rules for removal, MCP edit
and HTTP `PATCH`; the two bundled skills resolving to the same blob; both
plugin READMEs embedded and byte-compared. The reviewer also states it found no
first-party guarantee lost to the citation rewrite — the question the brief
asked directly.

## Reviewer's report, verbatim

**No. Batch F cannot be ruled at `b938c61`.** The ninth review still finds direct source contradictions, inconsistent release records, and machine-specific details in tracked files.

## Blocking findings

1. **Unit replacement misstates the outcome for a matching symlink.** The runbook says a symlink to a recognized rendering returns `UnitExists` unless forced. `Unit::change()` follows a symlink to a regular file for comparison and returns `unchanged` on a current-template byte match, even with `--force`. Automatic upgrade separately requires a regular destination entry and an exact legacy match. State those cases in that order, then describe forced replacement of other differing entries by rename. Qualify the guides’ `UnitExists` statements with “without `--force`.” [RUNBOOK.md:145](https://github.com/michelabboud/troll/blob/b938c61/RUNBOOK.md#L145) · [JSON guide:138](https://github.com/michelabboud/troll/blob/b938c61/docs/guides/json-output.md#L138) · [Full guide:148](https://github.com/michelabboud/troll/blob/b938c61/docs/llm-guide-full.md#L148) · [Unit decision code:129](https://github.com/michelabboud/troll/blob/b938c61/crates/troll/src/setup/mod.rs#L129)

2. **The startup guarantee still confuses binding with publication.** The runbook promises two replacements when a new process launches and binds. Troll publishes the token first, then initializes logging and probes process identity before publishing status. A logger or identity-probe failure can leave the new token alongside the old status. Say that a successful startup publishes the files separately, in order, after binding. Also scope the registry-preservation claim to startup. The stock unit launches `serve`, whose periodic sweep can remove reclaimable leases after one full interval. The full guide should qualify `registry_home` in the status payload as optional even on a current binary, as the JSON guide already does. [RUNBOOK.md:50](https://github.com/michelabboud/troll/blob/b938c61/RUNBOOK.md#L50) · [RUNBOOK.md:170](https://github.com/michelabboud/troll/blob/b938c61/RUNBOOK.md#L170) · [Full guide:211](https://github.com/michelabboud/troll/blob/b938c61/docs/llm-guide-full.md#L211) · [Startup sequence:103](https://github.com/michelabboud/troll/blob/b938c61/crates/troll/src/serve/mod.rs#L103) · [Status publisher:117](https://github.com/michelabboud/troll/blob/b938c61/crates/troll/src/serve/status.rs#L117) · [Periodic sweep:188](https://github.com/michelabboud/troll/blob/b938c61/crates/troll/src/serve/mod.rs#L188)

3. **Plugin setup overstates both refusal and preservation.** Both guides say an existing differing file returns `PluginExists`, then describe replacing it with `--force`. The preflight condition is `exists && !unchanged && !force`. `AGENTS.md` also promises other packages stay in place without the resolved-path qualification the JSON guide requires. State the force condition and tie skip, hard-link and rename decisions to preflight. Describe `unchanged` as skipping publication at that entry. A matching leaf symlink can still read different bytes after setup replaces its target at another package destination. [JSON guide:75](https://github.com/michelabboud/troll/blob/b938c61/docs/guides/json-output.md#L75) · [JSON guide:106](https://github.com/michelabboud/troll/blob/b938c61/docs/guides/json-output.md#L106) · [Full guide:154](https://github.com/michelabboud/troll/blob/b938c61/docs/llm-guide-full.md#L154) · [AGENTS.md:27](https://github.com/michelabboud/troll/blob/b938c61/AGENTS.md#L27) · [Plugin preflight and publication:73](https://github.com/michelabboud/troll/blob/b938c61/crates/troll/src/setup/plugins.rs#L73)

4. **The worktree inventory repeats a limitation the backlog already records.** The console handoff says `git status --short --ignored --untracked-files=all` lists tracked, untracked, and ignored files. Clean tracked files are absent from that output. Keep the preservation check and use a tracked-file inventory alongside status. The branch lookup itself now uses exact keys, resolving the eighth review’s regex finding. [Console handoff:232](https://github.com/michelabboud/troll/blob/b938c61/docs/handoffs/2026-12-01-console-phase-start.md#L232) · [BACKLOG.md:83](https://github.com/michelabboud/troll/blob/b938c61/BACKLOG.md#L83) · [Exact-key lookup:257](https://github.com/michelabboud/troll/blob/b938c61/docs/handoffs/2026-12-01-console-phase-start.md#L257)

5. **The changelog credits both rounds with edits they did not make.** The 0.0.71 entry says both systemd property lists gained all five named properties. The stop list omits `WantedBy` and `RequiredBy`. The 0.0.70 entry says it corrected the 0.0.67 and 0.0.68 entries, but its diff only edited the 0.0.69 entry below the new heading. The two older entries still call Summary the fourth question, and 0.0.68 still credits 0.0.69 with closing all seven findings. Name the properties each command actually gained and correct the older entries to reflect the nine prompt sites, final confirmation, possible lock creation, and the fixes that landed in 0.0.70. [CHANGELOG.md:18](https://github.com/michelabboud/troll/blob/b938c61/CHANGELOG.md#L18) · [Stop properties:218](https://github.com/michelabboud/troll/blob/b938c61/RUNBOOK.md#L218) · [CHANGELOG.md:81](https://github.com/michelabboud/troll/blob/b938c61/CHANGELOG.md#L81) · [0.0.68 entry:151](https://github.com/michelabboud/troll/blob/b938c61/CHANGELOG.md#L151) · [0.0.67 entry:206](https://github.com/michelabboud/troll/blob/b938c61/CHANGELOG.md#L206) · [0.0.70 diff](https://github.com/michelabboud/troll/commit/7381e5021e2c0473242c802eca0bd0a71dd3936e)

6. **The state files agree on the pending review but still disagree on what has happened.** `PLAN.md` includes 0.0.71 in the fix range. `HANDOFF.md` and `PROGRESS.md` end that range at 0.0.70 and describe 0.0.71 separately, even though it addresses a held finding. They also describe nine instruction-shape rows where the backlog has eight plus one source follow-up. Separately, the plan says redesign work starts after v0.1.0, while the handoff reports two redesign task commits before that release. Record one fix range and the actual backlog count, and distinguish the early branch work from the approved release sequence. [PLAN.md:5](https://github.com/michelabboud/troll/blob/b938c61/PLAN.md#L5) · [HANDOFF.md:6](https://github.com/michelabboud/troll/blob/b938c61/HANDOFF.md#L6) · [PROGRESS.md:36](https://github.com/michelabboud/troll/blob/b938c61/PROGRESS.md#L36) · [BACKLOG.md:78](https://github.com/michelabboud/troll/blob/b938c61/BACKLOG.md#L78) · [Approved release order:9](https://github.com/michelabboud/troll/blob/b938c61/docs/adr/0017-console-redesign-release-order.md#L9)

7. **The public tree still exposes local coordination details.** The original disclosure is gone from `HANDOFF.md`. The new backlog row repeats local profile names and calls them bare names, although the redesign plan also specifies reviewer effort. The console handoff still records private routing instructions and names reviewer models outside `docs/reviews/`. A public repository reader can recover those settings directly from the tracked files. Keep generic roles in the public plan and backlog, move local bindings and routing to the ignored notes, and retain reviewer provenance in review records. [BACKLOG.md:87](https://github.com/michelabboud/troll/blob/b938c61/BACKLOG.md#L87) · [Redesign plan:64](https://github.com/michelabboud/troll/blob/b938c61/docs/plans/2026-12-04-console-redesign-plan.md#L64) · [Redesign plan:122](https://github.com/michelabboud/troll/blob/b938c61/docs/plans/2026-12-04-console-redesign-plan.md#L122) · [Console handoff:47](https://github.com/michelabboud/troll/blob/b938c61/docs/handoffs/2026-12-01-console-phase-start.md#L47) · [Console handoff:76](https://github.com/michelabboud/troll/blob/b938c61/docs/handoffs/2026-12-01-console-phase-start.md#L76) · [CLAUDE.md:22](https://github.com/michelabboud/troll/blob/b938c61/CLAUDE.md#L22)

## Minor and informational findings

- **Minor · Third-party semantics survive the citation rewrite.** The runbook still explains effective systemd dependencies and stop effects. The console handoff still describes what worktree removal takes with it. Both guides and both plugin READMEs still explain how parent symlinks redirect writes. Port-zero assignment is still stated in the README and agent guides. Keep Troll’s decisions and the operator checks, and let the relevant manuals explain those mechanics. The JSON guide’s `InvalidExecutablePath` entry should describe Troll’s renderer rejecting the path, since that check occurs before any systemd invocation. [RUNBOOK.md:96](https://github.com/michelabboud/troll/blob/b938c61/RUNBOOK.md#L96) · [RUNBOOK.md:202](https://github.com/michelabboud/troll/blob/b938c61/RUNBOOK.md#L202) · [Console handoff:237](https://github.com/michelabboud/troll/blob/b938c61/docs/handoffs/2026-12-01-console-phase-start.md#L237) · [JSON guide:97](https://github.com/michelabboud/troll/blob/b938c61/docs/guides/json-output.md#L97) · [Full guide:154](https://github.com/michelabboud/troll/blob/b938c61/docs/llm-guide-full.md#L154) · [Claude README:13](https://github.com/michelabboud/troll/blob/b938c61/integrations/claude-code/README.md#L13) · [Codex README:13](https://github.com/michelabboud/troll/blob/b938c61/integrations/codex/README.md#L13) · [README.md:46](https://github.com/michelabboud/troll/blob/b938c61/README.md#L46) · [Short guide:5](https://github.com/michelabboud/troll/blob/b938c61/docs/llm-guide.md#L5) · [JSON guide:157](https://github.com/michelabboud/troll/blob/b938c61/docs/guides/json-output.md#L157) · [Renderer:171](https://github.com/michelabboud/troll/blob/b938c61/crates/troll/src/setup/mod.rs#L171)
- **Informational · Core corrections verified.** The wizard has nine prompt sites, five conditional, with unit selection and activation before config replacement and Summary last. The registry read can create `registry.lock`. Current units carry both environment assignments. CLI and MCP toggles take only the label. CLI and MCP removal accept optional tags, MCP edit requires one, and HTTP `PATCH` requires `If-Match`. HTTP zone `DELETE` also accepts optional `If-Match`, which the JSON guide correctly illustrates. The two bundled skills resolve to the same blob, and both plugin READMEs are embedded directly and covered by the byte-comparison test. I found no separate loss of a true Troll guarantee from moving filesystem mechanics to manual citations. The review used pinned Git objects and the supplied CI result. [Wizard:114](https://github.com/michelabboud/troll/blob/b938c61/crates/troll/src/wizard/mod.rs#L114) · [Registry read:91](https://github.com/michelabboud/troll/blob/b938c61/crates/troll-core/src/store.rs#L91) · [Unit renderer:49](https://github.com/michelabboud/troll/blob/b938c61/crates/troll/src/setup/mod.rs#L49) · [CLI zones:328](https://github.com/michelabboud/troll/blob/b938c61/crates/troll/src/cli.rs#L328) · [MCP zones:273](https://github.com/michelabboud/troll/blob/b938c61/crates/troll/src/mcp.rs#L273) · [HTTP zone handlers:627](https://github.com/michelabboud/troll/blob/b938c61/crates/troll/src/serve/api.rs#L627) · [Package test:170](https://github.com/michelabboud/troll/blob/b938c61/crates/troll/src/setup/plugins.rs#L170)

**Verdict — No at `b938c61`.** Correct unit replacement, startup publication, plugin preflight, and worktree inventory. Reconcile the changelog and state records, and remove local coordination details from the public files.