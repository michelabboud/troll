# Handoff — 2026-12-01: web console phase started

Written by the coordinator session at the maintainer's order to write full
handoffs before tokens run out. Private coordination notes for this machine
are in the git-ignored `docs/handoffs/2026-12-01-console-phase-start.local.md`.

## Resume with hexe-orc

Start line (run only on the maintainer's word; the 2026-12-01 order is
"finish running jobs, start nothing new"). Resolve `<checkout>` to the troll
checkout you mean before running it — `git rev-parse --show-toplevel` from
inside that checkout prints it — because `-C` decides which repository every
later instruction in this handoff acts on:

```sh
hexe-orc -C <checkout> -n troll-console docs/handoffs/2026-12-01-console-phase-start.md
```

Instructions for the orchestrator:

- Read `CLAUDE.md`, `CLAUDE.local.md`, the private companion file named
  above, and the plan (`docs/plans/2026-11-29-troll-plan.md`: decisions
  D14–D17 and phase 4W) before dispatching anything.
- You coordinate; Ari lanes build and review. One task per lane, each in its
  own worktree under `../troll_lanes/<name>`, locked with owner, task, date
  and state. Every brief names every file the change forces (see Gotchas)
  and ends with the lane's gate commands.
- Do **not** start at "Next steps" step 1 below: steps 1 to 3 are historical,
  as the note on that section says, and step 4 is the only live one. Read
  `PROGRESS.md` and `HANDOFF.md` for where the work actually stands and start
  from there. Then run tasks back to back; stop only at the gates the plan
  keeps (a deep review on a security-floor task, a blocking finding, anything
  on the maintainer's approval list). Gate G3, the page design, was approved on
  2026-12-04.
- Never stop or signal a process from troll's code, never add a dependency
  without a vetting note, never put platform code in `troll-core`, never put
  anything machine-specific or private in tracked files.

## Update 2026-12-04, later

- Task 4.6's deep review ruled **Does not hold** on one finding: a blank
  optional zone reason made the whole registry unreadable (the coordinator's
  brief had said 1–120 characters; the plan says optional, 120 max). Fixed in
  fix round 1 and merged as **0.0.45** with the planner's plan patch (console
  phase marked approved; example registry says `schema = 2`). Host `just ci`
  green, 422 tests. Rulings: `docs/reviews/2026-12-04-task-4.6-deep-review.md`.
- Michel's order of 2026-12-04 (relayed on the roundtable): Claude
  orchestrates only, all dev and review on `ari-*` profiles through hexe; run
  hygiene before starting; builds wait until the working filesystem has the
  free space the maintainer's private notes set for this machine.
- Task 4.7, apps and stacks (core, app range, `troll with --group`), merged
  as **0.0.46**. The `troll app` and `troll env` commands and
  `lease --group` are task 4.9's (the plan lists them there too).
- Task 4.8, red-zone enforcement, merged as **0.0.47** (host gate 460 tests).
- Task 4.11, the console design, merged as **0.0.48**
  (`docs/design/2026-12-04-console-design.md` and the mockup, also published
  as a private page for the maintainer). **Gate G3 is open:** the maintainer
  approves or marks up the design before task 4.12. Coordinator's
  recommendations on its three questions are at the end of the design file
  (group renew and release routes, no stack edit; `force_shared` on component
  removal; `[::1]` links).
- Task 4.9, command line and MCP, merged as **0.0.49** (host gate 477 tests).
- Task 4.10, HTTP routes, deep-reviewed (Does not hold; two findings fixed,
  rulings in `docs/reviews/2026-12-04-task-4.10-deep-review.md`) and merged
  as **0.0.50**.
- **Gate G3 approved** by the maintainer on 2026-12-04, with the three
  recommendations as rulings.
