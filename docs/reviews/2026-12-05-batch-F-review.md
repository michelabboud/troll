# Batch F review — the v0.1.0 contributor and operator documentation

**Target commit:** `025ec36` · **Base:** `367c22a` · **Dev mode:** mvp · **Date:** 2026-12-05

> **Edits after the fact, declared.** On 2026-12-05 the batch F review found
> that this record's citations did not resolve as links: they pointed into a
> reviewer's lane worktree (a `tree/` prefix), or carried a `:line` suffix that
> no path resolver accepts. Every such citation is now plain text naming the
> same file and line, so the citation survives where the dead link did not.
> External links and fenced code samples were left exactly as written. No
> finding, class, figure, line number or sentence was changed.

Batch F holds one task, 5.1 of the approved plan. It closed as soon as the task
landed, because the next task is the v0.1.0 release gate and rule 3.5 does not
let a high deep gate start while any batch is unruled. Both reviews ran on the
same pinned range, side by side, each in its own process with a fresh context,
from one identical brief.

| Seat | Reviewer | Effort | Reached through | Result |
|---|---|---|---|---|
| Deep (Strong tier) | Ari `gpt-6.2-sol` | xhigh | hexe, profile `ari-sol-deep` | success · 2,866,348 in / 20,317 out · 525 s |
| Mechanical | Ari `gpt-6-luna` | max | hexe, profile `ari-luna` | success · 5,251,147 in / 85,483 out · 1,886 s |

Neither runtime exposed the provider's model identity or the reasoning effort it
actually used; the efforts above are the profiles'. Claude Haiku 5.5 did not
read beside the mechanical lane: for troll every lane goes to Ari through hexe,
and this session only orchestrates.

**Isolation the runtime actually provided:** two separate hexe lanes on the Codex
hand, sharing no checkout with each other or with this session. Both were told
to read git objects only and never the working tree. Neither lane can write to
the repository, so each returned its cold-read note **in its reply** rather than
to disk — the sandbox is read-only, and a brief that asks such a lane to write a
file fails at that boundary. Every check needing a build, a browser or a running
service is marked *unavailable* and was run by the coordinator on the host.

**Luna's scoreboard:** five blocking findings and nine minor ones. Four of the
five blockers correspond to findings the deep lane raised independently — the
`init --yes` caveat (which the deep lane classed minor), the progress line, the
handoff, and the absolute paths in two review records. **One blocker is Luna's
alone, and it is the most consequential finding in either review:** the README's
"anonymised ledger" table and the plan's opening paragraph publish the real
inventory of the maintainer's development machine. The deep lane did not see it.
Three of its minor findings are also its own: the lease defaults presented as
fixed limits, the sweep's scope documented wider than the code, and the entry
tag described as a guarantee it cannot make. None of its findings was rejected
by the validator. No instrument failures.

**What the mechanical seat earned here.** The roster keeps Luna as "the cheap
second blind eye, never the judge", and this review is the case for keeping it.
A disclosure that a public repository should not carry was found by the lane that
costs least, in a batch where the expensive lane read the same brief and missed
it. Decorrelation is the whole argument for a dual review, and this is what it
buys.

## Disagreement between the two lanes, and how it was ruled

The README's missing `init --yes` caveat is **blocking** in the mechanical lane
and **minor** in the deep lane. The coordinator validated it against source —
`wizard/mod.rs` returns early with an existing configuration kept, so a config
lacking `service_port` gains none and a later `troll serve` without `--port`
fails — and ruled it **minor**: its consequence is a loud failure to start, not
a lost port, lease, entry or running process, which is where the brief drew the
blocking line. It is still a promise the code does not keep and is fixed in the
same round as the blockers. A disagreement is ruled, never averaged.

## Dispositions

