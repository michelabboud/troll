# Batch B review (tasks 3.1–3.4, 4.1, 4.2)

- **Target:** `dd088d7` (`checkpoint/0.0.32`). **Base:** `42098e4` (batch A ruled).
- **Why:** plan batch boundary, after task 4.2; the next step migrates a real legacy claim folder with `import-legacy`, then the v0.1.0 release.
- **Reviewers:** four lanes on Ari through hexe, each a separate process with a fresh context, reading a snapshot of the target and the change for its area only, with a cold-read note written before earlier reviews and backlogs were opened.
  - import (task 4.1), deep: Sol, deep-review profile (`gpt-6.2-sol`, xhigh). **Does not hold.**
  - init, setup and plugins (tasks 3.4, 4.2), deep: Sol, deep-review profile (`gpt-6.2-sol`, xhigh). **Does not hold.** (Its hexe receipt recorded a run error at capture; the review files were complete.)
  - setup, import and plugins, mechanical: Luna (`gpt-6-luna`). First run at **medium** effort (the profile's default), an instrument failure against the roster; re-run at max. Medium: **Does not hold**; max: **Holds.**
  - service, page and MCP (tasks 3.1–3.3, whose deep reviews were already ruled), mechanical: Luna. Medium: **Holds**; max: **Holds.**
- **Luna scoreboard:** medium runs: 3 findings, 2 confirmed (`container` dropped; config table gap), 1 half-refuted (`used_by`); max runs: 1 finding, confirmed (guide versus skill on hand edits); the max serve run missed the config-table gap the medium run found. Instrument failures: 2 (effort below the roster).
- **Same-family limits:** all four reviewers are one model family (Ari). Links of the form `tree/...` refer to each reviewer's snapshot of `dd088d7`.
- **Security:** no realistic finding at mvp; one hardening entry, S-013.
- **Outcome:** ruled by the maintainer on 2026-11-30 at `aa2dbab` (`checkpoint/0.0.41`), after seven fix rounds; see "Ruling" below.

## Coordinator rulings (2026-11-30, validated against source at `dd088d7`)

### Import (task 4.1)

| Finding | Ruling | Reason and fix |
|---|---|---|
| B1: an invalid row hides a port dispute | **Confirmed, blocking, fixed** | A row that fails mapping went to `unparseable` without being grouped by port. Fix: an invalid row with a readable live port disputes it; all candidates for the port become a conflict and nothing is written. |
| B2: mixed TOML shapes dropped silently | **Confirmed, blocking, fixed** | An array returned early over flat and named claims; a flat claim over named tables. Fix: every shape is scanned; a named table with a port and no description is skipped with a reason. |
| B3: example bullets inside Markdown code fences imported | **Confirmed, blocking, fixed** | Fences are tracked. |
| B4: an unrepresentable year aborts the batch | **Confirmed, downgraded to minor, fixed** | The user's own files; the store refused the whole batch and lost nothing. Now a row diagnostic. |
| B5: unbounded file read | **Confirmed, downgraded to minor, fixed** | A trusted local folder. 1 MiB cap per file with a bounded read. |
| I1: a non-numeric `pid` hides a dead claim | **Confirmed, fixed** | Malformed process fields become notes. |
| M1: the global JSON rule omits the import stream split | **Confirmed, fixed** | Full guide. |
| Mechanical: `used_by` and `container` dropped | **Split.** `container`: **confirmed, fixed** (carried on services, reported on apps). `used_by`: **refuted**, no legacy shape carries it. | |
| Coordinator addition: `project` given as a directory path | **Fixed** | Seen in a real legacy folder; mapped to its last component. |

### Init, setup and plugins (tasks 3.4, 4.2)

| Finding | Ruling | Reason and fix |
|---|---|---|
| B1: recovery guidance can act on a replacement lease | **Confirmed, blocking, fixed** | Skills and MCP descriptions: retry only with the original `leased_at`; a different one is a replacement; a lost lease reply is yours only if project and purpose match. |
| B2: a config edit can be lost during publication | **Downgraded to informational, backlog** | The user's own concurrent edit during their own wizard run; no registry loss (stopping rule). |
| B3: the unit and the service can use different homes | **Confirmed, blocking, fixed** | The unit pins absolute `XDG_CONFIG_HOME`/`XDG_STATE_HOME` used at setup; a note on unit discovery when `XDG_CONFIG_HOME` is set. |
| B4: executable paths systemd rejects | **Confirmed, blocking, fixed** | Refused before writing: `InvalidExecutablePath`, exit 3. |
| B5: re-running init moves off its own running service's port; 65535 dead end | **Confirmed, blocking, fixed** | A listener that is troll on troll's own service claim keeps the port; the search wraps. |
| B6: AGENTS.md stops before the plugin is installed | **Confirmed, blocking, fixed** | Full sequence. |
| B7: skills lease temporary servers | **Confirmed, blocking, fixed** | Port 0 for any throwaway server that can report its port (plan D2). |
| Minor: provenance omits five blank-line deletions | **Fixed** | |
| Minor: the plan's synopsis overstates the wizard | **Plan revision for the planner; backlog** | |
| Informational: package preflight with FIFOs and ancestor symlinks | **Security backlog S-013 (hardening)** | |
| Informational: the setup lock does not span claim and config | **Backlog** | |

### Service, page and MCP; guides

| Finding | Ruling |
|---|---|
| Minor: the full guide's config table omits `service_port` and `sweep_interval` | **Confirmed, fixed.** |
| Informational: the log thread exits silently when standard error fails | **Backlog.** |
| Minor: the full guide's duplicate-repair hand edit contradicts the skills | **Confirmed; next fix round** (with the JSON guide's MCP section, which still carries the old recovery advice). |

## Fix round 1

- `6e3e076` (import) and `8adb70a` (init, setup, plugins), merged as `ecfde33` and `8b74ed2` (`checkpoint/0.0.33`); host `just ci` green, 367 tests.
- Focused deep re-reviews of each fix round, below. Batch B is ruled when a round's reviews hold or find only cases the stopping rule makes informational.

## Re-review rounds

Each round: two focused deep reviews on Ari (Sol, deep-review profile, `gpt-6.2-sol`, xhigh), one for `import-legacy` and one for init, setup and the agent texts, each reading only that round's diff, the previous review and the coordinator's rulings. The rulings below were validated against source before each next fix round was briefed. From round 2 on, every brief carried a **stopping rule**: a finding blocks only if, with defaults or an ordinary environment, it causes registry data loss or a wrong write, refuses or misreports an ordinary case, or gives an agent a harmful instruction; deliberately unusual environments and hand-crafted inputs are informational and go to the backlog; a regression keeps its real severity.

### Review of fix round 1 (`8b74ed2`, `checkpoint/0.0.33`): import Does not hold; setup Does not hold

| Finding | Ruling |
|---|---|
| Import 1: an unreadable process identity makes a row eligible | **Refuted.** An unreadable identity reads as absent, as for a row with no `pid`; the row stays a candidate unless shown dead, with its note visible in the preview. |
| Import 2: a fenced Markdown example is applied and a real claim hidden | Confirmed; fences follow CommonMark indentation (round 2). Superseded by round 3, then round 5. |
| Import 3: a readable port can escape conflict detection | Confirmed; an unclosed-bold Markdown bullet and an undecodable JSON object with one readable port record an invalid claimant. |
| Import 4: mixed TOML can erase an invalid field from a flat claim | Confirmed regression; a table under a flat field's name belongs to the flat claim (refined in round 3). |
| Import minors: `/.` path ending; invalid-only disputes not counted; test sensitivity | Fixed. |
| Setup B1: matching lease labels cannot prove ownership after a lost reply | Confirmed; skills, MCP descriptions and guides never adopt a lease after a lost reply. |
| Setup B3: an unset or relative override can split setup and service homes | Confirmed; the unit pins the resolved XDG bases with `Environment=` lines. |
| Setup B3: setup rejects XDG values systemd can represent | Confirmed; values are C-escaped, only NUL and invalid UTF-8 refused. |
| Setup B3: activation by name can select an older unit in another home | Backlog: the setup note already explains unit discovery. |
| Setup B4: glob characters in the executable path | Confirmed; `*`, `?` and `[` refused. |
| Setup B5: a matching binary can be another troll instance; re-init can move its own service | Confirmed; the running service is recognised by its published status identity and its service claim. |
| Setup B5: no suggestions hides the manual port | Confirmed; interactive init asks for a port. |

Fixed in round 2 (`5fc1d79`, `checkpoint/0.0.35`).

### Review of fix round 2 (`5fc1d79`): import Does not hold; setup Does not hold

| Finding | Ruling |
|---|---|
| Import 1 and 2: a list-item fence exposes an example; an indented example line is imported | Confirmed; Markdown claims are column-0 bullets only, fence handling simplified (round 3). Superseded by round 5. |
| Import 3: a mixed TOML file with a complete named claim is rejected | Confirmed regression; a table with its own `port` and a description field stays a separate claim. |
| Setup B1: a port-only lookup lets an agent release a replacement lease | Confirmed; `release` and `renew` accept `--leased-at`, and every agent text uses the identity from the agent's own lease reply. |
| Setup B5: init presents an old registry's service as the selected one's | Confirmed; `serve.status` records `registry_home`, and init requires it to match. A verified service without a claim still guards the lease range. |
| Setup B3: rerunning init with the untouched default unit fails | Confirmed regression; an untouched 0.0.33 unit upgrades without `--force`. |
| Doctor directs an agent to edit the registry by hand | Confirmed; duplicate repair is the maintainer's, in doctor, the registry header and the guides. |

Fixed in round 3 (`c76c9af`, `checkpoint/0.0.36`).

### Review of fix round 3 (`c76c9af`): import Does not hold; setup Does not hold

| Finding | Ruling |
|---|---|
| Import: a two-space top-level fence ends at a column-0 line | Confirmed regression; only a list-item fence ends at a dedent (round 4). Superseded by round 5. |
| Setup B1: `troll with`'s own failure message suggests an unguarded recovery | Confirmed; it prints the guarded `troll release <port> --leased-at <time>` or says to let the lease expire. |
| Setup B5: init misreads its own service during an in-place upgrade | Confirmed regression; a status without `registry_home` was treated as unknown and kept (round 4). Superseded by round 5. |
| Setup B3: an untouched unit with one XDG override needs `--force` | Confirmed; the 0.0.33 rendering for the current environment is accepted (round 4). Extended in round 5. |
| Informational | Backlog: a symlink retargeted while `serve` runs; a non-UTF-8 registry path. |

Fixed in round 4 (`4c2cc13`, `checkpoint/0.0.37`).

### Review of fix round 4 (`4c2cc13`): import Does not hold; setup Does not hold

Import's three findings were further Markdown layouts (a heading after a list, a one-space list marker, a closed list fence consuming the next opener) where the fence tracking imported an example or hid a real claim. Four rounds of new branches had each found new layouts, so the ruling ended the class instead of parsing CommonMark.

| Finding | Ruling |
|---|---|
| Import B1–B3: Markdown layouts defeat the fence tracking | Confirmed; the fence tracking is removed. A Markdown file containing any fence marker is never imported automatically: its claim-looking lines go to review and their readable ports dispute, so no conflicting claim is written. Fence-free files keep the column-0 rule. |
| Setup B5a: the restart text assumes systemd for a foreground service | Confirmed; see B5b. |
| Setup B5b: init offers to start a unit with no configured port | Confirmed; when a verified troll service without `registry_home` runs on a port init would use, init writes nothing and refuses with `ServiceIdentityUnknown` (exit 3), asking the user to relaunch it with the upgraded troll. |
| Setup B3a: exporting the default state home blocks an untouched unit upgrade | Confirmed regression; a unit matching any of the four 0.0.33 XDG renderings upgrades without `--force`. |
| Setup B1a: the README renew example is unguarded | Confirmed; README guards both `renew` and `release`. |

Fixed in round 5 (`b091735`, `checkpoint/0.0.38`); host `just ci` green, 396 tests. Focused deep reviews of round 5 below.

### Review of fix round 5 (`b091735`): import Does not hold; setup Does not hold

Both reviews confirm the round-4 failures are gone. Each found one narrow remaining defect.

| Finding | Ruling |
|---|---|
| Import B1: an active description starting with `ReleasedBuilds` counts as released, so its port stops disputing | Confirmed (validated in source: the recovery passed the description to the release check, which compared only the first eight letters). The round-2 unclosed-bold recovery had the same flaw. Markdown rows never carry a release marker, so recovered Markdown rows always dispute; the release check matches the whole word `released`. |
| Import minor: the full agent guide omits the column-0 and fenced-file rules | Fixed in the guide. |
| Setup B5c: the refusal's recovery text can leave a foreground dashboard stopped (`troll serve` without a configured port is a usage error) | Confirmed (validated in source). One sequence that always works: stop the old process, rerun `troll init`, then start the dashboard again. |
| Setup minor: a refusal can create the empty registry lock file | Confirmed, harmless; the guides say init changes no configuration, claim or unit instead of promising no file at all. |
| Setup test gap: the state-only legacy unit candidate is not pinned | Test added. |
| Informational | Backlog: an empty config directory when a service appears concurrently at final confirmation; the non-UTF-8 registry path (already listed). |

Fixed in round 6 (`d55493e`, `checkpoint/0.0.39`); host `just ci` green, 401 tests.

### Review of fix round 6 (`d55493e`): import **Holds**; setup Does not hold

| Finding | Ruling |
|---|---|
| Import: B1 closed on every Markdown path; no ordinary TOML or JSON outcome changed | **Holds.** |
| Import minor: the full guide promises an entry for every claim-looking fenced line, but a bullet with an unreadable port token gets none | Confirmed; guide wording qualified in round 7. |
| Import informational: `status = "released2026-11-01"` (date glued to the word) now reads as active | Backlog: outside the documented boundary and the legacy conventions. |
| Setup: the recovery needs interactive init; an agent without a terminal that stops the process first can leave the dashboard down (`init` needs a terminal, `init --yes` keeps a config without `service_port`) | Confirmed (validated in source). Text only: the steps are for a terminal; without one, leave the process running and report to the user. |
| Setup informational | Unchanged backlog items (concurrent service at confirmation; non-UTF-8 registry path). |

Fixed in round 7 (`ecff2c1`, `checkpoint/0.0.40`); host `just ci` green, 401 tests.

### Review of fix round 7 (`ecff2c1`): setup Does not hold → ruled **no blocker**

The review confirms the round-6 blocker closed (the headless handoff works). Its hexe receipt recorded a run error at finalization; the review files were complete.

| Finding | Ruling |
|---|---|
| "Blocking": after stopping an older dashboard on 8234 with no claim, accepting init's suggested 8123 moves the dashboard to 8123 | **Downgraded to minor** (validated in source). The wizard shows the suggestion as `Service port [8123]` and accepts another port; the user confirms what is written, the claim, config and dashboard agree, and the old port had no claim to lose. Under the stopping rule this is neither a wrong write nor a misreport. Wording fix: the advice says to enter the reported port to keep it, and to restart the old dashboard with its original command if init refuses that port. |
| Minor: a fenced bullet with an out-of-range standalone number (`65536`) gets its own entry, which the guide wording leaves unclear | Confirmed; wording fixed. |

With no blocking finding left on either side, the coordinator recommends ruling batch B, with the informational items in `BACKLOG.md`. The wording fixes land as their own small commit, without a further deep review, because minors do not gate.

The wording fixes landed in `aa2dbab` (`checkpoint/0.0.41`); host `just ci` green, 401 tests.

## Ruling

**Batch B ruled by the maintainer on 2026-11-30**, at `aa2dbab` (`checkpoint/0.0.41`), on the coordinator's recommendation: no blocking finding left on either side after seven fix rounds; the open informational items stay in `BACKLOG.md`.

## The reviews, verbatim

### Import, deep (Sol)

Does not hold

### Batch B deep review of `import-legacy`

**Target** `dd088d7` (`checkpoint/0.0.32`) against `42098e4`, task 4.1, MVP. **Evidence** Static review of the extract and the scoped diff. All 20 extracted paths in the diff matched its target blob IDs. The coordinator supplied the green `just ci` result, including 346 tests. This lane did not build or run tests. B1, B2, and B5 are confirmed findings from the independent cold read. B3, B4, I1, and M1 were found in follow-up. The blockers concern migration behavior through the trusted local CLI.

#### Confirmed blocking findings

##### B1 — A malformed competing claim lets another file take its port

