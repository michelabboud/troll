# Release gate G2 — the high deep review for v0.1.0

**Date:** 2026-12-05 · **Kind:** high deep, release gate · **Verdict: No.**
`v0.1.0` does not pass at `6e16644`.

| Seat | Model | Effort | Route | Receipt |
|---|---|---|---|---|
| High deep (Top tier) | Ari `gpt-6.2-astra` | xhigh | hexe, profile `ari-astra` | success · 7,741,599 in (7,384,448 cached) / 25,056 out · 1,056 s |

**Single reviewer, Opus 5.5 validating, by Michel's word 2026-10-09.** The Top
tier's review seat goes to Astra through hexe and the coordinator validates
every finding against source before it reaches the maintainer; the pair is not
dual-blind, and this header says so rather than letting a single-reviewer gate
be read as one passed by a pair. For troll every lane goes to Ari and this
session only orchestrates.

**Target:** `6e16644`, tagged `gate/0.0.77`. No meaningful base: this is a
first release, so the range is the whole history. Evidence supplied to the
review: 26 suites, 537 passed, 0 failed, exit 0; 202 local links across 102
files, none broken.

## Two errors in the coordinator's brief, caught by the review

Recorded first, because they bear on how much the rest of this record can be
trusted. The brief I wrote carried two false statements about the project, and
the review found both by going to source instead of taking them from me:

1. It cited `crates/troll/src/platform.rs` for the registry's hard-link first
   publish. That file publishes **setup** files. The registry's own first
   publish is `StagedFile::install` in `crates/troll-core/src/store.rs:414`.
2. It said the plan carries decisions D1–D20. It carries **D1–D17**, with D10
   struck through and superseded by D14. There is no D18, D19 or D20.

Neither changed a finding. Both are the kind of error a brief hands a reviewer
for free, and the reason a review reads source rather than the brief.

## Coordinator validation — the blocking findings

### 1. CONFIRMED, and the most serious. One update can publish into a different registry home and destroy its backup.

`Store::update` (`crates/troll-core/src/store.rs:119-136`) takes the lock, then
builds `self.home.join(REGISTRY_FILE)` and `self.home.join(BACKUP_FILE)` as
**paths**, not handles. `self.home` is the configured path and may contain a
symlink. The transaction then resolves that path again at every step: the lock
inode at `acquire_lock`, the read in `read_current`, the directory handle at
`File::open(&self.home)` (`:241`), the staging files in
`write_temp(&self.home, …)` (`:244`, `:252`), and the two publishes (`:258`,
`:273`).

The guard between them, `check_update_state` (`:329-344`), checks only that an
entry **exists** at the path and is a **regular file**. It compares no identity
— no device, no inode. A populated second registry home satisfies it.

So if a symlink along the configured path is repointed after the read and
before publication, the transaction writes the **first** home's bytes into the
**second** home's files: the old primary's bytes land on the second home's
backup (`:258`) and the edited registry lands on the second home's primary
(`:273`). Both of the second home's files are destroyed, and its own lock was
never held, so a writer working there correctly can be mid-transaction.

**This is a data-loss path, so it is on the security floor and blocks in every
mode.** It needs no attacker and no second writer: a user or a sync tool
repointing a registry-home symlink during a write is enough. It is not the
cross-access drift already recorded in `BACKLOG.md`; it happens **inside one
access**, which is exactly the window the lock is documented to protect.

It also contradicts the decided storage architecture, which states that the
file under the lock is the source of truth, and ADR 0001's recovery contract
depends on the backup being the previous bytes of *that* registry.

### 2. CONFIRMED, and the codebase already knows it. MCP accepts a positional array where it advertises an object, including the force flag.

A derived Serde struct deserializes from a JSON array as well as from a map;
`deny_unknown_fields` constrains only the map form. Three nested MCP fields go
through a plain derived struct and so accept arrays:

- `ReleaseInput.claim: ReleaseClaimInput` (`crates/troll/src/mcp.rs:163`),
  whose second positional slot is **`force_shared`** (`:173`) — the flag that
  permits releasing a service other projects depend on.
- `EditInput.changes: EditFields` (`:207`) and the `changes` of
  `AppInput::Edit` (`:355`), whose positional slots include `clear_used_by`.