| Finding | Seat | Class | Disposition |
|---|---|---|---|
| The command-line guide's app section collides with its own earlier `myapp` claim: `app reserve` exits 3, then `app release` removes the port 8200 claim the reader made in section one | Deep | Blocking | Confirmed by the coordinator on the host, in guide order. Introduced by this batch. Fix dispatched |
| A busy port and a held service-state lock get one remedy, but `serve` takes the state lock before it binds | Deep | Blocking | Confirmed in source. Fix dispatched |
| A bare `troll release <port>` searches both tiers and can remove a lease where the text promises a permanent claim | Deep | Blocking | Confirmed on the host: `troll release 20001` answered "Released lease on port 20001". Fix dispatched |
| The quick start's prerequisites omit a host linker, and the pinned toolchain is `profile = "minimal"` | Deep | Blocking | Confirmed in `rust-toolchain.toml`. Fix dispatched |
| The README's demo binds every interface and serves the reader's checkout | Deep | Blocking | Confirmed; pre-existing since `c057e22`. Fix dispatched |
| The progress row added by this batch publishes rollout routing and a private check's due date | Both | Blocking | Confirmed. Introduced by this batch, by the coordinator. Fix dispatched |
| The README's "anonymised ledger" and the plan's opening paragraph publish the maintainer's real machine inventory, including the services on it | Mechanical | Blocking | **Confirmed and held for the maintainer.** The numbers are his and the narrative is his voice; the remedy is a disclosure decision, not a wording fix. Pre-existing |
| A tracked handoff carries internal message destinations, session identifiers and a live check schedule | Both | Blocking | **Confirmed and held for the maintainer**, same reason. Pre-existing |
| Two review records carry absolute paths under the maintainer's home directory — 44 lines in batch E's | Both | Blocking | Confirmed by the coordinator. Most were added today, by persisting reviewer citations verbatim. **Held for the maintainer** with a recommendation to normalise them to repository-relative, losing no review text |
| The sweep's scope is documented as "registry entries" where the code extracts only from `registry.lease` | Mechanical | Minor | Confirmed in `sweep.rs`. Fix dispatched |
| The README's missing `init --yes` caveat | Both | Minor after ruling | Ruled above. Fix dispatched |
| Lease maximum and ranges presented as fixed where `lease_max`, `lease_range` and `app_range` are configurable | Mechanical | Minor | Confirmed in `config.rs`. Fix dispatched |
| The entry tag described as a guarantee; it is a 64-bit FNV-1a change detector | Mechanical | Minor | Confirmed in `edit.rs`. Fix dispatched |
| The full agent guide's reclaimable definition can be read as allowing reclamation on a dead holder alone | Mechanical | Minor | Confirmed in `lease.rs`: the port must also be silent. Fix dispatched |
| `ARCHITECTURE.md` promises child-exit cleanup the code attempts, omits the ten-second drain deadline, and omits the HTTP API from what stops with the service | Deep | Minor | Fix dispatched |
| Standalone release and sweep instructions across five documents lack the process-keeps-running assurance | Both | Minor | Fix dispatched |
| The `0.0.60` changelog claims seven runbook failure modes; there are six | Deep | Minor | Fix dispatched |
| Systemd startup is duplicated across four documents and already drifting | Deep | Informational | Recorded; the fix round may consolidate it |
| Two console screenshots predate the shipped **Refresh now** control | Deep | Informational | Recorded in `BACKLOG.md`; the approved redesign recaptures them |

**A correction to the coordinator's own evidence, from the deep lane.** The
coordinator reported that a mutating route refuses a missing token with 403.
That was an Origin refusal firing first, not the token guard. Measured on the
host afterwards: a matching `Origin` with no token returns **401** with *"a
valid X-Troll-Token is required"*; a missing or foreign `Origin` returns **403**
before the token is examined. The guards both hold, and the reference
documentation was already correct; the coordinator's receipt overstated what its
own request had isolated. Recorded here because a review record is worth less if
it only corrects other people.

**Batch F was not ruled at the time of this record.** Six blocking findings were
dispatched for fixing, three were held for the maintainer because they are
disclosure decisions about his own information, and the fixes then owed a
focused re-review at the depth that found them before the v0.1.0 release gate
could start. The ruling that followed is the next section; it is dated and does
not change a word above.

## The ruling — batch F is ruled, 2026-12-05

**Ruled, by the maintainer's word of 2026-12-05.** Every finding above has a
disposition, every blocker is fixed, the three disclosure findings he held are
closed, and twelve focused re-reviews have run on the deep seat — the depth that
found the defects — each one validated against source by the coordinator before
anything reached him. The line is no longer stopped; the v0.1.0 release gate may
start.

- **Pinned target:** `025ec36` (0.0.60) · **base:** `367c22a` — unchanged, as
  pinned.
