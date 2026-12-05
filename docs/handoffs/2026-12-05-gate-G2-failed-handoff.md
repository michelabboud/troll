# Handoff — 2026-12-05, after gate G2 returned No

Written for a fresh session with no prior context, at the maintainer's request
as he moves to the Claude Code command line.

**Where we are in three lines.** Batch F is ruled and every documentation round
is closed. The v0.1.0 release gate ran and **failed** with six blocking
findings, two of which are defects in source rather than documentation. Nothing
is fixed yet; no `v0.1.0` tag exists and none may be created until the gate
passes.

## Exact state

| | |
|---|---|
| Branch | `main` at `130f1f9`, pushed, working tree clean |
| Version | `0.0.77` (`VERSION`, and the five files coupled to it, all agree) |
| Gate | `CARGO_NET_OFFLINE=true just ci` → **26 suites, 537 passed, 0 failed, exit 0** |
| Links | 202 local links across 102 tracked files, none broken |
| Tags | `checkpoint/0.0.77` · `gate/0.0.77` marks the tip presented to the gate. **No `v*` tag.** |
| Dev mode | mvp |

### Branches, and what is deliberately not merged

| Branch | Tip | Pushed | Contents |
|---|---|---|---|
| `main` | `130f1f9` | yes | everything through 0.0.77 plus the canvas snapshot |
| `redesign/r1` | `cd11391` | yes (pushed 2026-12-05; it had been local only) | documentation only: the canvas snapshot and the R1 ledger entry |
| `lane/r1-8.2` | `542c4dc` | yes | console code: every release dialog names its target and consequence. **Unreviewed.** |
| `lane/r1-8.3` | `ede6064` | yes | console code: the six approved palettes and a guard that measures them. **Unreviewed.** |

**The two feature lanes are not merged into `main`, on purpose.** Three reasons,
any one of which is sufficient: they hold console code that no review has read;
the approved plan puts the console redesign phase *after* the v0.1.0 release;
and v0.1.0 has just failed its gate, so merging feature work would put
unreviewed code into a candidate that is already red. Their work is preserved
and pushed — nothing is at risk in leaving them where they are.

**`redesign/r1` was cut at `307bcfa` (version 0.0.64), which is inside batch F.**
It therefore lacks every fix from 0.0.65 to 0.0.77 — sixteen rounds of
documentation corrections, the batch F ruling and the G2 review record. Anyone
resuming work there must rebase onto the current `main` or re-cut the line
first; building on it as it stands reintroduces defects that twelve reviews
removed. This is the open ADR 0017 question below.

### Worktrees

Three git worktrees, all locked, all small, beside the repository:

- `troll_lanes/redesign-r1` → `redesign/r1`, state `running`
- `troll_lanes/r1-8.2-release-copy` → `lane/r1-8.2`, state `not-ready`
- `troll_lanes/r1-8.3-palettes` → `lane/r1-8.3`, state `not-ready`

Three plain directories in the same place are **not** worktrees and are not
git-managed: `troll_lanes/reviews` (203 MB of reviewer snapshots — batch D to F
evidence), `troll_lanes/reports` (888 KB), `troll_lanes/vendor-src` (72 KB).
The reviewer snapshots are evidence and were deliberately left alone.

### Anything left running

Nothing this work started. The host carries several `@playwright/mcp` node
processes, which belong to the editor's own plugin and end with its session —
they are not troll's and not a task's. The last review lane (hexe) exited
normally.

## The modern redesign, as saved

The maintainer's live design canvas is in the repository on `main`:

- `docs/design/console-redesign/canvas-2026-12-05/` — the current canvas:
  `Main.dc.html` (the console), `Apps.dc.html` (apps and local ports),
  `canvas.json` (frames, titles and the two notes), and a `README.md` that
  records what it is.
- `docs/design/console-redesign/canvas/` — the **approved 2026-12-04** copies,
  preserved unchanged because task 10.3 of the redesign plan requires it.
- `docs/design/console-redesign/README.md` — what the redesign *is*: cards in
  sections rather than a table, the Cards/List switch, CSS-3D depth, icon
  actions with release the only red one, a lease countdown, six themes.

**Verified current.** The three files were read from the live artifact on
2026-12-05 and are byte-identical to the committed snapshot (SHA-256 match on
all three), so the repository copy is the canvas as it stands, not a stale one.
The canvas's own address is private and lives in the maintainer's local notes,
never in this public tree.