**The project identified this hazard on the other surface and fixed it there.**
`crates/troll/src/serve/api.rs:891-892` carries the comment *"Serde structs can
also deserialize from positional arrays. The HTTP contract only accepts
objects, while retaining each struct's field checks"*, and the `JsonObject<T>`
wrapper below it enforces exactly that. The MCP surface never got the wrapper.

So a malformed agent call that should be refused instead performs a destructive
operation, and can set a force flag the object form requires the caller to name
explicitly. The reviewer could not execute a wire check in its lane; the
conclusion rests on source and on the SDK trace recorded with the task 3.3
review, and the in-tree comment is independent corroboration.

### 3. CONFIRMED. The importer does not report a live claim inside the lease range, which decision D6 requires.

D6 (plan line 53) and the plan's contingency at line 277 both require the
importer to report an old claim inside the configured lease range that is still
live, and to exclude that port from allocation.

`Input::classify` (`crates/troll-core/src/legacy.rs:521-526`) receives the
registry, a `ProcessCheck` and a start-ticks lookup. `ProcessCheck` is
`is_alive(pid)` (`crates/troll-core/src/probe.rs:29-31`) — whether a *process*
lives, not whether a *port* listens. Neither the configured lease range nor any
listener evidence reaches it: `lease_range` appears nowhere in `legacy.rs` or
`commands/import.rs`, and `Report` (`legacy.rs`) has no category for it. Two
otherwise identical claims, one listening and one silent, produce the same
report.

The allocation half of D6 does hold — the allocator checks listeners
separately — so no port is taken from a live service. The report is silent,
which is the half that was approved and not built.

### 4. CONFIRMED. An acceptance check the maintainer approved for task 4.1 was never done, and the task is marked complete.

`BACKLOG.md:15` records his approval, verbatim in substance: a generated
1,000-entry registry of sample data, a timed load and a timed locked update,
a failure threshold 10–20× the measured time so a busy host does not flake,
and a README statement that troll is tested at 1,000 entries. Its status is
still `open, task 4.1`, and its own last clause — "Plan row 4.1 to be updated
by the planner at the next revision" — never happened: the row (plan line 216)
lists only the fixture and apply tests.

No such check exists in the test tree, and `README.md:25` is the illustrative
ledger that motivates the program, not a tested-scale statement. This is a
verification gap, not a measured slowdown — nothing here says troll is slow at
1,000 entries, only that nobody measured it.

### 5. CONFIRMED in part; one part the coordinator disputes.

- **The two console screenshots keep the capture host's unclaimed-listener
  count.** Confirmed, and already recorded at `BACKLOG.md:89`. The real fix is
  a fresh capture against a fixture registry with synthetic listeners as well
  as synthetic claims, which needs `troll serve` running — a task, not an edit.
- **The console handoff asserts that troll runs as a user service on the
  maintainer's machine** (`docs/handoffs/2026-12-01-console-phase-start.md:289-291`),
  and `BACKLOG.md:74` gives the same host state as the reason a verification
  gap exists. Confirmed: the unit name is the product's, but *that this machine
  runs it* is host state. Cheap to reword without losing either record's point.
- **`docs/assets/README.md:8-9` names the local image tool and its route.**
  Confirmed for the tool and the route, which are fleet detail and useless to
  an outside reader. The model name, the prompt, the processing, the hash and
  the licence are provenance that a public MIT repository should keep — a
  reader regenerating or re-licensing the asset needs them.
- **Reviewer-model attribution outside `docs/reviews/`** — *the coordinator
  disputes this one.* `docs/reports/2026-11-30-task-3.2-browser-check.md:3-5`
  says the check was run by the coordinator, naming the model. A model name in
  an authorship line is not machine-specific or private: the commits carry the
  same attribution in their trailers, and the local-layer rule that keeps
  reviewer provenance in `docs/reviews/` is about **seat bindings** — profile
  names, model slugs with their efforts, routing — not about who wrote a
  report. Stated here rather than silently declined.

### 6. CONFIRMED. Five published claims contradict the executable.

Spot-validated three directly; all three were as reported.