- **Fix commits, in order:** `719f0f6` (0.0.61) · `1cc1963` (0.0.62) ·
  `f1c885a` (0.0.63) · `307bcfa` (0.0.64) · `4c93351` · `eb1ff8a` · `32039d1`
  (0.0.65, merged at `51af56a`) · `113b08c` · `8111239` (0.0.66) · `2b64994`
  (0.0.67) · `032f0cd` (0.0.68) · `d61504d` · `67aa886` (0.0.69) · `7381e50`
  (0.0.70) · `b938c61` (0.0.71) · `419d03b` (0.0.72) · `b125f64` (0.0.73) ·
  `ed347f8` (0.0.74) · `bc3f3e5` (0.0.75) · `ba1b02a` (0.0.76).
- **Ruling applies to:** `main`, the only line in this batch; every fix is
  reachable from its tip. The redesign line `redesign/r1` was cut at `307bcfa`,
  inside this batch — it inherits batch F as it stood at that cut, and this
  ruling does not reach it (rule 3.5, worked cases 7 and 9; verified — the
  merge base of `main` and `redesign/r1` is `307bcfa`). That is recorded in
  `BACKLOG.md` as a decision owed on the release order.
- **Reviews owed and settled:** deep (`gpt-6.2-sol` at xhigh) · mechanical
  (`gpt-6-luna` at max) · twelve focused re-reviews on the deep seat, records
  `2026-12-05-batch-F-review-6.md` through `-12.md` and the earlier rounds
  inside this file. One instrument failure, recorded with the eleventh review
  and not counted as a review.
- **The bar this ruling is made on.** The maintainer ruled on 2026-12-05 that
  batch F rules on **source contradictions**, after the sixth review argued the
  instruction-shape class cannot be closed by enumeration — a wizard answer, a
  browser button, an HTTP method, an MCP action value or an instruction to an
  orchestrator all produce the effect a command pattern would, and matching
  none of them. Instruction-shape findings are recorded in `BACKLOG.md` instead
  of fixed; this batch contributed nine such rows, eight instruction-shape and
  one a source follow-up.
- **Two further decisions of his inside this batch,** both now conventions in
  the project's `CLAUDE.md`: troll's documentation states troll's own behaviour
  and **cites** the systemd, git and path-resolution manuals rather than
  restating them (0.0.71), and a sentence class five rounds had found wrong —
  inferring what the reader should therefore conclude — is **deleted** rather
  than reworded (0.0.74), because a deletion cannot introduce a new false claim
  and a rewrite can.
- **Open, and deliberately not blocking:** the instruction-shape rows above;
  the two contradictions in the 2026-11-29 plan's threat sketch and decisions
  D8/D17, which are due at the release gate's high deep review because that
  review re-reads the plan against reality; the console screenshots keeping the
  capture host's unclaimed-listener count, which needs a fresh capture against
  a fixture registry; the ADR 0017 release-order question on `redesign/r1`; and
  the earlier recorded test and tooling gaps. Every one has a `BACKLOG.md` row.

**What this batch cost, and what is worth keeping from it.** One task's
documentation took twelve focused re-reviews and sixteen version bumps. The
cause was the same every round until the ninth: a fix round's own prose carried
a new false claim, usually a sentence *about* someone else's software — what
`systemctl` would do with a unit, what `git` would do with a branch, what the
kernel would do with a rename. Two of the maintainer's decisions ended that
class structurally rather than instance by instance, and the numbers show it:
newly-introduced defects per round ran 8, 8, 3, 4 across the last four rounds,
against a steady 7 to 8 before them. The lesson that generalises is the one now
in the project's `CLAUDE.md` — a documentation round's safest edit is a deletion
— and its corollary, learned at 0.0.75: a subtractive round needs a review that
is explicitly asked what it removed that someone needed.

---

**Two edits to the verbatim bodies, declared.** Each lane cites findings by
absolute path. The coordinator replaced its own home-directory prefix with the
repository-relative path throughout, and the one descriptive mention of that
prefix with `/home/<user>`, because this is a public repository and one of the
findings below is that two earlier review records carry those paths.

The second and third edits were the coordinator's own mistakes, both caught by
focused re-reviews: the mechanical lane's disclosure finding quoted the two
other fleet projects **by name**, and then named two of the maintainer's fixed
services with their ports. Persisting it verbatim republished exactly what the
finding said not to publish — twice, because the first correction searched for
one of those service names with a literal space and the record spells it inside
backticks. All four are now described rather than quoted. The irony is recorded
on purpose: a record that only catches other people's errors is worth less, and
a verification pattern narrower than the text it checks is how both slipped
through.

