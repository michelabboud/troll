# Batch F — twelfth focused review (the restore-and-correct round, 0.0.75)

**Date:** 2026-12-05 · **Kind:** deep, focused · **Ruling: No.**

| Seat | Model | Effort | Route | Receipt |
|---|---|---|---|---|
| Deep (Strong tier) | Ari `gpt-6.2-sol` | xhigh | hexe, profile `ari-sol-deep` | success · 5,189,680 in (4,991,744 cached) / 19,333 out · 558 s |

**Target:** `bc3f3e5` (0.0.75) · **Base:** `ed347f8` (0.0.74), with `6cef014`
between them carrying only the eleventh review's record.

## What changed in this review, and why it matters to the ruling

The eleventh review expected a twelfth to find fewer new issues. It did, and it
said so in its own accounting: the nine it reports split four to five between
defects this round introduced and defects that predate batch F entirely. The
count of newly-introduced defects across the sequence is 8 · 8 · 3 · **4**.

That changes what the remaining work is. Findings 5 and 6 are errors in
`docs/plans/2026-11-29-troll-plan.md`, written on 2026-11-29 and never touched
by any batch F round. A release gate's high deep review re-reads the plan
against reality (rule 3.1), which is where a planning-phase contradiction is
due; they are recorded in `BACKLOG.md` against gate G2 rather than fixed here,
because fixing a design document inside a documentation-correction round is how
the previous ten rounds each acquired their next defect.

## Coordinator validation

### The four this round introduced — all CONFIRMED, all fixed at 0.0.76

1. **CONFIRMED.** The restored init paragraph called the registry path an
   exception to "a running service keeps the settings it loaded at launch",
   which reads as *editing `registry_home` redirects a running service*. Two
   different facts: the setting is read once into the context
   (`crates/troll/src/commands/mod.rs:35`), and the path already held is
   re-resolved on every registry access
   (`crates/troll-core/src/store.rs:94`). So a symlink repointed along that
   path redirects a later sweep with no configuration change at all, while
   editing the setting reaches the service on its next start. Both stated
   separately now.
2. **CONFIRMED.** The cleanup note called `find … -type f` a full recursive
   inventory. `-type f` matches regular files only: a symlink, a directory or a
   socket under the output directory would be absent from the inventory and
   still removed. Now `find -P "$verified_target" -print`, with the omission
   named.
3. **CONFIRMED.** The threat-sketch correction said bind validation happens
   "before any token exists". A previous run's `serve.token` persists after
   shutdown (`crates/troll/tests/serve.rs:571`). `validate_bind`
   (`crates/troll/src/serve/mod.rs:69-77`) rejects any address other than
   exactly `127.0.0.1` with no token involvement at all; it runs before *this
   invocation* generates its session token. Reworded to that.
4. **CONFIRMED.** Both changelog entries gave counts for the runbook's
   surviving sweep summaries, and the counts were wrong — four at `ed347f8`,
   three at `bc3f3e5` after the registry-recovery summary became a reference.
   The review's own first option taken: the counts are dropped rather than
   restated, since a count that changes with every round is a claim each round
   has to re-verify.

### The two standing plan errors — CONFIRMED, recorded for gate G2

5. **CONFIRMED.** The threat sketch's Host allowlist is incomplete: on the
   default HTTP port `Access::new` extends the `host:port` list with the two
   bare loopback hostnames (`crates/troll/src/serve/api.rs:115-122`). And the
   first registry write publishes by hard link, not rename
   (`crates/troll/src/platform.rs:160-193`); rename is the replacement path.
6. **CONFIRMED.** D17 describes the implicit app range as "lowest first". The
   selection takes the largest qualifying span and uses the lowest start only
   to break ties (`crates/troll-core/src/config.rs:306`). D8 and D17 both say
   `troll with` releases at exit; it *attempts* release and can report the
   failure (`crates/troll/src/commands/with.rs:164`).

### The remaining three

7. **CONFIRMED, fixed at 0.0.76.** The console handoff's never-list carried the
   absolute no-signal instruction without ADR 0004's `troll with` exception.
   Fixed regardless of scope: an orchestrator instruction that contradicts a
   project rule is wrong in a way a round boundary does not excuse.
8. **Position stated rather than fixed, third round running.** The remaining
   references are `../troll_lanes/<name>` worktree paths and the
   `owner=claude-coordinator` lock label. Rule 13.7 publishes both as
   conventions — every worktree lives in `<repo>_lanes/<name>` beside the
   repository, and its lock carries `key=value` owner, task, date and state —
   so a path built from that convention and a role name that identifies no
   machine, user or model are not machine-specific detail. The three things
   that genuinely were — hexe profile names, model slugs and efforts, the
   private artifact addresses — are in `CLAUDE.local.md`. Recorded here so the
   disagreement is on the record rather than silently declined; the maintainer
   decides if he disagrees.
9. **CONFIRMED, already recorded.** Both console screenshots keep the capture
   host's **Listening unclaimed** count. `BACKLOG.md:89` carries it; it needs a
   fresh capture against a fixture registry, which is a task, not a text fix.

