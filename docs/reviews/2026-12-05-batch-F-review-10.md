# Batch F — tenth focused review (round 0.0.72)

**Date:** 2026-12-05 · **Kind:** deep, focused · **Ruling: No.**

| Seat | Model | Effort | Route | Receipt |
|---|---|---|---|---|
| Deep (Strong tier) | Ari `gpt-6.2-sol` | xhigh | hexe, profile `ari-sol-deep` | success · 3,201,221 in (3,006,336 cached) / 16,671 out · 449 s |

Single reviewer, by the maintainer's standing word: every troll lane runs on the
Ari hand through hexe; Claude orchestrates and validates. Every finding was
checked against source before it was acted on.

**Target:** `419d03b` (0.0.72) · **Base:** `b938c61` (0.0.71). `82bd766`
between them carries only the ninth review's record.

## Coordinator validation

**Eight blocking findings. Seven confirmed outright, one confirmed in part.**

1. **CONFIRMED in part — local detail still public.** The serious half:
   `docs/design/console-design-system/README.md` carried two artifact
   addresses while describing them as *private to the maintainer*, in a public
   repository. Moved to the ignored notes. Also confirmed: the console
   handoff's start line named the maintainer's local orchestrator, and
   `HANDOFF.md` and `CHANGELOG.md` named that tool. Fixed.
   **Declined, with the reason recorded in the 0.0.73 changelog entry:** the
   task 3.2 browser report naming the model that produced it, and the console
   handoff naming a lane's worktree path and lock owner. A model that produced
   an evidence record is provenance of the same kind a review record carries,
   and the lane path follows rule 13.7's published convention. Neither is a
   machine-specific detail; the review grouped items of very different weight.

2. **CONFIRMED — the unit decision contradicted itself.** The runbook said a
   symlink "behaves differently from a file at every step" one paragraph after
   stating that branch 2 keeps a matching symlink and a matching file alike.
   The JSON guide called the three statuses ordered while `written` covers both
   the create branch and the forced replacement
   (`crates/troll/src/setup/mod.rs:101-118`: `Unchanged` → `unchanged`,
   `Upgrade` → `updated`, `Create` and `Replace` → `written`). Both guides also
   promised replacement under `--force` without allowing for a failed write.
   Restated as four ordered branches, with the status reported only on success.

3. **CONFIRMED, and the most consequential.** The runbook claimed a token the
   previous instance handed out "stops working the moment the token file is
   replaced". The router validates against the token it was constructed with
   (`crates/troll/src/serve/api.rs:168`, `self.token.matches(...)`, built in
   `api::router(..., token, ...)` at `serve/mod.rs:120`), so rewriting the file
   does not affect a running service. An operator could believe they had
   revoked access. Also confirmed: the timestamp diagnostic this coordinator
   invented last round — "a token newer than `serve.status` means a failed
   launch" — is unsound, because a healthy startup passes through the same
   window and a failed first launch can leave a token with no status at all.
   The diagnostic is removed rather than replaced; the identity check already
   answers the question properly. The JSON guide's "atomically replaces both"
   is corrected to two separate atomic writes.

4. **CONFIRMED — sweeps resolve the path again.** `Store::load()` resolves
   `self.home` on each call (`crates/troll-core/src/store.rs:94-96`), so "every
   sweep uses the registry the launch opened" is wrong: a parent symlink
   repointed under a running service sends a later sweep elsewhere. The
   interval and first-tick facts stand; the path-stability requirement is now
   stated and the preservation assurance scoped to startup.

5. **CONFIRMED — the `registry_home` condition was wrong.**
   `canonical_registry_home` appends missing components to a canonical ancestor
   and makes no directory-type check (`serve/status.rs:83-96`), and the
   publisher filters on `path.to_str().is_some()` (`:130-132`), so a path that
   resolves but is not UTF-8 is also omitted. The JSON guide's existing wording
   — present when troll can resolve *and represent* the path — is now used in
   the full guide too.

6. **CONFIRMED — `--force` suppresses one refusal only.** The preflight's reads
   and metadata checks can fail with `SetupIo`, and
   `platform::write_setup_file` can return `AlreadyExists` for a path that
   appeared after the check, surfaced as `PluginExists`
   (`setup/plugins.rs:104-107`) after earlier entries were written. The
   no-partial-update guarantee is now scoped to a preflight conflict, and the
   duplicated parent-symlink explanation in the JSON guide collapsed into one.