Nothing else in either body was changed: no finding, class, figure, line number
or sentence. The two earlier review records stay as they were, pending the
maintainer's decision on them.

## Deep review — Ari `gpt-6.2-sol` at xhigh, verbatim

## Cold-read note

I read only the diff from `367c22ab3d288f15945557ef89b7f4d2e979a771` to `025ec3669a3b57e6f832c8da7f803b22530499cd` for this note. It covered `README.md`, `ARCHITECTURE.md`, `RUNBOOK.md`, `docs/guides/command-line.md`, `BACKLOG.md`, `CHANGELOG.md`, `PROGRESS.md`, the three version files, and the three plugin manifests.

- **Potential blocker.** The command-line guide tells readers to copy an entry tag from `troll check` without asking for JSON, and says both app removal and app release accept `--if-tag` without identifying which tag each needs. Verify the flag spellings, where the tags appear, and what each comparison protects.
- **Potential blocker.** The runbook gives one recovery path for an occupied port and a held service-state lock. Changing the port may leave the same lock in use. Check whether interactive init can move the port while a service is running and whether the two errors need separate instructions.
- **Potential blocker.** The quick start has a complete lease command and names the two values needed for release. Its only installation prerequisite is rustup. Check whether a fresh Linux system also needs a linker or other system tools and whether the workspace toolchain file actually pins the advertised Rust version.
- **Potential disclosure.** The new progress entry describes two off-repository letters, their routing, and a pending registry-folder check. Check whether those references belong in the public record.
- **Minor.** The changelog promises seven failure modes. The runbook has six bullets. The command-line guide’s child example visibly doubles the backslash before `n`. Architecture and the README still have sweep or release descriptions whose immediate wording lacks the process-running assurance requested in the brief.
- All visible version edits agree on `0.0.60`. The diff contains documentation and version changes only.

## After reading the rest

**Batch F cannot be ruled.** The app walkthrough can remove an earlier claim after its reservation fails. The README omits a build prerequisite and gives a network-exposed demo command. The runbook has unsafe release and recovery instructions, and the candidate contains private rollout details and machine-specific paths.

| Question | Verdict |
|---|---|
| 1. Documentation matches code | **Fail.** The app walkthrough, recovery instructions, and several architecture details diverge from the target. |
| 2. Guarantees | **Fail.** Qualify scripted init, port-only release, app membership, and what entry tags protect. The documented lease defaults, timestamp comparison, and sweep eligibility match the source. |
| 3. Product promises | **Code confirmed, prose incomplete.** Release and sweep change registry entries. The sole signal sender forwards an eligible received signal to `troll with`’s own child without escalation. |
| 4. README acceptance | **Fail on the stated fresh Linux baseline.** The install needs a native linker. Once installed, the documented init, lease, and timestamped release sequence is valid by source inspection. |
| 5. Public repository hygiene | **Fail.** The diff republishes private rollout details, and the target already contains real project identifiers, internal message references, and home-directory paths. |
| 6. Internal consistency | **Fail.** The runbook and guides disagree on several operator details. All 73 local links and anchors checked across 12 documents resolved at the target. |
| 7. Version coupling | **Pass.** `VERSION`, the workspace manifest, all three workspace lockfile entries, and all three plugin manifests read `0.0.60`. |
| 8. Scope | **Pass.** The single commit changes 13 files, all documentation or version metadata. The source, HTTP routes, registry logic, web assets, and dependency entries are unchanged. |

### Blocking findings

1. **The app walkthrough can remove the earlier standalone claim.** `docs/guides/command-line.md:15` creates a permanent entry for `myapp`. The reservation at line 93 then returns `AppAlreadyExists`, because any permanent entry with that project name counts. If the reader continues, `app add` at line 107 can succeed on the existing project, and `app release` at line 110 can remove both the earlier claim and the newly added component. Give the reservation a distinct, unused project name, make successful reservation a prerequisite for the remaining steps, and require a fresh membership review before whole-app release. Walkthrough (`docs/guides/command-line.md:93`) · Reservation and add checks (`crates/troll-core/src/app.rs:145`) · Whole-app removal (`crates/troll-core/src/app.rs:320`)