**It is a mockup, not source.** The artboards use Google Fonts, a `<style>`
block, inline `style=` attributes and `onClick` bindings. All four are
impossible in the shipped page under its Content-Security-Policy. The
translation is classes in `style.css` and real listeners in `actions.js`, with
icons as inline SVG because the asset-safety test forbids `innerHTML`. The dual
view must be one set of nodes and a class on the container, not two copies of
the markup.

**Two details in it are plan conformance, not taste, and must survive any
revision:** the release confirmation says in words that the process keeps
running, and the listener filter has three states because the socket scan can
return `unknown`.

Two elements in the artboards **do not ship**, by the plan's own decisions: the
**Rescan sockets** button, because **Refresh now** already performs that read,
and **Open** on an unclaimed listener, because observing a socket establishes
neither HTTP intent nor a path (ADR 0012).

## What failed the gate — six blocking findings

Full record with evidence: `docs/reviews/2026-12-05-gate-G2-release-review.md`.
Reviewer: Ari `gpt-6.2-astra` at `xhigh` through hexe, profile `ari-astra`,
with the coordinator validating every finding against source. All six hold.

### 1. The registry store can publish into a different home and destroy its backup

**The most serious, and the one to fix first.** `Store::update`
(`crates/troll-core/src/store.rs:119-136`) takes the lock and then builds the
registry and backup paths as **strings** from the configured home, re-resolving
that home at every later step: the lock inode, the read, the directory handle
(`:241`), both staging files (`:244`, `:252`) and both publishes (`:258`,
`:273`). The guard between them, `check_update_state` (`:329-344`), checks only
that an entry **exists** and is a **regular file**. It compares no identity —
no device, no inode — so a populated second registry home satisfies it.

If a symlink along the configured path is repointed after the read and before
publication, the transaction writes the first home's bytes onto the **second**
home's backup and the edited registry onto its primary. Both of that home's
files are destroyed and its own lock was never held, so a writer working there
correctly can be mid-transaction.

This is a data-loss path, which is on the security floor and blocks in every
mode. It needs no attacker and no second writer — a sync tool or a hand-run
`ln -sfn` during a write is enough. It is **not** the cross-access drift
already recorded in `BACKLOG.md`; it happens inside one access, which is the
window the lock is documented to protect. It also contradicts the storage
contract ADR 0001 decided.

**The recommended fix, awaiting the maintainer's go** (it changes the storage
contract, so it is his): canonicalise the home once immediately after taking
the lock and use that resolved path for the rest of the transaction. About
twenty lines, no new dependency, no platform-specific code. The alternative —
binding the transaction to a directory handle and using `openat`/`renameat` —
is the fully correct fix but needs `*at` syscalls `std` does not expose, so it
costs a vetted dependency and a platform seam, because `troll-core` must stay
platform-independent. Canonicalising leaves a smaller residual: a *component*
of the already-resolved path being renamed during the window, which needs write
access in the user's own tree and is the same class as the existing hardening
entries. Either way the change supersedes part of ADR 0001's resolution
contract and so earns a **new** ADR rather than an edit to the decided one
(editing a decided ADR is forbidden). It also makes resolution
per-transaction rather than per-operation, so the runbook sentence added at
0.0.76 about a repointed symlink redirecting a later sweep needs amending in
the same change.

### 2. MCP accepts a positional array where it advertises an object, including the force flag

A derived Serde struct deserializes from a JSON array as well as a map;
`deny_unknown_fields` constrains only the map form. Three nested MCP fields go
through a plain derived struct and so accept arrays:

- `ReleaseInput.claim: ReleaseClaimInput` (`crates/troll/src/mcp.rs:163`), whose
  **second positional slot is `force_shared`** (`:173`) — the flag that permits
  releasing a service other projects depend on.
- `EditInput.changes: EditFields` (`:207`) and the `changes` of
  `AppInput::Edit` (`:355`), whose positional slots include `clear_used_by`.

**The fix already exists in the tree, on the other surface.**
`crates/troll/src/serve/api.rs:891-892` carries the comment *"Serde structs can
also deserialize from positional arrays. The HTTP contract only accepts
objects, while retaining each struct's field checks"*, and the `JsonObject<T>`
wrapper below it enforces it. Apply the same wrapper to those three nested MCP
fields, and add tests that a malformed array call returns `InvalidRequest` and
leaves the primary and backup untouched. No design decision needed.

### 3. The importer never reports a live claim inside the lease range, which D6 requires

Decision D6 (plan line 53) and the plan's contingency at line 277 both require
the importer to report an old claim inside the configured lease range that is
still live, and to exclude that port from allocation. The allocation half
holds; the reporting half was never built.