- **`troll check`'s human output does not show the fields the documentation
  tells an operator to inspect with it.** The formatter
  (`crates/troll/src/commands/inspect.rs:81-92`) prints bind, project, service,
  tag and an optional link. It prints no `used_by`, no container, no component.
  `README.md:59`, `docs/guides/command-line.md:45-47`,
  `docs/llm-guide-full.md:34-37` and `docs/llm-guide.md:17` route an operator
  through plain `troll check` before a forced release or a field clear — the
  two destructive cases where the field they need to see is the one not
  printed. They must say `troll check PORT --json` or MCP `troll_check`.
- **The first registry write is a hard link and creates no backup**
  (`crates/troll-core/src/store.rs:414`), against `README.md:224` and
  `ARCHITECTURE.md:107-108`, which promise rename and backup on every write.
- **`.env.example` says troll reads no environment variables, "yet (version
  0.0.1)".** It reads eight an operator can set: `XDG_CONFIG_HOME`,
  `XDG_STATE_HOME`, `XDG_DATA_HOME`, `HOME`, `NO_COLOR`, `TROLL_HOLDER`,
  `USER` and `GIT_CEILING_DIRECTORIES`, plus two test-only ones that do not
  belong in an operator file. Several of them decide **which registry is
  selected** and **what identity a lease records**, which is the whole reason
  this file is required.
- The JSON-RPC `-32602` promise in two manuals needs the SDK exception the task
  3.3 review accepted, recorded at `BACKLOG.md:36`.
- `ARCHITECTURE.md:90-93` describes the console's timed refresh without its
  conditions and says stacks can be edited; a stack renews and releases as a
  group, and editing targets one member.

## The plan needs revising

The review's verdict: **D6 is a code departure** (finding 3). **D4, D8, D12,
D14, D15 and D17, the threat sketch, and several task rows are the plan being
wrong about the code.** The two contradictions recorded for this gate after the
twelfth batch F review are both confirmed and both appear in that list, with
four more decisions beside them. The corrections are in the review's own
minor-findings table and are transcribed when the plan is revised.

## What the review confirmed as sound

Worth recording, because it is most of the system:

- **With a stable registry home, the concurrency story holds.** Readers and
  cooperating writers share the sidecar lock through publication; tagged edits
  compare inside the update; an applying sweep rechecks reclaimability under
  the lock and matches port, bind and original lease time when supplied; an
  overdue or unknown lease survives. The pinned suite covers 32 threads and
  four processes.
- **No hostile-page path to read or mutate the registry.** The Host check
  applies to every route, Origin and token are verified on every mutating
  method, the body limit holds, registry text is rendered through DOM text
  operations, links are built against explicit loopback hosts, and the
  token-bearing page is served `no-store` under a restrictive CSP.
- **The signal exception holds as ADR 0004 decided it.** The sender takes the
  owned child handle and a received stop signal, checks whether the child was
  reaped, and escalates nothing. No platform-specific production code in
  `troll-core`; no unvetted direct dependency.
- **Version coupling agrees** across `VERSION`, `Cargo.toml`, all three
  workspace entries in `Cargo.lock`, the marketplace file and both integration
  manifests, at 0.0.77. MIT licence, security policy and contributor
  instructions present. Workspace packages are `publish = false`.
- **No security backlog entry is reclassed.** All thirteen stay informational
  at this release's single-trusted-user boundary, each with the step the
  attacker cannot take; S-003's original permissions defect is confirmed fixed
  (`store.rs:459-469` copies permissions to both staged files before writing).
  The two integrity defects above need no hostile browser and no second account,
  which is why they block and the thirteen do not.
- **The missing hosted checks are an informational, recorded gap.** No
  `.github/`, no workflow, no publish or deploy trigger, so a tag publishes
  nothing by itself. The solo-maintainer workflow chooses local `just ci`
  deliberately; the review agrees it leaves a contributor's pull request
  without a repository-provided gate, and agrees with the twelfth batch F
  review that the relative worktree layout and the role-only lock owner are
  publishable conventions.

## Unavailable in this lane

A fresh install, a candidate `troll doctor` run, the live GitHub settings, a
directory-switch regression for finding 1, an MCP wire check for finding 2, and
the 1,000-entry timing measurement. The repository and its refs were left
untouched.

## Verbatim report

The reviewer's output follows unedited, except that its citation links — which
address `github.com` at the pinned sha — are reduced to the repository-relative
path and line they name, because a review record in this repository cites files,
not a hosting service.

<!-- The reviewer’s report. Citation links reduced to repository-relative
     path and line, as declared above. Nothing else changed. -->