7. **CONFIRMED — the same false inventory claim survived in a second place.**
   The worktree section was corrected last round; the Cargo cleanup note still
   said a `git status` run lists what is inside the target directory. It misses
   clean tracked files and says nothing about a directory outside the checkout.
   It inventories the directory directly now.

8. **CONFIRMED — stale bookkeeping.** `HANDOFF.md` still said version 0.0.71
   and still named the ninth review as the next step after recording its
   result. The revised 0.0.68 entry credited 0.0.70 with closing findings that
   round had explicitly held. Three further 0.0.72 entries overstated what that
   round established and are corrected in place.

**Minor, partly accepted.** The review again notes surviving third-party
mechanics and duplicated explanations. The JSON guide's double account of
parent redirection is collapsed; the operator-facing mechanics that are the
*reason* for a check are kept beside their citations, because an instruction
whose reason is only in a manual is an instruction people skip.

**Informational, verified by the reviewer against source:** the nine wizard
prompt sites with five conditional and the summary last; pre-summary lock
creation; both unit `Environment=` assignments; the zone label and tag rules;
renderer ownership of `InvalidExecutablePath`; both skills resolving to one
blob; both plugin READMEs embedded and byte-compared; and the two redesign task
commits sitting outside the target's ancestry on their recorded early base.

## The pattern, stated plainly

Rounds six through ten each ruled No on the round before, and from the seventh
on the findings were overwhelmingly in sentences the previous round had written.
Rounds nine and ten moved from third-party semantics to troll's own behaviour,
which means the reviews are now finding real errors about this codebase in
documentation this coordinator wrote. Two of this round's findings are claims
invented while fixing other claims. The next decision — another round, or batch
F presented for a ruling as it stands — is the maintainer's, and it is recorded
in `HANDOFF.md` as the next step.

## Reviewer's report, verbatim

**No. Batch F cannot be ruled at `419d03b`.** The pattern has continued. The round corrected several underlying rules, then introduced new contradictions in the sentences describing them.

## Blocking findings

