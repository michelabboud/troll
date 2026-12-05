# Handoff — 2026-12-05, registry fix written, work paused

Written for a fresh session with no prior context. **The maintainer stopped
work on this repository on 2026-12-05.** Nothing below is to be resumed until
he says so.

**Where we are in three lines.** Gate G2's first and most serious finding has a
decided fix (ADR 0019, committed) and an implementation on a pushed lane
branch, but nobody has validated that implementation against source and the
full gate has not run on it. Nothing of it is on `main`. The other five G2
findings, batch R1's owed reviews and the rest of the console redesign are
untouched since the previous tape.

The previous tape still holds the detail of all six gate findings and is not
superseded on those: `docs/handoffs/2026-12-05-gate-G2-failed-handoff.md`.

## Exact state

| | |
|---|---|
| `main` | the commit that adds this tape, on top of `92325c6` (ADR 0019); pushed with it |
| Version | `0.0.79`, unchanged. ADR 0019 and this tape are records inside task G2-1, which is open; its close-out carries the bump |
| Last green gate | `0.0.79`: 26 suites, 541 passed, 0 failed, exit 0. **`target/` was removed since** (below), so the next gate is a cold build |
| Tags | latest `checkpoint/0.0.79`; `gate/0.0.77` marks the candidate G2 rejected. **No `v*` tag** |
| Dev mode | mvp |
| Open batches | **R1**, unruled — console tasks 8.2 and 8.3, merged unreviewed (ADR 0018) |
| Left running | nothing |

### Branches

| Branch | Tip | Pushed | State |
|---|---|---|---|
| `main` | this tape's commit | yes | as above |
| `lane/g2-1-registry-home` | `04594ad` | yes | **the registry fix, unvalidated and ungated** — see below |
| `redesign/r1` | `cd11391` | yes | still cut at `307bcfa`, inside batch F; needs a re-cut or rebase before use |
| `lane/r1-8.2`, `lane/r1-8.3` | | yes | merged into `main` at 0.0.79 |

### Worktrees

- `troll_lanes/g2-1-registry-home` → `lane/g2-1-registry-home`, locked
  **`state=paused`**, `why=` and `head=04594ad` in the lock reason. Its
  working tree is clean; everything is in the commit.
- `troll_lanes/redesign-r1` → `redesign/r1`, locked `state=running`, but no
  process works in it. It waits on the re-cut decision below; it was not
  re-locked because work stopped.

Plain directories beside them, not worktrees: `troll_lanes/reviews` (batch D–F
reviewer evidence), `troll_lanes/reports` (lane evidence, including
`2026-12-05-task-g2-1/` below), `troll_lanes/vendor-src`.

## Task G2-1 — the registry home fix

### What is decided

ADR 0019, `docs/adr/0019-resolve-the-registry-home-once-per-transaction.md`,
the maintainer's decision of 2026-12-05 ("canonicalise once"): a store
operation resolves the registry home once on entry and performs every later
step — the lock, the read, staging, publication, the directory sync — on the
resolved path. It supersedes one sentence of ADR 0001 and states plainly what
it does not guarantee, because a resolved path is not a directory handle. Which
path appears in an error is fixed by two existing tests, not by preference.

### What the lane says it did — not yet checked by anyone

On `lane/g2-1-registry-home` at `04594ad`, two files:
`crates/troll-core/src/store.rs` (61 lines) and
`crates/troll-core/src/store_tests.rs` (62 lines). The lane reports:

- `Store::load` and `Store::update` resolve once and use the resolved path
  throughout; an absent home still loads as empty.
- Two regression cases pause an update at `AfterChange` and at
  `AfterRegistryStaged`, change the home symlink to a second populated home,
  and assert that home's registry and backup are unchanged. **On the unfixed
  store both failed on that assertion** (`0 passed; 2 failed`), and with the
  fix both pass.
- `store_tests.rs:962` and `crates/troll/tests/commands.rs:1600` — the two
  tests that fix which path an error names — pass unedited.
- One existing fixture changed: the lock-contention test (`store_tests.rs:692`)
  now passes the home to the private lock helper, whose signature changed.
- Format and Clippy clean. A filtered workspace run: 26 suites, 522 passed,
  5 failed, 16 excluded. The five are `troll with` signal tests, and the lane
  reports they fail identically on the unfixed source in its sandbox.

The evidence is outside the repository, in
`troll_lanes/reports/2026-12-05-task-g2-1/`: the unfixed and fixed regression
logs, the workspace and Clippy logs, the host load before each build, source
snapshots taken before the edit (`store.before.rs`, `store_tests.before.rs`),
the dispatch receipt, and both briefs.

### What must happen before this lands — in order

1. **Read the diff against source**, `92325c6..04594ad`, with ADR 0019 beside
   it. Check that nothing after the resolution step reads the configured home
   again, and that the lock is taken under the resolved path.