**No. `v0.1.0` does not pass G2 at `6e16644` (`gate/0.0.77`).** The most serious defect can replace a second registry **and its backup** while holding the first registry’s lock. A separate MCP input-validation defect can turn a malformed call into a permanent-claim deletion.

**The plan needs revision.** D6 is a code departure. D4, D8, D12, D14, D15 and D17 need wording corrections, as do the threat sketch and several task descriptions. The pinned plan contains D1–D17, with D10 expressly superseded. There are no D18–D20 in that document. `docs/plans/2026-11-29-troll-plan.md:46-64`

**I reclassify none of S-001 through S-013 as realistic at MVP.** S-003’s original permissions defect is already fixed. The two integrity defects below block release without requiring a hostile browser or a second OS user.

## Blocking findings

| Finding | Evidence at `6e16644` | Correction required for release |
|---|---|---|
| **1. One update can overwrite the wrong registry and its backup. Code departs from D4 and ADR 0001.** | `Store::update` locks and reads through the configured path. It resolves that path again to stage and publish. If a registry-home symlink changes after the read and before staging, a populated second home passes the recheck, which verifies file type and presence. The store can then put the first home’s old bytes into the second home’s backup and its edited bytes into the second home’s primary. This needs neither a second writer nor deletion of `registry.lock`. `BACKLOG.md:45` records status drift across accesses. This failure occurs **inside one access**. `crates/troll-core/src/store.rs:119-135` · `crates/troll-core/src/store.rs:239-279` · `crates/troll-core/src/store.rs:329-343` | Bind each transaction to one physical directory from lock acquisition through cleanup and final sync. The next transaction can resolve the configured path afresh. Verify with two populated fixture homes that a switch during an update preserves the second primary and backup byte for byte. |
| **2. MCP accepts a malformed nested permanent-release target. Code departs from its advertised input contract.** | `troll_release.claim` advertises an object. Its decoder delegates to a derived Serde struct, which also accepts positional arrays. The decoded fields, including `force_shared`, reach permanent release. Claim and app edit payloads have the same shape gap. HTTP already requires an actual object for this reason. This is a trusted agent making an invalid call that can change the registry. The conclusion is from source and the earlier locked-SDK trace. Independent wire execution was unavailable. `crates/troll/src/mcp.rs:160-175` · `crates/troll/src/mcp.rs:408-414` · `crates/troll/src/mcp.rs:538-561` · `crates/troll/src/serve/api.rs:891-915` · `docs/reviews/2026-11-30-task-3.3-deep-review.md:203-207` | Require objects at the nested MCP release and edit boundaries. Verify that malformed calls return `InvalidRequest` on both supported protocol lifecycles and preserve the primary and backup. |
| **3. The importer omits the live-in-range report. Code departs from D6.** | D6 and the contingency at plan line 277 require reporting a live legacy claim in the configured lease range. The classifier receives registry contents and process-liveness evidence. It receives neither the lease range nor socket-listening evidence. Two otherwise identical claims, one listening and one silent, can produce the same report. The allocator’s separate listener check does work. `docs/plans/2026-11-29-troll-plan.md:53` · `crates/troll/src/commands/import.rs:65-81` · `crates/troll-core/src/legacy.rs:519-542` | Report listening legacy claims against the configured lease range. Represent incomplete listener evidence explicitly. |
| **4. An approved task 4.1 acceptance check is missing.** | The maintainer approved a generated 1,000-entry registry, a timed load and locked lease addition, a calibrated regression threshold and a README statement of tested scale. The requirement is still open. The task is marked done, its plan row omits the amendment, and the candidate contains no matching check or receipt. This establishes a verification gap, not a measured slowdown. `BACKLOG.md:15` · `docs/plans/2026-11-29-troll-plan.md:216` · `PROGRESS.md:20` | Complete and record the approved check, or record an explicit maintainer decision moving it out of this release. |
| **5. Public assets and records still disclose machine-specific information.** | Both console PNGs retain the capture host’s **Listening unclaimed** count. The tracked handoff identifies the maintainer’s installed unit, and the backlog and changelog identify its running state. Reviewer-model attribution also remains outside `docs/reviews/`, and the asset README records the local generation route and model slug. The sweep covered all 241 tracked entries, including the raster assets. `docs/guides/console.md:33-35` · `BACKLOG.md:89` · `docs/handoffs/2026-12-01-console-phase-start.md:289-291` · `BACKLOG.md:74` · `CHANGELOG.md:688-691` · `docs/reports/2026-11-30-task-3.2-browser-check.md:3-5` · `docs/assets/README.md:7-10` | Recapture both images with synthetic **listeners and claims**. Keep the verification outcome, prompts and licensing in public records. Move host state and local routing details to local notes and reviewer attribution to the review record. |

