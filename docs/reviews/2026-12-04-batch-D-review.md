# Batch D review — the console phase (tasks 4.6–4.13) and the default service port (0.0.42)

- **Target:** `1ae6058` (0.0.52). **Base:** `checkpoint/0.0.41` (batch B, ruled). About 13,900 changed lines.
- **Shape:** the batch outgrew one reviewer (the coordinator did not close it at about 2,000 lines, as the review rules ask; recorded as the coordinator's miss), so it was split into three slices — **core** (`crates/troll-core`), **command line, MCP and setup**, **HTTP and page** — each with a mechanical and a deep review.
- **Reviewers:** mechanical on Ari Luna (`gpt-6-luna`, max effort); deep on Ari Sol deep (`gpt-6.2-sol`, xhigh); all through hexe, six separate processes with fresh contexts, each with its own snapshot of the target, its slice's diff and a cold-read note first. Same-host read access: blindness rested on each brief's exclusions. Per-task deep reviews of 4.6, 4.10 and 4.12 had run earlier.
- **Instrument note:** the first runs of the command-line and HTTP mechanical reviews stopped themselves (`ESCALATE`) after a search touched the earlier 2026-12-04 review records the brief excluded but the coordinator had left in their snapshots. The coordinator removed those records from the snapshots and re-ran both; the first runs' cold-read notes are kept beside them, not counted. The three deep reviewers' receipts show only the changelog naming those records, never the files.
- **Verdicts as returned:** core mechanical Holds; core deep Does not hold (3 blocking); command-line mechanical Does not hold (1 blocking); command-line deep Does not hold (4 blocking); HTTP mechanical Does not hold (1 blocking); HTTP deep Does not hold (2 blocking).
- **Outcome:** blocking findings fixed in two fix rounds (attached to this batch); a focused deep review of the target plus the fixes rules the batch.

## Coordinator rulings (2026-12-04, validated against source at `1ae6058`)

| Finding (reviewers) | Ruling | Reason and fix |
|---|---|---|
| Destructive actions can act on entries the operator did not confirm: claim release, component removal, app release, zone removal, confirmed sweep (core deep B1, command-line deep B4, HTTP deep B1; also task 4.12's review) | **Confirmed, blocking, fixed (round 1)** | Reverses the task 4.12 downgrade: four independent reviewers, and the console and agents are concurrent writers by design. The page's re-read leaves a one-request window. Fix: optional `If-Match` on the three deletes and an app member-set tag on app release, compared under the lock; a confirmed sweep can carry the approved lease list; the page always sends them; the CLI and MCP gain the same optional tag. |
| MCP cannot renew or release a stack, release one claim, or edit a zone (core deep B2, command-line mechanical, command-line deep minor, HTTP deep informational) | **Confirmed, blocking, fixed (round 1)** | D14: "every new action is also added to the command line and MCP, so an agent can do anything the page can". The plan's tool list was narrower than its own decision; the decision wins. |
| HTTP accepts writes without `Origin` (core deep B3; command-line and HTTP deep hardening) | **Confirmed, blocking on contract, fixed (round 1)** | The plan requires the served Origin on every mutating route; the task 4.10 brief (the coordinator's) recommended allowing a missing one. No attack path was found either way; the code now follows the plan. |
| Stale-edit recovery reports a surviving claim as gone after an in-place bind or component change (HTTP deep B2, HTTP mechanical) | **Confirmed, blocking, fixed (round 1)** | A regression from the task 4.12 fix round. Identity is now port, project, claimant and date, with changed fields shown before Review. |
| Init can report `ConfigChanged` after committing a claim and zone (command-line deep B1) | **Confirmed, blocking, fixed (round 2)** | Config re-checked inside the registry update, or the committed changes reported. |
| A zoned saved service port blocks choosing a replacement in the wizard (command-line deep B2) | **Confirmed, blocking, fixed (round 2)** | The interactive flow reports the zone and continues to the port prompt. |
| A custom lease range overlapping the new default app range locks the operator out after upgrade (command-line deep B3) | **Confirmed, blocking, fixed (round 2)** | An implicit default app range is chosen to avoid the lease range and announced; explicit overlaps still error, with the fix named. |
| Allocation rescans listeners per candidate while holding the lock (core deep, command-line deep) | **Confirmed, hardening, fixed (round 1)** | One listener snapshot per allocation. |
| Group membership not validated as one stack (core deep) | **Confirmed, hardening, fixed (round 1)** | Validation refuses a group spanning projects or holders, or a member without a component. |
| A zoned pin reports the holder, not the zone (core deep minor) | **Confirmed, minor, fixed (round 1)** | |
| A permanent edit cannot clear `container` (core mechanical) | **Confirmed, minor, fixed (round 1)** | Otherwise the only way out is release and re-claim, which the design forbids. |
| Existing `.`/`..` zones load but the page cannot act on them (core deep, core mechanical, HTTP deep minor) | **Confirmed, minor; page fixed (round 1), validation unchanged** | The task 4.10 ruling stands: an existing file still loads and the CLI manages it; the page now says so instead of offering failing buttons. |
| Duplicate focus keys for two listeners on one address (HTTP deep minor) | **Confirmed, minor, fixed (round 1)** | |
| JSON guide omits `with --group` events, init's zone field, newer refusal kinds; console guide omits the holder condition for stacks; the 0.0.51 changelog implies a stack edit (command-line mechanical and deep, HTTP deep) | **Confirmed, minor, fixed (round 1)** | |
| A timed-out allocation can commit after the page's recovery read, so a retry allocates twice (HTTP deep hardening) | **Confirmed, hardening, backlog** | Needs a per-request identity for deduplication. |
| Cross-site read requests can cause probe work (HTTP deep hardening) | **Confirmed, hardening, backlog** | No data read cross-origin; availability only. |

## Core, mechanical (verbatim)

### Cold-read note

#### Cold read — before opening `tree/`

I read `brief.md` and all of `change.diff`; I have not opened `tree/` yet. This is an initial map for the source review, not a verdict.

The diff appears to add schema 2 with a lazy schema-1 upgrade, computed entry tags, app and lease groups, red-zone enforcement, and an app allocation range. The transactional mutations appear to run through `Store::update`; the review should verify the lock and validation behavior in the extracted source, especially around schema migration, all-or-nothing group allocation/release, and stale-tag checks.

Areas to check against the plan, ADRs, and console ruling:

- Whether schema-1 TOML is rejected for schema-2-only fields, including malformed and empty values, while a normal schema-1 registry remains readable and migrates only on update.
- Whether every allocation path checks enabled zones and whether edits/release semantics match the stated red-zone and claim-only contracts.
- Whether app pins, automatic ports, contiguous allocation, component uniqueness, and app release dependencies behave correctly at boundaries.
- Whether lease group IDs, holder checks, renewals, and targeted release preserve unrelated or replacement leases.
- Whether computed tags cover every persisted field and are checked under the same store lock as mutation.
- Whether the new config range validation and default port agree with the approved design and existing defaults.

No hold decision is made from the diff alone; the specified source and rulings may resolve or change these initial questions.

### Review

Holds
CONFIRMED — static source review of target `1ae6058` (version 0.0.52), based on `checkpoint/0.0.41`.

No blocking findings. The following minor gaps remain.

##### Findings

###### Minor — Schema validation accepts reserved zone path segments

**Location:** `tree/crates/troll-core/src/validate.rs:427`; `tree/crates/troll-core/src/zone.rs:137`.

`validate_zones` accepts `.` and `..` because the zone-label character check allows dots without excluding those two complete labels. `add_zone` explicitly rejects both as reserved URL path segments. A schema-2 registry file containing `label = ".."` therefore passes `Store::load` even though the supported add operation refuses to create that state. If a console later addresses the accepted zone through its documented label path, URL normalization can make it difficult or impossible to target for editing or removal. Apply the reserved-segment check in registry validation as well, and cover file loading and updates.

###### Minor — Permanent edits cannot clear an existing container annotation

**Location:** `tree/crates/troll-core/src/edit.rs:17`; `tree/crates/troll-core/src/edit.rs:58`.

`PermanentChanges.container` uses `None` to mean “leave unchanged,” while applying `Some` always stores a string. Empty strings are rejected by container validation, so there is no valid edit that clears the optional `container` field. For example, after a service's container is retired, callers cannot remove its stale container annotation through the in-place edit API; they must leave the wrong metadata or release and recreate the claim. Use a clearable representation for this optional field.

##### Review limits

The specified plan, ADRs 0009–0014, and console design were read along with the core source and diff. No build or tests were run, as directed. No files under `tree/` were changed.

## Core, deep (verbatim)

### Cold-read note

#### Batch D core cold read

I read `brief.md` first to establish the candidate, review boundary and blocking threshold. I then read `change.diff`, starting with the production hunks and tracing the new app, edit, lease and zone operations back to the store. I used the test changes to identify the invariants the implementation is intended to preserve. This note records questions from the diff before opening `tree/`.

- Schema 1 parses through the new model with an extra raw-key check. The diff turns every successful schema-1 update into a schema-2 write, even when the callback changes nothing. Check the migration trigger promised by the plan, the scheduled sweep path, and whether the previous bytes remain recoverable at each publication step.
- The new app, group, edit and zone entry points appear to put their registry-dependent checks inside `Store::update`. Check the unchanged lock and backup code, plus caller paths that preview a decision or assemble a write themselves. Verify which destructive operations require a holder, a content tag or confirmation.
- `edit_permanent` refuses a service-to-app change based on the old dependency list. Check whether the ruling requires two edits or permits clearing dependencies and changing role together. A targeted edit searches both tiers by port, while claim-only release searches permanent claims only. Check both choices against documented behavior for schema-1 entries with the same port on different binds.
- App pins skip listener probes and can sit outside the app range. The automatic app and group allocator prefers a contiguous block, then tries scattered ports. Single leases use a separate scan. Check the approved pin policy, boundary behavior, probe cost under the lock and consistency among callers.
- Zone addition rejects `.` and `..` while the shared validation hunk appears to accept them in persisted schema 2. General conflict reporting assigns an allocation to its first matching zone. Check which labels are supported on disk and in the console, and whether overlapping zones should yield one conflict per allocation or one per zone.
- The change introduces a distinct post-update validation error. Trace it across the command line interface, Model Context Protocol and HTTP. Confirm the default port at the service entry point because the core config diff still represents an omitted `service_port` as `None`.

### Review

Does not hold

Batch D core deep review for `1ae6058` (version `0.0.52`), based on `checkpoint/0.0.41`, in MVP mode. Three blocking findings are confirmed by source inspection. Build, test, browser and timing results are unverified. The commit identity is the one supplied with the snapshot. `tree/VERSION` confirms the version.

I read `brief.md` first for scope and acceptance, then `change.diff` to trace the new mutation and publication paths. I recorded that first pass in `cold-read.md` before opening `tree/`. In the snapshot I started with the project instructions, plan, decision records and approved console design, then followed core calls into the command line, Model Context Protocol (MCP), HTTP and console. Project evidence came from the supplied snapshot and diff. The other review lanes, coordinator notes and December 4 files under `tree/docs/reviews/` were outside this review. Blindness relied on honoring those exclusions within the readable filesystem.

##### Blocking

###### B1. A release can delete a claim or component the operator did not confirm

The console refreshes immediately before submission and captures the row's tag, but its delete request sends only the port or the app and component name, plus `force_shared` when applicable. The locked core functions resolve the current row by those selectors and accept the force flag without comparing the version or dependents the operator saw. If an agent adds a dependent to a database claim after the refresh, the console can release that claim under the newly added project using a confirmation that listed only the old dependents. If another writer releases the old claim and assigns its port to a new project in that interval, the same click can remove the new claim. This is an ordinary concurrent-writer data error. The approved design requires confirmation of the service, port, project and current dependent projects. Send the reviewed tag with the deletion and check it under the lock before applying the force decision. The same gap affects app release when a component is added after preflight and zone removal when the covered ranges change after preflight. The app's external-dependency check still applies to every current member, and zone disable already carries a tag.

Evidence — `tree/crates/troll/web/actions.js:183`, `tree/crates/troll/web/actions.js:684`, `tree/crates/troll/web/actions.js:796`, `tree/crates/troll/web/actions.js:1032`, `tree/crates/troll/src/serve/api.rs:420`, `tree/crates/troll/src/serve/api.rs:730`, `tree/crates/troll-core/src/ops.rs:209`, `tree/crates/troll-core/src/app.rs:288`, `tree/crates/troll-core/src/app.rs:319`, `tree/crates/troll-core/src/zone.rs:213`, `tree/docs/design/2026-12-04-console-design.md:29` and `tree/docs/design/2026-12-04-console-design.md:75`.

###### B2. MCP cannot perform several of the console's registry operations

An MCP agent can allocate a stack and gets its group ID, but the renew and release input types require a single port and `leased_at`. The agent cannot renew or release the group in one transaction, even under the same holder. A set of per-port calls can partially finish if one request fails, defeating the all-or-nothing group contract. The MCP release tool also has no claim-only variant, and the zone tool cannot edit the reason or ranges of an existing zone. The corresponding CLI and HTTP actions already call core operations. D14 promises that agents can perform every new console action, and the approved console design retains stack renew and release. Expose these operations through the same core paths while preserving the existing single-lease identity check.

Evidence — `tree/crates/troll/src/mcp.rs:109`, `tree/crates/troll/src/mcp.rs:116`, `tree/crates/troll/src/mcp.rs:131`, `tree/crates/troll/src/mcp.rs:234`, `tree/crates/troll/src/mcp.rs:431`, `tree/crates/troll/src/mcp.rs:457`, `tree/crates/troll-core/src/lease.rs:362`, `tree/crates/troll-core/src/lease.rs:388`, `tree/crates/troll-core/src/ops.rs:209`, `tree/crates/troll-core/src/zone.rs:162`, `tree/docs/plans/2026-11-29-troll-plan.md:58` and `tree/docs/design/2026-12-04-console-design.md:70`.

###### B3. HTTP accepts mutations without the Origin required by the approved plan

The shared request guard checks origin only when the header is present. An ordinary local API client with a valid token and no `Origin` can write a claim, while the approved plan says every write needs the served origin and that a mutation whose origin differs receives 403. The API reference explicitly documents the local-client exception. The approved rulings supplied here leave the origin requirement in place. This blocks on contract conformance. In the browser threat model, the hostile site still faces the Host allowlist, token requirement, rejection of a supplied foreign origin and absence of cross-origin permission. Source inspection did not establish that such a page can use the omission. Reconcile the approved contract and the implemented local-client behavior explicitly.

Evidence — `tree/crates/troll/src/serve/api.rs:131`, `tree/crates/troll/src/serve/api.rs:156`, `tree/docs/plans/2026-11-29-troll-plan.md:35`, `tree/docs/plans/2026-11-29-troll-plan.md:162`, `tree/docs/design/2026-12-04-console-design.md:58` and `tree/docs/guides/json-output.md:492`.

##### Hardening

- **The fallback scan holds the registry lock while repeatedly rereading the kernel's TCP tables.** An app range with scattered free ports and no block large enough for the request forces a probe for every otherwise eligible port before the allocator returns the known scattered assignment. The Linux probe reads and parses both tables each time, and a request larger than the entire range also enters the scan. A concurrent list, claim or edit can hit the ten-second lock timeout on a busy host. That timing consequence is unverified. A single listener snapshot per allocation while holding the registry lock would remove the repeated reads. `tree/crates/troll-core/src/lease.rs:165`, `tree/crates/troll-core/src/app.rs:254`, `tree/crates/troll-probe/src/linux.rs:155`, `tree/crates/troll-probe/src/linux.rs:338` and `tree/crates/troll-core/src/store.rs:18`.
- **Schema 2 validates group fields individually and accepts inconsistent membership.** A hand-repaired registry can reuse a group ID on a second project's lease with the same holder. It loads, and a group release then removes both projects' entries. The locked holder check behaves as written. The missing invariant is that one group represents one stack, with a component label on each member. Normal allocation emits coherent groups, so this concerns recovery or other direct writers of schema 2. `tree/crates/troll-core/src/validate.rs:385`, `tree/crates/troll-core/src/lease.rs:313`, `tree/crates/troll-core/src/lease.rs:395` and `tree/docs/adr/0013-apps-are-project-groups.md:24`.

##### Minor

- **The file validator and zone creation disagree on dot-segment labels.** A manually recovered schema-2 registry can load an enabled zone named `.` or `..` and enforce it. All supported add paths reject those labels, and the console uses the label in a URL path that the browser normalizes, so the loaded policy cannot be edited or removed there. The CLI can still address it by literal label. `tree/crates/troll-core/src/validate.rs:424`, `tree/crates/troll-core/src/zone.rs:135` and `tree/crates/troll/web/actions.js:1036`.
- **A conflicting app pin can hide the red-zone reason.** If the operator enables a zone over an existing claim and then attempts to pin a component there, a standalone claim refusal names the zone, but the pinned allocation reports only the holder. Both correctly refuse the write. Checking the zone first for the pin would keep the policy diagnosis consistent. `tree/crates/troll-core/src/ops.rs:98` and `tree/crates/troll-core/src/app.rs:233`.

##### Informational

- **Schema migration and publication.** Loading a schema-1 file leaves its registry bytes in place. Raw-key validation also rejects empty or malformed schema-2 fields in a schema-1 file. On a successful update, including a no-op callback, the store converts to schema 2, validates, stages both files, syncs the backup before publishing the registry and holds the lock through the final directory sync. A failed closure or post-change validation leaves both files intact. If the final sync fails after publication, the error says the change was committed with uncertain durability. The exact previous bytes are the migration backup until the next rotating write. A sweep with nothing to reclaim uses the read path. These paths match the migration decision in ADR 0011. `tree/crates/troll-core/src/store.rs:119`, `tree/crates/troll-core/src/store.rs:224`, `tree/crates/troll-core/src/store.rs:369`, `tree/crates/troll-core/src/validate.rs:534`, `tree/crates/troll-core/src/sweep.rs:43` and `tree/docs/adr/0011-red-zones-and-registry-schema-two.md:16`.
- **Edits and error mapping.** Permanent, lease and HTTP zone edits compare computed content tags against the current entries inside the locked update. A stale edit leaves the files alone, and lease edits share renew's duration cap. A service with dependents needs a separate clearing edit. The shared command error mapping turns `InvalidChange` into `InvalidRequest` with exit 2 and preserves the field diagnostic, while a bad existing file is `InvalidRegistry` with exit 1. MCP uses the same mapping and HTTP uses 400 for invalid changes and 412 for stale tags. `tree/crates/troll-core/src/edit.rs:31`, `tree/crates/troll-core/src/edit.rs:82`, `tree/crates/troll-core/src/zone.rs:188`, `tree/crates/troll/src/error.rs:71`, `tree/crates/troll/src/error.rs:226`, `tree/crates/troll/src/mcp.rs:707` and `tree/crates/troll/src/serve/api.rs:986`.
- **Allocation and policy.** Reserving or adding app components publishes one complete change after checking holds, pins, zones and listeners for automatic choices. Disjoint automatic assignments and listening pins are allowed by ADR 0013. Group renew and release check every current holder before changing members. `with` cleanup also matches the originally allocated ports and start times. Typed claim release cannot remove a lease-only entry. Enabling a zone leaves allocations in place, and the zone list shows each overlapping label while counting each affected allocation once. `tree/crates/troll-core/src/app.rs:145`, `tree/crates/troll-core/src/app.rs:214`, `tree/crates/troll-core/src/lease.rs:409`, `tree/crates/troll/src/commands/with.rs:350`, `tree/crates/troll-core/src/ops.rs:209`, `tree/crates/troll-core/src/zone.rs:197` and `tree/crates/troll/src/commands/zone.rs:22`.
- **Configuration and browser boundary.** The `app_range` defaults to 10000–19999 and rejects lease or operating-system ephemeral overlap when the operating-system range is available. Init starts its fresh-port search at 7201, skips policy exclusions, and checks the selected port and well-known-zone conflicts again in the locked registry update. The service takes the explicit or configured port. Core validation restricts claim links to HTTP or HTTPS and a bounded path. Browser links append the path to a complete eligible loopback origin, including IPv6. Registry display uses text nodes and browser responses carry a same-origin-only script policy. These checks support the intended boundary alongside the conformance issue in B3. `tree/crates/troll-core/src/config.rs:145`, `tree/crates/troll-core/src/lease.rs:34`, `tree/crates/troll/src/wizard/ports.rs:15`, `tree/crates/troll/src/wizard/mod.rs:317`, `tree/crates/troll/src/wizard/mod.rs:419`, `tree/crates/troll/src/serve/mod.rs:79`, `tree/crates/troll-core/src/validate.rs:358`, `tree/crates/troll/web/app.js:62`, `tree/crates/troll/web/app.js:551` and `tree/crates/troll/src/serve/web.rs:16`.

## Command line, MCP and setup, mechanical (re-run) (verbatim)

### Cold-read note

#### Cold read — diff only

Initial pass over `brief.md` and `change.diff`, before opening `tree/`.

##### Scope and structure

The slice adds app allocation and environment output, grouped temporary leases (including `with --group`), red-zone commands, permanent and lease edits, and content tags/links in inspection output. It also changes `init` to offer a well-known-port zone and changes its default service port to 7201. MCP tools, user guides, and the setup wizard are updated alongside the shared command builders.

##### Areas to check against source and rulings

- Verify app/component parsing, pin matching, environment variable normalization, allocation atomicity, and handling of legacy unlabeled claims.
- Trace zone validation and enforcement across claim, lease, app allocation, service setup, and configuration paths; check overlapping-zone conflicts and whether they are counted once per allocation.
- Check that edit tags cover exactly the mutable entry content and that CLI/MCP edits remain guarded across concurrent changes.
- Follow group renew/release and `with` cleanup through errors, child failure, and cancellation; check empty or malformed groups and ownership semantics.
- Verify JSON serialization after tagged wrappers and the exit-code mapping for new errors, including schema `1` contracts.
- Check the well-known-zone offer, `--yes` behavior, and the locked init update against the 7201 default and the approved conflict-handling recommendations.
- Compare the agent guides and command syntax/help with the actual CLI and MCP schemas.

These are review leads from the patch alone, not confirmed findings. No source files in `tree/` have been opened yet.

### Review

Does not hold

##### Findings

###### Blocking — MCP cannot renew or release a lease group atomically

`tree/crates/troll/src/mcp.rs:116` and `tree/crates/troll/src/mcp.rs:131` define `troll_renew` and `troll_release` inputs with required `port` and `leased_at` fields and no group target; the handlers at lines 431–465 call only the single-lease builders. An MCP client can create a stack with `troll_lease(group: [...])`, but cannot renew or release that stack by its returned ID. This falls short of D14's cross-surface parity promise and D17's group mutation contract, reinforced by the approved console design's group renew/release ruling. If an agent tries to act on the stack by issuing separate per-port calls, a timeout or refusal between calls leaves members with different expiries or only some members released. Expose group-ID renew/release through MCP so the core can perform each operation as one locked update.

###### Minor — JSON guide describes only single-port `with` events

`tree/docs/guides/json-output.md:192`–`tree/docs/guides/json-output.md:202` describes `started.lease`, `finished.port`, and `release.lease` as the `with --json` shape, but grouped runs emit a flattened `group` ID and `components` array and omit the single-lease fields (`tree/crates/troll/src/commands/with.rs:589`–`tree/crates/troll/src/commands/with.rs:607`). An automation client following the guide for `troll with --group ... --json` will look for `started.lease` or `finished.port`, fail to capture the component ports/group ID, and be unable to associate the child result with its allocations. Document the grouped event fields and the grouped release-failure payload.

##### Review coverage

Compared the requested plan sections, ADRs, and approved console rulings with the CLI command tree, shared builders, MCP schemas and handlers, output/error mapping, init flow, agent guides, and the JSON guide. I found no other confirmed defects in the reviewed slice. No build or tests were run, as instructed.

## Command line, MCP and setup, deep (verbatim)

### Cold-read note

#### Cold read — Batch D, CLI, MCP, and setup

I read `brief.md` first for the pinned range, the review boundary, and the blocking criteria. I then read `change.diff` to trace the proposed command, mutation, and response paths. I recorded the following hypotheses before opening `tree/`. They are independent starting points for source verification.

- The edit adapters load snapshots and merge partial web changes before calling the core. The core must repeat port ambiguity and tag checks under the write lock. App edit additionally depends on the checked entry identifying the same project and component.
- Group renew, release and `with` cleanup need to be compared against single-port renew, release, lease edit and sweep. In particular, `with` captures each original port and start time for cleanup. I want to see whether an already absent member prevents it from cleaning up the remaining members, and whether direct single-port operations can produce that state.
- CLI and Model Context Protocol (MCP) appear to reuse the new builders. The HTTP adapters and core are outside the displayed hunks. I will verify which mutation and response paths are actually shared, and compare successful JSON and refusal shapes against the documented contract.
- In init the zone proposal and service claim are staged in one store update. Configuration publication follows the registry commit. I will check failure and retry behavior across that boundary, and whether reusing a configured service claim is consistent with the ruling that existing allocations survive a zone change.
- Schema-1 response wrappers appear designed to add tags without nesting the old entry fields. I will check release, drift, grouped lifecycle diagnostics, and app environment output before accepting that compatibility.
- Security review will trace how CLI- or MCP-supplied metadata reaches the console and which checks stand between a browser request and a registry mutation. I will classify any issue using the plan's attacker and the MVP threshold.

No source from the extraction informed this note. The plan, ADRs, design rulings, store implementation, and HTTP handlers are the next evidence.

### Review

Does not hold

**CONFIRMED by source inspection.** Batch D, command line, Model Context Protocol (MCP), and setup. Target `1ae6058`, version `0.0.52`, against `checkpoint/0.0.41`. MVP classification. Findings apply to the supplied extraction.

I read `brief.md` first to establish the scope and blocking criteria, then `change.diff` to identify the changed entry points and record [cold-read.md](cold-read.md). The first source reads in `tree/` were the project instructions and version, the plan, the console design with its approved rulings, and ADRs 0009–0014. They establish what setup, port allocation, registry edits, and the console must guarantee. I then followed the adapters to the registry store and compared them with the published command and JSON guides. The review used the supplied isolated lane and its permitted project material. Runtime behavior, benchmark timings, and provider model identity were unverified. No build or tests ran.

##### Blocking

###### B1. Init can report a configuration refusal after committing a claim and a red zone

An operator confirms first-time init. The initial configuration comparison succeeds, then init waits for the registry lock. During the wait, an editor saves a config with a different service port or registry home. Init acquires the registry lock and publishes the claim and the accepted `well-known` zone against its earlier configuration. The second configuration check then returns `ConfigChanged` (exit 3). The error omits the completed registry changes. A later `init --yes` sees the editor's file, takes the keep branch, and leaves those changes in place. The store makes the claim and zone atomic **with each other**. The refusal still leaves persistent policy and a service claim associated with settings that never went live. The existing config-race test changes the file before the first comparison. Add coverage for a change while the registry update is waiting, and make the outcome recoverable and visible if configuration publication cannot finish. [wizard/mod.rs:404](tree/crates/troll/src/wizard/mod.rs:404) · [wizard/mod.rs:419](tree/crates/troll/src/wizard/mod.rs:419) · [wizard/mod.rs:447](tree/crates/troll/src/wizard/mod.rs:447) · [wizard/tests.rs:1070](tree/crates/troll/src/wizard/tests.rs:1070)

###### B2. A zoned configured service port prevents the wizard from choosing a valid replacement

Start with an ordinary installation using 7201. Enable a zone that covers it while preparing to move the service. Enabling the zone intentionally preserves the existing claim. On the next interactive init, the check of the saved port returns `InZone` before the service-port prompt. The operator cannot enter an unzoned 7202 even when it is free. The suggestion loop already skips zoned candidates, and the final port check already refuses an explicitly chosen zoned port by name. The existing-config fixture asserts the early exit and does not reach the replacement choice. The failure is the blocked repair flow for a valid destination. [wizard/mod.rs:134](tree/crates/troll/src/wizard/mod.rs:134) · [wizard/ports.rs:205](tree/crates/troll/src/wizard/ports.rs:205) · [wizard/ports.rs:229](tree/crates/troll/src/wizard/ports.rs:229) · [wizard/tests.rs:1194](tree/crates/troll/src/wizard/tests.rs:1194) · [CHANGELOG.md:97](tree/CHANGELOG.md:97)

###### B3. A previously valid custom lease range can strand the registry during upgrade

Consider a supported pre-batch configuration with `lease_range = [15000, 15999]`, below the host's ephemeral range. The file predates `app_range`. On upgrade, the parser combines the saved lease range with the new default app range (10000–19999) and rejects the configuration before it opens the registry. A user cannot check or release existing leases through the CLI, load an MCP tool context, start the service, or open the interactive wizard's lease range prompt to repair the overlap. Running `init --yes` can still report the configuration as kept because its early path ignores the parse error in the ordinary case. D17 explicitly intends startup rejection for overlapping ranges. The missing behavior is dealing with an implicit new default during an upgrade from formerly valid settings, including a wizard path that can repair the conflict. [troll-core/src/config.rs:126](tree/crates/troll-core/src/config.rs:126) · [troll-core/src/lease.rs:24](tree/crates/troll-core/src/lease.rs:24) · [troll-core/src/lease.rs:105](tree/crates/troll-core/src/lease.rs:105) · [commands/mod.rs:35](tree/crates/troll/src/commands/mod.rs:35) · [wizard/mod.rs:107](tree/crates/troll/src/wizard/mod.rs:107) · [wizard/mod.rs:242](tree/crates/troll/src/wizard/mod.rs:242) · [plan:61](tree/docs/plans/2026-11-29-troll-plan.md:61)

###### B4. Console release confirmations can delete registry entries the operator never reviewed

A browser operator confirms releasing an app with two components. Another trusted session adds a third component between the browser's preflight read and the release taking the store lock. The request supplies the typed app name only. The shared builder calls a locked operation that checks current dependencies and removes all three components. The same gap applies to a forced component removal. The form shows dependent projects, but submits the app, component and force flag without the reviewed entry tag. A dependency added in that interval can be bypassed by a confirmation given for the previous list. The fresh preflight and lock both work as written. They do not compare the confirmed scope with the scope actually removed. Bind console release to the reviewed members or claim version inside the locked operation. This is a data correctness blocker for ordinary concurrent users of the CLI and console. [web/actions.js:182](tree/crates/troll/web/actions.js:182) · [web/actions.js:690](tree/crates/troll/web/actions.js:690) · [web/actions.js:796](tree/crates/troll/web/actions.js:796) · [serve/api.rs:730](tree/crates/troll/src/serve/api.rs:730) · [serve/api.rs:755](tree/crates/troll/src/serve/api.rs:755) · [troll-core/src/app.rs:307](tree/crates/troll-core/src/app.rs:307) · [troll-core/src/app.rs:324](tree/crates/troll-core/src/app.rs:324) · [console design:29](tree/docs/design/2026-12-04-console-design.md:29)

##### Hardening

- **Allocation can repeat the same expensive listener scan while holding the registry lock.** Stack and app allocation try to find a contiguous run before falling back. On Linux, each candidate rereads and parses the TCP tables. If the tables cannot establish silence for any candidate, an otherwise empty default app range causes up to 10,000 scans before returning the first probe error. Fragmentation can also drive many scans when allocation eventually succeeds. Other operations queue behind the same lock. The source confirms the scan count and lock scope. Wall-clock impact and whether a particular host hits the lock timeout are unverified. [troll-core/src/lease.rs:165](tree/crates/troll-core/src/lease.rs:165) · [troll-core/src/app.rs:153](tree/crates/troll-core/src/app.rs:153) · [troll-probe/src/linux.rs:155](tree/crates/troll-probe/src/linux.rs:155) · [troll-probe/src/linux.rs:338](tree/crates/troll-probe/src/linux.rs:338)
- **The mutation guard intentionally permits a missing Origin from token-authenticated local clients.** The plan's §3.5 wording calls for a served Origin on every mutation. A local client with the token can omit it, while requests with a foreign, null, or repeated Origin are refused. The hostile browser page in the threat sketch still needs the token, and the source shows no route for that page to read it through a foreign Host, framing, or cross-origin access. Keep the documented local-client exception aligned with the plan. The plan already records the separate hardening case of another local account that can read the loopback page. [serve/api.rs:131](tree/crates/troll/src/serve/api.rs:131) · [serve/api.rs:205](tree/crates/troll/src/serve/api.rs:205) · [serve/web.rs:48](tree/crates/troll/src/serve/web.rs:48) · [plan:35](tree/docs/plans/2026-11-29-troll-plan.md:35) · [plan:162](tree/docs/plans/2026-11-29-troll-plan.md:162)

##### Minor

- **MCP implements the named tool inventory, with a narrower action set than D14's general parity promise.** An MCP-only agent asked to change an existing zone's range can list the zone and discover its tag, but `troll_zone` has no edit action. The CLI can edit it and the console has a tagged patch. The MCP inventory in plan §3.5 names the five actions that shipped, so I treated this as a plan alignment issue. The group renew/release ruling likewise adds HTTP routes, and the agent skills correctly direct MCP callers to the CLI for those stack operations. [mcp.rs:233](tree/crates/troll/src/mcp.rs:233) · [commands/zone.rs:50](tree/crates/troll/src/commands/zone.rs:50) · [serve/api.rs:630](tree/crates/troll/src/serve/api.rs:630) · [plan:58](tree/docs/plans/2026-11-29-troll-plan.md:58) · [plan:164](tree/docs/plans/2026-11-29-troll-plan.md:164)
- **The CLI JSON reference omits new grouped and init response fields.** A consumer following the `with` section expects `started.lease`, `finished.port`, and `release.lease` on cleanup failure. With `--group`, the first two events identify the allocation with `group` and `components`, and a cleanup failure carries `release.leases`. The init example also omits the nullable `zone` field and its conflict result, and the exit-code table omits new refusal kinds such as `Stale` and `ZoneConflictsChanged`. Existing single-lease field paths are preserved. [json-output.md:15](tree/docs/guides/json-output.md:15) · [json-output.md:185](tree/docs/guides/json-output.md:185) · [json-output.md:789](tree/docs/guides/json-output.md:789) · [commands/with.rs:558](tree/crates/troll/src/commands/with.rs:558) · [wizard/mod.rs:488](tree/crates/troll/src/wizard/mod.rs:488) · [error.rs:250](tree/crates/troll/src/error.rs:250)
- **The console guide's stack workflow needs the service holder condition.** A shell agent using a documented `TROLL_HOLDER` override can allocate a group that appears in the console, but the browser's group actions use the service process's holder and return `NotHolder`. This is a deliberate core refusal that preserves the leases. The JSON API guide explains it. The console walkthrough should carry the same condition where it presents browser and shell actions side by side. [console.md:115](tree/docs/guides/console.md:115) · [json-output.md:599](tree/docs/guides/json-output.md:599) · [commands/registry.rs:169](tree/crates/troll/src/commands/registry.rs:169) · [commands/registry.rs:260](tree/crates/troll/src/commands/registry.rs:260)

##### Informational

- **Registry migration and ordinary failure boundaries hold at the store.** Reading schema 1 leaves it alone and rejects schema-2 fields tucked into a schema-1 file. The first successful update validates the changed registry under the lock, publishes schema 2, and saves the original bytes as the backup. If an app reserve hits a taken pin, or an edit hits a stale tag, the operation returns before publication. A post-publication directory sync failure is distinguished as `CommittedNotDurable`. This does not cover init's separate configuration file publication in B1. [troll-core/src/store.rs:94](tree/crates/troll-core/src/store.rs:94) · [troll-core/src/store.rs:119](tree/crates/troll-core/src/store.rs:119) · [troll-core/src/store.rs:251](tree/crates/troll-core/src/store.rs:251) · [troll-core/src/store.rs:369](tree/crates/troll-core/src/store.rs:369) · [troll-core/src/app.rs:214](tree/crates/troll-core/src/app.rs:214)
- **Edit and holder checks survive the trip through the adapters.** A claim whose bind, label, or web metadata changes after it was read is compared to the expected tag again under the locked port lookup. CLI and MCP report `Stale` with exit code 3, and HTTP uses 412. A different group holder reaches the same locked check on every member and is refused before any expiry or release is written. In-place lease editing uses the lease tag and preserves the start time and holder. Claim, permanent and lease edit, app writes and group allocation use shared builders where exposed. Zone edit and toggle use alternate entry points into the same locked core edit, with the HTTP variant requiring a tag. Schema-1 JSON keeps flat single-entry shapes and adds tags or derived links where documented. `env` emits validated `PORT_<COMPONENT>` assignments and reports unlabeled legacy claims on standard error. [commands/edit.rs:76](tree/crates/troll/src/commands/edit.rs:76) · [troll-core/src/edit.rs:30](tree/crates/troll-core/src/edit.rs:30) · [troll-core/src/edit.rs:81](tree/crates/troll-core/src/edit.rs:81) · [troll-core/src/lease.rs:370](tree/crates/troll-core/src/lease.rs:370) · [troll-core/src/lease.rs:409](tree/crates/troll-core/src/lease.rs:409) · [troll-core/src/zone.rs:181](tree/crates/troll-core/src/zone.rs:181) · [serve/api.rs:986](tree/crates/troll/src/serve/api.rs:986) · [commands/app.rs:240](tree/crates/troll/src/commands/app.rs:240)
- **Group cleanup tolerates a missing member.** If a port from a temporary stack is released before the child exits and later reused, cleanup matches the group's original port and lease-start pairs under the lock. It removes surviving originals and leaves the replacement alone. Child output remains on its inherited streams, troll's JSON events go to standard error, and a failed cleanup changes a zero child exit to 1. [commands/with.rs:164](tree/crates/troll/src/commands/with.rs:164) · [commands/with.rs:350](tree/crates/troll/src/commands/with.rs:350) · [troll-core/src/lease.rs:388](tree/crates/troll-core/src/lease.rs:388)
- **The 7201 suggestion and the well-known offer are wired through setup.** On a fresh installation a listening or claimed 7201 is skipped. The systemd unit invokes `serve` with no literal port and reads the value selected by init. An explicit `serve --port` wins. A low-port allocation makes the `well-known` prompt default to no, and an existing disabled zone with that name suppresses the offer. A conflict introduced after confirmation is compared under the store lock. [wizard/ports.rs:13](tree/crates/troll/src/wizard/ports.rs:13) · [wizard/ports.rs:181](tree/crates/troll/src/wizard/ports.rs:181) · [setup/mod.rs:210](tree/crates/troll/src/setup/mod.rs:210) · [serve/mod.rs:79](tree/crates/troll/src/serve/mod.rs:79) · [wizard/mod.rs:262](tree/crates/troll/src/wizard/mod.rs:262)
- **Web fields stay local across CLI and browser output.** A claim containing an eligible path beginning with `//` still links to its own fixed loopback host and port, because the validated path is appended to the complete origin. An IPv6 wildcard binds the link to `[::1]`, and a non-eligible bind omits it. The console renders registry strings as text, and the server applies the shared request and browser guards to the new routes. [troll-core/src/validate.rs:358](tree/crates/troll-core/src/validate.rs:358) · [output.rs:218](tree/crates/troll/src/output.rs:218) · [web/app.js:60](tree/crates/troll/web/app.js:60) · [web/app.js:556](tree/crates/troll/web/app.js:556) · [serve/api.rs:104](tree/crates/troll/src/serve/api.rs:104) · [serve/web.rs:16](tree/crates/troll/src/serve/web.rs:16)

## HTTP and page, mechanical (re-run) (verbatim)

### Cold-read note

#### Cold read — web mechanical review

Target: `1ae6058` (version 0.0.52), compared with `checkpoint/0.0.41`.

This note was written after reading only `brief.md` and the complete `change.diff`, before opening `tree/`. This is an independent review lane; I have not read other review records or coordinator notes. The review brief says the process is separate, but I cannot independently verify what files or context the runtime made reachable beyond the material provided here.

##### Scope understood

Review the HTTP API and embedded browser console against the approved plan, ADRs, and console design, in MVP mode. The principal attacker is a hostile web page open in the user's browser. Check mutation token and Origin guards, `If-Match` preconditions, the 64 KiB body limit, HTTP status/error mapping, request logs, safe display of agent-written strings and links, token handling, refresh and stale-write recovery, confirmations, and documentation accuracy. Do not modify `tree/`, build, or run tests.

##### Initial expectations from the diff

- Verify that Host, absolute-target authority, Origin, and token checks cover every write method and cannot be bypassed by repeated or malformed headers, alternate URL forms, or ordinary browser behavior.
- Verify that body buffering enforces the limit on both streamed and declared-size bodies, including routes that ignore bodies, without changing normal empty-body behavior.
- Trace `If-Match` parsing and conditional writes end to end, including tags for each editable record type and the documented 428/400/412 outcomes.
- Check that path/query decoding and generated endpoint URLs handle reserved names and encoded separators consistently.
- Inspect all dynamic DOM output and link construction for injection or unsafe navigation; then trace every write through token attachment and the dialog's refresh, confirmation, and uncertain-outcome recovery paths.
- Compare the HTTP reference and console guide with the implementation, including the default service port and documented request/response shapes.

The diff adds substantial API and UI surface, so these are review directions rather than conclusions. No defect has been confirmed from the diff alone.

### Review

Does not hold

##### Blocking

- **Mutable claim fields are mistaken for a deleted entry during stale recovery** — `tree/crates/troll/web/actions.js:586` (also `:591` and `:609`). `permanentIdentity` includes `bind` and `component`, both of which the console can edit. If another operator changes either while a claim edit is open, the first operator's PATCH gets a 412, but `reloadPort` rejects the still-existing claim because its identity no longer matches the old row. `reloadPatchTarget` then reports “The entry is gone” and leaves no review or retry action, so the draft cannot be resumed in that dialog. Claim release confirmations also misreport the row as gone after the same change. This breaks the approved recovery contract to show current values beside the draft and require review before resuming (`tree/docs/design/2026-12-04-console-design.md:40`).

##### Review notes

Reviewed the HTTP API, embedded console, HTTP reference, console guide, plan, ADRs 0009–0014, and approved console-design recommendations in this slice. No build or tests were run, as instructed. No confirmed additional findings.

## HTTP and page, deep (verbatim)

### Cold-read note

#### Cold read · Batch D web · `1ae6058` (`0.0.52`)

I read `brief.md` first for the pinned range, blind-review boundary, and blocking criteria, then `change.diff` for the changed HTTP, browser, and documentation surfaces. I wrote this before opening `tree/`. The items below are leads from the diff.

- **Start at the HTTP boundary.** Read `crates/troll/src/serve/api.rs` and `serve/web.rs` first after the governing plan, decisions, and console rulings. The diff adds the write methods to one guard, limits bodies before dispatch, and parses tags at the HTTP boundary. Trace where each request reaches the registry lock, which preconditions are checked against the loaded registry, and where failures become 400, 409, 412, 428, or 500. Check one-off service defaults and the session-token and log paths in the unchanged source.
- **Trace what a confirmation actually authorizes.** The browser refreshes before scoped actions and verifies a sweep with another preview. Several final requests still carry only a port, project, group ID, label, or `dry_run: false`. Determine whether a CLI, MCP, or automatic write between that read and the server's transaction can change the affected entries. Check which protections the rulings require, particularly for forced shared releases and whole-app release.
- **Follow a stale edit end to end.** The retry compares some fields that can themselves be edited when it decides whether a claim still exists. Check bind and component changes, multiple allocations on one port, and whether the merged draft can overwrite fields the operator left alone. Also check how zone state changes during a toggle confirmation interact with the accepted tag.
- **Follow list metadata into the DOM.** The app combines four reads, joins zone conflicts on tier, port, and project, and independently rebuilds links. Check distinct binds and expired members against the data model. Inspect which browser sinks receive agent-written values, where the token goes, and whether the URL builder and backend agree on accepted links. Check displayed lease details and compare the HTTP reference and console walkthrough against the actual response types and actions.
- **Follow the shared implementations and migration.** The diff delegates to reusable command builders, but leaves their implementations outside the web diff. Trace selected operations into the registry transaction and migrations in the extracted snapshot to determine whether HTTP gets the same validation and atomicity as the CLI and Model Context Protocol paths.

### Review

Does not hold

**Batch D web · `1ae6058` (`0.0.52`) · base `checkpoint/0.0.41` · MVP.** The two blockers are the gap between what the browser confirms and what the server changes, and stale-edit recovery that falsely reports a surviving claim as gone. Both are confirmed by source inspection. Runtime and browser behavior were not independently measured.

I read `brief.md` first to establish the review boundary and blocking criteria, then `change.diff` to identify the changed routes, browser actions, and documented contracts. I wrote `cold-read.md` before opening `tree/`. In the snapshot I started with `tree/AGENTS.md`, the plan, ADRs 0009–0014, and the approved console design, then `tree/crates/troll/src/serve/api.rs` and `serve/web.rs` to follow the request boundary into the browser and shared registry code. `tree/VERSION` confirms `0.0.52`. The commit and base identities are supplied by the brief.

##### Blocking

###### B1. Destructive requests can act on entries the operator never confirmed

The console refreshes and compares the scope before sending, but the request then crosses a separate HTTP and registry lock boundary. Release and removal carry only a name or port, plus the typed app name or the force flag where applicable. The core checks those parameters against the current registry and then changes the current entries. It never compares them with the entries the operator saw. The design requires the operator to review the full app membership and the current dependents of a shared service before confirming (`tree/docs/design/2026-12-04-console-design.md:29`, `:31`, `:50`).

- **App release.** The operator sees and confirms an app with two ports. An agent adds a third component after the console finishes its pre-submit read and before the release obtains the registry lock. The typed project name still matches and the core removes all three claims, including the new one. See `tree/crates/troll/web/actions.js:183`, `:796`, `tree/crates/troll/src/serve/api.rs:755`, and `tree/crates/troll-core/src/app.rs:324`, `:359`.
- **Single claim and component removal.** A shared service is shown with one dependent. A concurrent edit adds a second dependent in the same window. The submitted `force_shared=true` authorizes removal regardless of the updated dependent list. A release by port can also remove a replacement claim if the port was freed and re-claimed during that window. See `tree/crates/troll/web/actions.js:684`, `:700`, `tree/crates/troll/src/serve/api.rs:420`, `:730`, and `tree/crates/troll-core/src/ops.rs:136`, `:209`, `tree/crates/troll-core/src/app.rs:294`.
- **Zone removal and sweep have the same gap.** A zone's ranges can change after the operator confirms the displayed ranges, and deletion still uses the label alone. A silent lease can expire after the final sweep preview but before the locked sweep. If another lease was already reclaimable, the sweep can remove both while the confirmation named only the first. See `tree/crates/troll/web/actions.js:1032`, `:1084`, `:1108`, `tree/crates/troll/src/serve/api.rs:650`, `:777`, and `tree/crates/troll-core/src/zone.rs:213`, `tree/crates/troll-core/src/sweep.rs:43`.

Bind each console confirmation to the reviewed registry state. The mutation should check that state under the same lock as the write and return a refusal that triggers fresh review when it changed. Use the existing single-lease `leased_at` check as a model for binding an action to a specific record. For a forced release, the check also needs to cover the reviewed dependents.

###### B2. A normal claim edit can leave another operator's draft unable to recover

Open a claim edit and change its description. Another operator changes the bind or renames its component in place. The first save correctly receives `412 Stale`. The console reads the same port successfully, then treats the claim as gone because `permanentIdentity()` includes both the bind and component. `reloadPatchTarget()` leaves `candidate` at `null`, so the operator cannot compare the current values, resume, or use the current values in that dialog. The guide promises a comparison and explicit resume when the entry still exists. The reverse ambiguity also exists: a same-day release and re-claim by the same claimant can reuse every value in `permanentIdentity()`, so that comparison cannot reliably detect replacement. Use stable record identity where available and show the current occupant with the uncertainty when continuity cannot be established. See `tree/crates/troll/web/actions.js:282`, `:585`, `:603`, `:665`, `tree/crates/troll-core/src/edit.rs:51`, `:64`, and `tree/docs/guides/console.md:161`.

##### Hardening

- **An interrupted allocation can finish after the recovery read.** The browser's ten-second timeout aborts the fetch, while a started server worker can still commit. If the recovery reads finish while the original request is still awaiting its locked update, retrying a timed-out **Take lease** can allocate a second port. The read and uncertainty message are useful, but the service has no per-operation identity with which to resolve or deduplicate the retry. The ordering is possible from the source and its frequency is unverified. See `tree/crates/troll/web/app.js:114`, `tree/crates/troll/web/actions.js:246`, `:266`, `:837`, and `tree/crates/troll/src/serve/api.rs:789`.
- **The native-client Origin exception is in the HTTP reference and absent from the approved plan.** A token-bearing local request without `Origin` is admitted by design. A hostile browser page would still need the session token, and a foreign or opaque Origin is refused. Record the native-client exception in the plan so it describes the same boundary as the reference. See `tree/crates/troll/src/serve/api.rs:156`, `tree/docs/guides/json-output.md:492`, and `tree/docs/plans/2026-11-29-troll-plan.md:162`.
- **Cross-site read requests can cause local probe work where the browser permits them.** A hostile page that can reach loopback can issue a read that starts a registry load and Linux listener and owner scan. The responses grant no cross-origin read access. A browser-dependent availability impact remains unverified. See `tree/crates/troll/src/serve/api.rs:156`, `:297`, `:318`, and `tree/crates/troll-probe/src/linux.rs:316`.

##### Minor

- **The console offers actions it cannot send for existing `.` and `..` zones.** A valid schema-2 registry containing one of these zone labels still lists it with Edit, Enable or Disable, and Remove buttons. Every action fails in the browser's path builder before reaching the server. The CLI still handles those existing labels, as its compatibility test specifies. Explain the CLI fallback on those rows or give the console a route representation that round-trips the label. See `tree/crates/troll/web/app.js:94`, `:743`, and `tree/crates/troll/tests/commands.rs:2154`.
- **The changelog promises an edit for a whole stack.** A user following the 0.0.51 bullet can look for a stack-level editor that the approved design explicitly removed. The console guide and HTTP reference correctly document member edits and group renew and release. See `tree/CHANGELOG.md:26`, `tree/docs/design/2026-12-04-console-design.md:70`, and `tree/docs/guides/console.md:116`.
- **Multiple listeners on the same bind and port share a focus key.** On a host with two distinct listeners sharing a socket address through port reuse, the probe retains separate rows. Both unregistered rows get the same HTML ID and action focus key, so a refresh can move keyboard focus from the second listener's Claim port button to the first. See `tree/crates/troll-probe/src/linux.rs:316`, `tree/crates/troll/web/app.js:239`, `:367`, `:687`.

##### Informational

- **Cross-surface parity has explicit limits.** An agent using the Model Context Protocol can edit a claim or a stack member via the shared command builders. It cannot edit zone ranges, renew or release a group in one operation, or release just one unlabeled permanent claim in a multi-port project. Those limitations follow the narrower tool list in plan §3.5 and the current reference. Decision D14's broader statement that agents can do anything the page can should be reconciled with that list. The HTTP tier-specific claim release and the CLI's generic port release also have separate target selection, with a shared dependency guard. See `tree/crates/troll/src/mcp.rs:234`, `:431`, `:457`, `:548`, `tree/crates/troll-core/src/ops.rs:173`, `:209`, and `tree/docs/plans/2026-11-29-troll-plan.md:58`, `:164`.

##### Source trace and evidence limits

- **Registry writes and migration.** HTTP delegates to command builders. Claims check port ownership and zones inside `Store::update`. App and stack allocations collect all assignments before insertion. Stack renew and release check every holder within the transaction. Individual lease renew and release validate supplied start times there. Claim, lease, and zone PATCH compare tags before changing the locked state. App release checks the name and all external dependencies before removing anything. The store validates before publishing, reads schema 1 without rewriting it, rejects mixed versions, and backs up the original bytes before the schema-2 replacement. A final directory sync failure is reported as `CommittedNotDurable` and the console refreshes and reports that the change was saved. See `tree/crates/troll-core/src/ops.rs:28`, `:93`, `:231`, `tree/crates/troll-core/src/edit.rs:25`, `:73`, `tree/crates/troll-core/src/app.rs:145`, `:319`, `tree/crates/troll-core/src/lease.rs:283`, `:361`, `:388`, `:424`, `tree/crates/troll-core/src/zone.rs:181`, `tree/crates/troll-core/src/store.rs:94`, `:119`, `:251`, `:369`, and `tree/crates/troll/web/actions.js:208`.
- **HTTP and browser boundary.** The router applies the loopback Host allowlist, checks absolute target authorities, and requires a single token on POST, PATCH, and DELETE. It rejects a foreign, `null`, or repeated mutation Origin. The body cap is applied before handlers, including GET and DELETE routes that ignore bodies. The documented 428, 412, 413, 415, and 503 paths are visible in the router and its error mapping. The log records method, path, status and time, without query, headers or body. The page is served with `no-store`, framing denied, and a closed-by-default content policy that allows its own scripts, styles and connections. The console keeps the token in page memory, sends it to its own origin with redirects disabled, disables writes on 401, and renders registry strings through text nodes and form properties. Both link builders append the validated path to a complete loopback origin and the page sets `noopener noreferrer`. I found no source-supported path for the stated hostile web page to read registry contents, obtain the token, or make a registry write. See `tree/crates/troll/src/serve/mod.rs:69`, `tree/crates/troll/src/serve/api.rs:131`, `:205`, `:241`, `:824`, `:986`, `tree/crates/troll/src/serve/web.rs:12`, `:48`, `:77`, `tree/crates/troll/web/app.js:64`, `:114`, `:551`, and `tree/crates/troll/src/output.rs:218`.
- **Plan and documentation.** The reviewed API exposes the approved G3 group renew and release routes, shared-component force query and IPv6 links. The guide's startup example matches the 7201 suggestion. Init skips occupied or zoned ports, checks the service port and stages the optional well-known zone in the same locked update, and `serve` still gives an explicit flag precedence over the configured port. The console keeps drafts during polling, retains stale rows and offers Retry, and refreshes after successful changes even when polling is paused. The exceptions affecting the operator are listed above. See `tree/crates/troll/src/serve/api.rs:74`, `:730`, `tree/crates/troll/src/wizard/ports.rs:15`, `:205`, `:229`, `tree/crates/troll/src/wizard/mod.rs:302`, `:419`, `tree/crates/troll/src/serve/mod.rs:79`, and `tree/crates/troll/web/app.js:183`, `tree/crates/troll/web/actions.js:199`.

I inspected test source for selected HTTP guards and schema migration. No build, tests, live HTTP requests, or browser session were run. The verdict covers this extracted web slice and the supporting source paths described above.