`Input::classify` (`crates/troll-core/src/legacy.rs:521-526`) receives the
registry, a `ProcessCheck` and a start-ticks lookup. `ProcessCheck` is
`is_alive(pid)` (`crates/troll-core/src/probe.rs:29-31`) — whether a *process*
lives, not whether a *port* listens. Neither the lease range nor any listener
evidence reaches it; `lease_range` appears nowhere in `legacy.rs` or
`commands/import.rs`, and `Report` has no category for it. Two otherwise
identical claims, one listening and one silent, produce the same report.

The fix threads the configured lease range and a listener check into the
classifier and adds a report category, which changes a `troll-core` signature.

### 4. An acceptance check the maintainer approved for task 4.1 was never done

`BACKLOG.md:15` records his approval: a generated 1,000-entry registry of
sample data (never real claim files), a timed load and a timed locked update
with a lease added, a failure threshold 10–20× the measured time so a busy host
does not flake, and a README statement that troll is tested at 1,000 entries.
Its status is still `open, task 4.1`, and its own last clause — "Plan row 4.1
to be updated by the planner at the next revision" — never happened: the row
(plan line 216) lists only the fixture and apply tests.

No such check exists in the test tree, and `README.md:25` is the illustrative
ledger that motivates the program, not a tested-scale statement. This is a
verification gap, not a measured slowdown — nothing says troll is slow at 1,000
entries, only that nobody measured it. A failure that would force the threshold
up is, by his own words in that entry, the trigger to reopen SQLite.

**Build it rather than defer it, unless he says otherwise.**

### 5. Disclosure, partly confirmed and one part disputed

- Both console screenshots keep the capture host's **Listening unclaimed**
  count (already `BACKLOG.md:89`). The real fix is a fresh capture against a
  fixture registry with synthetic listeners as well as synthetic claims, which
  needs `troll serve` running — a task of its own.
- The console handoff asserts troll runs as a user service on the maintainer's
  machine (`docs/handoffs/2026-12-01-console-phase-start.md:289-291`), and
  `BACKLOG.md:74` gives the same host state as the reason a verification gap
  exists. Both reword cheaply without losing their point.
- `docs/assets/README.md:8-9` names the local image tool and its route. Drop the tool and the route; keep the model name,
  the prompt, the processing, the hash and the licence, which are provenance a
  public MIT repository should carry.
- **Disputed by the coordinator:** the review wants the model attribution out
  of `docs/reports/2026-11-30-task-3.2-browser-check.md:3-5`. A model name in
  an authorship line is not machine-specific or private — the commit trailers
  say the same thing, and the local-layer rule keeping reviewer provenance in
  `docs/reviews/` is about **seat bindings** (profile names, model slugs with
  efforts, routing), not about who wrote a report. The maintainer decides.

### 6. Five published claims contradict the executable

- **`troll check`'s human output does not show the fields the documentation
  tells an operator to inspect with it.** The formatter
  (`crates/troll/src/commands/inspect.rs:81-92`) prints bind, project, service,
  tag and an optional link — no `used_by`, no container, no component.
  `README.md:59`, `docs/guides/command-line.md:45-47`,
  `docs/llm-guide-full.md:34-37` and `docs/llm-guide.md:17` route an operator
  through plain `troll check` before a forced release or a field clear, the two
  destructive cases where the field they need is the one not printed. They must
  say `troll check PORT --json` or MCP `troll_check`.
- **The first registry write is a hard link and creates no backup**
  (`crates/troll-core/src/store.rs:414`), against `README.md:224` and
  `ARCHITECTURE.md:107-108`, which promise rename and backup on every write.
- **`.env.example` says troll reads no environment variables, "yet (version
  0.0.1)".** It reads eight an operator can set: `XDG_CONFIG_HOME`,
  `XDG_STATE_HOME`, `XDG_DATA_HOME`, `HOME`, `NO_COLOR`, `TROLL_HOLDER`,
  `USER`, `GIT_CEILING_DIRECTORIES`, plus two `TROLL_TEST_*` that do not belong
  in an operator file. Several of them decide which registry is selected and
  what identity a lease records, which is the whole reason the file is
  required.
- The JSON-RPC `-32602` promise in `docs/guides/json-output.md:1014-1016` and
  `docs/llm-guide-full.md:275-277` needs the SDK exception the task 3.3 review
  accepted (`BACKLOG.md:36`).