**6. Blocking — five published instructions or guarantees contradict the executable.** These are corrections to shipped material, distinct from the minor wording corrections in the approved plan.

| Published claim | Source contradiction and correction |
|---|---|
| `README.md:59`, `docs/guides/command-line.md:45–47` and `docs/llm-guide-full.md:34–37` direct the operator to inspect dependents or fields using plain `troll check`. The embedded short guide does the same for a container at `docs/llm-guide.md:17`. | Human output shows bind, project, service description, tag and optional link. It omits `used_by`, container and component. Before a forced release or field clear, specify **`troll check PORT --json` or MCP `troll_check`**, inspect the actual field, then use that entry’s tag. `crates/troll/src/commands/inspect.rs:77-92` · `crates/troll/src/output.rs:204-208` |
| `README.md:224` and `ARCHITECTURE.md:107–108` promise rename and backup on every registry write. `README.md:226` promises the token is never logged. | The first registry publish uses a hard link and creates no backup. Replacement stages the previous bytes as the backup and renames the new primary. The logger omits the token header and redacts literal token text in the method and path. S-010 records the limitation on encoded path text. State those actual guarantees. The registry hard-link implementation is in **`troll-core/src/store.rs`**. The `platform.rs:160` citation in the review brief points to setup-file publication. `docs/adr/0001-file-under-lock-is-the-source-of-truth.md:26-42` · `crates/troll-core/src/store.rs:407-424` · `crates/troll/src/serve/api.rs:229-236` · `crates/troll/src/serve/token.rs:42-47` |
| `.env.example:1–3` still says troll reads no environment variables and promises a complete inventory. | Document the supported XDG bases, `HOME`, `NO_COLOR`, `TROLL_HOLDER`, `USER` and `GIT_CEILING_DIRECTORIES`, including their defaults or fallback behavior. These affect the registry selected and the identity recorded on a lease. `crates/troll/src/platform.rs:24-64` · `crates/troll/src/commands/registry.rs:23-29` · `crates/troll/src/commands/with.rs:50-55` |
| `docs/guides/json-output.md:1014–1016` and `docs/llm-guide-full.md:275–277` promise JSON-RPC `-32602` for every malformed call envelope. | The pinned SDK treats explicit nulls in certain envelope fields as omissions. A list call can succeed. The earlier review expressly accepted this SDK behavior. Qualify both manuals with the accepted exception. This is separate from finding 2, which concerns a destructive tool’s own nested argument. `docs/reviews/2026-11-30-task-3.3-deep-review.md:44-52` · `BACKLOG.md:36` |
| `ARCHITECTURE.md:90–93` describes five-second polling without its conditions and says stacks can be edited. | Scheduled refresh reads four endpoints while the page is visible and refresh is enabled. A stack supports whole-group renew and release. Editing targets one member. Use the wording already approved at G3. `crates/troll/web/app.js:191-202` · `crates/troll/web/app.js:239-241` · `docs/design/2026-12-04-console-design.md:72-80` |

## Minor findings — the plan is wrong about the code

Line numbers in the first column refer to `docs/plans/2026-11-29-troll-plan.md` at the gate commit.