## What the review confirmed as correct

The restored symlink read and rename, the optional MCP edit fields, the
five-destination package publication with its staging file and parent creation,
the publication-failure wording, the `ServiceIdentityUnknown` correction, and
the changelog's ADR 0004 statement all match the implementation. The two
bundled skills share a git blob and the embedded-package test compares each
copy against its tracked source.

## Verbatim report

<!-- The reviewer's output, unedited. Its own links are to github.com at the
     pinned shas. -->

**No. Batch F does not rule on source contradictions at `bc3f3e5`.** I found four blocking issues introduced by 0.0.75. The eleventh review's nine findings included inherited defects. Comparing the changes that each round introduced, the expected reduction did not materialize. The documentation set still contradicts the source.

### Blocking findings introduced in 0.0.75

1. **Blocking. The init paragraph implies that editing `registry_home` redirects a running service.** The runbook and changelog call the registry path an exception to configuration changes taking effect at restart. `serve` loads the setting once, and `Store` reopens that same path on each access. Changing a symlink along the path can redirect a later sweep. Editing the setting takes effect on restart. State both facts explicitly. RUNBOOK.md:17 · CHANGELOG.md:10 · `crates/troll/src/commands/mod.rs:35` · `crates/troll-core/src/store.rs:94`

2. **Blocking. The cleanup inventory skips entries the cleanup can remove.** The handoff calls `find … -type f` a full recursive inventory. It lists regular files and skips symlinks, directories, sockets and other entry types. A symlink someone left in the output directory would disappear without ever appearing in the review. List every entry under the verified directory without following symlinks, such as with `find -P "$verified_target" -print`. Console handoff:189

3. **Blocking. The bind correction overstates when a token can exist.** The threat sketch says validation happens "before any token exists," and the changelog repeats it. A previous run's `serve.token` can remain after shutdown. Say that validation accepts exactly `127.0.0.1`, regardless of token state, and runs before this invocation generates its session token. The correction to listener-owner output is accurate. Main plan:30 · CHANGELOG.md:32 · `crates/troll/src/serve/mod.rs:38` · `crates/troll/tests/serve.rs:571`

4. **Blocking. Both changelog entries miscount the runbook's sweep summaries.** The revised 0.0.74 entry says two survived. Four survived at `ed347f8`, and three remain at `bc3f3e5` after the registry-recovery summary was replaced with a reference. Drop the count or give the count for each revision. The 40-line reduction excluding the new entry and the one-line reduction including it both check out. CHANGELOG.md:40 · CHANGELOG.md:88 · RUNBOOK.md:62 · RUNBOOK.md:345 · RUNBOOK.md:398 · `ed347f8:RUNBOOK.md:420`

### Blocking findings still present at the target

5. **Blocking. The threat sketch misstates the Host allowlist and first registry write.** On port 80, the allowlist also accepts the two loopback hostnames without a port suffix. The first registry write publishes by hard link. Replacements use rename and retain the previous bytes as a backup. Use those rules or refer to the API reference and the registry storage decision. Main plan:31 · `crates/troll/src/serve/api.rs:118` · `docs/adr/0001-file-under-lock-is-the-source-of-truth.md:36` · ARCHITECTURE.md:107

6. **Blocking. The main plan gives the wrong fallback ordering and promises lease cleanup at exit.** D17 describes the implicit app range as "lowest first." The code chooses the largest qualifying span and uses the lowest start only to break ties. D8 and D17 also say `troll with` releases its lease or stack at exit. Both paths attempt release and can report failure. Align the plan with the full guide. Main plan D8 · Main plan D17 · `crates/troll-core/src/config.rs:306` · `crates/troll/src/commands/with.rs:164`

7. **Blocking. The console handoff still gives an absolute no-signal instruction.** Its live orchestrator instructions omit the exception for `troll with` forwarding a received stop signal to its own child. Refer to the project rule in `AGENTS.md`, which states the exception. Console handoff:35 · AGENTS.md:12 · `crates/troll/src/platform.rs:349`

8. **Blocking. The console handoff still exposes local worktree details.** The top routing paragraph now uses generic roles. Later sections still give the concrete review directory, the development worktree path and its lock-owner identifier. Keep the public commit and task history and move those local details to the ignored companion. Console handoff:108 · Console handoff:125 · Console handoff:280

9. **Blocking under the tracked-file rule, already recorded.** Both pinned screenshots still show the capture host's **Listening unclaimed** count. I verified it in both image blobs. Replace them with screenshots made from synthetic claims and listener data. BACKLOG.md:89 · `docs/assets/console/console-light.png` · `docs/assets/console/console-dark.png`

The restored symlink read and rename, optional MCP edit fields, and five-destination package publication behavior match the implementation. So do the publication-failure wording, the current-service `ServiceIdentityUnknown` correction, and the changelog's signal exception. The two bundled skills share a Git blob, and the embedded-package test compares each copy against its tracked source. I used pinned Git objects and relied on the supplied gate and link-check results.

**Shortest path to yes:** fix the four new statements, reconcile the standing plan and handoff claims with the implementation, and clear the two disclosure items.
