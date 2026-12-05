# Handoff — 2026-12-01: web console phase started

Written by the coordinator session at the maintainer's order to write full
handoffs before tokens run out. Private coordination notes for this machine
are in the git-ignored `docs/handoffs/2026-12-01-console-phase-start.local.md`.

## Resuming

Resume only on the maintainer's word; the 2026-12-01 order is "finish running
jobs, start nothing new". The start line itself is the maintainer's local
tooling and lives in the git-ignored companion beside this file.

Whatever launches it, resolve the checkout first — `git rev-parse
--show-toplevel` from inside the checkout you mean prints it — because every
later instruction in this handoff acts on that repository, and a launcher's
working-directory option decides which one it is.

Instructions for the orchestrator:

- Read `CLAUDE.md`, `CLAUDE.local.md`, the private companion file named
  above, and the plan (`docs/plans/2026-11-29-troll-plan.md`: decisions
  D14–D17 and phase 4W) before dispatching anything.
- You coordinate; separate lanes build and review. One task per lane, each in
  its own worktree under `../troll_lanes/<name>`, locked with owner, task,
  date and state. Which lanes those are is in the maintainer's private
  companion file. Every brief names every file the change forces (see Gotchas)
  and ends with the lane's gate commands.
- Do **not** start at "Next steps" step 1 below: steps 1 to 3 are historical,
  as the note on that section says, and step 4 is the only live one. Read
  `PROGRESS.md` and `HANDOFF.md` for where the work actually stands and start
  from there. Then run tasks back to back; stop only at the gates the plan
  keeps (a deep review on a security-floor task, a blocking finding, anything
  on the maintainer's approval list). Gate G3, the page design, was approved on
  2026-12-04.
- Never stop or signal a process from troll's code — the one exception is
  `troll with` passing a stop signal it received to its own child, ADR 0004,
  and it is strict. Never add a dependency without a vetting note, never put
  platform code in `troll-core`, never put anything machine-specific or
  private in tracked files.

## Update 2026-12-04, later

- Task 4.6's deep review ruled **Does not hold** on one finding: a blank
  optional zone reason made the whole registry unreadable (the coordinator's
  brief had said 1–120 characters; the plan says optional, 120 max). Fixed in
  fix round 1 and merged as **0.0.45** with the planner's plan patch (console
  phase marked approved; example registry says `schema = 2`). Host `just ci`
  green, 422 tests. Rulings: `docs/reviews/2026-12-04-task-4.6-deep-review.md`.
- The maintainer's standing order of 2026-12-04: the coordinating session
  orchestrates only, with all development and review in separate lanes; run
  hygiene before starting; builds wait until the working filesystem has the
  free space required for this machine. Which lanes, and the free-space
  figure, are in the maintainer's private notes.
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
  slices (a mechanical seat and the Strong tier's deep seat, both named with
  their models in the review record), four fix rounds and three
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
  one directory. Preserve logs, reports, registries and anything git cannot
  give back before removing anything.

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
> inside it. **Inventory the directory itself, recursively and by entry, not
> by file** — `find -P "$verified_target" -print`, which lists every entry at
> every depth without following symlinks. `-type f` is not enough: it hides a
> symlink, a directory and a socket, any of which the cleanup would remove. A
> `git status` run is not
> an inventory — it reports what differs plus untracked and ignored entries,
> never a clean tracked file, and it says nothing at all about a directory
> outside the checkout. Use git only to classify what the listing found, and
> only for paths inside the checkout. Read the listing and move anything the
> toolchain cannot regenerate out of the directory first — a log, a report, a
> lane's own evidence, an `.env`, a local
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
> for a current service. For a lane, this project's own requirement is that
> nothing leaves a worktree or a branch that git cannot give back, and that is
> established by checks you run, never by a command's own refusal. What each
> command below removes, and what it refuses, is defined by git: see
> `git-worktree(1)`, `git-branch(1)`, `git-config(1)`, `git-reflog(1)` and
> `git-status(1)`.
>
> **The worktree.** Use `git worktree list --porcelain` to verify the exact
> worktree and branch. Then take the inventory in **two** steps, because
> neither command alone gives it:
>
> - `git status --short --ignored --untracked-files=all` for what has changed
>   and for untracked and ignored entries. The last flag is there because of
>   how `git-status(1)` reports the contents of an untracked or ignored
>   directory; without it such a directory can hide what is inside it.
> - `git ls-files` for the tracked files themselves. A clean tracked file
>   appears in no status output, so a status listing is not an inventory of
>   what the worktree holds — only of what differs.
>
> Whatever is in the worktree and not in git exists only there, and
> `git-worktree(1)` states what removal takes with it. So anything that is not
> regenerable build output — an `.env`, a local registry or database, a log, a
> report, a modified tracked file — is committed, copied outside the worktree,
> or set aside **before** you remove it. Confirm the commits are reachable from
> a branch or tag and that the worktree is idle, then run
> `git worktree remove` without `--force`. A refusal is the check working:
> answer it by preserving whatever it is protecting, never by forcing past it —
> which is also what rule 13.3 requires.
>
> **The branch.** Separately resolve the exact `refs/heads/` ref, confirm its
> tip and commits are reachable from another local branch or tag, and check
> that no worktree uses it. Establish that reachability yourself —
> `git for-each-ref --contains <branch> refs/heads refs/tags` and
> `git merge-base --is-ancestor <branch> main` — and treat `git branch -d` as
> the last step rather than the proof. The condition `-d` tests is stated in
> `git-branch(1)`, and it is a different question from whether the work
> survives, so neither its refusal nor its consent answers the one you need to
> ask. Never reach for `-D` to get past a refusal.
>
> Two things are easy to want back once the ref is gone. If you need the
> branch's own record of where it has been, read `git reflog <branch>`
> **before** deleting it; and if you may recreate the branch, note its
> settings first with `git config --get branch.<name>.remote` and `.merge`.
> Use those exact keys: `git-config(1)` says which lookups read their argument
> as a pattern, and a branch name can contain characters a pattern would treat
> as syntax.

- The 4.6 development lane (background). Teardown if it must be abandoned:
  let it exit; then, after checking the worktree is the lane's own and holds
  nothing unpushed you want, `git worktree unlock ../troll_lanes/4.6-core`,
  `git worktree remove ../troll_lanes/4.6-core` (add nothing like `--force`
  without the maintainer), `git branch -D lane/4.6-core` only if its work is
  discarded on purpose.
- troll's own service on the maintainer's machine (user unit
  `troll.service`); see the local notes. Stop with
  `systemctl --user stop troll.service`.