| Plan location | Correction and evidence |
|---|---|
| **Threat sketch, lines 31–34** | At HTTP port 80, add bare `localhost` and `127.0.0.1` to the two explicit host-and-port forms. Describe first publication, replacement and log redaction as above. Distinguish identifiers with an ASCII allowlist from descriptive text, which has a character limit and rejects control characters. `crates/troll/src/serve/api.rs:118-129` · `crates/troll-core/src/validate.rs:618-648` |
| **D4, line 51. D8 and D17, lines 55 and 61** | Stopping `serve` also takes down the HTTP API. CLI and MCP retain direct access. For `troll with`, both single and group cleanup **attempt** identity-checked release. A cleanup error changes a successful child exit to 1 and preserves a nonzero exit. `ARCHITECTURE.md:104-106` · `crates/troll/src/commands/with.rs:164-187` · `crates/troll/src/commands/with.rs:350-390` |
| **D12, line 64, and task 4.12, line 234** | The CLI separates roles. The approved console groups multi-entry and component-labeled projects, then shows single unlabeled claims of either role together. Remove the task row’s implication of whole-stack editing. `docs/design/2026-12-04-console-design.md:11-19` · `crates/troll/web/app.js:332-340` · `docs/design/2026-12-04-console-design.md:74-80` |
| **D14, line 58, and command synopsis, line 150** | Add CLI `zone edit` and say that a field edit through it takes no caller tag. A stale CLI view can overwrite a later edit to the same field. Also distinguish the whole-registry CLI sweep from the identity-scoped HTTP sweep. The shipped guides already recognize these limits. `crates/troll/src/commands/zone.rs:50-56` · `docs/llm-guide.md:29` · `docs/guides/json-output.md:1004-1008` |
| **D15, lines 59 and 230** | The well-known-zone offer defaults to yes with no conflicts, defaults to no with conflicts, and is suppressed when its label already exists. A refusal for a specified port names the zone. Automatic allocation skips zoned ports and can report range exhaustion. I judge the latter a plan wording error because task 4.8 expressly accepts exhaustion counting zoned ports as taken. `docs/adr/0014-init-offers-the-well-known-zone.md:10-20` · `crates/troll-core/src/lease.rs:231-253` |
| **D17, line 61** | The implicit app range is the **largest** eligible span of at least 1,000 ports from 1024 upward. Lowest start breaks a tie. Once a range is selected, component allocation prefers the lowest contiguous block. Explicit pins may register an already-listening service and may fall outside the app range. `crates/troll-core/src/config.rs:306-332` · `docs/adr/0013-apps-are-project-groups.md:16-22` |
| **Implementation descriptions, lines 68, 130, 140, 168, 216–217** | Update the vetted rmcp pin to 3.12.0. Include lease state `Unknown` and early reclamation of a silent lease with a confirmed dead holder. Include the project-root fallback when no Git marker exists. Import dry-run can create the lock file in an existing home. Agent setup writes a local package and prints the host installation commands. `docs/reports/2026-11-29-dependency-vetting.md:84` · `crates/troll-core/src/lease.rs:473-504` · `crates/troll-probe/src/classify.rs:143-151` · `crates/troll-core/src/store.rs:91-106` · `crates/troll/src/setup/plugins.rs:117-139` |

**Minor — documentation and state records.** `RUNBOOK.md:425–427` enumerates files and registries that supposedly survive recovery. Delete the enumeration and cite the filesystem manual for rename semantics, as `CLAUDE.md:16–29` directs. `HANDOFF.md:10` still makes the Batch F ruling the next action even though line 6 records it as complete. `BACKLOG.md:13` still requests the hard-link diagnostic implemented in `commands/doctor.rs:158`. Update those two state entries. `RUNBOOK.md:422-428` · `CLAUDE.md:16-29` · `HANDOFF.md:6-10` · `crates/troll/src/commands/doctor.rs:158-165`

## Security backlog

Each row is **informational** under the release’s single-trusted-user boundary. The line numbers refer to the `docs/security/backlog.md:10-22`.