- `ARCHITECTURE.md:90-93` describes the console's timed refresh without its
  conditions and says stacks can be edited; a stack renews and releases as a
  group, and editing targets one member.

## The plan needs revising

The gate's verdict: **D6 is a code departure** (finding 3). **D4, D8, D12, D14,
D15 and D17, the threat sketch, and several task rows are the plan being wrong
about the code.** The corrections are in the review record's minor-findings
table, each with its source citation. The plan carries **D1–D17**, with D10
struck through and superseded by D14.

## Next steps, in order

1. **Get the maintainer's decision on finding 1's fix** (canonicalise, or
   directory handles with a vetted dependency and a platform seam), then write
   the new ADR and the fix, with a regression test that switches the home
   mid-transaction and proves the second home's primary and backup survive byte
   for byte. Data-path work starts on the Strong tier.
2. **Apply `JsonObject<T>` to the three nested MCP fields** (finding 2) with
   its tests. No decision needed.
3. **Build the importer's live-in-range report** (finding 3).
4. **Build the 1,000-entry timing check** (finding 4), unless he defers it.
5. **Fix the five published claims** (finding 6) and the confirmed disclosure
   items (finding 5).
6. **Revise the plan** — D4, D6, D8, D12, D14, D15, D17, the threat sketch and
   the task rows, from the review record's table.
7. **Re-run the gate** against a new tip, tagged `gate/<version>`. A focused
   re-review at the depth that found the defects is owed before the batch can
   be ruled.
8. **Then, and only then, `v0.1.0`**, followed by `cargo install --path
   crates/troll`, `troll init` and `troll doctor` green.
9. **The console redesign phases 8–10** follow the release, from
   `docs/plans/2026-12-04-console-redesign-plan.md`, with the ADR 0017 question
   settled first.

## Decisions owed by the maintainer

1. **Finding 1's fix approach** — canonicalise once per transaction
   (recommended) or bind to a directory handle.
2. **Finding 4** — build the 1,000-entry timing check now, or move it out of
   this release explicitly.
3. **Finding 5's disputed item** — whether a model name in an authorship line
   outside `docs/reviews/` is a disclosure problem.
4. **ADR 0017 and `redesign/r1`** — the line was cut at `307bcfa`, before the
   release candidate, so the two pushed task commits sit outside the approved
   order. Three ways out: re-cut R1 from the post-release tip and replay the
   two tasks, rebase the lanes onto it, or supersede ADR 0017 with a dated
   successor allowing an early start. Editing the decided ADR is forbidden, so
   this is his choice. Recorded in `BACKLOG.md`.
5. **A stale note in his own rules.** `~/.claude/rules/LOCAL_dev.md` says
   hexe's `ari-astra` profile is commented out and the model should be passed
   on the command line. That is no longer true — the profile is live with
   `model = "gpt-6.2-astra"` and `effort = "xhigh"` — and following the note
   would mean a `--model` override the same file forbids. G2 was dispatched with
   `--profile ari-astra` on that basis. The note is his to correct.

## Gotchas worth carrying

- **Disk is 22 GB free, 2.2 %, below the 3 % floor.** 935 GB of the 1007 GB
  filesystem belongs to things outside this project; `target/` is 3.7 GB and
  the next gate needs it. `cargo clean` reclaimed 11.3 GB once in this
  sequence, which is the lever if a build will not fit.
- **A review brief is not a reliable narrator.** The brief written for G2
  carried two false statements about the project — the wrong file for the
  registry's hard-link publish, and twenty plan decisions where there are
  seventeen. The review caught both by reading source instead of the brief.
  Write briefs so a reviewer can check them, and expect it to.
- **What batch F cost, and why.** One task's documentation took twelve focused
  re-reviews and sixteen version bumps. Until the ninth round the cause was the
  same every time: a fix round's own prose carried a new false claim, usually a
  sentence *about* someone else's software. Two maintainer decisions ended the
  class structurally — cite the systemd, git and path-resolution manuals rather
  than restate them, and delete an inferred consequence rather than reword it —
  and both are now conventions in the project's `CLAUDE.md`. Newly-introduced
  defects per round fell 8, 8, 3, 4 once they were in force.
- **A subtractive round needs a review that is explicitly asked what it removed
  that someone needed.** The 0.0.74 deletion pass removed three facts operators
  used at the point of action; the eleventh review found them only because the
  brief asked.
- **Every development and review lane for this project goes to Ari through
  hexe**; this session only orchestrates. The seat bindings are in the
  maintainer's local notes, not in this tree.