Conflict detection receives only mapped candidates. A record can carry a clear port and qualify as live or have no process identity, then fail validation before the classifier groups it by port. Put port 8123 in two active flat TOML files with distinct owners. Use `project = "example-ui"` in one and `project = "Example-admin"` in the other. The report lists one candidate and one unparseable record. Apply assigns 8123 to `example-ui` without flagging the port as disputed. One of the competing files being ineligible for import does not resolve the ownership conflict. The lane brief and changelog both specify two files for one port as a conflict. The regression case needs to assert both the diagnostic and zero writes for the disputed port. The existing duplicate fixture keeps both rows valid. ([Grouping](tree/crates/troll-core/src/legacy.rs#L332), [validation](tree/crates/troll-core/src/legacy.rs#L490), [apply selection](tree/crates/troll/src/commands/import.rs#L80), [scope of conflicts](tree/CHANGELOG.md#L11), [current test](tree/crates/troll-core/tests/legacy.rs#L223))

##### B2 — Mixed TOML drops complete claims without a diagnostic

An array named `port` or `ports` takes precedence over the entire rest of the file. A complete flat claim similarly suppresses all named claims. A maintainer can append `[[ports]]` for port 8124 to a per-project file that already has a flat `port = 8123` and `service = "Admin UI"`. Only 8124 appears in the report. The same omission occurs if 8123 is in a named `[admin]` table with its own `purpose`. Apply looks successful while the registry omits a live permanent claim. The bare `[server]` table in the plural fixture provides a reason to ignore that metadata. A sibling that independently has the fields of a supported claim should be retained or explicitly diagnosed. The fixture tests assert the intended `[server]` behavior and never combine two complete supported shapes. ([Array selection and return](tree/crates/troll-core/src/legacy.rs#L224), [flat selection and return](tree/crates/troll-core/src/legacy.rs#L249), [plural fixture](tree/crates/troll-core/tests/fixtures/legacy/plural.toml#L1), [fixture test](tree/crates/troll-core/tests/legacy.rs#L145))

##### B3 — Markdown examples are imported as claims

The Markdown parser treats any line beginning with `- **` after whitespace as a claim bullet, regardless of Markdown context. An `example-ops.md` containing one real claim and a fenced Markdown example with the literal line `` - **8123** — `example-ui` Sample claim. `` yields an extra, eligible permanent row for port 8123. Fenced text is a literal example and never represents a Markdown list item. With an empty registry and no conflict, apply makes the example a permanent allocation. The existing fixture exercises top-level bullets only. A mixed real-bullet and fenced-example fixture would distinguish the two cases. ([Line scanner](tree/crates/troll-core/src/legacy.rs#L284), [record constructor](tree/crates/troll-core/src/legacy.rs#L575), [Markdown fixture](tree/crates/troll-core/tests/fixtures/legacy/ports.md#L1))

##### B4 — An unrepresentable date passes preview and aborts the batch

The ISO date-time fallback accepts dates outside the permanent registry's unsigned four-digit calendar-year format. For example, a valid claim with `claimed = "-000001-01-01T00:00:00"` becomes a candidate. The pinned `time` parser accepts the expanded negative year, and the preview uses `Date`'s display format, which can print it. Apply passes the same date to `Permanent`, whose serializer uses the unsigned four-digit format. Store serialization fails with `RegistrySerialize` and none of the otherwise valid claims are imported. The store protects the current registry, but the user gets a batch failure instead of a row-specific date diagnostic. The current invalid-date test exercises a value rejected by the importer parser itself. ([Preview parser and serializer](tree/crates/troll-core/src/legacy.rs#L623), [registry date codec](tree/crates/troll-core/src/model.rs#L96), [store serialization](tree/crates/troll-core/src/store.rs#L214), [error kind](tree/crates/troll/src/error.rs#L197), [current date test](tree/crates/troll-core/tests/legacy.rs#L266))

##### B5 — An oversized file can terminate the entire inventory

The CLI calls `fs::read_to_string` without a byte limit and buffers the content before deciding whether the file is a claim. A mistakenly copied dump or sparse `.toml` file larger than the importer's memory budget can exhaust memory before UTF-8 validation or per-file diagnostics. Preview then loses all valid-file rows too. The exact size that triggers termination depends on the runtime memory limit. The pinned parsers' nesting protections do not bound this file read. Existing input tests cover small malformed and non-UTF-8 bodies, so they would miss this failure. ([Unbounded read](tree/crates/troll/src/commands/import.rs#L148), [input tests](tree/crates/troll/tests/import.rs#L222))

#### Other confirmed findings

- **I1 — Informational. Optional field decoding can mask certain death.** A TOML row with `port = 40031`, `status = "released"`, and `pid = "unknown"` fails record decoding before it reaches the release or threshold checks. The row is reported as unparseable despite having both independent reasons to be classified as dead. It is excluded from apply either way. The release-precedence test uses a syntactically valid integer PID, so it proves the probe is skipped and leaves the decoding case uncovered. ([Optional PID decoding](tree/crates/troll-core/src/legacy.rs#L79), [TOML record decoding](tree/crates/troll-core/src/legacy.rs#L268), [dead precedence](tree/crates/troll-core/src/legacy.rs#L535), [test](tree/crates/troll-core/tests/legacy.rs#L238))
- **M1 — Minor. The full manual's global JSON rule omits the post-report import error.** The global section promises a command error object on stdout. A JSON apply that emits its report and then rejects an invalid holder exits 2 with the report on stdout and the error object on stderr. The import-specific JSON guide and the test agree with the implementation. An agent using the global rule alone would look for the error in the wrong stream. ([Global prose](tree/docs/llm-guide-full.md#L9), [import JSON contract](tree/docs/guides/json-output.md#L371), [test](tree/crates/troll/tests/import.rs#L335))

#### Controls and test coverage

- **Liveness and core boundary.** The importer checks either read-only process liveness or start ticks through the injected probe, with no signal path. Linux `process_start_time` handles zombie and exited leaders by checking the process group and rereading identity if the group is still live. This refutes the cold-read zombie concern. A genuine probe error leaves the row eligible and visible with an uncertainty field, which matches the specified requirement that the holder must be shown dead to exclude the row on liveness grounds. PID-only rows cannot distinguish reuse, given the old record's available identity. Core tests distinguish alive, dead, reused, and PID-only uncertainty. The actual harness JSON is exercised through the CLI for matching and reused start ticks. ([Core probe use](tree/crates/troll-core/src/legacy.rs#L453), [Linux probe](tree/crates/troll-probe/src/linux.rs#L104), [zombie coverage](tree/crates/troll-probe/tests/linux.rs#L435), [CLI harness test](tree/crates/troll/tests/import.rs#L384))
- **Write boundary.** A stable source directory is opened for reading only. Regular-file checks skip directories, diagnose stable symlinks and special files, and preserve a diagnostic for supported files whose content cannot be read. A missing registry home stays absent in preview. The importer resolves existing ancestors to reject a home in the legacy directory. The store rejects final-path symlinks at the lock, registry and backup, refuting the cold-read lock-file scenario. The importer tests compare source and registry bytes and cover literal home containment. They do not exercise source symlinks, special files, or a symlinked destination ancestor at the command boundary. ([Inventory](tree/crates/troll/src/commands/import.rs#L107), [home guard](tree/crates/troll/src/commands/import.rs#L170), [store symlink rejection](tree/crates/troll-core/src/store_tests.rs#L929), [containment test](tree/crates/troll/tests/import.rs#L358))
- **Atomic apply and compatibility.** `claim_batch` rechecks each port number under the update lock. A late refusal returns before store validation and publication, preserving the registry and its backup. A successful existing-registry update keeps the previous file as backup. If the final directory sync fails after publication, the documented `CommittedNotDurable` error distinguishes an installed batch of uncertain durability. Rerunning with unchanged eligibility and allocations produces no batch write. The documented already-registered match uses port, project, and service, even across binds, so the cold-read bind observation is consistent with the guide. The `claim` refactor preserves validation ahead of locking, duplicate rejection ahead of reading the clock, checked UTC conversion, and the existing error mapping. Tests compare backup bytes, exercise a mid-batch refusal, and check a repeat apply. ([Shared claim path](tree/crates/troll-core/src/ops.rs#L25), [locked update](tree/crates/troll-core/src/store.rs#L104), [backup and publication](tree/crates/troll-core/src/store.rs#L241), [already-registered contract](tree/docs/guides/json-output.md#L365), [refusal test](tree/crates/troll-core/tests/legacy.rs#L351), [repeat test](tree/crates/troll/tests/import.rs#L252))
- **Output and exits.** The report is written and flushed before apply. The machine-readable report is one versioned object on stdout. Success or apply failure after that report uses stderr, with pre-report failures using the regular CLI format. The source matches 0 for a completed report, including ordinary diagnostics or an empty apply, 1 for operational errors, 2 for usage or validation, 3 for an allocation refusal under the apply lock, and 4 for lock timeout. The CLI tests directly check 0 and 2 and both JSON stream layouts. The core regression seeds a conflicting port before the batch and verifies a refusal after the first in-memory insertion. The import CLI tests do not put a writer between snapshot and update or verify the stream layout for exits 3 and 4. ([Report and apply](tree/crates/troll/src/commands/import.rs#L59), [stdout flush](tree/crates/troll/src/output.rs#L132), [exit mapping](tree/crates/troll/src/error.rs#L178), [CLI error tests](tree/crates/troll/tests/import.rs#L324))

### Init, setup and plugins, deep (Sol)

Does not hold

Batch B deep review of `dd088d737e22bab76274541c82403379ba10f8de` (`checkpoint/0.0.32`) against `42098e4`, in minimum viable product (MVP) mode. Scope is init, Linux user-service setup, the Claude Code and Codex plugins, and their command and platform paths. The checkout was read-only. [Independent first findings](cold-read.md)

#### Blocking findings

##### B1 · Blocking · Confirmed — the bundled skills can direct an agent to remove a replacement lease

Both skills tell an agent to read after a failed call and prefer acting on a lease it finds. They allow the timestamp to come from that read and omit the requirement to preserve the identity of an already-selected lease. Suppose a release succeeds but its reply is lost. Another agent can take the newly available port before the first agent checks it. If the first agent follows the skill and uses the replacement's `leased_at`, release removes that second agent's reservation while it may still be preparing to bind. The server checks the supplied timestamp but passes no holder constraint. The same guidance can renew a replacement or select someone else's lease when a timed-out allocation returned no identity. Keep the original timestamp for reattempted renew/release and require positive attribution for an allocation with a lost result. The prior cancellation ruling covers commits with lost replies. This finding concerns the new plugin instructions for what to do with a different lease afterwards. The tool descriptions visible through the plugin repeat the recovery wording. [Claude skill](tree/integrations/claude-code/skills/troll/SKILL.md#L14) · [Codex skill](tree/integrations/codex/skills/troll/SKILL.md#L14) · [Tool descriptions](tree/crates/troll/src/mcp.rs#L262) · [Registry call](tree/crates/troll/src/commands/registry.rs#L142) · [Locked identity check](tree/crates/troll-core/src/ops.rs#L190) · [Prior ruling](tree/docs/reviews/2026-11-30-task-3.3-deep-review.md#L14)

##### B2 · Blocking · Confirmed — an edited config can be lost during publication

Interactive init obtains consent for replacing the version in its preview. It compares that version one last time before creating and syncing the temporary file. The final rename overwrites whatever is at the destination. A maintainer or editor can save a valid change to `registry_home` after the last read, while the wizard stages the file. The final rename discards the save without notice or a configuration backup, and the CLI continues to use the registry location from the stale preview. The directory lock serializes Troll's setup writers. A normal editor save does not take that lock. This is a supported config edit and can lose the exact change needed to point the migration at its intended registry. [Final version check](tree/crates/troll/src/wizard/mod.rs#L291) · [Stage, sync and rename](tree/crates/troll/src/platform.rs#L164) · [Supported config fields](tree/docs/guides/json-output.md#L590)

##### B3 · Blocking · Confirmed — the systemd installer and the service can use different homes

The unit is installed under the invoking shell's resolved config base. Its only startup input is `ExecStart=… serve`. If a user exports an absolute `XDG_CONFIG_HOME` in a shell after their systemd user manager has started, init writes a config and permanent claim there, and setup writes the unit in that same base. The manager may have no such directory in its unit search path, so the printed activation by name fails or selects an existing unit of the same name. Even if the installed unit is visible to the manager, `serve` resolves config and state from its own environment. With the manager on the default home, it can fail for a missing `service_port` or start against a different, valid registry. A shell-only `XDG_STATE_HOME` also sends the lock, status and token to a different location from the one the wizard presented. Tie the supported service setup path to the same resolved config and state homes, or detect an unsupported manager environment and give actionable activation instructions. [Unit destination](tree/crates/troll/src/setup/mod.rs#L43) · [Unit text](tree/crates/troll/src/setup/mod.rs#L159) · [Service startup](tree/crates/troll/src/serve/mod.rs#L38) · [User unit search path](https://www.freedesktop.org/software/systemd/man/latest/systemd.unit.html#Unit%20File%20Load%20Path) · [Service process environment](https://www.freedesktop.org/software/systemd/man/latest/systemd.exec.html#Environment%20Variables%20in%20Spawned%20Processes)

##### B4 · Blocking · Confirmed — the renderer reports success for executable paths rejected by systemd

The renderer emits an executable containing literal quotes, backslashes or control characters by quoting and escaping the command word. systemd unquotes and unescapes it, expands specifiers, then rejects those characters in the executable path. A binary under a directory such as `/home/alex/Alex's Tools/troll` therefore installs a unit successfully but systemd refuses to load its command. This also applies to the exact path in the unit escaping test. Spaces and literal percent signs are handled by quoting and doubling percent signs on supported paths. Reject unsupported executable paths before publishing a unit or use a supported absolute launcher path. [Renderer](tree/crates/troll/src/setup/mod.rs#L124) · [String-only assertion](tree/crates/troll/src/setup/mod.rs#L261) · [systemd v255 executable parser](https://github.com/systemd/systemd/blob/v255/src/core/load-fragment.c#L801-L890) · [systemd v255 path character check](https://github.com/systemd/systemd/blob/v255/src/basic/string-util.c#L1051-L1065)

##### B5 · Blocking · Confirmed — interactive init can register a new port while the existing service keeps the old one

A normal rerun with Troll serving on its own claimed port 8123 rejects that port as listening, proposes 8124, and refuses an explicit answer of 8123. Accepting the proposed port and confirming both writes creates a second permanent service claim and sets 8124 in config. The service loads config once. The offered activation reloads systemd's unit definitions and asks it to start the already-active unit. The dashboard remains at 8123 while the registry and config now advertise 8124. After a later manual restart, 8123 still has a permanent claim that never expires. The same startup snapshot lets authenticated HTTP clients keep taking leases from the old range after the CLI has moved to the new range. A related selection failure occurs when the valid configured port is 65535 and is unavailable. The search checks no lower port and exits before the wizard allows an alternate entry. Preserve the active configuration when it can be identified safely, or report the conflict and let the user choose another port with the effect on the existing claim and running service made explicit. [Default selection](tree/crates/troll/src/wizard/ports.rs#L56) · [Listener refusal](tree/crates/troll/src/wizard/ports.rs#L134) · [Claim and config publication](tree/crates/troll/src/wizard/mod.rs#L263) · [Activation commands](tree/crates/troll/src/setup/mod.rs#L16) · [Service context](tree/crates/troll/src/serve/mod.rs#L38) · [HTTP lease builder](tree/crates/troll/src/serve/api.rs#L244) · [systemctl start and restart semantics](https://www.freedesktop.org/software/systemd/man/latest/systemctl.html#Service%20Commands)

##### B6 · Blocking · Confirmed — repository agent instructions stop before the plugin is installed

`AGENTS.md` tells an agent to install with `troll setup claude` or `troll setup codex`, then follow the skill. On a clean host, following those steps leaves the skill and tools unavailable. The command creates the marketplace on disk and prints two commands for the user to run. The plugin READMEs correctly give the complete sequence. Put the same sequence in the repository instruction that agents actually read. [Repository instructions](tree/AGENTS.md#L19) · [Emitted commands](tree/crates/troll/src/setup/plugins.rs#L117) · [Claude Code README](tree/integrations/claude-code/README.md#L3) · [Codex README](tree/integrations/codex/README.md#L3)

##### B7 · Blocking · Confirmed — the skills tell temporary servers to reserve ports they can discover after binding

Both skills prescribe a lease or `troll with` for a temporary reachable process and say to prefer a lease when unsure. The plan permits a lease when the process needs a port number before it starts and explicitly gives throwaway servers the ephemeral tier. An agent starting a temporary local server that can print its assigned port would follow the bundled direction to allocate a registry entry and can leave it behind if the agent is interrupted. The test-specific instruction covers tests. Other throwaway servers still need the bind-port-0 and read-the-assigned-port workflow, with leases reserved for a number needed before startup. [Claude skill](tree/integrations/claude-code/skills/troll/SKILL.md#L10) · [Codex skill](tree/integrations/codex/skills/troll/SKILL.md#L10) · [Port allocation decision](tree/docs/plans/2026-11-29-troll-plan.md#L46) · [Agent guidance](tree/docs/plans/2026-11-29-troll-plan.md#L230)

#### Other findings

- **Minor · Confirmed — provenance omits five blank-line deletions.** The local upstream tag resolves to the recorded commit. Removing the listed ranges and upstream blank lines 4, 395, 440, 458 and 576 produces the vendored file byte for byte. Someone reconstructing it from the enumerated deletion ranges alone gets five extra blank lines. The deletion-only requirement holds. [Provenance](tree/crates/troll/vendor/setup-wizard/PROVENANCE.md#L13) · [Vendored renderer](tree/crates/troll/vendor/setup-wizard/src/display.rs#L1)
- **Minor · Confirmed — the plan's command synopsis overstates the wizard.** The wizard shows the pre-resolved registry home and asks whether to use it. It cannot pick a different home during the prompt or set up a skill. A maintainer who wants a new registry in a different location must set `registry_home` or choose a different configuration base before entering the wizard. Skill installation is a separate setup command. The detailed 3.4 acceptance row and shipped README describe the narrower wizard. [Plan synopsis](tree/docs/plans/2026-11-29-troll-plan.md#L116) · [Wizard prompt](tree/crates/troll/src/wizard/mod.rs#L95) · [Registry configuration](tree/docs/guides/json-output.md#L590) · [Plugin setup guide](tree/README.md#L175)
- **Informational · Confirmed — package preflight opens non-regular entries.** A directory at the expected filename returns `SetupIo` and remains untouched, even with `--force`. A FIFO at that filename or reached through a symlink can block on read while setup holds the marketplace lock. A regular-file symlink with identical bytes is retained. A dangling or differing regular-file link is refused without force, and a forced replacement swaps the leaf link instead of altering its target. Ancestor symlinks are followed. If a user redirects the export's `.agents` directory to their personal `.agents`, a forced export can overwrite the personal marketplace. These latter scenarios require arranging the local Troll files and do not change the port registry. The plan's browser attacker cannot create those filesystem entries through the shipped routes. [Preflight](tree/crates/troll/src/setup/plugins.rs#L71) · [Parent directory creation and publication](tree/crates/troll/src/setup/plugins.rs#L93) · [Rename versus first install](tree/crates/troll/src/platform.rs#L183)
- **Informational · Confirmed — the setup lock does not span the registry and configuration commits.** The port is checked from a snapshot with the registry lock already dropped. An ordinary release can remove a reused claim between that check and config publication, or remove a new claim after its locked update and before config publication. For example, a second agent cleaning up an interrupted init can release the exact service claim that the first agent is reusing. Config can then name a port with no permanent claim. A config publish failure after a new claim can likewise leave the claim visible, with retry available by choosing the same port. The first-time default retry path finds that claim automatically. The source does not show a lost registry update. [Locked load](tree/crates/troll-core/src/store.rs#L89) · [Claim and config sequence](tree/crates/troll/src/wizard/mod.rs#L254) · [Recovery suggestion](tree/crates/troll/src/wizard/ports.rs#L56)

#### Contract checks

- **Init and dry runs.** Without terminal input, init returns `Usage`, exit 2, and the `--yes` hint before resolving homes. `--yes` takes defaults on first run. With an existing config it intentionally reports `kept` with a null claim and optionally writes a unit. Interactive replacement has an explicit diff confirmation followed by final consent. The registry uses `Store::load` for preview and `Store::update` for a new claim. A missing registry home remains absent on cancellation, on an import preview and on a sweep dry run. An existing home can acquire the accepted empty lock file. Init has no dedicated dry-run flag. Its pre-apply path is the preview through the summary. [Dispatcher](tree/crates/troll/src/commands/mod.rs#L102) · [Terminal check](tree/crates/troll/src/wizard/mod.rs#L37) · [Consent](tree/crates/troll/src/wizard/mod.rs#L151) · [Stored claim](tree/crates/troll-core/src/ops.rs#L26) · [Import preview](tree/crates/troll/src/commands/import.rs#L59) · [Sweep preview](tree/crates/troll/src/commands/registry.rs#L179)
- **Service activation and process boundary.** Standalone setup publishes an atomic unit file, refuses differing contents with `UnitExists` and exit 3 unless forced, and prints the two activation commands. Interactive init runs `systemctl --user daemon-reload`, then `systemctl --user enable --now troll.service` only with separate activation consent and final apply consent. A reload failure skips enable, and the result records failed systemctl commands as documented. The generated unit and the setup command path contain no stop, restart or signal request. The only direct signal send in the changed platform code remains the existing `troll with` child-handle exception. [Unit policy](tree/crates/troll/src/setup/mod.rs#L62) · [Activation gate](tree/crates/troll/src/wizard/mod.rs#L143) · [Failure handling](tree/crates/troll/src/setup/mod.rs#L216) · [Child signal exception](tree/crates/troll/src/platform.rs#L349) · [JSON activation contract](tree/docs/guides/json-output.md#L40)
- **Package and host contract.** All ten `include_str!` destinations resolve directly to their checked-in source files. Both plugin manifests and the Claude marketplace entry match workspace version `0.0.32`. The Claude marketplace uses a relative string source. The Codex marketplace uses a local source object and the supported compatibility manifest. Both `.mcp.json` files specify the same `troll mcp` standard-input/output command, and both skills are byte-identical. For regular files, the installer preflights the package, leaves identical files untouched, returns `PluginExists` and exit 3 for changed bytes without force, and replaces differing files with force. It writes under troll's data home and prints, rather than invokes, the host commands. The skills give the test port-0 rule, separate app and service roles, `PORT` and `TROLL_PORT` for `troll with`, the timestamp requirement, a read before retrying, and the prohibition on hand-writing the registry. Shared services may list dependents, and MCP release only handles leases. [Claude manifest](tree/integrations/claude-code/.claude-plugin/plugin.json#L1) · [Codex manifest](tree/integrations/codex/.codex-plugin/plugin.json#L1) · [Installer](tree/crates/troll/src/setup/plugins.rs#L67) · [Child environment](tree/crates/troll/src/commands/with.rs#L106) · [Claude Code manifest reference](https://code.claude.com/docs/en/plugins/manifest-reference) · [Claude Code marketplace setup](https://code.claude.com/docs/en/plugins/create-marketplace#write-relative-paths-from-the-marketplace-root) · [Codex compatibility layout](https://developers.openai.com/plugins/build/plugins) · [Codex install command source](https://github.com/openai/codex/blob/main/codex-rs/cli/src/plugin_cmd.rs)
- **Platform, dispatcher and JSON.** Config and data homes accept absolute XDG bases, fall back to absolute `HOME` plus `.config` or `.local/share`, and reject a missing usable base. The state home has the parallel `.local/state` fallback. The changed setup and Linux probe plumbing remains in the binary or probe crate. The wizard renderer is included by path with no wizard Cargo dependency, and its provenance records the source, tag, commit, file and MIT grant. The dispatcher passes the global JSON and color controls and routes the three setup subcommands. The CLI lease range safeguard has moved to the shared allocation builder and still precedes registry-home creation. The new init/setup error kinds and numeric codes agree with the JSON guide. [Platform paths](tree/crates/troll/src/platform.rs#L40) · [Dispatcher](tree/crates/troll/src/commands/mod.rs#L102) · [Lease allocation guard](tree/crates/troll/src/commands/registry.rs#L57) · [Error mapping](tree/crates/troll/src/error.rs#L179) · [JSON exit codes](tree/docs/guides/json-output.md#L571) · [Provenance](tree/crates/troll/vendor/setup-wizard/PROVENANCE.md#L3)
- **Threat boundary.** The blockers above are functional behavior, wrong agent instructions, or loss of a concurrent edit. The new setup paths require a local command or a same-user agent. The hostile browser in the plan has no route to these installers or to the plugin's standard-input/output transport. The prior HTTP and MCP findings retain their recorded rulings. [Threat sketch](tree/docs/plans/2026-11-29-troll-plan.md#L22)

#### Test sensitivity

| Existing coverage | What the assertions catch and what can pass |
|---|---|
| [Nonterminal init and `--yes`](tree/crates/troll/tests/setup.rs#L94) | They catch the wrong usage code, a missing hint, config creation on refusal, wrong claim output or a normal repeated invocation that rewrites config or adds a second claim. The concurrent test checks one written result, one kept result and one claim. Its unsynchronized launch permits a serial execution, so it does not guarantee overlap at the publication boundary. |
| [Consent, conflicts and stale config](tree/crates/troll/src/wizard/tests.rs#L217) · [Final confirmation mutation](tree/crates/troll/src/wizard/tests.rs#L421) | They catch config, registry-home and service writes before final consent and detect a claim, listener or config change introduced at the summary. The configuration test edits before the first locked recheck, so it cannot catch B2. The existing-service case has a matching claim without a listener and the replacement case starts with no old claim, so neither detects B5. |
| [Service unit behavior](tree/crates/troll/tests/setup.rs#L190) · [Runner consent and failures](tree/crates/troll/src/wizard/tests.rs#L480) | Assertions detect content/exit changes for a regular file, wrong remake behavior and incorrect exposed systemctl arguments. The scripted runner detects early or unexpected activation. No test passes the generated unit to systemd or checks which homes the started process uses. The special-path assertion validates text for a path systemd rejects, and the integration assertion expects an unquoted executable path even when the build path itself contains spaces or percent signs. |
| [Package schema checks](tree/crates/troll/src/setup/plugins.rs#L170) · [Install, repeat, conflict and force](tree/crates/troll/tests/setup.rs#L333) | They catch manifest version and selected package-shape regressions, wrong installed paths, status regressions and overwrites of an edited first file. They also allow a sequential publisher that writes files before a conflict in a later file, a wrong host command duplicated in a test expectation, a symlink or directory mistake, or unsafe skill prose containing the expected keywords. An empty `PATH` prevents launching the real host binary. It does not detect an ignored attempt to launch it. |
| [Vendoring and CLI error table](tree/crates/troll/tests/setup.rs#L319) · [CLI mapping test](tree/crates/troll/src/error.rs#L436) | The vendoring check enforces the dependency and pinned strings. In-place changes to the renderer can still pass. The mapping test named for every CLI error has no cases for the new setup errors. Some mappings are covered by the wizard and integration tests, including `Usage`, `ConfigChanged`, `UnitExists` and `PluginExists`. |

#### Evidence and limits

I compared all 154 tracked blobs in the extract against the named commit and compared the complete path-filtered diff byte for byte. I verified the upstream tagged renderer and statically checked the workspace and plugin JSON. The coordinator reports a green `just ci` on `dd088d7`, covering formatting, Clippy with warnings denied and 346 tests. The retained host acceptance receipt covers `8d82cce` with version `0.0.30`. It records Claude Code validation and discovery of the skill and six tools directly from the checkout, and a Codex install from the checkout marketplace. It provides host compatibility evidence at that revision. The receipt does not independently demonstrate a fresh host installation from the `0.0.32` export produced by this binary. This lane ran no build, test suite, systemd activation or plugin host session. [Host acceptance receipt](tree/docs/reports/2026-11-30-task-4.2-plugin-acceptance.md#L1)

### Setup, import and plugins, mechanical (Luna, max)

Holds

### Batch B mechanical review

Target `dd088d7` (`checkpoint/0.0.32`), base `42098e4`; tasks 3.4, 4.1 and
4.2 and the listed CLI, dispatcher, help, error and platform changes.

No blocking findings. The setup flow preserves the claim/config ordering and
the separate service activation choice; the legacy importer defaults to a
report-only preview and batches eligible claims under one update; the plugin
files and setup output match their install paths. I found one minor guidance
conflict below.

#### Findings

##### Minor — The full guide contradicts the bundled no-edit instruction

- `tree/docs/llm-guide-full.md:3`
- That paragraph permits hand-editing the registry to repair duplicate port
  entries. Both bundled skills say never to hand-write or edit a claim file or
  `registry.toml` (`tree/integrations/claude-code/skills/troll/SKILL.md:16`,
  `tree/integrations/codex/skills/troll/SKILL.md:16`), matching task 4.2's
  required guidance. An agent that consults the full guide while resolving a
  duplicate can follow the manual-edit exception and bypass troll's validated
  registry update path, despite the plugin instruction. Align the full guide
  with the bundled guidance or state the recovery path in a way that does not
  direct agents to edit the registry.

#### Evidence and limits

- The task 4.2 acceptance report records both Claude manifest validations and
  a fresh Claude session listing the skill and six MCP tools. It also records
  Codex marketplace installation; a fresh Codex session was not checked, as
  noted in the existing backlog.
- The coordinator reports `just ci` passed at the target. I did not build or
  run tests, as directed; that result is not independently verified here.
- I read the requested plan sections, architecture and ADRs, the supplied
  diff, all changed files in `tree/`, and the specified guides. No changes were
  made in `tree/`.

### Service, page and MCP, mechanical (Luna, max)

Holds

### Mechanical review — batch B service, page, and MCP

**Target:** `dd088d7` (`checkpoint/0.0.32`)  
**Base:** `42098e4`  
**Scope:** tasks 3.1–3.3 and their service, web, MCP, timestamp, probe, core, command, test, and guide changes.

#### Findings

None. I found no new blocking, hardening, minor, or informational defect in the assigned scope. The changed code and the relevant help and guide text conform to the plan and describe the behavior I inspected. Previously reviewed findings and backlog items were not repeated.

#### Cold-read disposition

The cold read flagged that `crates/troll/tests/serve.rs` does not execute the browser JavaScript, leaving the task 3.2 browser acceptance unverified by that Rust test file alone. The separate `tree/docs/reports/2026-11-30-task-3.2-browser-check.md` records a Chromium check and an addendum at `e9f2a60` covering seeded rendering, release, stale-release refusal, and fetch failure. That evidence closes the apparent acceptance gap; I do not retain it as a finding.

#### Evidence and limits

- Read the specified plan sections, architecture, ADRs 0001/0005/0008, `change.diff`, and the changed files in the assigned scope. Also checked the relevant sections of `tree/docs/llm-guide-full.md` and `tree/docs/guides/json-output.md`.
- Inspected the known task review rulings and backlogs after writing `cold-read.md`; no new issue in this scope directly breaks the service, page, or MCP behavior.
- Per instruction, I did not build or run tests. The coordinator's report that `just ci` passed at `dd088d7` is not independently verified here.

### Setup, import and plugins, mechanical (Luna, medium; instrument failure)

Does not hold

#### Blocking

- **Blocking — `tree/crates/troll-core/src/legacy.rs:58-87,126-141`; `tree/crates/troll/src/commands/import.rs:209-223`.** Import parsing does not preserve legacy `used_by`, and the candidate/apply path explicitly writes `used_by: None`; it also drops `container` even though the parser reads it. A legacy shared database record with `role = "service"` and `used_by = ["api", "worker"]` is imported as a service with no dependents. After migration, `troll release <port>` no longer sees the shared-use list and can release the service without `--force-shared`, leaving its consumers without the registry safeguard. The report should retain these fields and the batch write should carry them forward, or classify records that cannot be represented as unparseable rather than silently discarding them.

#### Informational

- **Informational — `tree/crates/troll-core/src/legacy.rs:389-394`.** The `already_registered` match checks only port, project, and service, not bind or role. If the registry has the same port/project/service as a legacy candidate but the candidate says `role = "service"` on `127.0.0.1` while the current entry is an `app` on `0.0.0.0`, the report says “already registered” and `--apply` omits the candidate instead of surfacing the metadata difference as a conflict. The existing entry remains unchanged. Compare the other allocation-relevant fields before calling it a match.

#### Review notes

The cold read was written before opening the diff or implementation files. The scoped implementation and changed files were inspected, including the legacy parser and batch claim path, setup wizard and unit installer, plugin package files, help and command documentation, and the fixtures/tests. I found no reachable production `unwrap`, `expect`, or `panic` in this area that presents a separate actionable defect; the visible `expect` calls are on fixed internal paths or invariants, and the test panics are test-only.

No build or tests were run, as instructed. The coordinator reports `just ci` green at `dd088d7`; plugin acceptance evidence is recorded in `tree/docs/reports/2026-11-30-task-4.2-plugin-acceptance.md`. That evidence confirms Claude validation and discovery plus Codex marketplace installation, but explicitly does not confirm that a Codex session lists the skill and six tools.

### Service, page and MCP, mechanical (Luna, medium; instrument failure)

Holds

### Batch B mechanical review — service, page, MCP

- **Target:** `dd088d7` (`checkpoint/0.0.32`), as identified by the lane brief.
- **Base:** `42098e4`, as identified by the lane brief.
- **Area:** tasks 3.1–3.3 and their service, page, MCP, timestamp, probe, core and command changes.
- **Mode:** MVP; threat sketch: hostile browser page accessing loopback, with the local user trusted.
- **Review method:** read-only static review of the supplied `change.diff`, changed source and tests, plan, architecture, selected ADRs, guides and known-review/backlog records. The checkout directory is not a Git repository, so ancestry and commit identity were not independently verified.
- **Checks:** no build, tests or browser run was performed, per instruction. The reported `just ci` result (346 tests) is coordinator evidence and was not independently reproduced here.

No blocking or hardening finding was confirmed. Host validation and mutation-token checks cover the implemented HTTP surface; lease renew/release compare a supplied lease identity inside the locked update; MCP tool inputs are decoded at their boundary and synchronous work is dispatched to blocking workers.

#### Findings

##### Minor — full guide omits supported service settings

**Location:** `tree/docs/llm-guide-full.md:151-162`.

The guide says the following table lists the available configuration fields, but omits `service_port` and `sweep_interval`. The same guide says `troll serve` uses both settings, and the parser accepts them. A user following only the full guide cannot discover how to configure a default service port or change the automatic sweep interval; `troll serve` then reports that `--port` or `service_port` is required when no flag is supplied.

##### Informational — logger worker write failures are silent

**Location:** `tree/crates/troll/src/serve/log.rs:39-55,59-62,102-104`.

If the log writer returns a permanent I/O error, `write_log` exits the worker with an error before it signals `finished`. The `JoinHandle` and worker result are discarded, later `try_send` calls ignore `TrySendError::Disconnected`, and shutdown ignores the missing completion signal. For example, if the service's standard-error pipe is closed, its first failed log write terminates the worker; the HTTP service remains live but silently stops logging requests, sweeps and shutdown. This does not give the plan's browser attacker a new path and does not corrupt registry data.

#### Non-findings and scope

- No new realistic browser attack was found: a hostile origin cannot satisfy the exact Host allowlist through ordinary browser requests, and cross-origin reads/mutations remain constrained by the browser headers and token requirement.
- The page uses text nodes for registry and process values, and its release flow sends the captured lease timestamp.
- Known deep-review findings and rulings were not repeated. The review notes and backlog were consulted only after the cold read.
- The cold-read note records the plan-derived checks before the diff was opened; it contains no source-level finding and therefore provides no independent corroboration.

#### Evidence limits

The supplied `change.diff` and extracted tree were the only candidate evidence available. The directory has no Git metadata usable by this lane. The coordinator's full-gate result and the acceptance evidence for other tasks remain reported evidence; this review did not rerun them.

## Re-reviews, verbatim

Links of the form `tree/...` refer to each reviewer's snapshot of the round's merged checkpoint. Headings are nested three levels deeper than in the originals; text inside code fences is unchanged.

### Fix round 1, import (Sol, deep)

Does not hold

#### Batch B focused re-review of `import-legacy`

Reviewed `6e3e076` against `dd088d7` in the `8b74ed2` extract. All four changed Rust files match the diff's target blob IDs. All five diff sections, including the JSON guide hunk in the integrated guide, pass a reverse-apply check without writing files. The coordinator reported a green `just ci` with 367 tests at `8b74ed2`. The cases below follow from static source inspection. This lane ran neither a build nor a test. HEXE dispatched the lane as `gpt-6.2-sol`. The runtime model and effort are unverified.

Four blockers affect the trusted local migration. Each can be reached through `troll import-legacy <dir> --apply` with an empty registry and ordinary legacy inputs. The plan gives a hostile web page no path to this command. [CLI dispatch](tree/crates/troll/src/commands/mod.rs#L124) · [Threat sketch](tree/docs/plans/2026-11-29-troll-plan.md#L22)

##### Blocking

###### 1. An unreadable process identity now makes a row eligible for apply (I1 regression)

Put `port = 8123`, `service = "Preview UI"`, `pid = "unknown"`, and `processStartTicks = 501` in `preview.toml`, with no release marker. At the base, the optional PID decoder produced a row error. The new decoder records `Decimal::Invalid`, the process identity becomes `None`, and the required-PID check at line 634 only rejects `Decimal::Absent`. The row reaches `permanent_candidates` with a note and apply writes a permanent claim. Removing the tick field still leaves the invalid PID eligible. With a readable PID and unreadable ticks, the code falls back to PID-only liveness, so a reused live PID can also cause apply to register a stale claim that the base refused. [Base decoder in the diff](change.diff#L68) · [New decoder](tree/crates/troll-core/src/legacy.rs#L108) · [Eligibility](tree/crates/troll-core/src/legacy.rs#L603) · [Process identity](tree/crates/troll-core/src/legacy.rs#L778) · [Apply selection](tree/crates/troll/src/commands/import.rs#L77)

The ruling fixes a diagnostic for rows that can already be shown dead. Released and high-port rows with a bad PID now reach `dead_claims`, and a readable PID shown absent can establish death despite bad ticks. For an otherwise active row, a malformed identity should remain an invalid claimant so it can dispute the port without being applied itself. Preserve candidate eligibility on a probe error for a well-formed identity. The new core test explicitly expects the two malformed active rows to become candidates, so green CI is consistent with this regression. [New test](tree/crates/troll-core/tests/legacy.rs#L348)

###### 2. Markdown can apply a fenced example and suppress a real claim in the same file (B3)

Consider this `ports.md`, with four spaces before the three backticks on line 2.

````markdown
```markdown
    ```
- **8123** — `example-ui` Sample claim.
```

- **8124** — `real-ui` Real claim.
````

Markdown allows up to three leading spaces on a top-level closing fence. Line 2 is literal code, line 4 closes the fence, and 8124 is the real list item. The importer trims the indentation, so it closes on line 2, reads 8123 as a claim, opens a new fence on line 4, and ignores 8124. The preview and apply result each contain only 8123. A second variant is a fence opened on an indented continuation of a list item and left open when that item ends. The scanner keeps the fence open across the next top-level claim. The current test exercises marker kind, run length, and trailing text with fence indentation fixed at two spaces. [Scanner](tree/crates/troll-core/src/legacy.rs#L359) · [Regression test](tree/crates/troll-core/tests/legacy.rs#L308) · [CommonMark fenced code rules](https://spec.commonmark.org/0.31.2/#fenced-code-blocks)

###### 3. A readable port can still disappear from conflict detection (B1)

In `admin.md`, use `` - **8123 — `admin-ui` Admin UI. `` with the closing bold marker missing. Add a valid claim for 8123 in a second file. The port is a complete decimal number before the normal dash separator. The Markdown parser emits a diagnostic and continues before extracting the number or recording a claimant. The second file remains a permanent candidate, so apply writes 8123 despite the dispute. The new malformed Markdown test keeps the closing marker and breaks only the service name. [Markdown error branch](tree/crates/troll-core/src/legacy.rs#L388) · [Conflict collection](tree/crates/troll-core/src/legacy.rs#L462) · [Regression test](tree/crates/troll-core/tests/legacy.rs#L334)

A JSON object has a similar failure when the port is unique and a different identity key is repeated. With `{"port":8123,"pid":"unknown","pid":"unknown","service":"Admin UI"}`, both derived struct decoders reject the duplicate `pid`. The second error is discarded and the otherwise readable port becomes a file diagnostic only. An absent or ambiguous port is a different case. The fixture here supplies one clear, in-range port and no evidence of release. [JSON fallback](tree/crates/troll/src/commands/import.rs#L165) · [Identity fields](tree/crates/troll-core/src/legacy.rs#L130) · [Required dispute rule](tree/CHANGELOG.md#L7)

###### 4. Splitting mixed TOML can erase an invalid field from a flat claim (B2 regression)

In `admin.toml`, use this record with a structured bind address entered where the legacy flat format expects a string.

```toml
port = 8123
service = "Admin UI"
bind = { host = "0.0.0.0", port = 8123 }
```

The base decoded the entire flat record and refused the table-valued `bind`. The new splitter consumes `bind` as a named table because it contains a `port`, reports that table as skipped because it lacks a description, and leaves `bind` out of the flat row. The flat row now validates and apply writes the default `127.0.0.1`. The diagnostic labels `bind` as a skipped table even though it was supplied as a field of the imported claim. The ruling to skip descriptionless sibling tables covers metadata such as `[server]`. A recognized flat field also needs to survive shape classification and validation. The new mixed-shape tests combine valid records and use `worker`, which has no meaning as a flat field. [Field types](tree/crates/troll-core/src/legacy.rs#L62) · [Former flat dispatch](change.diff#L203) · [New shape split](tree/crates/troll-core/src/legacy.rs#L292) · [Default bind](tree/crates/troll-core/src/legacy.rs#L677) · [Mixed-shape tests](tree/crates/troll-core/tests/legacy.rs#L240)

##### Minor and informational findings

- **Minor, full guide conflict precedence.** A registry with `8123`, project `example-ui`, and service `Example UI`, plus a matching valid legacy row and a separate malformed live claimant for 8123, produces a conflict. The full guide's matching-entry rule reads as unconditional and gives no account of the invalid claimant. The detailed JSON guide describes `invalid_claimants`, and the changelog explains that they withhold the port. A reader relying on the full guide alone gets the wrong result for this case. [Full guide](tree/docs/llm-guide-full.md#L91) · [Classifier precedence](tree/crates/troll-core/src/legacy.rs#L526) · [JSON guide](tree/docs/guides/json-output.md#L381)
- **Minor, a directory path ending in `/.` is refused.** `project = "/srv/work/example-app/."` names the same directory as `/srv/work/example-app/`. The splitter selects `.` and the registry slug validator rejects it, so the valid directory basename is lost and the row is diagnosed instead of imported. The tested absolute path and repeated trailing slashes work. This edge case is visible in the preview, and the supplied material does not establish that the maintainer's files use the dot form. [Path mapping](tree/crates/troll-core/src/legacy.rs#L647) · [Project validation](tree/crates/troll-core/src/validate.rs#L342) · [Path cases](tree/crates/troll/tests/import.rs#L453)
- **Informational, disputes among only invalid legacy rows are absent from `conflicts`.** Two files with well-formed port 8123 and invalid project names are both diagnosed. The loop visits only ports with a candidate, so the summary reports zero conflicts and the invalid rows lack a grouped port. No candidate gets written, so the apply safeguard holds. This is narrower than the base changelog's two-files-for-one-port description. [Conflict loop](tree/crates/troll-core/src/legacy.rs#L503) · [Base behavior described in the changelog](tree/CHANGELOG.md#L41)

##### Rulings and controls

| Ruling | Result |
| --- | --- |
| B1, invalid row hides a dispute | The bad project from the prior review, wrong-typed TOML project, wrong-typed JSON service, and Markdown with a missing service after a complete bold port all withhold the port. Released structured rows are excluded from dispute recovery even if `status` is malformed and `state` identifies release. The readable-port gaps in blocker 3 remain. [Recovery and grouping](tree/crates/troll-core/src/legacy.rs#L470) · [Structured fixtures](tree/crates/troll/tests/import.rs#L288) |
| B2, mixed TOML | The three requested pairs retain both well-formed claims. `port` and `ports` arrays are scanned independently and the metadata-only `[server]` gets a skip reason. Blocker 4 concerns the newly ambiguous case where a table occupies a recognized flat field. [Shape dispatch](tree/crates/troll-core/src/legacy.rs#L292) · [Metadata assertion](tree/crates/troll-core/tests/legacy.rs#L209) |
| B3, Markdown fences | Ordinary backtick and tilde fences work, including a longer closing marker, a short run inside a fence, and a different marker inside a fence. Indentation and container boundaries still matter as shown in blocker 2. [Fence handling](tree/crates/troll-core/src/legacy.rs#L359) |
| B4, unrepresentable year | Fixed at the row boundary. The year range is checked after all date parser branches and agrees with the registry calendar-date format. Other candidates can still be applied. [Date parser](tree/crates/troll-core/src/legacy.rs#L849) · [Registry codec](tree/crates/troll-core/src/model.rs#L96) |
| B5, unbounded per-file read | Fixed. Files already over 1 MiB are diagnosed from metadata. The `take` limit reads at most one extra byte to detect growth past the cap after the metadata check. Exactly 1 MiB is eligible for parsing. [Bounded reader](tree/crates/troll/src/commands/import.rs#L183) |
| I1, bad PID hides certain death | The released and high-port fixture rows receive dead diagnostics, as ruled. A decode error in another claim field can still leave a released row in `unparseable`. Its recovered release state prevents a dispute, so neither category makes it eligible. Blocker 1 covers the new eligibility for active malformed process records. [Classification order](tree/crates/troll-core/src/legacy.rs#L603) · [Invalid identity recovery](tree/crates/troll-core/src/legacy.rs#L716) |
| M1, global JSON rule | Fixed in the integrated manual. A pre-report failure uses the regular error format. After stdout carries the report, success or a later error uses stderr. [Global rule](tree/docs/llm-guide-full.md#L17) · [JSON contract](tree/docs/guides/json-output.md#L389) · [Implementation](tree/crates/troll/src/commands/import.rs#L77) |
| `container` and `used_by` | Service containers are checked with registry validation in preview and copied into the batch request. App containers are visible in both report formats and omitted from apply as ruled. `used_by` stays absent. Existing matches remain classified by port, project and service, so an already-registered service is not updated solely to add container metadata. [Preview validation](tree/crates/troll-core/src/legacy.rs#L663) · [Apply mapping](tree/crates/troll/src/commands/import.rs#L244) · [Human report](tree/crates/troll/src/commands/import.rs#L341) |
| `project` directory paths | POSIX absolute and relative paths with ordinary last components map to those components. Original path text is retained in the report. Slash-only paths produce diagnostics and a pathname cannot influence role inference. See the minor finding for `/.`. [Mapping and role order](tree/crates/troll-core/src/legacy.rs#L641) · [Diagnostic](tree/crates/troll-core/src/legacy.rs#L706) |

The source inventory uses a read-only open. The registry-home containment check runs before snapshot loading can create a lock, and apply passes only candidates to the existing locked batch operation. The batch validates again under the lock and an insertion refusal returns before publication. The patch adds no source-directory write on the reviewed paths. [Command order](tree/crates/troll/src/commands/import.rs#L61) · [Read and containment](tree/crates/troll/src/commands/import.rs#L183) · [Locked claims](tree/crates/troll-core/src/ops.rs#L43) · [Store publication order](tree/crates/troll-core/src/store.rs#L104)

##### Test sensitivity by inspection

| New or amended test | What a regression would fail, and what can still pass |
| --- | --- |
| `imports_flat_claim_alongside_port_array`, `imports_named_claim_alongside_port_array`, `imports_named_claim_alongside_flat_claim` | Each fails if its pairing drops a claim, yields an unexpected diagnostic, or changes the expected port, service, or location. All can pass while the `bind` collision in blocker 4 persists. [Tests](tree/crates/troll-core/tests/legacy.rs#L240) |
| Amended `classifies_anonymised_legacy_shapes_and_preserves_locations` | Omitting the `[server]` skip, treating it as an error, or losing its section name fails the amended checks. [Assertions](tree/crates/troll-core/tests/legacy.rs#L196) |
| `ignores_example_claims_inside_markdown_fences` | A leaked sample, lost real bullet, incorrect line number, or diagnostic fails these cases. Both blocker 2 variants pass undetected. [Test](tree/crates/troll-core/tests/legacy.rs#L308) |
| `malformed_markdown_with_a_readable_port_disputes_it` | Dropping the dispute for this missing-service row fails. A missing bold delimiter is unexercised, and the test does not assert membership of the diagnostic in `invalid_claimants`. [Test](tree/crates/troll-core/tests/legacy.rs#L334) |
| `malformed_process_fields_leave_claims_classifiable` | Fails if the released, high-port, or absent-PID rows cease to be reported dead. Its active-row assertions enshrine blocker 1. [Test](tree/crates/troll-core/tests/legacy.rs#L348) |
| `invalid_project_disputes_a_port_under_apply` | Fails if the conflict or invalid claimant disappears, apply writes anything, or the human conflict omits the invalid file or reason. The cold-read concern about the human assertion is refuted. `Unparseable` is printed before the `Conflicts` heading that bounds the search. [Test](tree/crates/troll/tests/import.rs#L253) · [Output order](tree/crates/troll/src/commands/import.rs#L287) |
| `malformed_structured_rows_dispute_only_ports_they_might_hold` | Fails if either malformed live row is ignored, the released row blocks 8125, or the written ports differ. It does not distinguish a matching process identity from an absent or reused one on an invalid structured row. It also cannot catch duplicate identity fields. [Test](tree/crates/troll/tests/import.rs#L288) |
| `oversized_file_is_reported_and_other_files_are_read` | Fails if a stable file one byte above the cap is admitted, or an exactly-at-cap file is refused. Removing only `take` can pass because the oversized fixture is rejected by metadata. A controlled reader or file growth after metadata is needed to catch that omission. [Test](tree/crates/troll/tests/import.rs#L340) · [Read stages](tree/crates/troll/src/commands/import.rs#L183) |
| `out_of_range_claim_years_are_row_diagnostics_under_apply` | The signed negative example catches removal of the year guard. `10000-01-01T00:00:00` already fails the pinned ISO year parser, which accepts unsigned four-digit years or signed six-digit expanded years. The positive fixture would still pass if only the upper limit were removed. [Test](tree/crates/troll/tests/import.rs#L370) · [Parser call](tree/crates/troll-core/src/legacy.rs#L849) |
| `apply_persists_service_containers_and_reports_app_containers` | Fails if either JSON container is lost, the invalid service container is admitted, service persistence drops `container`, or app persistence retains it. The persisted registry is opened for both role assertions. [Test](tree/crates/troll/tests/import.rs#L406) |
| `apply_maps_project_paths_and_rejects_slash_only` | Fails if either tested basename or the preserved absolute source text is missing, slash-only input is admitted, or the apply response returns different project names. No dot-terminated directory is exercised. [Test](tree/crates/troll/tests/import.rs#L453) |

### Fix round 1, init and setup (Sol, deep)

Does not hold

Focused deep re-review of `dd088d7..8adb70a`, with source locations in the integrated `8b74ed2` extract. Minimum viable product (MVP) mode. Lease recovery can still release another agent’s reservation. Service setup can start a different unit, and init can accept a foreign listener or move away from its own running service. [Cold read](cold-read.md)

##### Blocking findings

###### B1 · Confirmed · Matching lease labels cannot establish ownership after a lost reply

Two agents in the same project can both request a lease with purpose `preview`. Agent A times out and its request never commits. B successfully leases the lowest free port. A’s recovery read can show exactly one match, even one created after A submitted its request. Both skills, the MCP tool description, and the full guide leave A with those two reusable labels as its attribution rule. If A takes B’s `leased_at` from that read and releases the lease, the locked timestamp check succeeds and B loses its reservation while preparing to bind. The request has no unique allocation identifier and release passes no holder constraint. Require request-specific evidence before adopting a lost allocation, such as a unique marker included in its purpose when requesting it. The same-timestamp retry rule fixes the original scenario when the agent already has the lease identity. [Claude skill](tree/integrations/claude-code/skills/troll/SKILL.md#L18) · [Codex skill](tree/integrations/codex/skills/troll/SKILL.md#L18) · [MCP input](tree/crates/troll/src/mcp.rs#L93) · [MCP recovery text](tree/crates/troll/src/mcp.rs#L235) · [Full guide](tree/docs/llm-guide-full.md#L153) · [Release builder](tree/crates/troll/src/commands/registry.rs#L142) · [Locked deletion](tree/crates/troll-core/src/ops.rs#L180)

###### B3 · Confirmed · An unset or relative override can still split setup and service homes

A desktop session can set an absolute `XDG_STATE_HOME` in the user manager while the terminal invoking `troll init` has it unset. With the ordinary shared configuration home, systemd loads the intended unit and starts it successfully. The wizard shows `$HOME/.local/state/troll`, while the daemon inherits the manager’s override and publishes its status, lock and token there. The CLI’s `doctor` can claim the service is stopped and clients reading the token at the wizard’s path cannot authenticate. Relative values have the same issue because the CLI resolves them to the fallback and the unit omits the assignment. The resolved absolute homes, including fallbacks, need to carry through to the service. [Home resolver](tree/crates/troll/src/platform.rs#L40) · [Unit rendering](tree/crates/troll/src/setup/mod.rs#L167) · [Service startup](tree/crates/troll/src/serve/mod.rs#L38) · [Status lookup](tree/crates/troll/src/commands/doctor.rs#L227) · [systemd process environment](https://www.freedesktop.org/software/systemd/man/latest/systemd.exec.html#Environment%20Variables%20in%20Spawned%20Processes)

###### B3 · Confirmed · Activation by name can select an older unit in another home

A user has an active `troll.service` from `~/.config/systemd/user` on port 8123. They export a different `XDG_CONFIG_HOME` in one terminal, run interactive init with a fresh registry, accept the new port it proposes and agree to activation. The new unit is written under the shell’s configuration base and correctly pins that base. The manager still searches its own directories and finds the old unit by name. Both commands can succeed while the dashboard uses the old registry and the new claimed port stays silent. The note advises action when the name cannot be found and is surfaced after activation. Where there is no old unit, the note explains the common discovery failure. Verify that activation targets the published unit and report a mismatch before enabling by name. [Unit path and discovery note](tree/crates/troll/src/setup/mod.rs#L18) · [Activation runner](tree/crates/troll/src/setup/mod.rs#L255) · [Wizard sequence](tree/crates/troll/src/wizard/mod.rs#L197) · [systemd user unit search path](https://www.freedesktop.org/software/systemd/man/latest/systemd.unit.html#Unit%20File%20Load%20Path) · [systemctl enable by name or path](https://www.freedesktop.org/software/systemd/man/latest/systemctl.html#Unit%20File%20Commands)

###### B3 · Confirmed · Setup newly rejects XDG values systemd can represent

An existing installation can use an absolute `XDG_STATE_HOME` with a tab in its directory name. With the value already present in the user manager, the old unit inherited it and both CLI and daemon could use it. Updating that unit now fails with `SetupIo`, even with `--force`. The error and test treat control characters as unrepresentable. In the checked systemd v255 and v262 sources, `Environment=` C-unescapes the quoted assignment and validates the resulting value as UTF-8, which allows a tab. The executable-path restrictions are separate. [New refusal](tree/crates/troll/src/setup/mod.rs#L175) · [Refusal fixture](tree/crates/troll/tests/setup.rs#L344) · [systemd assignment parser](https://github.com/systemd/systemd/blob/v255/src/core/load-fragment.c#L2529-L2555) · [systemd tab escape](https://github.com/systemd/systemd/blob/v255/src/basic/escape.c#L114-L135) · [systemd v255 value validation](https://github.com/systemd/systemd/blob/v255/src/basic/env-util.c#L53-L68) · [systemd v262 value validation](https://github.com/systemd/systemd/blob/v262/src/basic/env-util.c#L56-L71)

###### B4 · Confirmed · Setup still reports success for executable paths a supported systemd parser rejects

The original quote, backslash and ASCII control cases now return `InvalidExecutablePath` before publication. A Linux installation with a literal asterisk in the executable’s parent directory still slips through, for example `/opt/troll*/bin/troll`. Setup writes that path and reports success. On systemd v262, the `ExecStart=` parser calls `string_is_safe` with no flags after parsing and specifier expansion. That version rejects glob characters in the decoded path, including a literal asterisk. Quoting the word leaves the same decoded path. The unit therefore still fails to load on that version. [Executable validator](tree/crates/troll/src/setup/mod.rs#L137) · [Error mapping](tree/crates/troll/src/error.rs#L233) · [systemd v262 command parser](https://github.com/systemd/systemd/blob/v262/src/core/load-fragment.c#L916-L945) · [systemd v262 character checks](https://github.com/systemd/systemd/blob/v262/src/basic/string-util.c#L1077-L1102)

###### B5 · Confirmed · A matching binary can belong to a different Troll instance

Initialize profile A with a permanent service claim for 8123 and leave it stopped. Start `troll serve --port 8123` with the same binary and a separate configuration, registry and state home B. This is supported by `serve`, which takes a lock per state directory and can take an explicit port without consulting A’s claims. Re-run init in A. The matching registry entry and the executable or process name pass the exception, so init says the running service will keep serving 8123. That dashboard has B’s registry and token. If A later starts its own unit the bind fails. The socket check also ignores address, so a same-named owner on IPv6 can pass despite `serve` only supporting IPv4 loopback. The instance check needs to tie the listener to the selected state and registry. The existing boot, PID and process-start identity in `serve.status` can help, but the status currently carries no registry identity. [Claim pattern and owner check](tree/crates/troll/src/wizard/ports.rs#L38) · [Listener exception](tree/crates/troll/src/wizard/ports.rs#L150) · [Wizard message](tree/crates/troll/src/wizard/mod.rs#L141) · [Serve startup and supported bind](tree/crates/troll/src/serve/mod.rs#L38) · [Published service identity](tree/crates/troll/src/serve/status.rs#L15)

###### B5 · Confirmed · Re-init can still move its own active service configuration by default

Run the service from an executable named `troll-dev` on its claimed port 8123. Upgrade the binary at the same path by replacing its inode while the service is still running. Linux now reports the old executable with a ` (deleted)` suffix, and the old process name is `troll-dev`. Init rejects its own listener and silently offers 8124 under otherwise ordinary defaults. Accepting the proposed port and both confirmations adds a second permanent claim and saves 8124 while the old process still serves 8123. The same divergence occurs with an ordinary binary named `troll` if the operator changes the lease range to include the running port, because reserved ports are removed before the ownership check. If the operator changes the lease range and keeps the running port, the summary shows the new range while the live HTTP service keeps allocating from its startup range. CLI and MCP calls use the new range immediately. Surface the existing service and the activation consequences before offering a change. [Default search](tree/crates/troll/src/wizard/ports.rs#L62) · [Owner metadata](tree/crates/troll-probe/src/linux.rs#L581) · [Wizard apply](tree/crates/troll/src/wizard/mod.rs#L174) · [Startup context](tree/crates/troll/src/serve/mod.rs#L38) · [HTTP lease handler](tree/crates/troll/src/serve/api.rs#L232) · [Linux proc executable link](https://man7.org/linux/man-pages/man5/proc_pid_exe.5.html) · [systemctl service commands](https://www.freedesktop.org/software/systemd/man/latest/systemctl.html#Service%20Commands)

###### B5 · Confirmed · Running out of suggestions can still hide a valid manual port

The wraparound covers 8123 through 65535 when the configured port is 65535. On a host with ephemeral range 32768–65535 and a valid lease range of 8123–32767, an existing configuration can still contain port 65535, for example after the kernel range is expanded. Port 8000 can be completely free and valid for this wizard. Init exits `NoServicePort` before presenting the manual entry prompt. The original 65535 example with an ordinary free stock-range candidate is fixed. Either find a valid lower candidate or let interactive users enter one when the automatic search is exhausted. [Candidate range](tree/crates/troll/src/wizard/ports.rs#L81) · [Explicit port validation](tree/crates/troll/src/wizard/ports.rs#L108) · [Suggestion precedes prompt](tree/crates/troll/src/wizard/mod.rs#L129) · [Config accepts nonzero service ports](tree/crates/troll-core/src/config.rs#L133)

##### Other rulings and documentation

- **B2 and setup-lock race · Informational rulings stand.** The final config check still precedes staging and publication. The registry and configuration updates still use separate locking. These are the scenarios already recorded in the backlog. [Final recheck](tree/crates/troll/src/wizard/mod.rs#L294) · [Backlog](tree/BACKLOG.md#L39)
- **B6 · Fixed.** The repository instructions give the prerequisite, both printed host commands and the fresh session. The installer continues to print the appropriate marketplace and plugin commands for each host. [Repository instructions](tree/AGENTS.md#L19) · [Installer output](tree/crates/troll/src/setup/plugins.rs#L117)
- **B7 · Fixed.** Both byte-identical skills separate ephemeral, leased and permanent ports. A throwaway server that can report its assigned port uses port 0. The short and full guides give the same rule. [Claude skill](tree/integrations/claude-code/skills/troll/SKILL.md#L10) · [Codex skill](tree/integrations/codex/skills/troll/SKILL.md#L10) · [Short guide](tree/docs/llm-guide.md#L5) · [Full guide](tree/docs/llm-guide-full.md#L5)
- **Provenance · Fixed.** Removing the enumerated ranges and five blank lines from tagged `v0.1.4` at `34f929f` reconstructs the vendored renderer byte for byte. The plan synopsis and package preflight keep their assigned dispositions. [Provenance](tree/crates/troll/vendor/setup-wizard/PROVENANCE.md#L13) · [Plan backlog](tree/BACKLOG.md#L41) · [Security backlog](tree/docs/security/backlog.md)
- The new error code and optional JSON `note` match the shipped output. The full guide’s configuration defaults and its two-stream `import-legacy --apply --json` description match the source. The guide’s service behavior and recovery limitations are covered in B1, B3, B4 and B5 above. [JSON setup contract](tree/docs/guides/json-output.md#L40) · [Error mapping](tree/crates/troll/src/error.rs#L233) · [Full guide](tree/docs/llm-guide-full.md#L11) · [Import output](tree/crates/troll/src/commands/import.rs#L77) · [Config](tree/crates/troll-core/src/config.rs#L133)
- The blocking scenarios use ordinary local operations or valid Linux paths. The browser-facing entry points are confined to the HTTP API and page. [Threat sketch](tree/docs/plans/2026-11-29-troll-plan.md#L22)

##### Test sensitivity

| Changed coverage | What it detects and what can still pass |
| --- | --- |
| [MCP descriptions](tree/crates/troll/tests/mcp.rs#L226) | Reads real `tools/list` metadata and rejects the old retry phrases if they replace the asserted new text. It accepts the label-only allocation rule and also passes if contradictory directions are appended. The claim assertion only rejects the substring `lease found`. It exercises no allocation, renewal, release or skill packaging. |
| [Keep a running port](tree/crates/troll/src/wizard/tests.rs#L441) | Removing either the process-name or path branch fails a fixture, including the existing-claim recovery with no config. It asserts unchanged registry entries, port and human output. The fixture proves name or path matching and supplies no service status or registry identity. It passes for the foreign-instance logic and does not exercise an upgrade of a running renamed binary. |
| [Refuse wrong or missing owners and claims](tree/crates/troll/src/wizard/tests.rs#L491) | Rejects a foreign name, a listener with no matching claim, and a second socket with no visible owner. Removing the corresponding guards causes the explicit-port checks to succeed and the test fails. It does not exercise a foreign process sharing the name or executable, a socket on the wrong address, or an ambiguous probe across the final confirmation. The existing late-listener test still checks an ordinary competing listener. [Late recheck](tree/crates/troll/src/wizard/tests.rs#L535) |
| [Wrap from 65535](tree/crates/troll/src/wizard/tests.rs#L517) | Fails if wraparound is removed, or if the lease range, a contrary claim or a known listener can displace the expected 8127. It still passes when all usable lower candidates are below 8123 and the wizard exits before allowing a manual choice. |
| [XDG rendering and discovery](tree/crates/troll/tests/setup.rs#L288) · [Init `--yes --service`](tree/crates/troll/tests/setup.rs#L176) | The fixtures detect dropping either assignment, breaking the sample quoting and percent escaping, or losing the note in the checked outputs. They inspect the installed text. The scripted activation path checks the command arguments, so loading an old unit under the same name can pass. [Runner and consent](tree/crates/troll/src/wizard/tests.rs#L595) |
| [Unset XDG](tree/crates/troll/tests/setup.rs#L328) · [Relative config XDG](tree/crates/troll/tests/setup.rs#L423) · [Invalid XDG](tree/crates/troll/tests/setup.rs#L344) | Catches a change to the current omission behavior, the relative config install path, or failure to reject the three sampled state values before writing. Relative state is untested. The omission expectations pass in the manager-inheritance failure. The invalid-value test treats a newline as unrepresentable even though systemd’s parser supports the escaped value. |
| [Executable rendering and refusal](tree/crates/troll/src/setup/mod.rs#L303) · [Copied binary](tree/crates/troll/tests/setup.rs#L372) · [Running executable path](tree/crates/troll/tests/setup.rs#L202) | The renderer tests catch loss of quoting, percent doubling, the dollar prefix or rejection of the listed characters. The copied executable asserts the exit code, error kind and lack of unit publication. The general integration assertion duplicates the renderer’s transformations. None submits the result to systemd’s parser, so the v262 path case can pass. |

##### Evidence

The supplied 60,149-byte diff matches the Git diff for `dd088d7..8adb70a` byte for byte. All 154 extracted file contents and modes match `8b74ed2`. The other lane’s changes to the JSON guide are confined to its import section. I checked the focused code paths, tests and upstream systemd source statically. The coordinator reports a green host `just ci` at `8b74ed2` with 367 tests, including socket and terminal coverage. This review ran no builds, tests, service activations or plugin hosts. The systemd outcomes above follow from source and documented manager behavior.

### Fix round 2, import (Sol, deep)

Does not hold

#### Batch B focused re-review of `import-legacy`

Reviewed `7f52d26` against `6812b4a` in the `5fc1d79` extract, in MVP mode. Three blockers affect the ordinary local migration. Each is reachable through the trusted user's CLI with an empty registry. The plan exposes no import entry point to a web page. [CLI dispatch](tree/crates/troll/src/commands/mod.rs#L124) · [Threat sketch and entry points](tree/docs/plans/2026-11-29-troll-plan.md#L22)

##### Blocking

###### 1. A list-item fence can expose an example before the item ends

Use this `ports.md`. The opener is indented four spaces, and the example and closer are indented two spaces.

````markdown
- Documentation for the example

    ```markdown
  - **8123** — `example-ui` Sample claim.
  ```
- **8124** — `real-ui` Real claim.
````

The list item's content starts at two spaces. The fence opens two spaces further in, which CommonMark permits. The scanner ends the fence when the indentation falls below the opener's four spaces. It reprocesses the two-space code line as a claim and then treats the actual closer as another opener. The next top-level item clears that fence. Apply writes both 8123 and 8124. The round-1 scanner kept 8123 inside the fence for this input, so its appearance as a candidate is a round-2 regression. [Fence exit and bullet scan](tree/crates/troll-core/src/legacy.rs#L413) · [Apply selection](tree/crates/troll/src/commands/import.rs#L81) · [CommonMark list items](https://spec.commonmark.org/0.31.2/#list-items) · [CommonMark fenced code](https://spec.commonmark.org/0.31.2/#fenced-code-blocks)

A fence can also open directly after a list marker. Replacing the first three lines above with a single line consisting of `- ` followed by the opening fence produces the same erroneous apply set. The scanner records the item's indentation but does not examine the text after the list marker for a fence. This form already leaked the sample in round 1. [Opening and list handling](tree/crates/troll-core/src/legacy.rs#L427) · [CommonMark list items](https://spec.commonmark.org/0.31.2/#list-items)

###### 2. Round 2 imports a claim-shaped line from an indented Markdown example

Use the following file with four spaces on each of the three example lines.

````markdown
## Example

    ```markdown
    - **8123** — `example-ui` Sample claim.
    ```

- **8124** — `real-ui` Real claim.
````

CommonMark treats the three lines as literal indented code. At `6812b4a` the scanner treated the backticks as a fence and ignored the sample. Round 2 correctly rejects those markers as fences, then strips indentation before checking for a port bullet. Apply now writes 8123 as well as 8124. The new four-space test covers a marker followed by a real bullet and a marker inside an open fence. It has no four-space example bullet outside a fence. [Indentation gate and bullet scan](tree/crates/troll-core/src/legacy.rs#L428) · [Round-1 behavior in the removed lines](change.diff#L102) · [Four-space test](tree/crates/troll-core/tests/legacy.rs#L362) · [CommonMark indented code](https://spec.commonmark.org/0.31.2/#indented-code-blocks)

###### 3. Round 2 rejects a mixed TOML file with a complete named claim

Use this `mixed.toml` with two distinct ports.

```toml
port = 8123
project = "example-ui"
note = "Example UI"

[service]
port = 8124
purpose = "Shared cache"
```

Round 1 scanned the flat claim and the independently complete named claim. Round 2 reserves every recognized flat record field name as soon as a scalar root `port` exists. It folds the `[service]` table into the flat record, where `service` must be a string. The report shows an invalid flat row for 8123, has no claim or separate diagnostic for 8124, and writes neither port. If another file claims 8124, apply can write that competing row without showing the lost claim. The prior bad-`bind` example is fixed, but the reservation also changes the valid named-plus-flat case. The existing mixed test uses `[worker]`, which avoids the collision. [Flat fields and record types](tree/crates/troll-core/src/legacy.rs#L19) · [Shape dispatch](tree/crates/troll-core/src/legacy.rs#L312) · [Flat decode and recovery](tree/crates/troll-core/src/legacy.rs#L358) · [Mixed test](tree/crates/troll-core/tests/legacy.rs#L270) · [Original mixed-shape ruling](tree/docs/reviews/2026-11-30-batch-B-review.md#L20)

##### Minor

- The full guide now gives a competing invalid claimant precedence over a matching registry entry. Its preceding sentence still says an invalid row with a readable live port appears under `invalid_claimants` without stating when the group exists. With one malformed legacy row for a port and an existing permanent registry entry for it, the report has one `unparseable` row and zero conflicts. A conflict group needs a valid legacy candidate or at least two invalid legacy claimants. The apply set remains empty in the single-invalid case. [Full guide](tree/docs/llm-guide-full.md#L93) · [Conflict group construction](tree/crates/troll-core/src/legacy.rs#L525) · [Invalid-only group threshold](tree/crates/troll-core/src/legacy.rs#L566)

##### Informational backlog

- A JSON object with the duplicate `pid` from the new fixture and a quoted decimal `"port":"8123"` remains a file diagnostic and lets a competing 8123 candidate through. The regular identity decoder can read the string, while the duplicate-key fallback accepts only JSON integers. This requires a malformed duplicate-key object with a wrong-typed port outside the fixture. [Regular identity decode](tree/crates/troll-core/src/legacy.rs#L127) · [Fallback port decode](tree/crates/troll/src/commands/import.rs#L235)
- A hand-edited JSON object with duplicate active `status` fields and a unique PID known dead can withhold an otherwise eligible port. The duplicate-key fallback drops even an unambiguous PID and start time. The case requires a malformed object and differs from the fixture, which establishes death by an explicit release. [JSON visitor](tree/crates/troll/src/commands/import.rs#L207) · [Identity construction and liveness](tree/crates/troll-core/src/legacy.rs#L783)
- A released flat TOML row with `pid = { value = 101 }` now yields an unparseable diagnostic instead of a dead-claim diagnostic, and remains excluded from disputes and apply. This round-2 change requires a hand-made table-typed identity, even though its table has no nested port and could never have been mistaken for a named claim. [Flat process-table check](tree/crates/troll-core/src/legacy.rs#L358) · [Dispute filtering](tree/crates/troll-core/src/legacy.rs#L793)

##### Rulings checked

| Round-2 item | Result by source inspection |
| --- | --- |
| Markdown fence indentation and list exits | The exact prior four-space closer example works. A dedent from the tested list fence to the next top-level item also works. Blockers 1 and 2 cover ordinary inputs outside those fixtures. The changelog's CommonMark claim is too broad for those inputs. [Scanner](tree/crates/troll-core/src/legacy.rs#L403) · [Tests](tree/crates/troll-core/tests/legacy.rs#L362) · [Changelog](tree/CHANGELOG.md#L7) |
| Readable port survives missing bold closer or repeated JSON key | The prior malformed Markdown bullet recovers 8123 before the dash. The exact duplicate-`pid` JSON row with a numeric port recovers 8123 through the visitor. Both reach the invalid claimant group and withhold the competing candidate. Explicit release evidence in the new examples and a repeated port key prevent a dispute. [Markdown recovery](tree/crates/troll-core/src/legacy.rs#L447) · [JSON recovery](tree/crates/troll/src/commands/import.rs#L174) · [Conflict precedence](tree/crates/troll-core/src/legacy.rs#L594) |
| Table under a flat field | The exact inline `bind` example stays in the flat row and fails decoding. It disputes 8123 without defaulting the bind or creating a skipped table. Table-valued flat process fields also reach the shape diagnostic. Blocker 3 covers the reservation's effect on complete named claims. [TOML dispatch](tree/crates/troll-core/src/legacy.rs#L312) · [Integration fixture](tree/crates/troll/tests/import.rs#L390) |
| Precedence and JSON streams in the guides | An invalid claimant plus a matching valid legacy candidate produces a conflict. One valid candidate plus one matching permanent entry, with no competitor, is already registered. After a JSON report, apply success or failure goes to standard error. The detailed guide also covers pre-report failures. [Classifier](tree/crates/troll-core/src/legacy.rs#L594) · [Stream routing](tree/crates/troll/src/commands/import.rs#L81) · [JSON guide](tree/docs/guides/json-output.md#L387) |
| Trailing `/.` | Skips trailing empty and dot components. The test's slash-only and final parent cases remain invalid, and the original valid path text remains in the report. [Path mapping](tree/crates/troll-core/src/legacy.rs#L714) · [Project validation](tree/crates/troll-core/src/validate.rs#L342) |
| Invalid-only disputes | Two invalid legacy claimants for the same port create one group with zero candidates. A separate single invalid row remains an unparseable diagnostic. Apply uses only permanent candidates. [Grouping](tree/crates/troll-core/src/legacy.rs#L566) · [Apply selection](tree/crates/troll/src/commands/import.rs#L86) |
| Bounded read and calendar year | The production path calls the directly tested reader, which caps consumption at 1 MiB plus one byte. The date guard follows all parse branches. The signed negative fixture exercises the guard and the unchanged unsigned five-digit input exercises parse rejection. The coordinator reported that the pinned parser rejects an expanded positive year in this build. [Bounded reader](tree/crates/troll/src/commands/import.rs#L243) · [Date guard](tree/crates/troll-core/src/legacy.rs#L1011) · [Date fixture](tree/crates/troll/tests/import.rs#L501) |

The scan still opens the legacy files for reading, and the registry-home guard runs before the store load. Candidate publication still goes through the locked batch, which returns on the first validation or allocation error before writing the registry. The Markdown and TOML findings change which claims reach that batch. [Command order](tree/crates/troll/src/commands/import.rs#L65) · [File open](tree/crates/troll/src/commands/import.rs#L243) · [Batch operation](tree/crates/troll-core/src/ops.rs#L43) · [Store update](tree/crates/troll-core/src/store.rs#L112)

##### Test sensitivity

| New or amended test | Behavior its assertions distinguish |
| --- | --- |
| [Four-space fence markers](tree/crates/troll-core/tests/legacy.rs#L362) | Treating the four-space opener or closer as a top-level fence changes the eligible port or line and fails. An indented example bullet outside a fence is untested. |
| [Unclosed list-item fence](tree/crates/troll-core/tests/legacy.rs#L389) | Carrying the fence past the list item hides the only real bullet and fails. The sample is at the opening fence's indentation, and the real bullet is at column zero. A fence ending on a dedent that stays inside the item passes this test. |
| [Markdown missing its bold closer](tree/crates/troll/tests/import.rs#L340), [JSON duplicate PID](tree/crates/troll/tests/import.rs#L349), [table-valued bind](tree/crates/troll/tests/import.rs#L390) | Each fails if the malformed row loses its port, becomes eligible, or disappears from the conflict diagnostic. The shared helper checks the competing candidate count, diagnostic and empty write result, and checks that no registry file was created. The bind fixture has no independent named claim. |
| [Released, ambiguous and missing claims](tree/crates/troll/tests/import.rs#L358) | A lost release marker for either release fixture, or a last-key-wins decoder for the ambiguous port, would withhold 8123 and fail. A first-key-wins decoder could silently dispute 8124 and pass. The fixture has no 8124 candidate, and a single invalid row without a candidate creates no group. The unparseable count alone also cannot distinguish the missing-port file diagnostic from a stray invalid claimant on an uncontested port. |
| [Table-valued process fields](tree/crates/troll-core/tests/legacy.rs#L284) | Treating either table as a second claim exposes 8124. Tolerating the field would leave two valid 8123 candidates. Both outcomes fail the assertions. |
| [Invalid-only conflict](tree/crates/troll/tests/import.rs#L437) | Dropping the 8123 group, grouping the lone 8124 claimant, losing either invalid source, or writing any claim fails. |
| [Direct reader limit](tree/crates/troll/src/commands/import.rs#L437) | Reading only the cap returns text and fails the first assertion. Consuming all cap-plus-two bytes still returns no text but fails the assertion that one byte remains. The existing command-level size test covers exact-cap admission, oversized-file diagnostics, and importing the other files. |
| [Path basenames](tree/crates/troll/tests/import.rs#L584) | Losing either dot-terminated basename, stripping the original source text, accepting the slash-only or final-parent path, or returning different written projects fails. |

##### Evidence

The four Rust files match the diff's target blob IDs. The integrated JSON guide has a different whole-file blob ID. All five diff sections, including the JSON guide, reverse-apply cleanly in check mode. The cold read preceded opening the extract and the original batch review. HEXE supplied a separate review lane dispatched as `gpt-6.2-sol`. Runtime model and effort were unavailable. The coordinator reported a green host `just ci` at `5fc1d79` with 382 tests, including all socket and terminal tests. This lane performed static review and read-only patch checks, with no build or test execution.

### Fix round 2, init and setup (Sol, deep)

Does not hold

Focused re-review of `6812b4a..8594de1` in the integrated `5fc1d79` extract, in minimum viable product (MVP) mode. Four blocking findings concern wrong lease mutations, misidentified running services, default unit upgrades, and duplicate-repair instructions. [Cold read](cold-read.md)

##### Blocking findings

###### B1 · Confirmed · A port-only lookup still lets an agent release a replacement lease

The lost-reply case from the prior review is fixed. The two skills, the full guide and the renew and release tool descriptions still tell an agent to look up the timestamp before its **first** mutation if it only knows the port. A preview owner can retain the port from a successful human-mode `troll lease` reply, which prints only the number. Once the preview is stopped and the lease expires, the hourly sweep can remove it and another agent can lease that port. If the first owner now follows the lookup instruction, it retrieves the replacement's timestamp. The locked guard accepts that timestamp and releases or renews the replacement. The original request succeeded, so the new lost-reply prohibition does not apply. Require an identity retained from allocation or independently established. A port lookup alone shows its current allocation. [Human lease output](tree/crates/troll/src/commands/registry.rs#L82) · [Claude skill](tree/integrations/claude-code/skills/troll/SKILL.md#L15) · [Codex skill](tree/integrations/codex/skills/troll/SKILL.md#L15) · [Renew tool](tree/crates/troll/src/mcp.rs#L257) · [Release tool](tree/crates/troll/src/mcp.rs#L285) · [Full guide](tree/docs/llm-guide-full.md#L151) · [Locked release](tree/crates/troll-core/src/ops.rs#L174) · [Locked renew](tree/crates/troll-core/src/lease.rs#L160)

The `troll with` cleanup instructions leave a second route to the same wrong release. After automatic cleanup fails, a read can correctly match the original lease. The sweep can then reclaim it because its recorded process has exited, and another worker can lease the port before plain `troll release` acquires the lock and deletes the current entry. The guides should direct agents to a guarded release using the already reported timestamp, or to leave the lease for sweep if they cannot issue a guarded release. [Short guide](tree/docs/llm-guide.md#L19) · [Recovery instructions](tree/docs/llm-guide-full.md#L43) · [JSON guide](tree/docs/guides/json-output.md#L150) · [CLI release](tree/crates/troll/src/commands/registry.rs#L126) · [Sweep rules](tree/docs/guides/json-output.md#L562)

###### B5 · Confirmed · Init can present an old registry's dashboard as the selected registry's running service

With default config and state directories, start the dashboard on its claimed port 8123. Copy the registry to a new directory, keep the source for rollback, and change the supported `registry_home` setting. Leave the service up and rerun interactive init, keeping the range and port and skipping unit installation. Both registries contain the dashboard claim. The status, boot, process start time and socket owner all match, so the wizard reports a reused claim and a running service at 8123. Because init itself keeps the config, its restart warning is absent. The dashboard and its lease actions still use the original registry, while CLI and MCP use the destination. This needs no split environment between the terminal and systemd. Compare the live service's startup registry identity with the selected registry before describing it as the same service. [Supported registry setting](tree/crates/troll-core/src/config.rs#L151) · [Startup store](tree/crates/troll/src/commands/mod.rs#L44) · [Status fields](tree/crates/troll/src/serve/status.rs#L15) · [Identity check](tree/crates/troll/src/wizard/ports.rs#L87) · [Summary](tree/crates/troll/src/wizard/mod.rs#L175) · [HTTP lease write](tree/crates/troll/src/serve/api.rs#L232)

The same check also hides a running service if it has no claim. Start the documented `troll serve --port 8123` before init on a fresh install. With the normal ephemeral range, enter a lease range of 8100–8123. The process has a valid status and owns the socket. The missing claim makes `running_port` empty, so init suggests 8124 and can write the range without a refusal or warning while the service stays at 8123. The claim should gate reuse of a permanent allocation. The status can establish that a service is running and that its settings will persist. [Supported invocation](tree/docs/llm-guide.md#L25) · [Explicit port startup](tree/crates/troll/src/serve/mod.rs#L38) · [Lease-range guard](tree/crates/troll/src/wizard/ports.rs#L76) · [Manual description](tree/docs/llm-guide-full.md#L65)

###### B3 · Confirmed regression · Rerunning init with the untouched default unit now fails

Install with `troll init --yes --service` on the base, with both XDG overrides unset. Upgrade the binary in place and rerun the same command against the same home. The base unit contains no `Environment=` assignments. The new template always contains two, so the byte comparison returns `UnitExists` and init exits 3 on the untouched unit at the original binary path. Interactive init also aborts at the background service choice, before the final summary. The ordinary init rerun now requires a separate `troll setup service --force` command. An upgrade path specific to the old generated template can preserve the refusal for user-modified units. [Renderer diff](change.diff#L147) · [Unit comparison](tree/crates/troll/src/setup/mod.rs#L123) · [New assignments](tree/crates/troll/src/setup/mod.rs#L159) · [Noninteractive init](tree/crates/troll/src/wizard/mod.rs#L81) · [Interactive preflight](tree/crates/troll/src/wizard/mod.rs#L235) · [Existing rerun test](tree/crates/troll/tests/setup.rs#L176) · [Documented rerun](tree/docs/guides/json-output.md#L26)

###### Confirmed · Doctor still directs an agent to edit the registry by hand

The full guide now says agents should report duplicate ports and stop. The `doctor` warning, including in JSON, still tells its reader to stop other troll writers before editing the registry and calls this the only exception. The JSON guide and generated registry header repeat that exception without identifying the maintainer as the actor. A registry produced by troll 0.0.16 can contain two valid claims on distinct binds. An agent diagnosing that supported registry can follow the current machine-readable instruction, stop a writer and discard a valid claim without a maintainer deciding which service should move. The command fixture currently requires the contradictory instruction. [Full guide](tree/docs/llm-guide-full.md#L11) · [Supported older data](tree/docs/guides/json-output.md#L131) · [Doctor diagnostic](tree/crates/troll/src/commands/doctor.rs#L155) · [JSON guide](tree/docs/guides/json-output.md#L278) · [Registry header](tree/crates/troll-core/src/store.rs#L20) · [Fixture](tree/crates/troll/tests/commands.rs#L447)

##### Minor

- **Confirmed · The executable-path error gives incomplete advice.** A literal `*` now correctly produces `InvalidExecutablePath`, but the diagnostic describes a plain absolute UTF-8 path by excluding quotes, backslashes and control characters only. The offending path already satisfies that list. Both guides give the full list. [Error text](tree/crates/troll/src/error.rs#L108) · [Validator](tree/crates/troll/src/setup/mod.rs#L137) · [JSON guide](tree/docs/guides/json-output.md#L45)

##### Round-two dispositions

- **B1 and JSON Model Context Protocol (MCP) recovery.** The project-and-purpose adoption rule is gone from the four mutation descriptions, both skills and the guides. An unknown reply now leads to a new lease if needed and sweep after expiry. Retrying a known mutation preserves the original timestamp. The first-mutation lookup gap remains above. [Descriptions](tree/crates/troll/src/mcp.rs#L235) · [JSON guide](tree/docs/guides/json-output.md#L553)
- **B3 homes and controls.** The resolver supplies both bases, including unset and relative fallbacks, for both init and standalone setup. A manager's inherited state override cannot replace the generated assignment. Tabs, newlines and the sample multibyte control round-trip through the systemd parser's C unescape. The assignments retain UTF-8 validation and NUL rejection. The upgrade refusal above arises at installation, before any activation. [Resolver](tree/crates/troll/src/platform.rs#L40) · [Renderer](tree/crates/troll/src/setup/mod.rs#L159) · [systemd environment parser](https://github.com/systemd/systemd/blob/v262/src/core/load-fragment.c#L2573-L2597) · [Parser byte decoding](https://github.com/systemd/systemd/blob/v262/src/basic/extract-word.c#L73-L85) · [Environment value validation](https://github.com/systemd/systemd/blob/v262/src/basic/env-util.c#L56-L71)
- **B4 executable glob paths.** `*`, `?` and `[` now fail before unit publication, covering the prior examples. [Validator](tree/crates/troll/src/setup/mod.rs#L137) · [systemd command parser](https://github.com/systemd/systemd/blob/v262/src/core/load-fragment.c#L929-L945)
- **B5 port handling.** The prior different-state-home instance is rejected. A live service with matching status and claim keeps its port after an in-place binary replacement. Its claimed port is refused inside a proposed lease range, including at the final recheck. The summary warns about startup settings when a recognized service is running and settings change. Interactive init now reaches manual entry after an exhausted search. Fresh `--yes` still propagates `NoServicePort`, and the existing-config `--yes` fast path keeps its previous behavior. [Port selection](tree/crates/troll/src/wizard/ports.rs#L62) · [Prompt and fresh defaults](tree/crates/troll/src/wizard/mod.rs#L119) · [Final recheck](tree/crates/troll/src/wizard/mod.rs#L279)
- **Other documentation.** The two packaged skills are byte-identical. The short and full guides preserve port 0 for suitable throwaway servers. The round-two import paragraph agrees with the merged classifier and the final JSON guide on invalid claimants and already-registered rows. [Short guide](tree/docs/llm-guide.md#L5) · [Full guide](tree/docs/llm-guide-full.md#L93) · [Classifier](tree/crates/troll-core/src/legacy.rs#L571) · [JSON import contract](tree/docs/guides/json-output.md#L386)

##### Test sensitivity

| Changed coverage | Which mutations the assertions detect |
| --- | --- |
| [MCP mutation descriptions](tree/crates/troll/tests/mcp.rs#L226) | Removing the lost-reply, new-lease or sweep instructions from any of the four tools fails. Restoring the literal old project-and-purpose language fails too. The assertions accept port-only lookup guidance and do not inspect the bundled skills or manuals. |
| [Keep the live port](tree/crates/troll/src/wizard/tests.rs#L463) | Reintroducing the old executable-name/path requirement rejects the deleted `troll-dev` fixture. The test checks the reused claim, resulting config, unchanged registry entries and human output. Removing the new preference for a running port among several existing service claims still passes, since the fixture owns a single claim. |
| [Reject mismatched status, owner or claim](tree/crates/troll/src/wizard/tests.rs#L517) | Fixtures vary status presence, port, PID, process start time, boot ID, claim and presence of a second ownerless listener. The PID mismatch uses a live process in the synthetic table and therefore checks socket ownership independently of liveness. With the wrong-port fixture, accepting a live status with no socket on its reported port can still pass because the requested port is different. Startup registry identity and partially parsed sockets are absent from the fixtures. |
| [Running port in the lease range](tree/crates/troll/src/wizard/tests.rs#L556) · [Startup-settings summary](tree/crates/troll/src/wizard/tests.rs#L594) | The range test fails when either the preview guard or final recheck is removed, and it checks config and registry contents. The summary tests catch omission for either a range or port change. Both require a pre-existing dashboard claim and neither exercises the already-changed registry case. |
| [Manual port after exhaustion](tree/crates/troll/src/wizard/tests.rs#L642) | Removing the interactive fallback fails before the scripted prompt. The test checks the new claim and prompt detail. The scripted answer ignores the default argument and bypasses terminal rendering. It does not assert the saved port or exercise fresh noninteractive exhaustion. |
| [Unset fallbacks](tree/crates/troll/tests/setup.rs#L328) · [Relative fallbacks](tree/crates/troll/tests/setup.rs#L455) · [Absolute assignments](tree/crates/troll/tests/setup.rs#L288) | Either missing fallback fails the corresponding test. Absolute assignment tests catch lost quoting, percent escaping or discovery instructions in their sampled paths. These check installed text. The init rerun fixture uses two explicit overrides and its first unit comes from the same binary, so it misses the default upgrade regression. |
| [Control escapes](tree/crates/troll/tests/setup.rs#L349) · [Invalid environment bytes](tree/crates/troll/tests/setup.rs#L374) · [NUL renderer guard](tree/crates/troll/src/setup/mod.rs#L352) | Refusing the tab or emitting a raw newline, escape character or multibyte control fails the fixture. The invalid-value cases check refusal before publication. The NUL fixture covers an input the OS cannot pass through the environment. The assertions compare rendered unit text. |
| [Executable path renderer](tree/crates/troll/src/setup/mod.rs#L309) · [Glob guard](tree/crates/troll/src/setup/mod.rs#L338) · [Copied binary](tree/crates/troll/tests/setup.rs#L401) | Removing any of the three glob refusals fails the renderer test. The command-level test catches publication or a wrong exit kind for a literal quote or asterisk. The message assertion checks the generic plain-path hint and misses its omitted glob characters. |

##### Evidence

The 62,545-byte supplied diff matches the Git diff byte for byte. All 155 extracted file contents and executable modes match `5fc1d79`. The scoped changes reverse-check cleanly against the extract. The JSON guide is the only scoped file with a different target blob, and the merge changes that file only in the import section.

The coordinator reports a green host `just ci` at `5fc1d79` with 382 tests, including the socket and terminal tests. This was a static review. I ran no builds, tests, systemd activations or agent hosts. The observations about systemd follow from source, and the test sensitivity assessments follow from reading the fixtures and assertions. No realistic hostile-web-page finding was identified in the reviewed changes. [Threat sketch](tree/docs/plans/2026-11-29-troll-plan.md#L22)

### Fix round 3, import (Sol, deep)

Does not hold

#### Batch B fix round 3 review of `import-legacy`

Target `c76c9af` (`checkpoint/0.0.36`), base `5fc1d79`, MVP. All three prior reproductions are fixed. One ordinary Markdown input that worked in round 2 now writes an example claim and omits a real claim.

##### Blocking

###### A two-space top-level fence can put an example in the registry

Put this in `ports.md` in the legacy folder. The opening and closing fences each have two leading spaces. This is a top-level fenced block under CommonMark. Its contents may start at column zero. [CommonMark fenced code blocks](https://spec.commonmark.org/0.31.2/#fenced-code-blocks)

````markdown
  ```markdown
- **8123** — `example-ui` Sample claim.
  ```
- **8124** — `real-ui` Real claim.
````

The opener sets `ends_at_dedent`. The sample at column zero ends the scanner's fence and is parsed as a claim. The actual closing marker then opens a new indented fence. The final real bullet is also at column zero, so it ends that second fence and is parsed too. With an empty registry, `--apply` can commit **both ports**, including the example on 8123. If the closing marker is at column zero instead, it opens a top-level fence after the sample has escaped. That version **commits only 8123** and silently drops 8124. Neither version needs malformed Markdown, a probe result, or non-default settings. [Fence state and claim scan](tree/crates/troll-core/src/legacy.rs#L416) · [Fence opening rule](tree/crates/troll-core/src/legacy.rs#L877) · [Apply selection](tree/crates/troll/src/commands/import.rs#L81) · [Locked write](tree/crates/troll-core/src/ops.rs#L44)

The new dedent rule causes this behavior as written. Round 2 kept the sample inside a lightly indented top-level fence, and its test included the two-space opener and column-zero sample. Round 3 moved the opener to column zero, so the assertions no longer cover the regression. The original batch ruling required the importer to ignore example bullets in code fences. This is a functional blocker through the trusted local CLI under the stated stopping rule. [Previous scanner and fixture](change.diff#L47) · [Fixture change](change.diff#L221) · [Current fixture](tree/crates/troll-core/tests/legacy.rs#L346) · [Original batch ruling](tree/docs/reviews/2026-11-30-batch-B-review.md#L22)

##### Minor

- The embedded full manual says the importer supports Markdown port bullets and omits the new column-zero requirement. A user can indent a real claim with two spaces, alongside another claim at column zero, and get a report containing only the latter with no diagnostic for the indented row. The column-zero restriction is intentional, and the guide should state it explicitly. [Full manual](tree/docs/llm-guide-full.md#L91) · [Claim scan](tree/crates/troll-core/src/legacy.rs#L430)

##### Prior rulings and guide checks

| Ruling | Result by source inspection |
| --- | --- |
| List-item fence with a shallower example or an opener directly after the list marker | Both exact examples are excluded. The scanner keeps the fence across the still-indented sample and recognizes the direct list-marker opener. The real column-zero bullet remains eligible. [Scanner](tree/crates/troll-core/src/legacy.rs#L407) · [List-marker parsing](tree/crates/troll-core/src/legacy.rs#L921) |
| Four-space indented Markdown example | The sample cannot match the claim prefix on the original line. The indented closing marker is consumed and the real column-zero bullet is eligible. [Claim scan](tree/crates/troll-core/src/legacy.rs#L416) |
| Flat claim with a complete named `[service]` table | A table with `port` and a description key is decoded separately, using its own source section. The root `note` still describes the flat claim. An incomplete table under a flat field, including the prior inline `bind` example, stays with the flat claim and yields its diagnostic. [TOML shape selection](tree/crates/troll-core/src/legacy.rs#L312) · [Flat decode](tree/crates/troll-core/src/legacy.rs#L362) |
| Full guide's invalid-claimant wording | Corrected. One invalid claimant alone is unparseable. A valid legacy candidate or a second invalid claimant on its port makes it a conflict. A matching existing permanent allocation alone does not create the group. [Full manual](tree/docs/llm-guide-full.md#L100) · [Conflict grouping](tree/crates/troll-core/src/legacy.rs#L548) |
| JSON report and apply streams | The report is printed before apply and stays on standard output. A subsequent success or error is emitted on standard error. The registry batch still validates and inserts under the store lock. [JSON guide](tree/docs/guides/json-output.md#L421) · [Command](tree/crates/troll/src/commands/import.rs#L81) · [Store update](tree/crates/troll-core/src/store.rs#L114) |

##### Test sensitivity

| New or amended test | What a broken implementation would change |
| --- | --- |
| [Complete inline `pid` claim](tree/crates/troll-core/tests/legacy.rs#L283) and [complete named `[service]` claim under apply](tree/crates/troll/tests/import.rs#L396) | Sending either complete table into the flat row fails the candidate and source assertions. The command test also checks both committed ports in the registry. |
| [Incomplete process tables](tree/crates/troll-core/tests/legacy.rs#L295) | Skipping either table as unrelated or tolerating it as an undecodable process identifier fails the assertion for one invalid flat claimant with a field-specific reason. |
| [Fence marker, length, and trailing text](tree/crates/troll-core/tests/legacy.rs#L345) | Closing the top-level fence on the short marker, the other marker, or the marker with trailing text exposes the example. Missing the actual close hides the real bullet. Both fail the assertions. The old indented opener is gone. |
| [Fence indentation](tree/crates/troll-core/tests/legacy.rs#L371) | The first case catches a fence that stays open across the real column-zero bullet. The second catches a four-space closer accepted for a column-zero opener. In the third, the opener and closer at four and seven spaces can both be ignored and the result is identical. A scanner that opens the first fence but rejects its seven-space closer also passes because the next line dedents and opens a new fence. |
| [Column-zero closer](tree/crates/troll-core/tests/legacy.rs#L409) | Accepting the too-deep closer or refusing the column-zero closer makes the column-zero marker start a new fence and hides the real bullet. Removing list-marker recognition alone still passes. The too-deep marker starts an indented fence of its own and the column-zero marker closes it. |
| [Three Markdown apply reproductions](tree/crates/troll/tests/import.rs#L339) | Each checks the exact candidate, its source line, and the reported write, so it catches recurrence of its original bad output. All three also pass with fence handling removed and the column-zero claim rule intact. Conversely, in all three the sample remains fenced if indentation is stripped before matching a claim. An indented claim-shaped line with no fence around it would distinguish a broken column-zero rule. |

##### Evidence

The cold-read note predates inspection of `tree/` and the batch review record. All three Rust blobs match the `742fae4` IDs in `change.diff`, and the patch reverse-applies in check mode. The extract reports version `0.0.36`; the lane has no usable Git object database for independently resolving the integrated commit. The coordinator reports green host `just ci` at `c76c9af`, with 394 tests including all socket and terminal tests. This lane performed source inspection and read-only patch checks. No build or tests were run. HEXE supplied this review lane and recorded the dispatched model as `gpt-6.2-sol`. Runtime model and effort are unverified.

### Fix round 3, init and setup (Sol, deep)

Does not hold

Focused static re-review of `5fc1d79..c76c9af` (`checkpoint/0.0.36`) in minimum viable product mode. Three blocking findings remain in lease recovery and ordinary upgrade paths. [Cold read](cold-read.md)

##### Blocking findings

###### B1 · Confirmed · Human `troll with` output still directs the unsafe recovery sequence

The manuals now tell agents to use the reported `leased_at` in a guarded release. The human error from `troll with` still tells them to check that the lease is theirs before releasing it. The README supplies a plain `troll release <port>` example. If cleanup times out on the registry lock, the agent can check after the lock clears and correctly see its original lease. After that read, a sweep can reclaim the silent port because the recorded supervisor has exited. Another worker can lease it before the first agent's unguarded release. That release deletes the replacement under the registry lock. The active runtime instruction needs the same guarded recovery or expiry guidance as the manuals. The existing human failure fixture requires the unsafe wording and forbids printing any `troll release` command, including a guarded one. [Human diagnostic](tree/crates/troll/src/commands/with.rs#L507) · [Supervisor PID](tree/crates/troll/src/commands/with.rs#L66) · [Sweep eligibility](tree/crates/troll-core/src/lease.rs#L220) · [Unguarded release example](tree/README.md#L69) · [Release dispatch](tree/crates/troll/src/commands/registry.rs#L156) · [Failure fixture](tree/crates/troll/tests/with.rs#L465)

###### B5 · Confirmed regression · Interactive init misidentifies its own running service during an in-place upgrade

With defaults, run init and start the 0.0.35 dashboard on its permanent claim at 8123. Replace the executable in place and run interactive 0.0.36 init while the dashboard stays up. Leave the configuration and registry unchanged. The old service's genuine status has the boot ID, PID, start time and port, and omits `registry_home`. Init verifies the listener, maps missing identity to a registry mismatch, reports a service for another registry and rejects an explicit answer of 8123 with `PortTaken`. With 8124 free, accepting the suggested port and confirming the writes adds a second permanent claim and changes `service_port` to 8124 while the dashboard is still using the original registry and listening at 8123. The same-registry case reused 8123 on the base. The existing-config `--yes` path returns before this scan. [Optional status field and comparison](tree/crates/troll/src/serve/status.rs#L15) · [Running service classification](tree/crates/troll/src/wizard/ports.rs#L98) · [Port selection and refusal](tree/crates/troll/src/wizard/ports.rs#L163) · [Configuration and claim writes](tree/crates/troll/src/wizard/mod.rs#L284) · [Noninteractive path](tree/crates/troll/src/wizard/mod.rs#L81)

Keep requiring a proven registry match for reuse. Distinguish an unknown startup registry from a verified different one, and give the maintainer a restart-and-rerun path that preserves the configured port and claim. Both guides currently prescribe the false classification, and the copied-registry fixture expects it for a missing identity without exercising an unchanged registry. [Full guide](tree/docs/llm-guide-full.md#L69) · [JSON guide](tree/docs/guides/json-output.md#L32) · [Copied-registry fixture](tree/crates/troll/src/wizard/tests.rs#L577)

###### B3 · Confirmed remaining round-two regression · An untouched unit with one XDG override still requires force

On 0.0.33, leave `XDG_CONFIG_HOME` unset, set only `XDG_STATE_HOME` to an ordinary absolute directory such as `$HOME/.local/state-alt`, and install using `troll setup service` or `troll init --yes --service`. The historical renderer emits only `Environment="XDG_STATE_HOME=…"` in that unit. With the same environment and executable path after upgrading, 0.0.36 generates both assignments and recognizes only the earlier unit with zero assignments. The existing unit matches neither template. Both commands return `UnitExists` (exit 3), and interactive init also fails preflight if service installation is selected. This reproduces the round-two refusal with one supported override and needs no split between the shell and the user manager. Exact comparison against the old renderer for the current environment would cover this case while retaining the edited-unit guard. [Legacy and current template selection](tree/crates/troll/src/setup/mod.rs#L49) · [Upgrade comparison](tree/crates/troll/src/setup/mod.rs#L134) · [Init preflight](tree/crates/troll/src/wizard/mod.rs#L240) · [Unset-only upgrade fixture](tree/crates/troll/tests/setup.rs#L202) · [Changelog’s broader upgrade claim](tree/CHANGELOG.md#L16)

##### Ruling checks

- **B1, first mutation.** The CLI uses the HTTP and Model Context Protocol timestamp parser. With the flag, renew checks identity under the registry update lock and release uses the locked lease-only operation. A replacement returns `Changed`. A permanent claim alone returns `NotFound` for guarded release, even with `--force-shared`. Omitting the flag preserves the existing CLI behavior. Both packaged skills are byte-identical and agree with the revised tool descriptions and manuals on retaining identity from the allocation reply. The remaining recovery route is the human diagnostic above. [CLI arguments](tree/crates/troll/src/cli.rs#L65) · [Parser](tree/crates/troll/src/commands/timestamp.rs#L14) · [Locked renew](tree/crates/troll-core/src/lease.rs#L160) · [Locked release](tree/crates/troll-core/src/ops.rs#L174) · [Tool descriptions](tree/crates/troll/src/mcp.rs#L235) · [Bundled guidance](tree/integrations/codex/skills/troll/SKILL.md#L12)
- **B5, registry switch and unclaimed listener.** A current service that published registry A is refused at its listening port when init selects a copy B, even if both contain the same dashboard claim. A stable alias for A resolves to the same identity. Listener detection precedes claim lookup. A verified listener without a claim now blocks a lease range containing its port at preview and at the final scan. If a different free port is chosen, the summary warns that the live instance retains its startup settings. [Publisher](tree/crates/troll/src/serve/mod.rs#L117) · [Canonical path comparison](tree/crates/troll/src/serve/status.rs#L75) · [Range and listener checks](tree/crates/troll/src/wizard/ports.rs#L83) · [Summary](tree/crates/troll/src/wizard/mod.rs#L189) · [Final scan](tree/crates/troll/src/wizard/mod.rs#L284)
- **B3, default unit.** The no-assignment template matches the historical bytes at the same executable path. Both setup and init can replace that untouched regular file with status `updated`. An edited unit still requires force. The same lock covers the install-time comparison and publication among troll installers. The one-assignment regression is above. [Installer](tree/crates/troll/src/setup/mod.rs#L63) · [Byte comparisons](tree/crates/troll/src/setup/mod.rs#L116)
- **Doctor and executable hint.** Human and JSON doctor output share the new duplicate warning. The generated header and both manuals agree that the maintainer chooses and repairs, and agents report and stop. The executable-path hint names all three rejected glob characters. [Doctor](tree/crates/troll/src/commands/doctor.rs#L155) · [Registry header](tree/crates/troll-core/src/store.rs#L20) · [Full guide](tree/docs/llm-guide-full.md#L11) · [JSON guide](tree/docs/guides/json-output.md#L305) · [Executable hint](tree/crates/troll/src/error.rs#L113)

##### Test sensitivity

| Changed coverage | What would fail if the behavior regressed |
| --- | --- |
| [Guarded command-line mutations](tree/crates/troll/tests/commands.rs#L430) · [Claim protection](tree/crates/troll/tests/commands.rs#L474) | Ignoring the flag, truncating the timestamp to a coarser precision, or publishing a stale mutation fails the `Changed` and unchanged-byte assertions. The fixture also requires two invalid timestamp forms to return `Usage` and matching requests to renew and release successfully. Fallthrough to permanent release fails even with `--force-shared`. |
| [MCP descriptions](tree/crates/troll/tests/mcp.rs#L226) | Removing the required ownership and lost-reply wording or restoring the sampled port-only phrases fails. Equivalent unsafe wording with different words could pass, and this fixture does not read the manuals, README or human `with` output. |
| [Status publication](tree/crates/troll/src/serve/status.rs#L154) · [Live canonical path](tree/crates/troll/tests/serve.rs#L665) · [Serve fixture](tree/crates/troll/tests/serve.rs#L91) | Omitting `registry_home`, leaving a stable alias unresolved, or failing to resolve an ordinary missing directory fails a status assertion. The live helper retains its checks for PID, boot and start identity, bound port and token format. The post-start config edit checks the status value, without exercising later registry operations. |
| [Same-registry reuse](tree/crates/troll/src/wizard/tests.rs#L473) · [Copied registry](tree/crates/troll/src/wizard/tests.rs#L577) | Dropping alias canonicalization or a legitimate reuse fails. Dropping the mismatch gate or either refusal/prompt diagnostic fails the copy cases, which also check unchanged config and both registries on refusal. The missing-identity case requires the same message as a known mismatch, so it enforces the behavior flagged in B5. |
| [Unclaimed listener](tree/crates/troll/src/wizard/tests.rs#L644) · [Final range recheck](tree/crates/troll/src/wizard/tests.rs#L682) | Making live detection depend on a claim, allowing an unclaimed listener to be selected, or dropping the startup-settings warning fails the new fixture. The existing late-status fixture catches removal of the final range guard for a claimed listener. The new unclaimed fixture exercises the preview rejection. |
| [Untouched unit upgrade](tree/crates/troll/tests/setup.rs#L202) · [Executable hint](tree/crates/troll/tests/setup.rs#L474) | Removing the automatic upgrade or either default assignment fails both tested entry points. Automatic replacement of the sampled edited unit also fails. The fixture never installs an older one-assignment unit. Omitting a rejected character category from the hint fails, even if the path printed earlier contains the character. |
| [Human and JSON doctor](tree/crates/troll/tests/commands.rs#L555) · [Generated header](tree/crates/troll/tests/commands.rs#L178) · [Store header and no-op write](tree/crates/troll-core/src/store_tests.rs#L323) | Removing the maintainer or agent guidance fails the affected output assertions. Keeping the expected text and appending conflicting instructions could pass. The store fixture also retains its checks for preserving previous bytes and skipping backup rotation on a no-op. |

##### Informational backlog

- A registry symlink retargeted while `serve` is still running can make the recorded canonical path disagree with the store's current destination because operations still resolve the configured path. This requires a live symlink switch. [Startup status](tree/crates/troll/src/serve/status.rs#L123) · [Context store path](tree/crates/troll/src/commands/mod.rs#L44) · [Store writes](tree/crates/troll-core/src/store.rs#L114)

##### Evidence

All 155 extracted paths match the target Git blobs and executable modes. The 82,102-byte supplied diff matches the Git diff for its 29 paths and passes the reverse-apply check. The import implementation and version-only paths were outside that diff. I compared the earlier unit renderer at `checkpoint/0.0.33` and the service status shape at `5fc1d79` directly from Git.

The coordinator reported a green host `just ci` at `c76c9af` with 394 tests, including the socket and terminal tests. I ran no builds, tests or services. The failure scenarios and test sensitivity above follow from source and assertion inspection. No hostile-web-page security finding was identified in the scoped changes. [Threat sketch](tree/docs/plans/2026-11-29-troll-plan.md#L22)

### Fix round 4, import (Sol, deep)

Does not hold

#### Batch B fix round 4 review of `import-legacy`

Target `1c5478f` against `c76c9af`, reviewed in the `4c2cc13` extract (`checkpoint/0.0.37`), MVP. The two exact round-3 reproductions are fixed. Three nearby cases still change which claims reach the registry. The findings are confirmed by tracing the source. Each uses a regular `ports.md` and a fresh registry.

##### Blocking

###### B1. A heading can leave the previous list's indent active

````markdown
- Documentation
## Example
  ```markdown
- **8123** — `example-ui` Sample claim.
```
- **8124** — `real-ui` Real claim.
````

The heading ends the list. The scanner keeps `list_indent = Some(2)` because the heading follows no blank and has no list marker. It opens the two-space top-level fence as a list fence. The sample dedents to column zero and becomes a permanent candidate. The actual column-zero closer opens a new top-level fence and swallows the real claim. With `--apply` the registry gets 8123 alone. The expected write is 8124 alone. This is the original wrong-write failure with an ordinary heading before the fence. The new heading fixture exercises only the version with a blank before the heading. [List-state update](tree/crates/troll-core/src/legacy.rs#L433) · [Fence containment](tree/crates/troll-core/src/legacy.rs#L927) · [Apply](tree/crates/troll/src/commands/import.rs#L81) · [Heading fixture](tree/crates/troll-core/tests/legacy.rs#L443) · [CommonMark headings](https://spec.commonmark.org/0.31.2/#atx-headings)

###### B2. Round 4 can hide a real claim after a one-space-indented list item

````markdown
 - Documentation for the example
   ```markdown
   - **8123** — `example-ui` Sample claim.
- **8124** — `real-ui` Real claim.
````

The list marker has one leading space and its content starts at column three. CommonMark allows that list indentation and ends the fence at the end of the item, the same boundary used by the existing unclosed-list-fence fixture. The scanner recognizes the list marker but records its indent only at column zero. The three-space opener therefore becomes a top-level fence. It consumes 8124, reports `no legacy port bullets found in Markdown`, and `--apply` writes nothing while exiting 0. The removed round-3 scanner ended its three-space fence when it reached 8124. This is a confirmed regression against the supplied base. [List-state assignment](tree/crates/troll-core/src/legacy.rs#L433) · [Fence selection](tree/crates/troll-core/src/legacy.rs#L898) · [File diagnostic](tree/crates/troll-core/src/legacy.rs#L488) · [Empty apply](tree/crates/troll/src/commands/import.rs#L297) · [Existing unclosed-fence fixture](tree/crates/troll-core/tests/legacy.rs#L493) · [CommonMark list indentation and fence boundaries](https://spec.commonmark.org/0.31.2/#list-items)

###### B3. A closed list fence can consume the next top-level opener

````markdown
- ```markdown
  Example inside the list item.
    ```
```
- **8123** — `example-ui` Sample claim.
```
- **8124** — `real-ui` Real claim.
````

The four-space marker closes the first fence in Markdown. It is two spaces into the item's content, within CommonMark's three-space allowance. The scanner computes the closer limit from the list-marker line's outer indent of zero, so it rejects that closer. On the next line it checks for a matching closer before checking whether the line belongs to the list item. This consumes the bare top-level opener. The example becomes the sole candidate, and its real closer starts a new fence that hides 8124. Apply commits 8123 alone. Both fences are explicitly closed in this input. The supplied base has the same result. The existing column-zero closer fixture labels the valid list-relative closer too deep and expects the dedented marker to close the list fence. [Closer limit](tree/crates/troll-core/src/legacy.rs#L898) · [Close before containment](tree/crates/troll-core/src/legacy.rs#L420) · [Existing closer fixture](tree/crates/troll-core/tests/legacy.rs#L467) · [Locked write](tree/crates/troll-core/src/ops.rs#L44) · [CommonMark fenced code blocks](https://spec.commonmark.org/0.31.2/#fenced-code-blocks)

##### Minor

- The integrated full guide still says it supports Markdown port bullets without stating the column-zero requirement. A reader can indent a real bullet two spaces alongside a column-zero claim and see only the latter in the report, with no row diagnostic for the indented claim. The JSON guide now states the requirement correctly. Its separate promise to ignore fenced examples is contradicted by B1 and B3. [Full guide](tree/docs/llm-guide-full.md#L93) · [JSON guide](tree/docs/guides/json-output.md#L353) · [Claim prefix](tree/crates/troll-core/src/legacy.rs#L445)

##### Prior rulings

| Ruling | Result on the extracted source |
| --- | --- |
| Two-space top-level opener from the prior review | With either supplied closer, 8123 stays in the fence and only 8124 on line 4 is eligible. B1 covers the same example after a heading that ends a list. [Scanner](tree/crates/troll-core/src/legacy.rs#L420) · [Command fixtures](tree/crates/troll/tests/import.rs#L339) |
| Shallower list example, direct list-marker opener, and four-space code example | The exact prior fixtures exclude their sample and retain the real bullet. The column-zero claim rule also excludes each of those indented samples. B2 and B3 expose adjacent list-boundary failures. [Fixtures](tree/crates/troll/tests/import.rs#L360) |
| Flat claim alongside a complete named TOML table | A complete `[service]` or inline `pid` table with its own port and description becomes a separate claim. The incomplete inline `bind` fixture remains part of the flat row and disputes its port. Incomplete table-valued `pid` and `processStartTicks` use the explicit flat-field diagnostic. The JSON guide's TOML rule matches the selection logic. [TOML decode](tree/crates/troll-core/src/legacy.rs#L312) · [JSON guide](tree/docs/guides/json-output.md#L414) |
| Round-2 dispute recovery and project-path fixes | The missing Markdown bold closer and duplicate-PID JSON fixtures recover the unique live port and withhold it when disputed. Released and ambiguous rows stay out of the dispute. Two invalid same-port rows form a conflict with no valid candidates. A lone invalid row stays unparseable. A path ending `/.` maps to its last project component. These paths remain as described in the round-2 changelog, and the full guide's invalid-claimant wording agrees with grouping. [Round-2 record](tree/CHANGELOG.md#L42) · [Command fixtures](tree/crates/troll/tests/import.rs#L458) · [Grouping](tree/crates/troll-core/src/legacy.rs#L569) · [Path fixture](tree/crates/troll/tests/import.rs#L703) · [Full guide](tree/docs/llm-guide-full.md#L99) |
| Report and apply streams | The command writes the JSON report to stdout before apply, then writes the result or later error to stderr. The guides agree. Apply still revalidates under the store lock and writes the candidate batch together. [Command](tree/crates/troll/src/commands/import.rs#L81) · [JSON guide](tree/docs/guides/json-output.md#L432) · [Store](tree/crates/troll-core/src/store.rs#L114) |

##### Test sensitivity

| New or amended coverage | What the assertions distinguish |
| --- | --- |
| [Two-space opener with each closer](tree/crates/troll-core/tests/legacy.rs#L372) and [both CLI apply tests](tree/crates/troll/tests/import.rs#L339) | Restoring round-3 dedent exposes 8123 in both cases. Rejecting either valid closer also hides 8124 in that case. The core assertions pin the port and line. The CLI helper checks the report, apply response and persisted registry. |
| [Three-space opener with a four-space false closer](tree/crates/troll-core/tests/legacy.rs#L408) | Using the opener's indent plus three for a top-level closer exposes 8123 and misses 8124. The exact candidate assertion catches this. |
| [List-context test](tree/crates/troll-core/tests/legacy.rs#L443) | With tracking active, omitting the blank-triggered reset breaks the first case. Keeping a list fence across every nonzero indent breaks the numbered-item case. Deleting carried list context altogether still satisfies both cases. The second fixture's four-space tilde opener then uses the indented-code branch, which also dedents at the two-space backtick opener. Add a positive list-continuation case with a two-space opener and a real column-zero bullet after the item, alongside the three failure cases above. |
| [Shared CLI helper and older examples](tree/crates/troll/tests/import.rs#L360) | Checking persisted ports catches a discrepancy between the reported write and the store. All three older samples are indented, so they still pass if fence handling is removed while the column-zero rule remains. The new top-level cases supply the independent fence check. An indented claim-shaped line outside a fence would independently pin the column-zero rule. |

##### Evidence

The cold-read note predates inspection of `tree/`. The three Rust blob hashes match the target IDs in `change.diff`. The integrated JSON guide has a different blob hash and contains the supplied import hunks. The full patch reverse-applies in check mode. The extract reports `0.0.37`. This lane has no usable Git object database for independently resolving the integrated commit or the exact round-2 history.

The coordinator reports green host `just ci` at `4c2cc13`, with 401 tests including all socket and terminal tests. This lane performed source inspection and read-only patch checks. No build or tests were run. The findings are functional issues through the trusted local CLI. The reviewed path provides no new browser-facing entry point. HEXE supplied the separate review lane and recorded the dispatched model as `gpt-6.2-sol`. Provider runtime model and reasoning effort are unverified.

### Fix round 4, init and setup (Sol, deep)

Does not hold

Focused static re-review of `c76c9af..a51d2ce` against the integrated `4c2cc13` snapshot (`checkpoint/0.0.37`), in minimum viable product mode. The three cases reported in round 3 are repaired as described. The changes still leave blocking failures in ordinary dashboard startup and unit upgrade paths, and the README still demonstrates an unguarded lease renewal. [Cold read](cold-read.md)

##### Blocking findings

###### B5a · Confirmed · The restart instruction targets systemd even for a foreground dashboard

With default homes, initialize 0.0.35 without installing the optional unit and launch the dashboard with `troll serve`, as the README directs. Upgrade the binary and run interactive init while the dashboard stays open. Init correctly recognizes the older listener and keeps its configured port and claim, then tells the operator or agent to run `systemctl --user restart troll.service`. There is no unit to restart. If the optional unit was installed and left inactive, the same command tries to start a second instance against the state directory that the foreground process still locks. Rerunning init after either command still sees the old listener. Print the systemd command conditionally and direct operators of a foreground instance to relaunch it with the upgraded binary. The short and full agent guides repeat the unconditional instruction. [Runtime diagnostic](tree/crates/troll/src/wizard/ports.rs#L19) · [Listener identification](tree/crates/troll/src/wizard/ports.rs#L116) · [README launch instructions](tree/README.md#L80) · [State-directory lock](tree/crates/troll/src/serve/mod.rs#L38) · [Short guide](tree/docs/llm-guide.md#L32) · [Full guide](tree/docs/llm-guide-full.md#L69) · [JSON guide](tree/docs/guides/json-output.md#L32)

###### B5b · Confirmed · Init offers to start a unit that has no configured port

With default homes and no `service_port`, launch 0.0.35 using `troll serve --port 8123`, the standalone command documented in the short guide. Upgrade in place and run interactive init while it is still listening. The new keep branch skips the service-port prompt and leaves `service_port` unset. The wizard still offers to install the unit and enable it now. If accepted, it installs `ExecStart=… serve` with no `--port`, calls `systemctl --user enable --now`, and displays the unit result. The generated command exits with `Usage` because it has neither source of a port, even after the foreground process exits. Declining activation still yields the manual commands to start the same unusable unit. Keep the port unset while identity is unknown, and defer the wizard’s unit installation and activation instructions until it has a configured port. The new unset-port fixture declines the unit, so it misses this path. [Supported launch](tree/docs/llm-guide.md#L27) · [Kept disposition and activation prompt](tree/crates/troll/src/wizard/mod.rs#L145) · [Install and activate](tree/crates/troll/src/wizard/mod.rs#L214) · [Generated unit](tree/crates/troll/src/setup/mod.rs#L196) · [Manual activation commands](tree/crates/troll/src/setup/mod.rs#L108) · [Missing-port refusal](tree/crates/troll/src/serve/mod.rs#L79) · [Unset-port fixture](tree/crates/troll/src/wizard/tests.rs#L672)

###### B3a · Confirmed regression · Explicitly exporting the default state home blocks an untouched unit upgrade

Install the 0.0.33 unit at the same executable path with both XDG variables unset. Later, a shell profile exports `XDG_STATE_HOME="$HOME/.local/state"`, with `XDG_CONFIG_HOME` still unset. Neither effective home nor the unit path changes. In `c76c9af`, the exact zero-assignment template is accepted. In round 4, the sole legacy candidate now contains a state assignment, the current template contains two assignments, and the old unit matches neither. `troll setup service` and `troll init --yes --service` return `UnitExists` and require force despite the identical resolved paths. This reinstates the round-2 refusal without a split between the shell and the user manager. Preserve recognition of the exact old bytes when the omitted overrides resolve to the same defaults. The added matrix always uses the same override presence at install and upgrade. [Resolved homes](tree/crates/troll/src/platform.rs#L40) · [Current and legacy candidates](tree/crates/troll/src/setup/mod.rs#L49) · [Exact comparison](tree/crates/troll/src/setup/mod.rs#L135) · [Init preflight](tree/crates/troll/src/wizard/mod.rs#L292) · [Fixture matrix](tree/crates/troll/tests/setup.rs#L202) · [Changelog](tree/CHANGELOG.md#L14)

###### B1a · Confirmed · The README's adjacent renew example writes to a replacement lease

The changed README block now guards release but still tells readers to extend a lease with `troll renew 20017`. An agent that saved port 20017 from an earlier lease can follow that example after the silent lease expires, is swept, and another worker leases the port. Without `--leased-at`, renew takes the current lease on that port and updates its expiry. This example predates round 4 and remains in the same lease-management example being repaired. Show a guarded renewal alongside the guarded release, and tell readers to set `LEASED_AT` from their own `troll lease --json` reply. The embedded guides already teach that rule. [README lease examples](tree/README.md#L63) · [Renew dispatch](tree/crates/troll/src/commands/registry.rs#L97) · [Locked renew](tree/crates/troll-core/src/lease.rs#L160) · [Optional identity check](tree/crates/troll-core/src/ops.rs#L216) · [Agent guidance](tree/docs/llm-guide.md#L13)

##### Ruling checks

- **B1, release fixed.** On cleanup failure, the human diagnostic renders the original lease timestamp and supplies a guarded release or expiry. JSON retains the original lease in `release.lease`. The guarded CLI branch uses the lease-only operation, checks identity under the store lock, and cannot release a permanent claim. The README distinguishes lease release from permanent-claim release. [Failure diagnostic](tree/crates/troll/src/commands/with.rs#L474) · [CLI dispatch](tree/crates/troll/src/commands/registry.rs#L156) · [Locked release](tree/crates/troll-core/src/ops.rs#L174) · [README](tree/README.md#L69)
- **B5, classification and preservation fixed.** The old genuine status shape from `5fc1d79` decodes with no `registry_home`. At the configured 8123, accepting the default or entering 8123 keeps the file and original claim byte for byte. The keep branch cannot allocate in a copied registry either. A recorded different home still refuses the occupied port, while a canonical match can reuse its service claim. The live-port range check still runs at preview and commit, including without a claim. [Optional status field](tree/crates/troll/src/serve/status.rs#L15) · [Port choice](tree/crates/troll/src/wizard/mod.rs#L244) · [Commit branches](tree/crates/troll/src/wizard/mod.rs#L336) · [Range guard](tree/crates/troll/src/wizard/ports.rs#L74) · [Known mismatch](tree/crates/troll/src/wizard/ports.rs#L199)
- **B3, the one-override case fixed.** I compared the renderer with `checkpoint/0.0.33`. For the same accepted executable and unchanged ordinary environment, the legacy candidate has the historical ordering, raw absolute paths, and escaping. One state or config override upgrades automatically. A unit already matching the current template stays unchanged, and a differing edited unit still requires force. Automatic replacement is limited to an exact legacy match on a regular file under the install lock. [Legacy renderer](tree/crates/troll/src/setup/mod.rs#L178) · [Comparison](tree/crates/troll/src/setup/mod.rs#L117) · [Install lock](tree/crates/troll/src/setup/mod.rs#L82) · [Setup guide](tree/docs/llm-guide-full.md#L77)

##### Test sensitivity

| Changed coverage | What would fail if the behavior regressed |
| --- | --- |
| [Human and JSON `with` failure](tree/crates/troll/tests/with.rs#L465) | Removing the exact timestamp, the guarded command, or the expiry option fails the human assertions. A second release command also fails. The JSON case requires the original lease object and verifies a successful child becomes exit 1 on cleanup failure. The human case verifies a nonzero child exit survives. The fixture checks the command as text. |
| [Unknown startup registry preserves port and claim](tree/crates/troll/src/wizard/tests.rs#L577) | A port migration, claim change, known-mismatch refusal or missing restart/rerun text fails the unchanged and copied registry cases. The fixture requires the systemd text and checks `running == false`. It does not assert the serialized claim status or distinguish a foreground process from a systemd unit. |
| [Explicit and late port changes](tree/crates/troll/src/wizard/tests.rs#L628) | Allowing the alternate port when status already exists or appears at the summary fails the error, phase and unchanged-byte assertions. |
| [Unset port and absent claim](tree/crates/troll/src/wizard/tests.rs#L672) | Adding a port prompt, defaulting `service_port`, creating a claim, or dropping the requested lease-range edit fails. Unit installation and activation are declined in this fixture. |
| [Known different registry](tree/crates/troll/src/wizard/tests.rs#L701) | Accepting the copied registry's live port, losing the mismatch message, or failing to select 8124 on the alternate path fails. The fixture checks both registry files for no writes on refusal and preserves the source on success. |
| [0.0.33 unit matrix](tree/crates/troll/tests/setup.rs#L202) · [Renderer assertions](tree/crates/troll/src/setup/mod.rs#L350) · [NUL rejection](tree/crates/troll/src/setup/mod.rs#L398) | The two entry points check exact current bytes, `updated` or `unchanged` status, no activation, and refusal to overwrite the sampled edited unit. Removing a one-override upgrade, normalizing the legacy trailing slash, or losing an escape fails the matrix. The lower-level tests catch changes to the sampled executable quoting and NUL rejection. The matrix does not vary raw environment presence across the upgrade. |

##### Informational backlog

- A registry path containing non-UTF-8 bytes can leave `registry_home` absent after every restart. This requires a non-UTF-8 filesystem path, so the restart loop is outside ordinary installs. [Status publication](tree/crates/troll/src/serve/status.rs#L124)

##### Evidence

All 155 extracted paths match `4c2cc13` Git blobs and executable modes. The 48,049-byte supplied diff matches `c76c9af..a51d2ce` and passes the reverse-apply check. The other round-4 lane changes the import section of the JSON guide outside the reviewed hunks. The lane receipt identifies a separate dispatch. This review used the supplied round-3 report and the pinned source without consulting a parallel round-4 report.

The coordinator reported green host `just ci` at `4c2cc13` with 401 tests, including the socket and terminal tests. I ran no builds, tests or services. The findings and test sensitivity are based on source inspection. I found no realistic attack path for the plan's hostile-web-page attacker in the scoped changes. [Threat sketch](tree/docs/plans/2026-11-29-troll-plan.md#L22)

### Fix round 5, import (Sol, deep)

Does not hold

#### Batch B fix round 5 review of `import-legacy`

Target `e0cd771` against `4c2cc13`, reviewed in the `b091735` extract (`checkpoint/0.0.38`), MVP. The file-level fence guard closes all three round-4 layout failures. Release detection on the new path can still let a competing claim reach the registry.

##### Blocking

###### B1. An active service description can suppress its port dispute

Use an empty registry and two ordinary legacy files. In `ports.md`, put a well-formed claim above a fenced example.

````markdown
- **8123** — ReleasedBuilds dashboard (`build-ui`) owns this port.

```sh
printf '%s\n' sample
```
````

In `other.toml`, put a different claim for the same port.

```toml
port = 8123
service = 'Admin UI'
```

Round 4 accepts the Markdown bullet as an active claim. The parser finds the service name anywhere after the dash, and the fenced example follows the claim. The two candidates conflict. Round 5 correctly reports the Markdown line in `unparseable`, then passes the entire description to `recovered_from_port` as a possible status. `release_marker` compares only the first eight bytes, so it treats `ReleasedBuilds` as a release. The row drops out of the port dispute, `other.toml` becomes the sole eligible candidate, and `--apply` writes 8123 for `other`. The expected result is one conflict with the Markdown line in `invalid_claimants` and zero writes for 8123. This is a regression on the supported bullet shape and requires no malformed input or special environment. Recognize an explicit Markdown release marker independently of arbitrary service prose. [New Markdown recovery](tree/crates/troll-core/src/legacy.rs#L491) · [Release prefix](tree/crates/troll-core/src/legacy.rs#L860) · [Ordinary Markdown record](tree/crates/troll-core/src/legacy.rs#L908) · [Conflict grouping](tree/crates/troll-core/src/legacy.rs#L586) · [Apply](tree/crates/troll/src/commands/import.rs#L297)

##### Minor

- The embedded full agent guide still describes Markdown support without either the column-zero rule or the new file-level review rule. An agent following that section alone will see that a valid top-level claim in a file with a shell example has moved to `unparseable` but will have no explanation in the guide for that disposition. The same section correctly tells the agent to preview before apply and links to the JSON guide. [Full guide](tree/docs/llm-guide-full.md#L93) · [Embedded guide](tree/crates/troll/src/help.rs#L8) · [JSON guide](tree/docs/guides/json-output.md#L360)

##### Scope and guide checks

- Every round-4 reproduction contains a marker at the start of a line after spaces or tabs. The guard scans the whole file before parsing candidates and routes each of these files exclusively to diagnostic or invalid-claim recording. A direct list opener such as `-` followed by a backtick run falls outside the agreed marker definition on that line. The list-marker fixture has a separate whitespace-prefixed closer that triggers the guard. The fence-free test pins this distinction. [Guard](tree/crates/troll-core/src/legacy.rs#L407) · [Recovery](tree/crates/troll-core/src/legacy.rs#L467) · [Direct list fixture](tree/crates/troll-core/tests/fixtures/legacy/markdown-review/list-marker-fence.md#L1) · [Fence-free test](tree/crates/troll-core/tests/legacy.rs#L351)
- Fence-free files retain column-zero parsing and the existing `Claimed:` continuation. In the supplied base, with no marker after spaces or tabs, the only remaining fence opener would have followed a list prefix. That old list fence cannot contain a column-zero claim. TOML, JSON, folder traversal and validation are outside the production diff. The already-eligible set still goes through one store update, which validates requests under the lock before committing. Unrelated eligible ports can still be applied when the report contains disputes. [Markdown parser](tree/crates/troll-core/src/legacy.rs#L416) · [TOML parser](tree/crates/troll-core/src/legacy.rs#L292) · [Format dispatch](tree/crates/troll/src/commands/import.rs#L168) · [Batch validation](tree/crates/troll-core/src/ops.rs#L43) · [Locked update](tree/crates/troll-core/src/store.rs#L114)
- The JSON guide matches the marker definition, diagnostic shape, fallback to one file diagnostic, range, conflict grouping, and the report/apply streams. Its promise that readable rows dispute the port unless marked released fails in B1. [Markdown contract](tree/docs/guides/json-output.md#L360) · [Grouping and streams](tree/docs/guides/json-output.md#L434) · [Command output order](tree/crates/troll/src/commands/import.rs#L81)

##### Test sensitivity

| New test | Failure the assertions catch and remaining gaps |
| --- | --- |
| [Fence-free Markdown](tree/crates/troll-core/tests/legacy.rs#L351) | Treating inline runs, the direct list opener or two-character runs as markers drops the two expected candidates. Accepting indented claims adds a third. The test compares exact candidate ports and lines and requires no diagnostics. |
| [Fence markers and no readable port](tree/crates/troll-core/tests/legacy.rs#L380) | Missing either marker family, or emitting a line diagnostic for the mistyped row, fails the exact file-level diagnostic assertions. The tilde case uses a leading space and tab and four markers. |
| [Readable unreleased permanent ports](tree/crates/troll-core/tests/legacy.rs#L398) | Missing the indented lower or upper bound, the missing bold closer, or the leading plus breaks the exact conflict groups. Disputing a released or unreadable row removes a named TOML candidate. A single diagnostic at port 0 or 32768 cannot prove its absence from the conflict index because there is no eligible candidate at either port, and one invalid claimant alone produces no conflict. Two rows at each excluded port would expose that mutation. No row exercises an active description beginning with `released`. |
| [Eleven CLI fence fixtures](tree/crates/troll/tests/import.rs#L343) | Reintroducing an import or omitting either diagnostic fails on the exact rows, the apply reply, or the missing-registry assertion. A row can still appear in `unparseable` without disputing its port, so these fixtures alone do not establish conflict protection. |
| [Cross-file conflict under apply](tree/crates/troll/tests/import.rs#L381) | A lost dispute for the indented 8123 row fails the conflict, candidate, and persistence assertions. Every tested successful fenced dispute in the new core and CLI tests comes from an indented row. A mutation that emits only diagnostics for column-zero rows would pass all five tests. Pairing both indentation forms with valid candidates would distinguish that mutation, and an active release-prefixed description would cover B1. |

##### Evidence

The cold read was written after the brief, prior review and diff, before opening `tree/`. The three changed Rust files have the target blob IDs in `change.diff`. The integrated JSON guide has a different blob ID and contains the supplied hunk. The full patch reverse-applies in check mode and the extract records version `0.0.38`. Commit ancestry is unverified because the extract has no usable Git object database. The coordinator reports green host `just ci` at `b091735`, with 396 tests including all socket and terminal tests. This lane performed source inspection and read-only patch checks. No build or tests ran here. B1 is a functional defect in the trusted local command. The review found no browser-facing path into this command. HEXE records `gpt-6.2-sol` as the dispatched model. Provider runtime identity and reasoning effort are unverified.

### Fix round 5, init and setup (Sol, deep)

Does not hold

Focused static review of `4c2cc13..2fe22d0` in the supplied `b091735` snapshot, in MVP mode. The refusal protects the configuration, claims and unit in the prior upgrade scenarios. The new recovery text still directs agents to a launch that can fail in the documented foreground setup.

##### Blocking

###### B5c · Confirmed · The recovery text can leave a foreground dashboard stopped

Use default homes, leave `service_port` unset, and run the older dashboard with `troll serve --port 8123`, as the short guide demonstrates. Upgrade and invoke init while the dashboard is running. The `ServiceIdentityUnknown` refusal is correct. An agent following the relaunch option can stop that process and then run the printed `troll serve`. With neither a flag nor a configured port, `resolve_port` returns `Usage` and the dashboard stays down. The same diagnostic says to restart a unit if one was **installed**. A user who installed the optional unit but left it inactive and ran the dashboard in the foreground can follow that instruction while the reported process still owns the state-directory lock. Starting the unit then fails to acquire the lock and the old process remains. Both paths follow the new recovery text in an ordinary setup. [Diagnostic](tree/crates/troll/src/error.rs#L102) · [Standalone launch](tree/docs/llm-guide.md#L27) · [Port resolution](tree/crates/troll/src/serve/mod.rs#L79) · [Service lock](tree/crates/troll/src/serve/mod.rs#L43) · [Optional unit](tree/README.md#L82)

For an unconfigured foreground service, tell the operator to stop the reported process, rerun init, then start the upgraded dashboard using the configured port. If offering a foreground relaunch before init, preserve the original options and account for whether the running port has the required claim. Limit the unit restart to a listener actually managed by that unit. Align all three guides with the recovery text. [Claim requirement](tree/crates/troll/src/wizard/ports.rs#L224) · [Unclaimed listener fixture](tree/crates/troll/src/wizard/tests.rs#L769) · [Short guide](tree/docs/llm-guide.md#L32) · [Full guide](tree/docs/llm-guide-full.md#L71) · [JSON guide](tree/docs/guides/json-output.md#L37)

##### Minor

- **Confirmed · A refusal can create `registry.lock`.** With default homes, create `config.toml` with just a lease setting, start the older dashboard with `--port 8123`, and run interactive init before the dashboard has accessed the registry. The preview loads the existing registry directory before checking the listener. `Store::load` opens the lock with creation enabled even when `registry.toml` is absent. The refusal leaves the config, registry records and unit intact, but the empty lock file remains. The same read can occur in the new `--yes` guard when it must check for a claim at a port different from the configured one. The short guide and changelog promise no file writes. Qualify that promise or omit lock creation on this path. [Preview read](tree/crates/troll/src/wizard/mod.rs#L123) · [Kept-config read](tree/crates/troll/src/wizard/mod.rs#L215) · [Lock creation](tree/crates/troll-core/src/store.rs#L141) · [Short guide](tree/docs/llm-guide.md#L32) · [Changelog](tree/CHANGELOG.md#L13)

##### Ruling checks

- **B5a · Original branch removed.** Init exits before installing or invoking systemd in the prior configured foreground case. The conditional restart wording still needs the ownership qualification in B5c. [Refusal before prompts](tree/crates/troll/src/wizard/ports.rs#L128) · [Kept-config guard](tree/crates/troll/src/wizard/mod.rs#L81) · [Activation order](tree/crates/troll/src/wizard/mod.rs#L183)
- **B5b · Unit side effect fixed.** With no configured port or claim, the ordinary standalone listener is examined in the default suggestion and `ServiceIdentityUnknown` propagates before unit selection. Explicit entry of the listener's port and its appearance at final confirmation are checked before the claim or configuration write. With an existing config, `--yes --service` checks before installing or upgrading the unit. The exact prior standalone case is covered by the same predicates as the new 8234 example. [Default suggestion](tree/crates/troll/src/wizard/ports.rs#L164) · [Selected-port check](tree/crates/troll/src/wizard/ports.rs#L212) · [Final check](tree/crates/troll/src/wizard/mod.rs#L314) · [Existing config path](tree/crates/troll/src/wizard/mod.rs#L81)
- **Matching and different startup registries retain their behavior.** A verified listener with a canonical match and an unambiguous troll service claim is reused. A verified listener for the source registry returns `PortTaken` if the same port is selected after switching to a copy. The live-port lease range guard still covers current-version services without a claim. [Canonical comparison](tree/crates/troll/src/serve/status.rs#L75) · [Reuse and refusal](tree/crates/troll/src/wizard/ports.rs#L224) · [Current-version fixture](tree/crates/troll/src/wizard/tests.rs#L473) · [Copied registry fixture](tree/crates/troll/src/wizard/tests.rs#L715) · [Range guard](tree/crates/troll/src/wizard/ports.rs#L134)
- **B3a · Fixed.** A unit installed with both variables unset still matches the zero-assignment legacy candidate when the shell explicitly exports the default state base. The four presence combinations use the resolved bases and compare full bytes. The literal current-environment spelling preserves recognition of legacy trailing-slash units. A differing edited unit requires force. [Candidates](tree/crates/troll/src/setup/mod.rs#L61) · [Comparison](tree/crates/troll/src/setup/mod.rs#L147) · [Upgrade exercises](tree/crates/troll/tests/setup.rs#L271)
- **B1a · Fixed.** The README takes `leased_at` from the caller's lease reply and passes it to both commands. The reply includes it at the top level. Renew checks the timestamp inside the locked update, as does guarded release, which operates on leases only. [README](tree/README.md#L63) · [JSON reply](tree/crates/troll/src/output.rs#L22) · [Renew](tree/crates/troll-core/src/lease.rs#L160) · [Release](tree/crates/troll-core/src/ops.rs#L174)

##### Test sensitivity

| Changed test | What would fail and what remains uncovered |
| --- | --- |
| [Configured port or existing service claim](tree/crates/troll/src/wizard/tests.rs#L577) | The configured-port case has only an unrelated app claim. The service-claim case has a different configured port. Removing either trigger in either init mode fails the error assertion. Config, registry and unit comparisons and the runner assertion catch changes to those artifacts or activation. |
| [Selected port and apply-time refusal](tree/crates/troll/src/wizard/tests.rs#L624) | An unrelated old listener at 8234 allows the configured 8123 suggestion but blocks explicit selection of 8234. For the late cases, a summary callback publishes the listener and its status on either 8234 or the original configured port. Removing the preview or commit check fails the error or prompt-count assertion. |
| [No configured port or claim](tree/crates/troll/src/wizard/tests.rs#L668) | The old listener at 8234 reaches the first suggestion check in interactive init and the unset-port guard in the existing-config `--yes` branch. Skipping the listener or continuing to install the unit fails the assertions. The test already has a config file and checks `registry.toml` rather than `registry.lock`. Its exact-message assertion locks in the recovery text without exercising it. |
| [Existing config and upgradable unit through the CLI](tree/crates/troll/tests/setup.rs#L203) | Moving refusal after installation either rewrites the legacy unit or returns the wrong status. The fixture checks process exit 3, the JSON error, port and PID, and original file bytes. The fixture starts from an already initialized config, so it does not exercise a fresh `--yes` refusal. |
| [Legacy-unit matrix for both entry points](tree/crates/troll/tests/setup.rs#L266) | Omitting the no-assignment candidate breaks the two default-export rows. Omitting the resolved config-only candidate breaks the row that unsets the default config override. Removing literal spelling breaks the trailing-slash row. The same-environment state-only fixture also matches the literal candidate, so deleting the resolved state-only candidate alone would escape detection. Install the state-only legacy unit with the default base, unset that override and retry to distinguish those candidates. The matrix also checks exact output, unchanged status, no activation and preservation of the edited specimen. |

##### Informational backlog

- An old listener appearing at final confirmation on a fresh setup can leave an empty config directory when final validation refuses, since init creates the directory to take its lock first. This requires a service to change concurrently with init. [Commit order](tree/crates/troll/src/wizard/mod.rs#L287) · [Directory lock](tree/crates/troll/src/platform.rs#L133)
- A current service on a non-UTF-8 canonical registry path continues to omit `registry_home` after relaunch. This is the prior backlog case and requires a non-UTF-8 filesystem path. [Status publication](tree/crates/troll/src/serve/status.rs#L124)

##### Evidence

`git apply --reverse --check --verbose` accepted every supplied hunk against `tree/`. Nine touched files match their diff postimage hash prefixes. The integrated JSON guide differs outside the reviewed hunks. This extracted directory has no Git history for independent commit ancestry verification. The cold read predates inspection of `tree/`, and the supplied round-4 report was the only prior review consulted. [Cold read](cold-read.md)

The coordinator reports green host `just ci` at `b091735` with 396 tests, including the socket and terminal tests. This review used source inspection and ran zero builds, tests or services. Source inspection found no route from the plan's hostile web page into the changed init or setup paths. [Threat sketch](tree/docs/plans/2026-11-29-troll-plan.md#L22)

### Fix round 6, import (Sol, deep)

Holds

#### Batch B import-legacy round 6 re-review

Target `ce89056` against `b091735`, reviewed in the `d55493e` extract (`checkpoint/0.0.39`). Minimum viable product (MVP) severity. No blocking or hardening findings. The round-5 blocker is closed. One guide sentence overstates which fenced bullets are listed individually.

##### B1 and structured release behavior

- **B1 confirmed closed.** In a fenced file, every recovered Markdown port gets a port-only identity. Fence-free recovery does the same both for a missing bold closer and for a readable, closed port whose description fails parsing. A complete Markdown record stores the inline name and prose in `name` and `notes`. Its optional `Claimed:` continuation sets only the date. Release classification reads `status` and `state`, both absent from Markdown records and their recovered identities. If a parsed record then fails validation, its permanent-range port goes directly into the invalid-claim index. [Markdown recovery](tree/crates/troll-core/src/legacy.rs#L407) · [Markdown record](tree/crates/troll-core/src/legacy.rs#L908) · [Release inputs](tree/crates/troll-core/src/legacy.rs#L679) · [Validation error grouping](tree/crates/troll-core/src/legacy.rs#L540)
- The round-5 reproduction now puts the `ReleasedBuilds` bullet in `unparseable` and in the 8123 conflict alongside the competing TOML claim. The same result follows for prose beginning with the standalone word `Released`. The identity can dispute a port in 1–32767, and grouping keeps that port out of the candidates sent to apply. [Disputed port](tree/crates/troll-core/src/legacy.rs#L806) · [Grouping](tree/crates/troll-core/src/legacy.rs#L573) · [Apply input](tree/crates/troll/src/commands/import.rs#L81)
- **TOML and JSON.** Complete records use the same status check for both fields. Recoverable TOML and JSON decode errors pass `status` and `state` to the same check through `ClaimIdentity`. The JSON duplicate-field fallback also checks every textual status or state and requires an unambiguous port. The new matcher accepts a subset of what the old prefix check accepted. The only removals are instances of `released` immediately followed by an alphanumeric character. The shipped `released`, `ReLeAsEd; …`, and `active` fixture values retain their outcomes, as does the dated release form. I found no evidence of a supported ordinary release status becoming eligible for a wrong write. [TOML recovery](tree/crates/troll-core/src/legacy.rs#L383) · [JSON dispatch and fallback](tree/crates/troll/src/commands/import.rs#L168) · [Identity classification](tree/crates/troll-core/src/legacy.rs#L806) · [Matcher](tree/crates/troll-core/src/legacy.rs#L858) · [TOML fixtures](tree/crates/troll-core/tests/fixtures/legacy/documented.toml#L24) · [JSON fixture](tree/crates/troll-core/tests/fixtures/legacy/legacy-harness.json#L11)
- The importer is reached through the local CLI. The HTTP routes expose no legacy import entry point for the threat model's hostile web page. [CLI dispatch](tree/crates/troll/src/commands/mod.rs#L124) · [HTTP routes](tree/crates/troll/src/serve/api.rs#L43) · [Threat model](tree/docs/plans/2026-11-29-troll-plan.md#L22)

##### Guides

- **Minor.** The full guide says claim-looking lines in a fenced file appear as unparseable for review. In the mixed fixture, `- **8125oops** — Unreadable port.` looks like a claim but gets no diagnostic of its own. The scanner rejects that number token before setting `found`, and other readable rows prevent the file-level fallback. An agent checking preview line numbers against the guide would expect an entry for line 11. The file is still excluded from import, and the guide directs the agent to review it, so the wording does not lead to a wrong registry action. Qualify the promise as line diagnostics for bullets with a readable decimal token, with a file-level fallback when none is found. [Full guide](tree/docs/llm-guide-full.md#L101) · [Scanner](tree/crates/troll-core/src/legacy.rs#L462) · [Fixture and expected lines](tree/crates/troll-core/tests/legacy.rs#L398)
- The JSON guide gives the exact marker rule, the column-zero rule in fence-free files, and the defined release boundary for structured claims. Its permanent range, conflict grouping, and report/apply streams agree with the implementation. The full guide now covers the column-zero restriction and whole-file exclusion and retains the instruction to preview before apply. [JSON Markdown and release rules](tree/docs/guides/json-output.md#L361) · [JSON conflicts and streams](tree/docs/guides/json-output.md#L437) · [Full guide](tree/docs/llm-guide-full.md#L101) · [Report and apply](tree/crates/troll/src/commands/import.rs#L81)

##### Test sensitivity

These are predictions from the fixtures and assertions.

| Changed test | Failure the assertions would expose |
| --- | --- |
| [Release matcher unit test](tree/crates/troll-core/src/legacy.rs#L976) | Restoring prefix matching accepts `releasedBuilds`, `released2`, and `releasedé`. Requiring exact equality rejects the dated and punctuation forms. The positive cases also expose lost case folding and leading-whitespace handling. |
| [Every readable fenced permanent port disputes](tree/crates/troll-core/tests/legacy.rs#L398) | Dropping column-zero disputes loses 8123, 8124, and 8126 from the exact conflict list. Treating prose as status still loses 8123 and 8124 with the new release matcher because the token ends at punctuation. Losing 1 or 32767 changes the exact list. Admitting 0 or 32768 to the final dispute index creates an unexpected two-invalid-row conflict even without a valid candidate at the boundary. The exact diagnostics also catch omission of the overflow row or inclusion of the unreadable mixed token. |
| [TOML word boundary](tree/crates/troll-core/tests/legacy.rs#L478) | Restoring prefix matching makes 8123 dead. Rejecting the whitespace-separated date makes 8124 eligible. Exact candidate and dead-claim counts, ports, and release reason cover both outcomes. |
| [Fenced CLI round-5 reproduction](tree/crates/troll/tests/import.rs#L411) | Against round 5, there is no conflict and `other.toml` writes 8123. The assertions require the exact Markdown diagnostic in both report locations, no permanent candidates, an empty apply result, and an absent registry. Retaining the new matcher while restoring only fenced prose-to-status handling would pass this `ReleasedBuilds` case. The fenced core test's `Released; …` rows would catch that regression. |
| [Fence-free unclosed bold with release prose](tree/crates/troll/tests/import.rs#L496) | Passing the description to release detection again suppresses the dispute even with the new matcher because `Released` ends at whitespace. The helper requires the conflict, matching invalid claimant, empty apply result, and absent registry. [Shared assertions](tree/crates/troll/tests/import.rs#L562) |
| [Malformed JSON with release prefix](tree/crates/troll/tests/import.rs#L514) | A duplicate `pid` forces visitor recovery. Accepting `releasedBuilds` suppresses the dispute and allows the competing TOML write. The shared assertions catch both. A visitor that discarded all status text would still pass this negative case, but would fail the retained affirmative JSON test. |
| [Released or ambiguous malformed JSON](tree/crates/troll/tests/import.rs#L523) | Losing the first `ReLeAsEd` in the duplicate-status fixture would block the valid 8123 write. Using the last duplicated port in `ambiguous.json` would also block it. A decoder choosing the first duplicate port would pass because that port is 8124 and no second claimant competes there. This coverage gap predates round 6. |

##### Informational backlog

- A hand-edited structured row with `status = "released2026-11-01"` can now become a candidate if otherwise valid, even if the writer meant it to be retired. That requires a date glued to the release token, a form outside the documented boundary and the supplied legacy conventions. [Release matcher](tree/crates/troll-core/src/legacy.rs#L858)

##### Evidence

The cold read was written from the brief, `prior-review.md`, and `change.diff` before opening `tree/`. The three changed Rust files match the target blob prefixes in the diff. Both integrated guide files have differing blob IDs and contain the supplied hunks. The patch passed a reverse-apply check without changing the extract, which records version `0.0.39`. Commit ancestry is unverified because the extract has no usable Git object database. The coordinator reports green host `just ci` at `d55493e`, with 401 tests including every socket and terminal test. This lane used source inspection and read-only patch checks. No build or test ran here. HEXE identifies `gpt-6.2-sol` as the dispatched model. Provider runtime identity and reasoning effort are unverified.

### Fix round 6, init and setup (Sol, deep)

Does not hold

Focused static re-review of `b091735..e3a5509` in the integrated `d55493e` snapshot, in MVP mode. The new order works with a completed interactive init in the ordinary setups below. It can leave a dashboard stopped when an agent follows the retry from a session without terminal input.

##### Blocking

**Confirmed · The retry can fail after the agent has stopped the dashboard.** Use default homes, an existing `config.toml` containing only `lease_default = '2h'`, and an older dashboard started with `troll serve --port 8123`. An agent with no terminal on standard input runs `troll init --yes --json`. The kept-config guard sees the verified old listener and returns `ServiceIdentityUnknown` because `service_port` is absent. The agent stops the reported process and runs the prescribed `troll init`. The terminal gate returns `Usage` with exit 2. Its diagnostic points to `--yes`, but repeating `troll init --yes --json` after the listener is gone returns success with `config.status: "kept"` and `claim: null`. The port remains unset. A subsequent `troll serve` without a flag returns `Usage`, leaving the dashboard down. This is the ordinary lease-settings-only configuration already covered by a refusal fixture. The terminal and keep rules are unchanged. Round 6 makes completion of that retry a prerequisite for bringing the dashboard back. [Recovery diagnostic](tree/crates/troll/src/error.rs#L102) · [Terminal gate](tree/crates/troll/src/wizard/mod.rs#L37) · [Kept config](tree/crates/troll/src/wizard/mod.rs#L81) · [Refusal guard](tree/crates/troll/src/wizard/mod.rs#L201) · [Port resolution](tree/crates/troll/src/serve/mod.rs#L79) · [Refusal fixture](tree/crates/troll/src/wizard/tests.rs#L668)

Keep the stop–init–start sequence. Put the terminal and interactive confirmation requirement before the stop instruction in the diagnostic and all three guides. An agent that cannot complete the wizard should hand off the recovery while the dashboard is still running. Start after init applies the configuration if the wizard has not already started the service. The JSON and full guides already document the terminal and `--yes` keep rules elsewhere. [Short guide](tree/docs/llm-guide.md#L32) · [Full guide](tree/docs/llm-guide-full.md#L71) · [JSON guide](tree/docs/guides/json-output.md#L26) · [Optional activation](tree/crates/troll/src/wizard/mod.rs#L138)

##### Recovery checks

| Ordinary setup | Result after the reported process stops and interactive init applies the configuration |
| --- | --- |
| Foreground with `--port 8123`, no configured port | With the old socket free, init can select 8123, claim it and write `service_port`. Bare `troll serve` then uses that port. [Port selection](tree/crates/troll/src/wizard/ports.rs#L164) · [Config publication](tree/crates/troll/src/wizard/mod.rs#L318) · [Port resolution](tree/crates/troll/src/serve/mod.rs#L79) |
| Foreground with a configured port | Init searches from that port and retains it when available. A matching service claim is reused. `troll serve` reads the configured port on startup. [Suggestion](tree/crates/troll/src/wizard/ports.rs#L188) · [Claim reuse](tree/crates/troll/src/wizard/mod.rs#L318) · [Serve startup](tree/crates/troll/src/serve/mod.rs#L38) |
| Installed unit active | The conditional stop targets the unit that owns the process. With an in-place binary upgrade and the same homes, the unit's `ExecStart` uses the upgraded binary on its next start. If the operator chooses activation during init, init reloads systemd and starts the unit after applying the configuration. [Unit command](tree/crates/troll/src/setup/mod.rs#L210) · [Activation order](tree/crates/troll/src/wizard/mod.rs#L183) · [Activation commands](tree/crates/troll/src/setup/mod.rs#L317) |
| Unit installed but inactive, dashboard running in the foreground | The ownership condition directs the operator to stop the foreground process. The operator can skip the optional unit prompt and use `troll serve` after applying the configuration. That ordering releases the old instance's state-directory lock before the next launch. [Unit prompt](tree/crates/troll/src/wizard/mod.rs#L269) · [Service lock](tree/crates/troll/src/serve/mod.rs#L38) |

The diagnostic and all three guides agree on the stop–init–start order. The guides' revised refusal guarantee matches the code. Init checks the listener before changing the configuration, claims, unit or activation. A read of an existing registry home may create `registry.lock`, through the interactive preview or the kept-config claim check. [Interactive preview](tree/crates/troll/src/wizard/mod.rs#L123) · [Apply-time check](tree/crates/troll/src/wizard/mod.rs#L314) · [Kept-config claim check](tree/crates/troll/src/wizard/mod.rs#L215) · [Lock creation](tree/crates/troll-core/src/store.rs#L141)

##### Test sensitivity

The new row would fail for both entry points if `(None, Some(state_base))` were removed. It seeds a legacy unit containing only `XDG_STATE_HOME=$HOME/.local/state` and explicitly removes both overrides from the child process. The literal candidate therefore has zero assignments. The other resolved candidates have zero assignments, config only, or both. The current renderer also writes both. With full-byte comparison, removing the resolved state-only candidate produces `UnitExists` and exit 3, so the test's first expected exit 0 fails before the `updated` assertion. The diagnostic tests assert the wording and do not execute the recovery. [New row](tree/crates/troll/tests/setup.rs#L271) · [Child environment and success assertion](tree/crates/troll/tests/setup.rs#L299) · [Candidate generation](tree/crates/troll/src/setup/mod.rs#L61) · [Byte comparison](tree/crates/troll/src/setup/mod.rs#L147) · [Diagnostic assertion](tree/crates/troll/src/wizard/tests.rs#L700)

##### Informational backlog

- A listener that appears during final confirmation can leave an empty config directory after refusal. This requires the service to change concurrently with init. [Directory lock](tree/crates/troll/src/wizard/mod.rs#L287)
- A service on a non-UTF-8 canonical registry path can still omit `registry_home` after upgrade. This requires a filesystem path the status JSON cannot represent. [Status publication](tree/crates/troll/src/serve/status.rs#L124)

##### Evidence

`git apply --reverse --check --verbose` accepted every supplied hunk. Four of the six touched files match their diff postimage hash prefixes. The full and JSON guides differ outside the supplied hunks. Commit ancestry is unverified because the extract has no Git history. The cold read was written before source inspection. A subsequent source search surfaced archived review excerpts. The blocker and the test sensitivity were checked against the source cited above. The coordinator reports green host `just ci` at `d55493e` with 401 tests, including the socket and terminal tests. This lane used static inspection and ran zero builds, tests or services. [Cold read](cold-read.md)

### Fix round 7, init and setup (Sol, deep)

Does not hold

Focused static re-review in MVP mode of `d55493e..8ad6352` in the supplied `ecff2c1` extract (`checkpoint/0.0.40`). The headless handoff closes the round-6 blocker. The terminal instructions can move a working dashboard to a different port and create a permanent claim for that port.

##### Blocking

**Confirmed · Confirming init’s suggestion can change the dashboard endpoint.** Use default homes and lease range, a config containing only `lease_default = '2h'`, and an older foreground dashboard started with `troll serve --port 8234`. Leave 8123 free and give the dashboard no existing claim. This is the no-port/no-claim refusal covered by the wizard fixture. A terminal-capable agent follows the new wording, stops the reported process, accepts the wizard’s displayed service port, and applies the settings. With the listener gone, init has neither its live port nor a configured port or claim to reuse. It suggests 8123, and Enter accepts that suggestion. Init then creates the permanent claim for 8123 and saves `service_port = 8123`. A restart with bare `troll serve` leaves the original URL on 8234 down. Repeating the original command brings back 8234 but leaves the permanent claim and saved default on 8123. [Diagnostic](tree/crates/troll/src/error.rs#L102) · [Refusal fixture](tree/crates/troll/src/wizard/tests.rs#L668) · [Port selection](tree/crates/troll/src/wizard/ports.rs#L164) · [Prompt default](tree/crates/troll/src/wizard/prompt.rs#L37) · [Claim and configuration writes](tree/crates/troll/src/wizard/mod.rs#L318) · [Restart port resolution](tree/crates/troll/src/serve/mod.rs#L79)

Tell terminal users to keep the original launch details, enter the **reported port** explicitly if init can claim it, and complete the final apply before starting the upgraded dashboard through its prior launcher. If the port cannot be claimed, preserve or restore the prior launch and hand off the endpoint decision. The fallback matters with default settings too. A dashboard launched with `--port 22000` can listen there, and `init --yes` with the same lease-only config still refuses the older listener. After it stops, interactive init rejects 22000 because it is in the default lease range. A successful explicit-port serve and an eligible permanent init claim have different conditions. [Short guide](tree/docs/llm-guide.md#L32) · [Full guide](tree/docs/llm-guide-full.md#L71) · [JSON guide](tree/docs/guides/json-output.md#L41) · [Kept-config refusal](tree/crates/troll/src/wizard/mod.rs#L201) · [Default lease range](tree/docs/llm-guide-full.md#L67) · [Reserved-port check](tree/crates/troll/src/wizard/ports.rs#L212)

##### Minor

**Confirmed · Fenced-file fallback needs a distinction for decimal overflow.** A fenced file whose sole claim bullet is `- **65536**` gets a line-numbered `unparseable` diagnostic. The parser detects the standalone decimal token and marks a bullet found before trying to parse its value as a port. The guides’ “no readable bullets” wording leaves this case ambiguous because 65536 is readable as a decimal but outside the port type. Say that a standalone decimal token gets a line diagnostic even if its value cannot be represented as a port. A token such as `8125oops` does get skipped, and a file with only that malformed bullet gets the whole-file diagnostic. Only recovered ports in 1–32767 dispute other legacy claims. [Full guide](tree/docs/llm-guide-full.md#L103) · [JSON guide](tree/docs/guides/json-output.md#L366) · [Fenced parser and fallback](tree/crates/troll-core/src/legacy.rs#L462) · [Dispute range](tree/crates/troll-core/src/legacy.rs#L806) · [Fixture and asserted lines](tree/crates/troll-core/tests/legacy.rs#L398)

##### Recovery checks

- **Without a terminal.** The error and all three guides tell the agent to keep the listener running and report the refusal. Interactive init checks whether standard input is a terminal before opening the wizard. On the existing-config `--yes` path, the service guard runs before any optional unit install. Away from the refusal, that path returns the existing config as kept without setting `service_port`. [Terminal check](tree/crates/troll/src/wizard/mod.rs#L37) · [Keep path](tree/crates/troll/src/wizard/mod.rs#L81) · [Refusal guard](tree/crates/troll/src/wizard/mod.rs#L201)
- **With a terminal and a claimable port.** The restart works at the default 8123 or a matching configured port once the wizard applies its settings. If the old unit runs the executable upgraded in place, its `ExecStart` reads the configuration on startup. Init can also install or update the unit and activate it after applying the settings. When activation succeeds, the dashboard is already running. [Port suggestion](tree/crates/troll/src/wizard/ports.rs#L188) · [Final confirmation and activation order](tree/crates/troll/src/wizard/mod.rs#L178) · [Unit command](tree/crates/troll/src/setup/mod.rs#L210) · [Activation](tree/crates/troll/src/setup/mod.rs#L317)
- **Diagnostic coverage.** The wizard assertion checks the exact text. The setup integration assertion checks the terminal instruction, port confirmation, headless handoff, and preservation of the config, registry and unit. Both cover the refusal itself. The post-stop outcome above follows from the source. [Wizard assertion](tree/crates/troll/src/wizard/tests.rs#L700) · [Setup assertions](tree/crates/troll/tests/setup.rs#L253)

##### Evidence

The cold read was written from the brief, prior review and diff before source inspection. All six extracted files match the diff’s postimage blob hash prefixes, and `git apply --reverse --check --verbose` accepted every hunk. Commit ancestry is unverified because the extract lacks Git history. The coordinator reports green host `just ci` at `ecff2c1` with 401 tests, including the socket and terminal cases. This lane ran zero builds, tests or services and wrote only the two reports. [Cold read](cold-read.md)