| Entry | Attack story and missing step at MVP |
|---|---|
| S-001 · line 10 | Another local account could read the embedded token and mutate the registry. That requires a second local principal with direct loopback access. |
| S-002 · line 11 | Same-user code could read the token or edit the registry. The hostile page lacks that user’s filesystem or shell access. |
| S-003 · line 12 | A second account could read a private registry after a mode-widening replacement. The current writer copies permissions to both staged files before writing bytes. Record the original defect as fixed. `crates/troll-core/src/store.rs:459-469` |
| S-004 · line 13 | Swapping an entry between inspection and open could redirect a read. The attacker needs write access to the relevant directory. |
| S-005 · line 14 | Unlinking a held lock could allow a second writer to lock a different inode. The hostile page lacks directory-unlink access. |
| S-006 · line 15 | A second account could open a staging file before permissions are narrowed. It needs a second account with directory traversal and file access during that window. |
| S-007 · line 16 | An outside writer could have its registry replacement overwritten. It needs filesystem write access and must bypass the sidecar lock. Finding 1 requires no outside registry writer. |
| S-008 · line 17 | An older libc could invoke a shell for a locally selected executable. The hostile page cannot choose the command passed to `troll with`. |
| S-009 · line 18 | Inherited blocked signals could defeat child forwarding. The hostile page cannot set the launching process’s signal mask. |
| S-010 · line 19 | A reversible encoding of a token placed in a path can remain in the request log. The originating client must already possess the token, and the hostile page has no log-reading route. |
| S-011 · line 20 | A timing leak could aid token recovery. It needs measurable secret-dependent timing in the built binary and a caller able to reach and measure the comparison after the Origin check. |
| S-012 · line 21 | Excessive MCP work could exhaust resources. The hostile page cannot open or control the private stdio transport. |
| S-013 · line 22 | A redirected package path could overwrite another local file, or a special file could stall setup. The attacker needs to arrange local filesystem entries and have setup invoked. |

I found no hostile-page path to read registry contents or mutate them. The router applies the Host check to all routes, verifies Origin and token on every mutating method, and enforces the 64 KiB body limit. The console renders registry text through DOM text operations, constructs links against explicit loopback hosts, and serves the token-bearing HTML with `no-store` and a restrictive CSP. Browser-originated reads can induce probe work where the browser permits loopback requests. That availability concern is already recorded at `BACKLOG.md:60`. Its impact remains unmeasured. `crates/troll/src/serve/api.rs:131-190` · `crates/troll/src/serve/api.rs:240-262` · `crates/troll/src/serve/web.rs:16-52` · `crates/troll/web/app.js:575-596` · `BACKLOG.md:60`

## Concurrency and release mechanics

- **With a stable registry home**, readers and cooperating writers use the same sidecar lock through publication. Tagged edits compare inside the update. An applying sweep rechecks reclaimability under lock and, when supplied, matches port, bind and original lease time. An overdue or unknown lease survives. The Linux probe requires a complete enough scan before declaring a port silent. The pinned concurrency suite covers 32 threads and four processes. `crates/troll-core/src/store.rs:91-135` · `crates/troll-core/src/edit.rs:25-43` · `crates/troll-core/src/sweep.rs:48-94` · `crates/troll-probe/src/linux.rs:353-368` · `crates/troll-core/tests/lease_concurrency.rs:20-25`
- **The signal exception holds.** The production sender takes the owned child handle and a received stop signal, checks whether the child has been reaped, and does no escalation. The drain deadline belongs to HTTP service shutdown. I found no production platform-specific implementation in `troll-core` and no unvetted external direct dependency. `crates/troll/src/platform.rs:349-381` · `crates/troll/src/serve/mod.rs:153-179` · `docs/reports`
- **Version and install checks agree.** `VERSION:1`, `Cargo.toml:8`, all three workspace entries at `Cargo.lock:1075,1092,1101`, `.claude-plugin/marketplace.json:11` and both integration `plugin.json:3` files say **0.0.77**. The Codex marketplace has no version field. The README’s locked path install builds the single `troll` executable. MIT licensing, the security reporting policy and contributor instructions are present. `Cargo.toml:6-14` · `Cargo.lock:1075-1102` · `README.md:239-255` · `SECURITY.md:3-25`
- **Hosted PR checks are an informational, recorded gap.** The tree contains no `.github/`, workflow, YAML, or publish/deploy trigger. The workspace packages inherit `publish = false`. A tag alone publishes no artifact through this repository. The approved solo-maintainer workflow explicitly chooses local `just ci`. A contributor’s PR therefore has no repository-provided automated gate. I agree with Batch F that the relative worktree layout and role-only lock owner are publishable conventions. `docs/plans/2026-11-29-troll-plan.md:75-79` · `BACKLOG.md:8` · `docs/reviews/2026-12-05-batch-F-review-12.md:78-88`

I reviewed the pinned Git objects. The supplied evidence is **26 suites, 537 passed, 0 failed**, plus **202 local links checked across 102 files, 0 broken**. A fresh install, candidate `doctor` run, live GitHub settings, directory-switch regression, MCP wire check and 1,000-entry timing measurement were unavailable under the review restrictions. The repository and its refs were left untouched.