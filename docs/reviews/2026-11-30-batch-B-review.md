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
- Focused deep re-review of `dd088d7..6e3e076` and `dd088d7..8adb70a`: dispatched; batch B is ruled when both are validated.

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