2. **The service-state lock and a busy port require different recovery steps.** `RUNBOOK.md:83–86` offers choosing another port for either error. `serve` acquires a lock on the **state directory** before it binds. Running init can claim a new port while the existing service keeps its startup settings and lock. Split the remedies. For lock contention, use the existing instance or stop the identified instance before starting its replacement. For a bind conflict, check the listener and select a free port. After reboot, use the actual bound address from `troll doctor` or the service log, since `--port` can override the configured value. Runbook recovery (`RUNBOOK.md:83`) · Lock before bind (`crates/troll/src/serve/mod.rs:38`) · Init’s restart notice (`crates/troll/src/wizard/mod.rs:186`) · Doctor’s bound-port report (`crates/troll/src/commands/doctor.rs:287`)

3. **A port number alone can release the wrong entry.** `README.md:71` describes `troll release 8123` as releasing a permanent claim. With neither `--if-tag` nor `--leased-at`, the CLI searches both tiers and can remove a lease that now occupies that port. `RUNBOOK.md:115` has the same problem: the configured service port is insufficient evidence that the current entry belongs to troll. The console guide repeats the unguarded cleanup at line 144. In each case, inspect the current permanent claim and use `troll release <port> --if-tag <tag>`. State that the process keeps running. README example (`README.md:71`) · Runbook teardown (`RUNBOOK.md:115`) · Console cleanup (`docs/guides/console.md:141`) · CLI release dispatch (`crates/troll/src/commands/registry.rs:297`)

4. **The README’s build command can fail before the reader reaches init.** `README.md:165–172` lists rustup and `PATH` setup. The repository correctly pins Rust `1.98.1`, but rustup’s minimal Rust toolchain does not provide the host linker required by `cargo install` on a minimal Linux system. Name the distro’s build-tool prerequisite and the need for access to the locked dependencies or a populated Cargo cache. With that prerequisite supplied, the quick start gives the reader both values needed for safe release. The output flattens `port` and `leased_at` into the top-level JSON. Quick start (`README.md:165`) · Toolchain pin (`rust-toolchain.toml:1`) · Lease output (`crates/troll/src/output.rs:25`) · Flattened lease fields (`crates/troll/src/output.rs:233`)

5. **The README demo can expose the checkout to other machines.** `README.md:66` launches Python’s unauthenticated file server with its default bind and document root. `troll with` supplies the port and inherits the working directory. A reachable network peer can read files served from the launch directory. Use the console guide’s example of binding to `127.0.0.1` and serving a dedicated demo directory. README example (`README.md:66`) · Child environment (`crates/troll/src/commands/with.rs:305`) · Loopback demo (`docs/guides/console.md:43`)

6. **Private rollout details and machine paths are tracked.** `PROGRESS.md:36` adds internal routing and a registry-folder check date. The plan explicitly places those rollout details in private notes. The base already exposes real project names and rollout status at `PROGRESS.md:22`, internal destinations and message IDs in the console handoff at lines 74–83, and maintainer home paths in the batch A review at line 756 and repeated throughout the batch E review beginning at line 101. A public repository reader can associate those details with the maintainer’s infrastructure and activity. Keep generic task status publicly, move specific rollout details to the private notes, and replace machine paths with portable references. Public author attribution and clearly marked demo paths are legitimate. The text scan found no credential matching the secret patterns checked. New progress entry (`PROGRESS.md:36`) · Plan boundary (`docs/plans/2026-11-29-troll-plan.md:9`) · Handoff (`docs/handoffs/2026-12-01-console-phase-start.md:74`) · Batch A review (`docs/reviews/2026-11-30-batch-A-review.md:756`) · Batch E review (`docs/reviews/2026-12-04-batch-E-review.md:101`)

### Other findings

- **Minor · App guards.** `docs/guides/command-line.md:109–118` uses `--force-shared` on a demo service with no dependents and describes both guards as protecting “the entry.” Use the component tag for `app remove` and the fresh app tag for `app release`. Both are printed by `troll app show`. A whole-app release refuses external dependents even with the correct confirmation name. Tags compare current contents under the lock, so a change followed by a return to the same contents can reproduce a tag. The cold-read concern about `troll check` was refuted: human output already prints both claim and lease tags, and `--tag` is correct for edits. Guide (`docs/guides/command-line.md:104`) · App tags in output (`crates/troll/src/commands/app.rs:293`) · Tag comparison and dependency check (`crates/troll-core/src/app.rs:333`) · Human check output (`crates/troll/src/commands/inspect.rs:77`) · Tag semantics (`docs/adr/0010-in-place-edits-use-entry-tags.md:30`)