- Task 4.12, the page, browser-checked on the host (Playwright, seeded
  registry), deep-reviewed (Does not hold; one blocker and four smaller items
  fixed, one downgraded to the backlog, one ruled not a defect; rulings in
  `docs/reviews/2026-12-04-task-4.12-deep-review.md`) and merged as
  **0.0.51**.
- Task 4.13, docs and skills (console guide, HTTP reference, README with
  screenshots from a demo registry, skills naming all ten MCP tools), merged
  as **0.0.52**.
- Batch D (tasks 4.6–4.13 and the 0.0.42 port change), reviewed in three
  slices by Ari (Luna mechanical, Sol deep), four fix rounds and three
  focused reviews; **ruled 2026-12-04** and merged as **0.0.53**
  (`docs/reviews/2026-12-04-batch-D-review.md`). The planner's section 3.5
  patch is applied with it.
- Letters sent 2026-12-04 for tasks 4.4 (the ports rule text) and 4.5 (two
  harnesses that write claim files). Each closes on an acknowledgement; 4.5 also
  needs a week with no new claim files. **The recipients, their addresses, the
  message identifiers and the acknowledgement route are in the maintainer's
  private rollout record** — see the git-ignored `CLAUDE.local.md` for its
  path. Do not copy them back into a tracked file.
- Acknowledged 2026-12-04 by both 4.5 recipients: one already binds port 0 and
  writes no claim files, the other has no claim file and its fix waits on the
  maintainer's go. Task 4.5's verification window and the saved folder listing
  to compare against are recorded privately. Task 4.4: the playbook session
  could not read the shared channel, so the text went to it directly, and it
  will put the rule change to the maintainer.
- 0.0.53 was installed and checked on the maintainer's machine with his
  approval (2026-12-04): the service came back, the health check and
  `troll doctor` passed, and the page and its Origin rule were verified. A
  copy of the registry was saved before the install. What was installed
  where, and the state that machine was in, are in the maintainer's private
  record.
- Next: task 5.1 (docs), then 5.2 (release gate G2: the maintainer's high
  deep review, then `v0.1.0`).

## Update 2026-12-04

- Task 4.6 harvested, gated (host `just ci` green, 419 tests), merged as
  **0.0.44** (`9e71832`, `checkpoint/0.0.44`); its worktree and branch are
  removed. Its **deep review is running** (review folder
  `../troll_lanes/reviews/4.6-core-9e71832/`, writes `review.md`). Next:
  rule on it; then task 4.7, apps and stacks.
- The working filesystem was short of space from growth outside troll. See the
  superseding note under Gotchas before removing any build output: resolve the
  exact output directory, confirm it is idle and regenerable, and remove that
  one directory. Logs, reports, registries and anything git cannot give back
  stay in place.

## Repository state

- Branch `main`, last commit `2f7a2ae` ("web console phase approved"),
  pushed. Version **0.0.43** (`checkpoint/0.0.43`). The handoff commit itself
  follows on `main`.
- Rulesets on GitHub: `main` refuses force pushes and deletion; `v*` and
  `checkpoint/*` tags are immutable; pull requests merge with a merge commit
  only. Secret push protection is on.
- One lane branch is open: `lane/4.6-core` in the worktree
  `../troll_lanes/4.6-core` (locked, owner `claude-coordinator`), cut from
  `2f7a2ae`, **uncommitted work in progress** (see below).

## Verified done

- Phases 1–3 and tasks 4.1–4.2, all reviewed; batch B ruled by the maintainer
  on 2026-11-30 after seven fix rounds (`docs/reviews/2026-11-30-batch-B-review.md`).