1. **Local coordination details remain public.** The console handoff still gives the local launcher, routing assignment, worktree layout and owner label. The root handoff and changelog still name the local tooling, and the browser report names the coordinator model and lane environment. The design-system README also publishes two addresses it explicitly identifies as private. These conflict with `CLAUDE.md:22` and the disclosure row marked done in `BACKLOG.md:87`. Move the local details and private addresses to ignored notes, keep roles and project state in the public documents, and correct the closure record. [Console handoff:7](https://github.com/michelabboud/troll/blob/419d03b/docs/handoffs/2026-12-01-console-phase-start.md#L7) · [Console handoff:125](https://github.com/michelabboud/troll/blob/419d03b/docs/handoffs/2026-12-01-console-phase-start.md#L125) · [Root handoff:8](https://github.com/michelabboud/troll/blob/419d03b/HANDOFF.md#L8) · [Changelog:8](https://github.com/michelabboud/troll/blob/419d03b/CHANGELOG.md#L8) · [Browser report:4](https://github.com/michelabboud/troll/blob/419d03b/docs/reports/2026-11-30-task-3.2-browser-check.md#L4) · [Design-system README:7](https://github.com/michelabboud/troll/blob/419d03b/docs/design/console-design-system/README.md#L7) · [Project rule:22](https://github.com/michelabboud/troll/blob/419d03b/CLAUDE.md#L22) · [Backlog:87](https://github.com/michelabboud/troll/blob/419d03b/BACKLOG.md#L87)

2. **The unit decision still contradicts itself.** The runbook says a symlink behaves differently at every step, immediately after correctly saying that a matching regular file and a matching symlink both return `unchanged`. The JSON guide says `written`, `unchanged`, and `updated` are decided in that order, but `written` covers both the first decision and the last. Both guides also promise replacement under `--force` without allowing for inspection or write errors. State the branches in order: missing path creates, current bytes match and skip, a regular legacy match upgrades, and another inspected entry is refused or selected for forced replacement. Report publication only on success. [Runbook:147](https://github.com/michelabboud/troll/blob/419d03b/RUNBOOK.md#L147) · [JSON guide:146](https://github.com/michelabboud/troll/blob/419d03b/docs/guides/json-output.md#L146) · [Full guide:148](https://github.com/michelabboud/troll/blob/419d03b/docs/llm-guide-full.md#L148) · [Changelog:17](https://github.com/michelabboud/troll/blob/419d03b/CHANGELOG.md#L17) · [Unit decision:129](https://github.com/michelabboud/troll/blob/419d03b/crates/troll/src/setup/mod.rs#L129) · [Publication and outcomes:101](https://github.com/michelabboud/troll/blob/419d03b/crates/troll/src/setup/mod.rs#L101)

3. **Token and status timestamps do not establish startup outcome.** The runbook and changelog say a newer token means a failed launch. A healthy startup passes through that same window, and a failed first launch can leave a token with no status file at all. Replacing the file also does not revoke a token in a running server. The router checks its own in-memory token. Describe the two separately atomic publications, in order, and use process and listener identity to diagnose readiness. Align the JSON guide’s wording that startup “atomically replaces both.” [Runbook:50](https://github.com/michelabboud/troll/blob/419d03b/RUNBOOK.md#L50) · [Runbook:189](https://github.com/michelabboud/troll/blob/419d03b/RUNBOOK.md#L189) · [Changelog:26](https://github.com/michelabboud/troll/blob/419d03b/CHANGELOG.md#L26) · [JSON guide:652](https://github.com/michelabboud/troll/blob/419d03b/docs/guides/json-output.md#L652) · [Startup sequence:103](https://github.com/michelabboud/troll/blob/419d03b/crates/troll/src/serve/mod.rs#L103) · [Token check:168](https://github.com/michelabboud/troll/blob/419d03b/crates/troll/src/serve/api.rs#L168)

4. **Recurring sweeps use the startup-configured path, which is resolved on each access.** The new sentence says every sweep uses “the registry the launch opened.” The same runbook correctly says the store reopens the configured path each time. If a parent symlink changes, a later sweep can reach a different registry. Keep the recurring interval and first-tick rule, state that the path must remain stable, and scope the stock unit’s registry-preservation assurance to startup before the first sweep. [Runbook:183](https://github.com/michelabboud/troll/blob/419d03b/RUNBOOK.md#L183) · [Runbook:207](https://github.com/michelabboud/troll/blob/419d03b/RUNBOOK.md#L207) · [Runbook:303](https://github.com/michelabboud/troll/blob/419d03b/RUNBOOK.md#L303) · [Periodic sweep:188](https://github.com/michelabboud/troll/blob/419d03b/crates/troll/src/serve/mod.rs#L188) · [Store construction:52](https://github.com/michelabboud/troll/blob/419d03b/crates/troll/src/commands/mod.rs#L52) · [Store access:94](https://github.com/michelabboud/troll/blob/419d03b/crates/troll-core/src/store.rs#L94)

5. **`registry_home` is optional, but the new explanation gives the wrong condition.** The full guide and changelog describe an inability to resolve a canonical *directory*. The helper can append missing components to a canonical ancestor, performs no directory-type check, and can resolve a path that the publisher then omits because it cannot represent it as UTF-8. Use the JSON guide’s formulation: the field is present when Troll can resolve and represent the startup path. The same unknown-identity guidance applies to a current service. [Full guide:211](https://github.com/michelabboud/troll/blob/419d03b/docs/llm-guide-full.md#L211) · [Changelog:36](https://github.com/michelabboud/troll/blob/419d03b/CHANGELOG.md#L36) · [JSON guide:657](https://github.com/michelabboud/troll/blob/419d03b/docs/guides/json-output.md#L657) · [Path resolution:83](https://github.com/michelabboud/troll/blob/419d03b/crates/troll/src/serve/status.rs#L83) · [UTF-8 filter:130](https://github.com/michelabboud/troll/blob/419d03b/crates/troll/src/serve/status.rs#L130)

6. **Plugin `--force` bypasses one refusal, not the other failure paths.** Both guides say preflight raises nothing with `--force`. Reads and metadata checks can still return `SetupIo`. A destination that appears after preflight can also return `PluginExists` during publication, after earlier files were written. And `unchanged` means setup skipped publication at that entry. A matching symlink can read different bytes afterward if its target is another destination that setup replaces. State the five possible destinations and their skip, hard-link or rename decisions once. Limit the no-partial-update guarantee to a conflict detected in preflight. [JSON guide:77](https://github.com/michelabboud/troll/blob/419d03b/docs/guides/json-output.md#L77) · [JSON guide:114](https://github.com/michelabboud/troll/blob/419d03b/docs/guides/json-output.md#L114) · [Full guide:154](https://github.com/michelabboud/troll/blob/419d03b/docs/llm-guide-full.md#L154) · [Preflight and publication:73](https://github.com/michelabboud/troll/blob/419d03b/crates/troll/src/setup/plugins.rs#L73) · [File publisher:164](https://github.com/michelabboud/troll/blob/419d03b/crates/troll/src/platform.rs#L164)

7. **The handoff still makes the same false inventory claim in its Cargo cleanup note.** The worktree-removal section now correctly uses `git ls-files` alongside `git status`. The earlier cleanup section still says `git status` lists what is inside the target directory. It misses clean tracked files, as both the new section and the backlog acknowledge, and it cannot inventory a target outside the checkout. Inventory the resolved output directory directly and use Git to classify paths inside the checkout. [Cleanup note:189](https://github.com/michelabboud/troll/blob/419d03b/docs/handoffs/2026-12-01-console-phase-start.md#L189) · [Worktree inventory:234](https://github.com/michelabboud/troll/blob/419d03b/docs/handoffs/2026-12-01-console-phase-start.md#L234) · [Backlog:83](https://github.com/michelabboud/troll/blob/419d03b/BACKLOG.md#L83)

8. **The state and release records still disagree.** `HANDOFF.md:5` says 0.0.71 and `:10` calls the ninth review next, while `VERSION` says 0.0.72 and `HANDOFF.md:6`, `PLAN.md:6`, and `PROGRESS.md:36` already record the ninth review’s result. The revised 0.0.68 entry also says 0.0.70 closed all the eighth review’s errors, while the 0.0.70 entry explicitly says it held the third-party semantics findings. Record 0.0.70’s fixes and the 0.0.71 rewrite separately, and update the stale version and next step. The narrower corrections to the 0.0.71 property lists and the 0.0.70 changelog edit history match their diffs. [Handoff:5](https://github.com/michelabboud/troll/blob/419d03b/HANDOFF.md#L5) · [Handoff:10](https://github.com/michelabboud/troll/blob/419d03b/HANDOFF.md#L10) · [Version](https://github.com/michelabboud/troll/blob/419d03b/VERSION) · [Plan:6](https://github.com/michelabboud/troll/blob/419d03b/PLAN.md#L6) · [Progress:36](https://github.com/michelabboud/troll/blob/419d03b/PROGRESS.md#L36) · [Changelog:157](https://github.com/michelabboud/troll/blob/419d03b/CHANGELOG.md#L157) · [Changelog:225](https://github.com/michelabboud/troll/blob/419d03b/CHANGELOG.md#L225)

## Minor and informational

- **Minor.** The citation rewrite still restates effective systemd relationships, Git status behavior, parent-symlink traversal and port-zero assignment. Keep the operator checks and cite the manuals for those mechanics. The runbook also repeats startup publication and sweep scope, and the JSON guide explains parent redirection twice. Give each rule one explanation and link back to it. [Project convention:16](https://github.com/michelabboud/troll/blob/419d03b/CLAUDE.md#L16) · [Runbook:98](https://github.com/michelabboud/troll/blob/419d03b/RUNBOOK.md#L98) · [JSON guide:102](https://github.com/michelabboud/troll/blob/419d03b/docs/guides/json-output.md#L102) · [README:46](https://github.com/michelabboud/troll/blob/419d03b/README.md#L46)
- **Informational.** Verified the nine wizard prompt sites, five conditional, with unit and activation before configuration replacement, Summary last, and possible pre-summary lock creation. Both unit assignments, the zone label and tag rules, and renderer ownership of `InvalidExecutablePath` hold. Both skills resolve to the same blob, and both plugin READMEs are embedded and covered by the byte-comparison test. The two redesign task commits share the recorded early base and are outside the target’s ancestry. The review used pinned Git objects and relied on the supplied test and link-check results. [Wizard:114](https://github.com/michelabboud/troll/blob/419d03b/crates/troll/src/wizard/mod.rs#L114) · [Registry read:91](https://github.com/michelabboud/troll/blob/419d03b/crates/troll-core/src/store.rs#L91) · [Zone handlers:627](https://github.com/michelabboud/troll/blob/419d03b/crates/troll/src/serve/api.rs#L627) · [Package test:170](https://github.com/michelabboud/troll/blob/419d03b/crates/troll/src/setup/plugins.rs#L170) · [ADR 0017:11](https://github.com/michelabboud/troll/blob/419d03b/docs/adr/0017-console-redesign-release-order.md#L11)

**Verdict — No at `419d03b`.** Remove the remaining disclosures, correct the unit and plugin decisions, fix the startup, status and sweep guarantees, repair the inventory claim, and reconcile the handoff and changelog.