- **Minor · Init and state paths.** `README.md:82–84` should carry the qualification already in `RUNBOOK.md:78–82`: plain `init --yes` can initialize a fresh installation, but an existing configuration keeps its bytes and gains no service-port claim. An existing configuration can also produce a refusal, including when its saved port is in an enabled zone. At `RUNBOOK.md:59–61`, specify that `XDG_CONFIG_HOME` selects the configuration directory, `registry_home` relocates the registry, and `XDG_STATE_HOME` selects service state. At line 113, distinguish the token and lock files that remain from `serve.status`, which graceful exit attempts to remove. README (`README.md:82`) · Existing-config branch (`crates/troll/src/wizard/mod.rs:87`) · Zone refusal (`crates/troll/src/wizard/mod.rs:277`) · Paths (`crates/troll/src/platform.rs:40`) · Status cleanup (`crates/troll/src/serve/status.rs:140`)

- **Minor · Architecture and console drift.** `ARCHITECTURE.md:35–36` promises child-exit cleanup where the code attempts it. Lines 76–77 omit the ten-second drain deadline. Lines 88–91 omit the visible-page and pause conditions and imply stack-wide editing, while the console edits individual member leases and offers group renew and release. Line 100 omits the HTTP API from the surfaces lost when the service stops. The screenshots linked from `README.md:137` and `docs/guides/console.md:20–22` lack the shipped **Refresh now** control. Update these descriptions and recapture the existing console. Architecture (`ARCHITECTURE.md:72`) · Child cleanup (`crates/troll/src/commands/with.rs:350`) · Drain deadline (`crates/troll/src/serve/mod.rs:153`) · Polling (`crates/troll/web/app.js:239`) · Stack actions (`crates/troll/web/actions.js:957`) · Refresh control (`crates/troll/web/index.html:25`)

- **Minor · Standalone release and sweep instructions need the process-running assurance.** The clearest omissions are `README.md:55,126–129`, `ARCHITECTURE.md:16–21,74–77,90–94`, the console action tables at `docs/guides/console.md:96,114–116`, and the standalone release and sweep sections in `docs/guides/json-output.md:180–195,393–401` and `docs/llm-guide-full.md:47–53`. Add the assurance at the action, including in the short agent guide and bundled skills where they tell readers to release. In the command-line sweep walkthrough, also say the live sweep recomputes eligibility and may include leases absent from the dry run. The console’s scoped sweep can limit the operation to reviewed identities. CLI sweep walkthrough (`docs/guides/command-line.md:61`) · Sweep evaluation (`crates/troll-core/src/sweep.rs:39`) · Signal boundary (`crates/troll/src/platform.rs:349`)

- **Minor · Duplicated procedures are already drifting.** `CHANGELOG.md:9` says seven failure modes and `RUNBOOK.md:76–100` has six bullets. Splitting the bind and lock cases would reconcile the count. Systemd startup is repeated in the runbook, README, console guide, and full agent guide. Keep the operational procedure in the runbook and link from the other surfaces. The cold-read concern about `printf` was refuted: the child shell reduces `\\` inside double quotes to one backslash before `printf` interprets `\n`. Changelog (`CHANGELOG.md:7`) · Runbook (`RUNBOOK.md:26`) · Child example (`docs/guides/command-line.md:48`)

### Verification and ruling

- **Correction to the brief’s HTTP receipt.** With an accepted `Host` and matching `Origin`, a missing token returns **401**. A missing or foreign `Origin` returns **403** before token validation. Both branches are explicit in the source and asserted in the pinned integration test. The JSON reference is correct. The reported 403 establishes a refusal, but the receipt as stated does not isolate the token check. The browser token guards cross-origin writes. The service trusts local clients that can read the loopback page. Request guard (`crates/troll/src/serve/api.rs:131`) · Pinned test (`crates/troll/tests/serve.rs:441`) · HTTP reference (`docs/guides/json-output.md:713`)
- **Ran:** commit resolution, pinned diff and whitespace checks, source walkthroughs, version and scope comparison, local link and anchor verification, and a tracked-text disclosure scan. I inspected the two existing console screenshots from Git blobs. All repository reads used Git objects and the review wrote no files.
- **Unavailable in this lane:** a fresh Linux installation, `just ci`, the socket-binding integration tests, live HTTP and shutdown checks, and `systemctl --user` execution. The coordinator reported 537 passing tests and clean formatting and lint at this target. The generated unit and printed commands match the runbook. Actual activation and startup after reboot remain unverified. External link destinations were outside the local link check.
- **Runtime:** Hexe dispatched `gpt-6.2-sol`. The provider model identity, reasoning effort, and review seat were unavailable to this lane.