- Task 4.3 (the maintainer's own migration) done 2026-11-30.
- 0.0.42: troll's service port suggestion starts at 7201 (ADR 0009). Host
  `just ci` green, 404 tests. **Not yet reviewed** (it was meant as a small
  batch C); fold it into the batch D review of the console phase.
- 0.0.43 and `d744d9f`/`2f7a2ae`: the plan revision for the web console with
  app groups (phase 4W: tasks 4.6–4.13, decisions D14–D17, gate G3),
  **approved by the maintainer on 2026-12-01**. The plan file's header still
  says "draft"; the planner was asked to flip it, `PLAN.md` already says
  approved.
- PR #1 (quick start and ideas) merged as `395a863`.

## In progress

- **Task 4.6, console core** (registry schema 2, in-place edit with an entry
  tag, `web`, `component`, `group`, zone model; ADRs 0010–0012). Dispatched
  to a development lane with the brief kept by the coordinator; the first run
  stopped correctly on a file-boundary gap (`troll-core/src/lease.rs`), the
  brief was corrected and the lane re-dispatched. Its result is uncommitted
  in `../troll_lanes/4.6-core`.

## Next steps, in order

> **Steps 1 to 3 are historical (noted 2026-12-05).** Do not dispatch from
> them. Task 4.6 landed at `checkpoint/0.0.44`, its deep review was ruled and
> its blocking finding fixed at `0.0.45`, and tasks 4.7 to 4.13 are all done;
> batch D was ruled on 2026-12-04 and merged at `0.0.53`. Gate G3, the
> maintainer's approval of the page design, was given on 2026-12-04. Step 4 is
> the only live one, and `PROGRESS.md` and `HANDOFF.md` carry its current
> state: task 5.1 is done, batch F is unruled and still in review,
> letter 4.4 is awaiting a response and 4.5 is in its verification window, and
> gate 5.2 / G2 and `v0.1.0` follow the ruling. Read those two files for where
> things stand, not this list.

1. When the 4.6 lane returns: read its diff, run the host gate (`just ci`,
   which includes the socket, signal and terminal tests the lane sandbox
   cannot run), commit on `lane/4.6-core`, merge with `--no-ff`, bump the
   version (below), tag `checkpoint/<VERSION>`, push.
2. Task 4.6 is on the security floor: a deep review of that commit before
   4.7 builds on it.
3. 4.7 apps and stacks → 4.8 red zones → 4.9 CLI and MCP and 4.10 HTTP
   (parallel lanes) → 4.11 design pass, **gate G3: the maintainer approves the
   page design** → 4.12 the page → 4.13 docs and skills, then the batch D
   reviews (include the 0.0.42 change).
4. Then 4.4 and 4.5 (maintainer rollout letters), 5.1 docs, 5.2 release gate
   G2 and `v0.1.0`.

## Gotchas

> **Editorial note (2026-12-05).** This note supersedes **every** cleanup
> instruction in this handoff — the one below and the one under "Update
> 2026-12-04" — because neither establishes what it would remove.
>
> Resolve the exact Cargo output path first (normally `target/` under the
> checkout you mean). Confirm that directory is idle and that no build or test
> is running in it.
>
> Then take an inventory of that directory before cleaning anything, because
> `cargo clean --target-dir` removes the whole directory and makes no
> distinction between what the toolchain can rebuild and what someone left
> inside it. `git status --short --ignored --untracked-files=all -- <the
> verified directory>` lists what is there without collapsing it to one line.
> Read that list and move anything the toolchain cannot regenerate out of the
> directory first — a log, a report, a lane's own evidence, an `.env`, a local
> registry or database. Only once the inventory shows nothing but build output
> does `cargo clean --target-dir <the verified directory>` remove exactly what
> it is meant to.
>
> With that done, it leaves everything else in place: the registry and its
> backups, logs, reports, review records, any `.env` or local database, every
> git-ignored file outside that directory, and every process on the machine.
> If you cannot establish that a directory is regenerable build output, leave
> it and say so.

- **Version bump touches five files:** `VERSION`, line 8 of the root
  `Cargo.toml`, `integrations/claude-code/.claude-plugin/plugin.json`,
  `integrations/codex/.codex-plugin/plugin.json`,
  `.claude-plugin/marketplace.json`; then `cargo update -w --offline -q`.
  Tests fail if any differ.
- **Two different "schema" numbers:** 4.6 moves the registry *file* to schema
  2; every JSON *reply* envelope stays `"schema": 1`.
- **Lane briefs must name every file a change forces**, including production
  constructors of any struct that gains a field (grep `Name {` across all
  crates) and tests that assert a changed string.
- **Disk was tight:** reclaim the main build output after each gate by the
  superseding note below, and measure host load before a build, reading it as
  a factor of the machine's core count rather than an absolute number. The
  bands for this machine are in the maintainer's private notes.
- Lanes in the sandbox cannot run `--test commands`, `serve`, `mcp` or
  `with`; the coordinator runs those on the host.

## Left running

> **Editorial note (2026-12-05).** The teardown commands below are historical.
> Use the runbook's [verified unit stop procedure](../../RUNBOOK.md#stop-a-systemd-user-service)
> for a current service. For a lane, use `git worktree list --porcelain` to
> verify the exact worktree and branch. List its tracked, untracked **and
> ignored** files — `git status --short --ignored --untracked-files=all`,
> because without the last flag an ignored directory collapses to one line and
> hides what is inside it. `git worktree remove` deletes ignored files
> silently, so anything there that is not regenerable build output — an
> `.env`, a local registry or database, a log, a report — must be preserved or
> set aside **before** you remove the worktree. A modified tracked file is the
> same case: its changes exist only in that worktree, and removal takes them
> with it, so commit them, or copy them somewhere outside the worktree, before
> you remove anything. `git worktree remove` refuses while a tracked file is
> modified, and that refusal is the check working — answer it by preserving
> the change, never by adding `--force`. Confirm its commits are reachable
> from a branch or tag and that the worktree is idle, then use
> `git worktree remove` without force. It deletes that one directory and the
> worktree's administrative entry; the branch, every commit on it, every other
> worktree, the main checkout and every process stay as they are.
>
> Before deleting the branch, separately resolve the exact `refs/heads/` ref,
> confirm its tip and commits are reachable from another local branch or tag,
> and check that no worktree uses it. Then `git branch -d` removes that one
> local ref, its reflog, and the local `branch.<name>` configuration section
> if the branch has one — its upstream, merge and rebase settings. The commits
> stay reachable through whatever else names them, and the remote's own
> branch, every tag and every other local branch are untouched. The reflog and
> the configuration are the parts worth noticing: if you need the branch's own
> record of commits it moved away from, read `git reflog <branch>` first, and
> if you may recreate the branch, note its settings before deleting it —
> `git config --get branch.<name>.remote` and `.merge`, by exact key, because
> a branch name can contain characters a pattern match would treat as regular
> expression syntax.
>
> **Read a refusal for what it is.** `git branch -d` refuses when the branch
> is not merged into its upstream — the one that configuration names, when it
> resolves — or into `HEAD` when there is no resolvable upstream. That is not
> the same question as whether the work survives. A tag or
> another branch can hold every commit and `-d` will still refuse, and a
> pushed branch its upstream merged will be deleted even though the default
> branch never took it. So establish reachability yourself with
> `git for-each-ref --contains <branch> refs/heads refs/tags` and
> `git merge-base --is-ancestor <branch> main`, and treat `-d` as the last
> step rather than the proof. Never reach for `-D` to get past a refusal.

- The 4.6 development lane (background). Teardown if it must be abandoned:
  let it exit; then, after checking the worktree is the lane's own and holds
  nothing unpushed you want, `git worktree unlock ../troll_lanes/4.6-core`,
  `git worktree remove ../troll_lanes/4.6-core` (add nothing like `--force`
  without the maintainer), `git branch -D lane/4.6-core` only if its work is
  discarded on purpose.
- troll's own service on the maintainer's machine (user unit
  `troll.service`); see the local notes. Stop with
  `systemctl --user stop troll.service`.