2. **One oddity in the lane's report, already explained.** It says both
   regression cases "were already present at dispatch". They were: the
   dispatch before it, which the provider refused after 172 seconds, had
   written them before it was stopped. Checked by the coordinator before
   pausing — the lane's `store_tests.before.rs` snapshot differs from `main`
   at `92325c6` (four uses of `AfterRegistryStaged` against three), while its
   `store.before.rs` is byte-identical to `92325c6`. So the recorded pre-fix
   failure ran against the unfixed store, and the proof stands. Read the test
   itself as part of step 1, since no one has yet.
3. **Run the full gate on the host**, `CARGO_NET_OFFLINE=true just ci`, in the
   lane worktree. It cannot run inside the lane's sandbox, which blocks sockets
   and `troll serve`. Measure the host first. Cold build.
4. **Prove or disprove the five `troll with` failures on the host.** The host
   gate was green at 0.0.79, so they are expected to pass there; if they do
   not, they are a regression from this change until shown otherwise.
5. **Amend three published sentences** that describe the old per-access
   resolution: `RUNBOOK.md:21`, `RUNBOOK.md:216`, and `RUNBOOK.md:306–307` —
   the third was found by the lane. State what troll now does; delete rather
   than reword anything that infers a consequence (the project's `CLAUDE.md`).
6. **Close the task**: `CHANGELOG.md`, `PROGRESS.md`, `PLAN.md`, the gate G2
   row in `BACKLOG.md`, `VERSION` to 0.0.80 with its coupled files, merge the
   lane into `main` as a true merge commit, `checkpoint/0.0.80`, push. Then
   remove the merged worktree through git.

Gate G2 finding 1 is then fixed but not *ruled*: the re-run of the gate, at the
depth that found it, is what rules it.

## Everything else still open

From the previous tape, unchanged: G2 findings 2–6 (the MCP positional-array
wrapper, the importer's missing live-in-range report, the 1,000-entry timing
check, the disclosure items, the five published claims), the plan revisions for
D4, D6, D8, D12, D14, D15, D17 and the threat sketch, a fresh gate, and only
then `v0.1.0`. Batch R1 owes its mechanical and deep review and 8.2's
task-level deep review. The two console screenshots predate the palette change.

**The console redesign is mostly unbuilt.** On `main`: six palettes with no
picker (four are unreachable), and the clearer release dialogs. Not built:
cards instead of tables, the Cards / List switch, icon actions, the lease
countdown meter, CSS 3D depth, the theme picker and the browser test tooling.

## Decisions owed by the maintainer

1. **The rest of the console redesign — before v0.1.0, or after.** Asked on
   2026-12-05 and not answered. ADR 0017 says after; the coordinator recommends
   keeping it after the registry fix at least, because task 9.1 rewrites how
   the page renders and would put a second large unreviewed change into a
   candidate that has already failed its gate.
2. **Disk.** The working filesystem is below the maintainer's 3 % floor and
   nothing left inside this project can fix it (below). Asked whether to clear
   two other projects' build caches; not answered.
3. **Finding 4** — build the 1,000-entry timing check now, or move it out of
   this release explicitly.
4. **Finding 5's disputed item** — whether a model name in an authorship line
   outside `docs/reviews/` is a disclosure problem.
5. **`redesign/r1`** — re-cut from the current `main`, or rebase.
6. **A configuration note of his own** that no longer matches his machine and
   decides how the Top-tier reviewer seat is reached; recorded in his local
   notes.

Finding 1's approach is **decided** and is no longer on this list.

**A conditional authorization that was not used and does not carry forward.**
On 2026-12-05 the maintainer agreed that if the development lane's provider
refused the brief a second time, the task could move to the Strong-tier Claude
seat. The provider did not refuse again, so the move never happened. The
authorization covered that one case; it is not a standing change to who builds
on this project.

## Gotchas this task paid for

- **A lane sees its branch's committed tree, nothing else.** The first dispatch
  could not read ADR 0019 because the coordinator had written it and not
  committed it. Commit every document a brief names before dispatching.
- **A linked worktree's git metadata is outside a sandboxed lane's writable
  root.** `.git` in a worktree is a file pointing into the main repository's
  `.git`, so the lane cannot commit, stage or stash. The coordinator commits.
  Prove a regression test fails by writing it first and running it before the
  fix — that needs no git and is a stronger proof than a stash.
- **The development provider's content classifier refused a brief that
  described the defect as an attack** — a symlink repointed to overwrite
  another directory's files. Described as the invariant it is, one transaction
  holding one directory, the same task ran. The refused brief is kept in the
  evidence folder.
- **The full gate cannot run inside a lane.** It binds sockets and starts
  `troll serve`. A lane can run filtered suites; the coordinator runs the gate
  on the host.
- **Evidence written under an ignored `target/` dies with `cargo clean`.** Copy
  it out before anything cleans; this task's is in `troll_lanes/reports/`.
- **Disk: about 26 GB free, 2.6 %, below the 3 % floor.** This project's own
  `target/` (8.8 GiB) was removed with `cargo clean` after checking it was
  idle, which was needed because the development tooling refuses to dispatch
  below 20 GB free. What is left that could restore the floor is two other
  projects' build caches, about 13 GB and 9 GB — not this project's to remove.