**Before gate G2:** correct the six blockers, validate the fixes on the resulting pinned candidate, spell out the request headers in the HTTP receipt, and obtain the coordinator’s ruling from both independent reviews. The clean-Linux install-and-lease walkthrough should be part of the focused validation.

---

## Mechanical review — Ari `gpt-6-luna` at max effort, verbatim

## Cold-read note

At that point I had resolved base `367c22a` to `367c22ab3d288f15945557ef89b7f4d2e979a771`, read target `025ec3669a3b57e6f832c8da7f803b22530499cd`, and read its full diff across `.claude-plugin/marketplace.json`, `ARCHITECTURE.md`, `BACKLOG.md`, `CHANGELOG.md`, `Cargo.lock`, `Cargo.toml`, `PROGRESS.md`, `README.md`, `RUNBOOK.md`, `VERSION`, `docs/guides/command-line.md`, and the Claude/Codex plugin manifests.

Independent first pass: the README appears to provide a direct fresh-checkout → install → init → lease → release path and tells the reader to use their own returned port and timestamp. The changed release and sweep passages mostly say the process keeps running. I saw no obvious host, user path, credential, or private value in the displayed diff. I flagged `troll init --yes`, the complete command syntax/defaults, and the “all paths are documentation/version metadata” boundary for source verification; I saw no Rust-file change in the diff.

## After reading the rest

### 1. Documentation matches code — Mostly; one blocking mismatch and two minor inaccuracies

- **Blocking — `README.md:82-86`:** “Use `troll init --yes` for defaults in scripts” omits that an existing configuration is kept unchanged. With an existing config missing `service_port`, `init --yes` does not add one, so a subsequent `troll serve` without `--port` can fail. `cli.rs:56-63` says the flag keeps existing configuration; `wizard/mod.rs:94-100` returns early with that configuration kept. The accurate caveat is in `RUNBOOK.md:79-82` and `docs/guides/json-output.md:30-35`. **Fix:** qualify the README: `--yes` writes defaults on a fresh installation and preserves existing configuration, including missing fields.

- **Minor — `README.md:41`:** It presents seven days and `20000–24999` as fixed lease limits. Both are defaults: `lease_max` and `lease_range` are configurable (`crates/troll-core/src/config.rs:255-264`); policy validation requires positive durations and a default no greater than the configured maximum (`crates/troll-core/src/lease.rs:81-97`). **Fix:** label the maximum and range as defaults.

- **Minor — `RUNBOOK.md:72`:** “A sweep removes reclaimable registry entries” could include permanent claims. The implementation sweeps only `registry.lease` (`crates/troll-core/src/sweep.rs:78-97`). **Fix:** say “reclaimable lease entries.”

The other command syntax, flags, defaults, paths, environment variables, exit codes, tool names, routes and request guards I checked match the target source. I found no source change to explain a changed behavior.

### 2. Overclaims — Mostly accurate, with a tag overstatement and an ambiguous lease-state summary

- **Minor — `docs/guides/console.md:68-70`:** “A change to those contents changes the tag” states a guarantee the implementation cannot strictly make. Tags are 64-bit FNV-1a fingerprints; the source calls FNV-1a a change detector, not a security primitive (`crates/troll-core/src/edit.rs:233-238`). The comparison protects against ordinary stale edits, not authentication or collision-proof detection (`edit.rs:117-121`). **Fix:** describe tags as non-cryptographic stale-change detectors.

- **Minor — `docs/llm-guide-full.md:275`:** “reclaimable is silent and expired or has a dead holder PID” can be read as allowing reclamation solely because the holder PID died. The source always checks the listener: a listening lease is `Overdue` if expired or `Active` if not (`crates/troll-core/src/lease.rs:487-503`). **Fix:** state explicitly that the port must be silent and the lease must be expired or have a known-dead holder.

The guide’s earlier sweep summary at `docs/llm-guide-full.md:221` is accurate: a dead holder permits early reclamation only for a silent lease. The source also confirms that leases reserve registry entries; they do not reserve OS sockets.

### 3. Process policy — Code behavior is intact; some standalone operational guidance omits it

The source removes registry records on release and sweep; it contains no process-stop action in those paths (`crates/troll-core/src/ops.rs:234-255`, `app.rs:319-369`, `sweep.rs:78-97`). The README, runbook and command-line guide state the process behavior clearly.

**Minor — `docs/guides/json-output.md:182-199,393-401`, `docs/guides/console.md:96,114-116`, `docs/llm-guide.md:25,34`, and `docs/llm-guide-full.md:49-53,98-99,223`:** These describe manual release actions and their results without saying that a running process continues. An operator or agent reading only these sections could mistake registry release for process shutdown. The full guide does say “Sweep never stops a process” at line 107. **Fix:** add an explicit sentence to the manual release and sweep sections that these operations change registry state and leave processes running.

### 4. README acceptance — Met

A contributor with a fresh checkout can install rustup, put Cargo’s bin directory on `PATH`, install from the checkout with `cargo install --path crates/troll --locked`, run interactive `troll init`, take a JSON lease, and release it using their own returned port and `leased_at`. The `--yes` caveat above affects scripts with an existing configuration, not this interactive fresh-install path.

### 5. Private or machine-specific content — Fail, blocking

- **Blocking — `README.md:21-25` and `docs/plans/2026-11-29-troll-plan.md:42`:** The README’s exact ledger counts are from the actual machine inventory; the plan explicitly calls them counts from “the machine that prompted troll.” The plan also names two of the actual fixed services running on that machine, with their port numbers. **Fix:** remove the real inventory or replace it with clearly synthetic data. These README and plan details predate Batch F.

- **Blocking — `PROGRESS.md:36`:** The new Batch F progress line exposes rollout status, two other fleet projects by name, and a registry-folder check deadline. The plan says this maintainer rollout is kept in private notes (`docs/plans/2026-11-29-troll-plan.md:9,218`). `PROGRESS.md:22` already contains related details. **Fix:** keep only public task status in tracked progress and move rollout details to ignored local notes.

- **Blocking — `docs/handoffs/2026-12-01-console-phase-start.md:74-89`:** This tracked handoff contains internal message destinations and session IDs, named external projects, a live registry-check schedule and details about the maintainer’s installed service and registry. **Fix:** remove the private operational details from tracked material; retain only public, aggregate progress.

- **Blocking — `docs/reviews/2026-12-04-batch-E-review.md:101,103,105,125` and `docs/reviews/2026-11-30-batch-A-review.md:756`:** These contain actual absolute paths under `/home/<user>` (the Batch E review has 44 matching lines). **Fix:** replace host-specific paths with repository-relative paths or commit-pinned Git references.

I did not find a token or credential in the document samples I checked. The blockers above are machine inventory, private planning and host-path disclosures.

### 6. Internal consistency — Mostly; privacy and wording issues remain

The `init --yes` wording conflicts across the README, runbook and JSON reference; see question 1. The release/process omission also appears in the standalone JSON, console and agent guidance; see question 3. The runbook’s “registry entries” sweep wording is broader than the lease-specific wording elsewhere.

I found no missing internal file or anchor in the changed-doc links I checked. The duplicated lease defaults in the README and reference should be labeled as defaults in both places.

### 7. Version coupling — Pass

All required values are `0.0.60`: `VERSION`, workspace `Cargo.toml`, the `troll`, `troll-core` and `troll-probe` entries in `Cargo.lock`, and the marketplace, Claude and Codex plugin manifests.

### 8. Scope — Pass

The target diff changes 13 paths. It contains documentation and version metadata only: no `.rs` file, HTTP route, registry logic or dependency change. The metadata diff is version-only. `git diff --check` produced no errors.

## Checks and ruling

I used Git-object reads only: `git rev-parse`, `git diff`, `git show` and `git grep`. I did not read the working tree, edit files, touch `.git/`, build or run tests. The three loopback integration tests were unavailable under the sealed sandbox restriction. The host `just ci` and runtime results in the brief are coordinator-reported, not independently verified here.

The runbook’s systemd commands match the commands emitted by `troll setup service` in source. Actual `systemctl --user` operation remains unverified, as the brief states; I found no wording that depends on a different observed behavior.

**Batch F cannot be ruled.** Outstanding blockers are the README’s `init --yes` caveat and the tracked private/machine-specific disclosures listed under question 5. Several minor documentation fixes are also reported above.

**Model:** `gpt-6-luna`. **Effort:** not exposed by the runtime.
