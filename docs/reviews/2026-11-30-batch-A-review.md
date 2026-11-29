# Batch A review (tasks 1.1–2.4)

- **Target:** `5a95181` (`checkpoint/0.0.16`). **Base:** `c53e0a6` (`checkpoint/0.0.8`) for the command-line crate, `26289f3` for core and probe.
- **Why:** batch boundary before phase 3, whose HTTP service, web page and MCP server reuse the core operations and the JSON shapes reviewed here.
- **Reviewers:** four lanes on Ari through hexe, each a separate process with a fresh context, reading a snapshot of the target and the change only, with a cold-read note written before the earlier reviews and backlogs were opened.
  - core and probe, deep: Sol, deep-review profile (`gpt-6.2-sol`, xhigh). **Does not hold.**
  - core and probe, mechanical: Luna (`gpt-6-luna`, max). **Does not hold.**
  - command-line crate, deep: Sol, deep-review profile. **Does not hold.**
  - command-line crate, mechanical: Luna. **Holds.**
- Same-family limits: all four reviewers are one model family. Links of the form `tree/...` refer to each reviewer's snapshot of `5a95181`; the same paths exist in the repository at that commit.
- None of the findings relies on an attacker; the browser-facing entry point is still a stub at this commit. No new security-backlog entry.

## Coordinator rulings (2026-11-30, validated against source at `5a95181`)

Findings that several lanes reported are merged. "Core" is the core-and-probe deep review, "core-mech" its mechanical review, "CLI" the command-line deep review.

| Finding | Ruling | Reason and fix |
|---|---|---|
| Core B1, CLI B2 (lease half): two leases on distinct binds get the same port number | **Confirmed, fix now** | `lease` checks bind overlap, then asks whether the number is listening; `127.0.0.1` and `::1` both get the lowest port, and renew and release then refuse both as ambiguous. Task 1.4 requires every returned port to be unique, and the planned lease routes address a lease by port. Fix: new entries take a port number no entry in the registry already uses (ADR 0007). |
| Core B2, CLI B2 (claim half): two permanent claims on one number cannot be released | **Confirmed, fix now** | Same rule (ADR 0007): `claim` refuses a number the registry already holds, whatever the bind. Release keeps refusing ambiguity; a duplicate can then only come from a hand-edited file, which `doctor` reports. No new command-line flag. |
| Core B3: no lease-only delete for `DELETE /api/v1/leases/{port}` | **Confirmed, fix now** | Generic `release` searches both tiers. Add a lease-tier release that selects and removes inside one locked update, like `renew`. |
| Core B4, core-mech B1, CLI B4: an incomplete listener scan answers "not listening" | **Confirmed, fix now** | `is_listening` and `listeners` discard the skipped-row count. Fix: a skipped row whose state and port are readable still counts as positive evidence; when unreadable rows remain and no listener was found, the answer is uncertain (an error), never "free". `check` reports an incomplete scan instead of `free`; `list` shows such a lease as unknown, not silent; `doctor` marks drift counts as a warning. Allocation and sweep already treat an error as "not free" and "keep". Frequency on real procfs is unmeasured. |
| Core-mech B2, CLI B5, core informational: a probe outage is reported as range exhaustion | **Confirmed, fix now** | When no verified free port exists and at least one candidate was indeterminate, `lease` returns a probe failure (exit 1), not `RangeExhausted` (exit 3). |
| Core B5: a zombie thread-group leader, or a PID hidden by `hidepid`, reads as a dead holder | **Confirmed, fix now** | `stat` reports the leader task's state; a zombie leader with live threads is a live process. `NotFound` under a `/proc` mounted with `hidepid` is not proof of death. Fix: on `Z`, look for a live thread; on `NotFound` with `hidepid` in force, answer unknown. Unknown keeps the lease. |
| Core B6: the first `sweep --dry-run` creates the registry home and lock | **Split.** Creating a missing registry home on a read: **confirmed, fix now**. Creating `registry.lock` in an existing home: **accepted** | A read-only command (`check`, `list`, `sweep --dry-run`) on a fresh machine must not create the registry home; there is nothing to read. The lock file is ADR 0001's synchronisation and carries no registry data; the dry-run promise is that the registry and backup are unchanged. The JSON guide says so. |
| Core B7: D6 is skipped when the ephemeral range cannot be read | **Confirmed, fix now** | On Linux a read or parse failure is not "unsupported platform". `lease` and `with` refuse with a clear error when the range is unreadable on Linux; other commands run, and `doctor` reports it. |
| Core B8: address words decoded little-endian on every host | **Confirmed, fix now** | procfs prints each 32-bit word in host order; decode with the host's byte order and test both orders. One line; Linux on big-endian hardware is a supported target of the Linux release. |
| CLI B1: ordinary JSON errors omit `schema` | **Confirmed, fix now** | Every JSON object carries `"schema": 1`, errors included; the shared test helper asserts it. |
| CLI B3: a relative `XDG_CONFIG_HOME`, or a dangling `config.toml` link, forks the registry | **Confirmed, fix now** | Ignore a relative `XDG_CONFIG_HOME` as the XDG specification requires; a `config.toml` entry that exists but cannot be read (including a dangling link) is an error, not "use defaults". |
| CLI B6: an invalid request field is reported as a corrupt registry | **Confirmed, fix now** | Validate request fields at the operation boundary with the shared rules and report them as a usage error (exit 2), distinct from `InvalidRegistry`. |
| CLI B7: `doctor` exits 0 after the lock deadline | **Confirmed, fix now, on the plan's wording** | The plan's exit table gives 4 for a lock held past the timeout. `doctor` still prints its report, then exits 4. An immediately busy lock in the self-test stays a warning. |
| Informational: `doctor` calls a dangling registry-home link "created on first write" | **Fix now** | Report it as failed. |
| Minor: README implies owner identity on release; README presents working commands as planned | **Fix now** | Docs. |
| Minor: drift guide calls the expiry bucket "active leases" | **Fix now** | It is a time window; say so. |
| Minor: plan says colour is off only when `NO_COLOR` is unset | **Plan revision to the planner** | The code follows the published `NO_COLOR` convention (an empty value counts as unset); the plan's wording changes, not the code. |
| Informational: test gaps (two-hour boundary, owner re-check after the scan, doctor backup read-back, lock fixture timing, sweep kept arrays) | **Fix now** | Add the tests. |
| Informational: the sweep test cannot prove the decisive probe runs inside the lock | **Backlog** | Needs a lock-observing seam; the code does evaluate inside the locked update today. |
| Informational: a saved lease can outlive delivery of its number when the caller's output fails | **Backlog** | The lease expires; with `troll with` the holder PID allows early reclaim. |

Batch A is **not ruled** until the fix round lands and a focused re-review at deep depth returns and is validated. Phase 3 does not start on the core operations or JSON shapes before then.

---

## core-deep review (as returned)

### Cold-read note

### Cold read — Batch A core and probe

Target `5a95181` (`checkpoint/0.0.16`), base `c53e0a6`. Scope is `troll-core` outside the store implementation and `troll-probe`. This note records the source read before opening the named prior reviews or backlogs. No build, tests, or live reproduction.

#### First findings

- **Blocking — Allocation can return the same port to two callers.** [lease.rs](tree/crates/troll-core/src/lease.rs:110), [lease_operations.rs](tree/crates/troll-core/tests/lease_operations.rs:571). A still-silent IPv4 loopback lease does not conflict with a request for IPv6 loopback. Two workers asking for those binds can both get the first configured port while correctly holding the lock in turn. Both port-only renew and release then refuse ambiguity. The operation tests require this outcome. The 32-thread and four-process tests exercise the default bind only, so they cannot catch it. This is an allocation and mutation identity issue even if the address comparison itself follows ADR 0005.
- **Blocking — Port-only release can orphan valid permanent claims.** [ops.rs](tree/crates/troll-core/src/ops.rs:28), [ops.rs](tree/crates/troll-core/src/ops.rs:78), [lease_operations.rs](tree/crates/troll-core/tests/lease_operations.rs:558). Two permanent requests at `127.0.0.1` and `127.0.0.2` on the same port both succeed. Generic release has no bind selector and refuses both even with `force_shared`. Those entries never expire, so the operation that registered them offers no way to release either through the core mutation API.
- **Blocking — Generic release cannot enforce the planned lease-only delete.** [ops.rs](tree/crates/troll-core/src/ops.rs:77), [ops.rs](tree/crates/troll-core/src/ops.rs:92), [plan §3.5](tree/docs/plans/2026-11-29-troll-plan.md:139). Suppose a legitimate client views a lease and then requests its release. Another writer releases it and puts a permanent app claim on that port. Generic release removes the new permanent claim even with a supplied holder and `force_shared = false`. A separate check before calling release does not close the gap. This is a core interface finding for the next batch, with no claim of an HTTP path at this commit.
- **Blocking — An incomplete listener scan can authorize allocation or deletion.** [linux.rs](tree/crates/troll-probe/src/linux.rs:89), [linux.rs](tree/crates/troll-probe/src/linux.rs:161), [linux test](tree/crates/troll-probe/tests/linux.rs:64), [lease.rs](tree/crates/troll-core/src/lease.rs:214). The port-23 fixture identifies a `LISTEN` row but has a malformed inode. The display scan counts the skipped row, while the safety check discards that count and the test requires `Ok(false)` on port 23. An expired lease on such a port is reclaimed on both checks or an otherwise unclaimed port can be allocated. A display report can remain partial while the mutation probe preserves uncertainty or uses the readable state and local port. This conclusion is about inputs the parser explicitly handles, independent of whether ordinary procfs produces this particular malformed inode.
- **Blocking under the literal dry-run requirement — A first dry run creates a file.** [sweep.rs](tree/crates/troll-core/src/sweep.rs:43), [lease_sweep.rs](tree/crates/troll-core/tests/lease_sweep.rs:267), [ADR 0001](tree/docs/adr/0001-file-under-lock-is-the-source-of-truth.md:18). With an existing empty registry home and no lock file, `sweep(..., true)` creates `registry.lock`. The test requires it and the registry and backup are untouched. The general first-read lock rule is explicit in the ADR, so the final disposition needs to reconcile that with the brief's literal wording.
- **Blocking candidate — Linux startup can bypass the reserved-range check when the sysctl is unavailable.** [linux.rs](tree/crates/troll-probe/src/linux.rs:17), [config.rs](tree/crates/troll-core/src/config.rs:104), [lease.rs](tree/crates/troll-core/src/lease.rs:72). Failure to read or parse the Linux ephemeral range becomes `None`, which disables the overlap check. If the startup caller passes that through, a sandbox that exposes TCP tables but masks the sysctl accepts a lease range inside the real automatic range. A later port-zero bind can then take a booked but not yet listening port. Caller behavior remains to be checked after this note.
- **Blocking candidate — A dead thread-group leader can be mistaken for a dead holder.** [linux.rs](tree/crates/troll-probe/src/linux.rs:169), [lease.rs](tree/crates/troll-core/src/lease.rs:207). If a Linux process's main thread exits and a worker continues preparing to bind, the implementation's sole liveness sample is the leader's `stat`. A `Z` result and silence send the still-working holder's unexpired lease to the early sweep path. Confirm Linux thread-group semantics before final classification.
- **Informational candidate — Linux address decoding assumes a little-endian CPU.** [linux.rs](tree/crates/troll-probe/src/linux.rs:215), [linux.rs](tree/crates/troll-probe/src/linux.rs:233), [linux test](tree/crates/troll-probe/tests/linux.rs:18). Each procfs word is decoded with `to_le_bytes`. If the kernel prints words in native order on big-endian Linux, an IPv4 loopback row becomes `1.0.0.127`, and equivalent IPv6 words are reversed as well. Drift then reports a silent registered listener and an unclaimed address. The fixture uses little-endian input. Kernel behavior and supported target scope remain to be verified.
- **Informational — Two tests leave named boundaries unguarded.** [drift.rs](tree/crates/troll-core/src/drift.rs:120) uses 119 and 121 minutes, so changing the inclusive two-hour boundary to exclusive still passes. [linux.rs](tree/crates/troll-probe/src/linux.rs:335) unit-tests `same_process`, but deleting the after-scan comparison from `read_owner` leaves that test and the stable owner fixtures passing. A deterministic change of field 22 during owner capture would test the actual discard path.

#### Source observations

- With the same bind and a shared store lock, allocation checks the current registry in ascending order, and only an affirmative `Ok(false)` from the port probe qualifies. Renew caps the requested duration from the current clock, checks a supplied holder, and leaves the original lease timestamp alone. Release refuses a shared service with a nonempty `used_by` without force.
- With reliable probes, unexpired leases are active unless a dead holder and silence justify early reclaim, required probe failures produce unknown, and expired listeners are overdue. The sweep filters only `Reclaimable` and recomputes against the latest registry in the update closure. For an existing lock file the preview preserves registry and backup bytes. The second-probe test demonstrates recomputation, and would not by itself catch moving that recomputation outside the lock.
- The three drift results use the shared bind relation and a strict-future, inclusive two-hour interval. Mapped addresses, both wildcard cases and nonoverlapping addresses use the same conflict primitive as validation. The config parser denies unknown fields and validates positive durations, the default versus the max, and inclusive overlap with a supplied OS range. The one-hour sweep interval and service-port fields are absent from this core config. The service and wizard tasks are still ahead.
- The Linux owner scan reads start time before file-descriptor discovery and rechecks after metadata capture. Missing or changed start times drop the owner, while unreadable descriptor directories leave the socket visible. Display classification checks project paths, then executable or the documented process-name fallback, then user ID. No visible owner yields system and a visible but unclassified owner falls back to unknown. Git top-level implementation is excluded by the brief. The unsupported probe methods return errors directly, though `lease` itself converts a range of probe errors into `RangeExhausted`. The changed core runtime has no operating-system-specific calls or procfs dependency.

### Review

Does not hold

### Batch A deep review — core and probe

**CONFIRMED by source inspection.** Target `5a95181` (`checkpoint/0.0.16`), base `c53e0a6`, MVP. The blocking findings concern valid allocations the mutation API cannot address, the next batch's lease-only operation, and paths that can treat a live listener or holder as absent. Resolve those contracts before the HTTP, web, and Model Context Protocol surfaces depend on them.

The findings marked **Cold read** originate in [cold-read.md](cold-read.md), written before opening the two prior reviews and the two backlogs. Follow-up evidence is labeled where it changes a finding. This review used the supplied directory extract and verified that all 26 changed files match the Git blob postimages in `change.diff`. The extract lacks Git metadata, so the commit and tag labels come from the lane envelope. The envelope records dispatch as `gpt-6.2-sol`. Provider identity and reasoning effort are unverified. The coordinator reports `just ci` green at the target, including formatting, Clippy with `-D warnings`, and 181 tests. Raw gate output was unavailable in the supplied materials. No builds, tests, or live reproductions ran in this lane.

#### Blocking findings

##### B1 — Allocation can hand out the same numeric port twice

**Blocking · Cold read.** The locked allocator rejects overlapping addresses, then asks whether anyone is listening on the numeric port. Two cooperating `troll lease` invocations asking for `127.0.0.1` and `::1` can both receive the lowest port if neither child has started listening. Both entries are valid and their returned numbers are identical. `renew` and `release` then refuse both as ambiguous. A silent permanent claim on a distinct bind can also share the newly allocated number and make generic release ambiguous. The lock serializes the decisions correctly. The allocation predicate permits the duplication. [Allocation](tree/crates/troll-core/src/lease.rs#L101) · [renew selection](tree/crates/troll-core/src/lease.rs#L148) · [release selection](tree/crates/troll-core/src/ops.rs#L78) · [CLI forwards the bind](tree/crates/troll/src/commands/registry.rs#L53)

The core tests explicitly require a second lease to reuse the number on a distinct bind and require both mutations to refuse the resulting ambiguity. The 32-thread and four-process tests all request `bind: None`, so they cannot catch this. Task 1.4 calls for unique returned numbers and the planned lease URLs address leases by port. Make new number-addressed leases reserve unique numeric ports under the lock and account for existing valid data. Keep address overlap for registry validation and drift. [Current assertions](tree/crates/troll-core/tests/lease_operations.rs#L278) · [ambiguous leases](tree/crates/troll-core/tests/lease_operations.rs#L571) · [concurrency input](tree/crates/troll-core/tests/lease_concurrency.rs#L37) · [task 1.4](tree/docs/plans/2026-11-29-troll-plan.md#L166)

##### B2 — A valid permanent claim can become impossible to release

**Blocking · Cold read.** A user can claim `8123` on `127.0.0.1` and on `127.0.0.2`. Both CLI operations succeed. Release has no bind selector and refuses ambiguity before applying `force_shared`. Neither claim expires or can be reclaimed by sweep, so the supported commands give the user no way to retire either claim. The CLI integration test demonstrates the dead end. Keep automatic refusal for an ambiguous port and expose a way to select the exact entry under the lock, with the same dependent-service safeguard. [Claim and release](tree/crates/troll-core/src/ops.rs#L23) · [release selection and shared guard](tree/crates/troll-core/src/ops.rs#L69) · [CLI test](tree/crates/troll/tests/commands.rs#L355)

##### B3 — The planned lease-only delete has no atomic core operation

**Blocking · Cold read.** The planned browser action and `DELETE /api/v1/leases/{port}` are lease-only. Generic `release` searches both tiers and ignores `holder` on the permanent branch. An otherwise valid request to remove a lease at a port occupied only by a permanent app claim would delete the claim if this primitive were wired in with `force_shared = false`. Checking the tier with a separate store read leaves a race if a CLI writer replaces the lease with a claim before the delete. Add a lease-only selection and removal in the same locked transaction, mirroring renew's tier scoping. This is a dependency finding. `serve` and `mcp` are stubs at the reviewed commit. [Core release](tree/crates/troll-core/src/ops.rs#L77) · [lease-only renew](tree/crates/troll-core/src/lease.rs#L148) · [planned route](tree/docs/plans/2026-11-29-troll-plan.md#L139) · [current command dispatch](tree/crates/troll/src/commands/mod.rs#L58)

##### B4 — An incomplete Linux listener scan can authorize allocation or sweep

**Blocking · Cold read.** `scan_tables` returns a skipped-row count. `is_listening` discards it and can return `Ok(false)` even when a skipped row contains a readable local port and `LISTEN` state. The existing port-23 fixture gives that row a malformed inode and explicitly expects `false`. In that scenario an otherwise free lease candidate is allocated and an expired lease is removed on a second, identically incomplete scan. The same loss of uncertainty reaches `check` through `listeners()`, which drops the diagnostics before `check` returns `free`. A display scan can still show parsed rows, but the safety probe needs to preserve positive evidence from readable state and port and return uncertainty when unreadable data prevents a negative answer. This is a confirmed input-path failure. Its frequency on native procfs is unmeasured. [Table scan](tree/crates/troll-probe/src/linux.rs#L79) · [port check](tree/crates/troll-probe/src/linux.rs#L161) · [fixture row and assertion](tree/crates/troll-probe/tests/linux.rs#L56) · [sweep state](tree/crates/troll-core/src/lease.rs#L214) · [CLI free verdict](tree/crates/troll/src/commands/inspect.rs#L37)

##### B5 — The Linux probe confuses a dead or hidden task with a dead holder

**Blocking · Cold read, confirmed in follow-up.** `is_alive` treats the state of the task at `/proc/<pid>/stat` as the state of the whole process. A multithreaded holder can have a zombie group leader while a worker continues running. If the leader calls `pthread_exit` during startup and the worker is still preparing to listen, sweep reclaims its unexpired reservation. Linux emits the task's own state in `stat` and retains a zombie leader while threads remain. Use process-level evidence before treating the leader's `Z` as a dead holder. The current zombie fixture exercises only the state character. [Liveness check](tree/crates/troll-probe/src/linux.rs#L169) · [early reclaim](tree/crates/troll-core/src/lease.rs#L202) · [zombie fixture](tree/crates/troll-probe/tests/linux.rs#L295) · [Linux stat producer](https://github.com/torvalds/linux/blob/v6.12/fs/proc/array.c#L442-L497) · [Linux thread-group exit](https://github.com/torvalds/linux/blob/v6.12/kernel/exit.c#L689-L721)

**Follow-up.** The same check treats every `NotFound` as dead. Linux with `hidepid=2` deliberately returns `ENOENT` for a live process the caller cannot inspect. For example, an operator can lease a port for a root-managed helper whose PID is known but whose `stat` file is hidden. Running sweep before the helper binds removes the reservation early. The CLI accepts a PID without a visibility prerequisite. Preserve `Unknown` when the probe cannot distinguish absence from filtered visibility. [NotFound branch](tree/crates/troll-probe/src/linux.rs#L170) · [CLI passes the requested PID](tree/crates/troll/src/commands/registry.rs#L53) · [Linux procfs permissions](https://github.com/torvalds/linux/blob/v6.12/fs/proc/base.c#L720-L744)

##### B6 — The first dry sweep changes the filesystem

**Blocking against the brief's no-write requirement · Cold read, expanded in follow-up.** On a fresh configuration, `troll sweep --dry-run` creates the configured registry directory and then `registry.lock` before reporting an empty preview. With the directory already present, the core still creates the lock on the first load. Registry and backup bytes are preserved. First-read lock creation is intentional under ADR 0001, and the core test explicitly requires that side effect even for a dry run. The sweep path needs a noncreating read policy that preserves synchronization, or an explicit ruling that narrows what the dry-run promise covers. [Sweep preview](tree/crates/troll-core/src/sweep.rs#L35) · [fresh-home assertion](tree/crates/troll-core/tests/lease_sweep.rs#L267) · [eager CLI setup](tree/crates/troll/src/commands/mod.rs#L20) · [sweep dispatch](tree/crates/troll/src/commands/mod.rs#L90) · [ADR 0001](tree/docs/adr/0001-file-under-lock-is-the-source-of-truth.md#L18)

##### B7 — Linux startup skips D6 if the ephemeral range cannot be read

**Blocking · Cold read, caller confirmed in follow-up.** The Linux sysctl reader maps read and parse failures to `None`, and CLI startup passes that straight to config validation, disabling the check. On a host where the process can read the TCP tables but its mount policy hides the range file, a configured lease range overlapping the live kernel range passes startup. A port-zero bind can then take a reserved number before the lease holder starts to listen. The JSON guide documents the fallback, and the existing startup test covers a known overlap only. Distinguish unsupported platform from a Linux read failure and require a verified disjoint range before leasing on Linux. [Linux range probe](tree/crates/troll-probe/src/linux.rs#L15) · [startup handoff](tree/crates/troll/src/commands/mod.rs#L20) · [config validation](tree/crates/troll-core/src/config.rs#L101) · [decision D6](tree/docs/plans/2026-11-29-troll-plan.md#L51) · [documented fallback](tree/docs/guides/json-output.md#L265) · [startup test](tree/crates/troll/tests/commands.rs#L588)

##### B8 — Linux address decoding reverses words on big-endian hosts

**Blocking for the unqualified Linux target · Cold read, confirmed in follow-up.** The kernel prints the IPv4 address and each IPv6 32-bit word as a raw numeric value, with separate host-order conversion for the ports. `parse_word` always reconstructs the bytes in little-endian order. On a big-endian Linux host a listener bound to `127.0.0.1` is printed as `7F000001` and decoded by troll as `1.0.0.127`. Drift reports the registered loopback claim silent and the decoded address unclaimed. Port-only checks are unaffected. Decode each word in the producing host's byte order and make the fixture expectations cover both orders. The reported green gate cannot establish correct big-endian decoding. [Decoder](tree/crates/troll-probe/src/linux.rs#L215) · [fixed-order fixtures](tree/crates/troll-probe/tests/linux.rs#L56) · [Linux IPv4 producer](https://github.com/torvalds/linux/blob/v6.12/net/ipv4/tcp_ipv4.c#L2704-L2752) · [Linux IPv6 producer](https://github.com/torvalds/linux/blob/v6.12/net/ipv6/tcp_ipv6.c#L2065-L2087)

#### Minor and informational findings

- **Minor · Follow-up — The README implies permanent claims enforce owner identity.** A local caller claiming under one `TROLL_HOLDER` can release an unshared service under a different holder value. Permanent release checks sharing and explicit force. It never compares `claimed_by`. The plan's required guard is the one for services with dependents. [README](tree/README.md#L49) · [permanent release](tree/crates/troll-core/src/ops.rs#L92) · [CLI release](tree/crates/troll/src/commands/registry.rs#L105)
- **Minor · Follow-up — The drift guide describes a state filter the core does not perform.** A lease due in an hour with a dead holder and a silent port is `reclaimable` in the lease list and still appears in `leases_expiring`. The task specifies a time window and the code implements it directly. The guide calls the included leases active. [Guide](tree/docs/guides/json-output.md#L160) · [drift expiry filter](tree/crates/troll-core/src/drift.rs#L75) · [lease states](tree/crates/troll-core/src/lease.rs#L202)
- **Informational · Cold read — A failed Linux probe can look like a genuinely full range.** With access denied to `net/tcp`, every available registry candidate is skipped and `lease` returns `RangeExhausted`. The operator receives a port-capacity refusal despite the probe failure. The current CLI explicitly surfaces the unsupported-platform error before calling the core on non-Linux, so that case is guarded. [Allocation refusal](tree/crates/troll-core/src/lease.rs#L112) · [table read error](tree/crates/troll-probe/src/linux.rs#L81) · [platform dispatch](tree/crates/troll/src/platform.rs#L44)
- **Informational · Cold read — The drift test misses the exact two-hour boundary.** Its 119- and 121-minute cases pass if `<=` becomes `<`. A lease exactly two hours out would silently disappear from the report. An exact-expiry fixture would also protect the strict lower bound. [Window filter and fixtures](tree/crates/troll-core/src/drift.rs#L75) · [boundary test](tree/crates/troll-core/src/drift.rs#L120)
- **Informational · Cold read — The owner identity test can pass with the second check disconnected.** Deleting the after-scan comparison in `read_owner` leaves the `same_process` unit assertions, stable-process fixtures, and missing-initial-start-time cases passing. A PID that changes during the scan could then be accepted. Exercise a changed or missing second sample through the owner-capture path. [Owner verification](tree/crates/troll-probe/src/linux.rs#L261) · [comparison test](tree/crates/troll-probe/src/linux.rs#L335) · [initial-read fixtures](tree/crates/troll-probe/tests/linux.rs#L270)
- **Informational · Cold read — The sweep test demonstrates a second probe but cannot place it inside the lock.** Moving that probe before `Store::update` still gives the fixture its two expected calls and updated result. A real concurrent renewal could then land between the recheck and the deletion. The current code evaluates inside the locked update. A test that observes the lock during the decisive probe or interleaves a renewal would distinguish the two implementations. [Locked evaluation](tree/crates/troll-core/src/sweep.rs#L43) · [second-probe test](tree/crates/troll-core/tests/lease_sweep.rs#L284)

#### Checks that hold in the reviewed source

| Area | Source result and test sensitivity |
|---|---|
| Allocation and renew | With equal binds and reliable observations, the locked operation picks the lowest eligible port. The fixture catches skipping a lower eligible port or treating an explicit probe error as free. The renew test catches dropping the holder check, using the old expiry as the base, dropping the cap, or changing `leased_at`. [Operations test](tree/crates/troll-core/tests/lease_operations.rs#L210) · [renew test](tree/crates/troll-core/tests/lease_operations.rs#L395) |
| Release and sweep | A service with dependents requires force, and force does not bypass a supplied lease holder check. With reliable observations, the state machine keeps overdue and unknown leases, reclaims expired silent leases and allows early reclaim only after a dead holder and silence. Tests assert retained entries and byte preservation for the preview and a no-op. The mutation re-evaluates current state under the lock. [Release tests](tree/crates/troll-core/tests/lease_operations.rs#L464) · [states and bytes](tree/crates/troll-core/tests/lease_sweep.rs#L178) · [store lock scope](tree/crates/troll-core/src/store.rs#L102) |
| Drift and bind rules | All three comparisons are present. Drift and registry validation share canonical address overlap, including mapped IPv4 and the dual-family `::` wildcard. Tests compare both directions and verify representative overlaps and disjoint pairs. [Drift calculation](tree/crates/troll-core/src/drift.rs#L42) · [shared comparison](tree/crates/troll-core/src/validate.rs#L360) · [overlap tests](tree/crates/troll-core/tests/registry.rs#L537) |
| Configuration | Named defaults are 24 hours, seven days, and 20000–24999. Duration and range validation reject nonpositive values, a default above the max, port zero, and reversed ranges. Known ephemeral ranges are checked inclusively, with both bounds in diagnostics. Unknown fields are refused and the CLI tests a misspelled key. Sweep interval and service port configuration belong to the pending service and setup work. [Policy](tree/crates/troll-core/src/lease.rs#L13) · [strict config decode](tree/crates/troll-core/src/config.rs#L66) · [unknown field test](tree/crates/troll/tests/commands.rs#L543) |
| Probe and platform boundary | TCP rows are selected by `LISTEN` state. On little-endian Linux the fixtures distinguish IPv4, native IPv6, and mapped IPv4. Owner discovery deduplicates descriptors and compares field 22 before and after capture. The classifier uses the documented lowest-PID owner, then considers project paths before executable or its documented process-name fallback and then owner UID. Other platforms have explicit probe errors in source. The changed core production modules use injected checks and a clock, with Linux code confined to the probe or binary platform layer. Non-Linux runtime behavior remains unverified in this lane. [Linux scan](tree/crates/troll-probe/src/linux.rs#L79) · [owner scan](tree/crates/troll-probe/src/linux.rs#L103) · [classifier](tree/crates/troll-probe/src/classify.rs#L56) · [unsupported probe](tree/crates/troll-probe/src/unsupported.rs#L15) · [core traits](tree/crates/troll-core/src/probe.rs#L23) |

The blockers follow from reachable source paths, fixture behavior, or contracts the next batch will depend on. There is no hostile-browser entry point at this commit because the HTTP service is a stub. The verdict covers new core and probe findings.

## core-mech review (as returned)

### Cold-read note

### Cold read — batch A core and probe

Target: `5a95181`, base `26289f3`. Scope: `crates/troll-core` and `crates/troll-probe`.

#### Findings

##### Blocking — incomplete `/proc` scans can allocate an occupied port

`tree/crates/troll-probe/src/linux.rs:164` returns the `found` flag after `scan_tables` has skipped malformed rows and reported only a count. If a skipped row represents a listener on the candidate port, `is_listening` returns `Ok(false)`; `troll-core::lease` then accepts that port and records it as available. For example, a malformed `/proc/net/tcp` row for a live listener in the lease range is counted as skipped and the same port can be leased, violating the allocation check that the port is not listening.

##### Informational — listener probe errors are reported as range exhaustion

`tree/crates/troll-core/src/lease.rs:117` discards `ListenerCheck` errors with `matches!(..., Ok(false))`. If `/proc/net/tcp` is unreadable for every candidate, leasing returns `Refused::RangeExhausted` and the “no free port” diagnostic instead of preserving the probe failure. This is fail-closed for allocation, but gives later command, HTTP, and MCP callers the wrong refusal result for an unavailable probe.

No build or tests were run, as instructed.

### Review

Does not hold

### Batch A mechanical review — core and probe

- **Target:** `5a95181` (`checkpoint/0.0.16`); **base:** `26289f3`.
- **Scope:** `crates/troll-core` and `crates/troll-probe`.
- **Mode:** MVP. The findings below are correctness and error-contract issues; no hostile-web-page attack path is claimed.
- **Evidence:** reviewed the requested plan sections, architecture and ADRs, scoped diff, then all changed files in full. No build or tests were run, as instructed. The coordinator reports `just ci` green on the host; I did not independently verify that run.
- `cold-read.md` preserves the two findings first identified before opening the excluded reviews and backlogs. Both remain after checking those references; B2 is classified as blocking here because downstream callers reuse the core's typed refusal result.

#### Blocking

##### B1. An incomplete `/proc` scan can lease a port that is already listening

**Location:** `tree/crates/troll-probe/src/linux.rs:96,164`; the consumer is `tree/crates/troll-core/src/lease.rs:117`.

`scan_tables` increments `skipped_rows` when a row fails parsing, but `LinuxProbe::is_listening` discards that count and returns `Ok(found)` as though the scan were complete. If a skipped row represents a listener on the candidate port, the result is `Ok(false)` and core records that occupied port as a lease.

**Failure scenario:** a malformed or truncated `/proc/net/tcp` row describes a live listener on the first otherwise eligible lease port. The parser skips the row, `is_listening` reports the port free, and `lease()` publishes it. The caller then starts a service that fails to bind or collides with the existing listener. This breaks the core allocation invariant reused by the CLI, HTTP service and MCP server.

##### B2. A failed listener probe is returned as a range-exhaustion refusal

**Location:** `tree/crates/troll-core/src/lease.rs:117-121`.

`matches!(listeners.is_listening(port), Ok(false))` discards every probe error. If the Linux tables cannot be read for all candidate ports, `lease()` returns `Refused::RangeExhausted` with “no free port” instead of reporting that listener state could not be checked. Allocation fails closed, but the typed result classifies an unavailable probe as a normal user refusal; downstream CLI, HTTP and MCP error handling will build on that incorrect distinction.

**Failure scenario:** `/proc/net/tcp` is unreadable, so every `is_listening` call returns `ProbeError`. The user receives the exit-3 range-exhausted result even though the configured range may be empty of listeners; API clients likewise receive a refusal instead of an operational probe failure.

#### Other checks

- Task 1.4 acceptance is represented in the source: shared-service release protection, expiry/overdue/dead-holder sweep behavior, lowest-eligible-port selection, range exhaustion, and 32-thread plus four-process uniqueness coverage.
- Task 1.5 has Linux IPv4/IPv6 fixture parsing, malformed-row accounting, owner lookup fixtures, and a real socket/PID check. The task 2.4 drift core reports listening-unclaimed, claimed-silent and expiring leases with a named two-hour window.
- I found no production `unwrap`, `expect` or explicit panic path in the reviewed core/probe implementation. Panics in the reviewed tests are test assertions and fixture setup.
- The documented task 2.2 concern about the 200-iteration live probe test's runtime is already in `tree/BACKLOG.md` and is not repeated here.
- Findings on Git top-level detection and the store are covered by the excluded reviews or backlog and are not repeated here.


## cli-deep review (as returned)

### Cold-read note

### Batch A command-line cold read

Target `5a95181` (`checkpoint/0.0.16`), based on `c53e0a6`. These are the first-pass source observations from the plan, architecture decisions, scoped diff and affected command-line files. The prior reviews, backlogs and user guides were unopened. This was a static review.

1. **Blocking — ordinary error replies omit the schema.** `tree/crates/troll/src/error.rs:107` and `:182` emit an object with only `error`, while regular command results have `schema: 1` (`tree/crates/troll/src/output.rs:13`). A script that checks the version before dispatching a valid `check 0 --json` usage response cannot decode it. The same mismatch affects refusal, configuration and lock errors. The failure assertion at `tree/crates/troll/tests/commands.rs:99` accepts either shape without checking the schema.
2. **Blocking — a legal pair of permanent binds lacks a release operation.** `tree/crates/troll/src/cli.rs:113` accepts a bind for a claim, while the release arguments at `:60` provide only port and the shared-service override. The integration case at `tree/crates/troll/tests/commands.rs:355` registers port 8123 separately at 127.0.0.1 and 127.0.0.2, then expects `Ambiguous`. The same user who created the two valid claims has no address-qualified way to remove either through the command surface.
3. **Blocking — a relative configuration environment value can select different registries on consecutive invocations.** `tree/crates/troll/src/platform.rs:31` accepts every nonempty `XDG_CONFIG_HOME`, and `tree/crates/troll/src/commands/mod.rs:28` uses it to open or create state. With `XDG_CONFIG_HOME=config`, a claim from one project directory and a check from another can operate on different registries. The test at `tree/crates/troll/tests/commands.rs:628` covers an empty value only.
4. **Blocking candidate — role filtering changes meaning with `--drift`.** `tree/crates/troll/src/commands/inspect.rs:117`–`:147` limits a regular role-filtered list to matching permanents. `tree/crates/troll/src/commands/list.rs:33`–`:51` applies the role only to silent permanent rows. With a silent app, a silent lease, an expiring lease and an unregistered listener, `list --role service --drift` still reports the lease and listener rows. The dashboard could use different populations for its table and drift badge. The current drift integration test at `tree/crates/troll/tests/commands.rs:890` exercises only the unfiltered path. Guide confirmation is pending.
5. **Blocking candidate — a registry read that times out in doctor exits 0.** `tree/crates/troll/src/commands/doctor.rs:99`–`:115` turns `StoreError::Locked` into a warning, then derives exit status from rows marked failed at `:169`. A long-held lock produces unknown drift counts and a successful process exit, while other commands return 4 for the same timeout. The integration test at `tree/crates/troll/tests/commands.rs:797` explicitly expects warning and success. The plan lists lock timeout as 4 globally. Guide confirmation is pending.
6. **Blocking candidate — doctor can report a dangling registry home as healthy.** `tree/crates/troll/src/commands/doctor.rs:81` groups all missing metadata results with a genuinely absent home. A configured symlink whose directory target is missing yields a green registry row and default drift counts. The ordinary path passes that directory to `create_dir_all` at `tree/crates/troll/src/commands/mod.rs:30`. The doctor test at `tree/crates/troll/tests/commands.rs:831` covers an absent ordinary directory only.
7. **Blocking candidate — list and check lose the probe completeness signal.** `tree/crates/troll/src/commands/inspect.rs:19`–`:34` uses `listeners()` and cannot carry `skipped_rows`. `check` derives `free` from the absence of a returned listener at `:45`–`:51`; list uses the same observations as authoritative even for negative lease states at `:201`–`:206`. Doctor handles `skipped_rows` explicitly at `tree/crates/troll/src/commands/doctor.rs:147`–`:155`. If `listeners()` silently drops malformed rows, an incomplete probe can yield a confident free verdict or a reclaimable lease display. The probe call's implementation still needs checking.
8. **Blocking candidate — a lease can be saved before its only script-facing identifier is delivered.** `tree/crates/troll/src/commands/registry.rs:63`–`:77` commits a lease, then prints only the port in plain mode. If stdout fails after a successful commit, `tree/crates/troll/src/output.rs:135`–`:145` and `tree/crates/troll/src/error.rs:63` report an output failure without the allocated port or committed outcome. A wrapper that retries after its output destination is full can reserve a second port while the first stays leased.
9. **Minor candidate — empty `NO_COLOR` has different meanings in the plan and implementation.** The plan says auto colour requires `NO_COLOR` to be unset at `tree/docs/plans/2026-11-29-troll-plan.md:65`. The code and terminal test permit colour for an empty value at `tree/crates/troll/src/platform.rs:22`–`:28` and `tree/crates/troll/tests/help.rs:79`–`:83`. A runner exporting an empty value on a terminal gets escape bytes. The implementation documents its convention.
10. **Informational — several tests cover only one side of the rule they name.** The sweep test at `tree/crates/troll/tests/commands.rs:449` seeds only a reclaimable lease, so a CLI that mistakenly discards both kept arrays would still pass that case. The lock-timeout test at `:495` checks exit 4 and preservation without measuring a timeout. The kind assertion at `tree/crates/troll/src/commands/inspect.rs:337` changes from `ours` at the join to `system` at projection. The live test at `tree/crates/troll/tests/commands.rs:732` does not assert that an excluded app's listener is absent from the unregistered section.

The source uses a single exhaustive mapping for the ordinary error types. Release passes no holder for the trusted local user and forwards `--force-shared`. The ordinary successful lease prints exactly one port on its own line. Doctor explicitly loads the registry, tries the lock on independent handles and exercises hard links with distinct temporary names. Its code issues no writes to the registry or backup paths. No browser entry point is implemented in this batch.

### Review

Does not hold

### Batch A deep review of the command-line crate

**CONFIRMED by source inspection.** Candidate `5a95181` (`checkpoint/0.0.16`), base `c53e0a6` (`checkpoint/0.0.8`), development mode MVP. The exported version is `0.0.16`, and all 19 candidate blob hashes match the supplied crate diff. The coordinator reported a green `just ci` on this candidate, including formatting, Clippy with warnings denied, and 181 tests. This lane performed a static review. The raw gate receipt was unavailable, and runtime scenarios below are source traces.

#### Blocking findings

##### B1 · Ordinary JSON errors omit the version field

For an ordinary command, the top-level JSON object on error contains only `error`. For example, `check 0 --json` exits 2 and emits a usage error that a schema-first consumer rejects. Lock timeouts, refusals, and commands waiting for later tasks take the same path. This contradicts the batch requirement and the 0.0.13 changelog. The JSON guide examples instead describe the omission as current behavior, so copying them into the Model Context Protocol (MCP) or HTTP server would propagate the inconsistency. Put `schema: 1` on the ordinary error object and assert it in the shared integration helper. **Cold read 1.** [Error object](tree/crates/troll/src/error.rs#L106), [ordinary reporter](tree/crates/troll/src/error.rs#L175), [test helper](tree/crates/troll/tests/commands.rs#L99), [changelog](tree/CHANGELOG.md#L38), [JSON example](tree/docs/guides/json-output.md#L204)

##### B2 · Port-only mutation cannot address allocations the CLI allows

Permanent claims at 127.0.0.1 and 127.0.0.2 can have the same port. The release test demonstrates that a trusted user can create both records and then has no CLI selector to remove either. The same problem reaches leases. Before either process starts, two lease calls with distinct binds can both get the same silent port because allocation tests for bind overlap. Both plain replies give the same number, and renew and release refuse the ambiguous number. This defeats task 1.4's unique-port requirement and would carry through to the planned HTTP routes that accept only a port. The core fixture demonstrates both successful duplicate allocations. Preserve the ambiguity refusal and shared-service check. Give leases a unique port on allocation and provide a bind selector for records that legitimately share a number, including existing records. **Cold read 2, extended by core trace.** [CLI arguments](tree/crates/troll/src/cli.rs#L53), [permanent-claim fixture](tree/crates/troll/tests/commands.rs#L355), [allocation](tree/crates/troll-core/src/lease.rs#L110), [port-only lookup](tree/crates/troll-core/src/ops.rs#L69), [lease fixture](tree/crates/troll-core/tests/lease_operations.rs#L571), [plan contract](tree/docs/plans/2026-11-29-troll-plan.md#L166)

##### B3 · Config resolution can silently fork the registry

`config_home()` treats a relative `XDG_CONFIG_HOME` as a valid base. With `XDG_CONFIG_HOME=config`, a claim from project A is written under project A and a check from project B uses project B's registry. The XDG specification requires an absolute path and says to ignore relative values. An independent route to the same result starts with an absolute config home. If `config.toml` is a symlink to a temporarily unavailable dotfiles checkout, reading it returns `NotFound`, the CLI uses defaults, and a write can create a second registry while the intended `registry_home` still contains the original claims. Doctor also uses that fallback. Make XDG resolution independent of the working directory and distinguish a missing config entry from an unreadable existing entry. **Relative path from cold read 3, dangling config from follow-up.** [Config home](tree/crates/troll/src/platform.rs#L31), [ordinary config load](tree/crates/troll/src/commands/mod.rs#L20), [doctor config load](tree/crates/troll/src/commands/doctor.rs#L43), [empty-value test](tree/crates/troll/tests/commands.rs#L627), [XDG Base Directory Specification](https://specifications.freedesktop.org/basedir/latest/#basics)

##### B4 · An incomplete listener scan can produce a free verdict or allow reclamation

The Linux scan counts parse failures, but both `listeners()` and the port-wide `is_listening()` discard that count. The existing probe fixture includes a row with TCP state LISTEN that the parser skips because its inode is invalid. With a missing row for the only listener on a port, `check` can emit `free` for an unregistered port, and `list` can show a live lease as `silent` and `reclaimable`. The CLI's allocation and sweep also use the port check, so the same negative result can allow allocation over that socket or removal of an expired lease whose port is listening. Doctor surfaces a probe warning but still labels drift counts `ok`. A positive observation can establish that a port is occupied. A negative result from a partial scan needs an unknown or failed verdict and must not authorize allocation or reclamation. The behavior is statically confirmed for a rejected LISTEN row. Its occurrence on the coordinator's host is unverified. **Cold read 7, extended by probe and sweep trace.** [Existing rejected-row fixture](tree/crates/troll-probe/tests/linux.rs#L58), [probe adapters](tree/crates/troll-probe/src/linux.rs#L155), [check verdict](tree/crates/troll/src/commands/inspect.rs#L45), [list lease state](tree/crates/troll/src/commands/inspect.rs#L201), [sweep decisions](tree/crates/troll-core/src/sweep.rs#L69), [doctor](tree/crates/troll/src/commands/doctor.rs#L147), [preservation rule](tree/docs/plans/2026-11-29-troll-plan.md#L52)

##### B5 · Lease reports a probe outage as range exhaustion

On Linux with `/proc/net/tcp` unreadable to the caller, `is_listening` returns an error on every eligible port. Allocation discards each error, then returns `RangeExhausted` with exit 3 even for an empty registry and unused range. The same read failure surfaces as `Probe` with exit 1 on `check`. An MCP client could treat the lease result as capacity pressure and ask the caller to pick a new range, while neither range can be verified. Keep skipping indeterminate candidates while looking for a verified free port. If an indeterminate candidate prevents a conclusive exhaustion result, return a probe failure. **Follow-up.** [CLI lease call](tree/crates/troll/src/commands/registry.rs#L53), [range search](tree/crates/troll-core/src/lease.rs#L112), [probe read](tree/crates/troll-probe/src/linux.rs#L79), [exit mapping](tree/crates/troll/src/error.rs#L149)

##### B6 · Bad request fields and corrupt on-disk state share one failure kind

With a healthy registry and an unused port, `claim 8123 --project Demo --service web --json` reaches the store and fails validation on the staged entry. That validation uses the same `StoreError::Invalid` as a corrupt entry read from disk, so the CLI emits `InvalidRegistry` and exit 1. The user supplied an invalid command argument. An API or MCP client cannot use the stable error kind to distinguish a field correction from a registry recovery incident. Validate request fields through the shared rules at the operation boundary and keep them distinct from registry-read failures. Map invalid CLI arguments to usage. **Follow-up.** [Claim arguments](tree/crates/troll/src/cli.rs#L113), [claim append](tree/crates/troll-core/src/ops.rs#L47), [project validation](tree/crates/troll-core/src/validate.rs#L226), [staged validation](tree/crates/troll-core/src/store.rs#L105), [persisted validation](tree/crates/troll-core/src/store.rs#L171), [exit mapping](tree/crates/troll/src/error.rs#L125)

##### B7 · Doctor exits 0 after the actual registry lock deadline

Holding the lock through the store's read deadline gives `doctor --json` a registry warning, `counts: null`, and exit 0 when its other checks succeed. A script waiting for the documented exit 4 to retry a lock timeout treats the diagnostic as completed. The test and doctor-specific guide deliberately specify exit 0. The approved command plan and general exit table say 4 for this timeout. Keep an immediately busy lock in the capability self-test as a warning and resolve the deadline behavior against the plan before consumers copy it. **Cold read 5.** [Doctor timeout](tree/crates/troll/src/commands/doctor.rs#L99), [doctor result](tree/crates/troll/src/commands/doctor.rs#L169), [held-lock test](tree/crates/troll/tests/commands.rs#L797), [doctor guide exception](tree/docs/guides/json-output.md#L179), [plan exit rules](tree/docs/plans/2026-11-29-troll-plan.md#L137)

#### Other findings

- **Informational · Doctor mislabels a dangling registry-home link.** When `registry_home` itself is a symlink whose target directory is missing, doctor sees `NotFound` and marks the registry readable with the message that the first write will create it. The ordinary command cannot create a directory at the existing symlink and returns `RegistryHomeIo`. This can happen after the user removes the referenced directory. The missing-home test exercises a genuinely absent path. **Cold read 6.** [Doctor home check](tree/crates/troll/src/commands/doctor.rs#L78), [ordinary directory setup](tree/crates/troll/src/commands/mod.rs#L28), [missing-home test](tree/crates/troll/tests/commands.rs#L829), [Rust directory creation](https://doc.rust-lang.org/stable/src/std/fs.rs.html#3760)
- **Informational · A saved lease can outlive delivery of its port number.** If the caller's redirected output runs out of space after the locked write succeeds, `lease` reports a generic output error with no allocation identifier. Retrying can consume a second reservation. In the default case there is no holder process ID for early reclamation of the first. This differs from the previously reviewed post-publication durability failure. Here the write succeeds and the response fails. **Cold read 8.** [Lease command](tree/crates/troll/src/commands/registry.rs#L53), [output and flush](tree/crates/troll/src/output.rs#L130), [output error](tree/crates/troll/src/error.rs#L62)
- **Minor · The drift guide gives the expiry bucket a stronger meaning than it has.** It says the bucket contains active leases. A silent lease expiring in one hour with a dead holder PID is reclaimable and still appears in that bucket, which tests the timestamp only. A caller using the expiry list as a list of active leases gets an extra row. **Follow-up.** [Expiry predicate](tree/crates/troll-core/src/drift.rs#L75), [lease state](tree/crates/troll-core/src/lease.rs#L195), [JSON guide](tree/docs/guides/json-output.md#L160)
- **Minor · The plan's empty `NO_COLOR` behavior differs from the implementation and manual.** Auto colour on a terminal remains enabled when the variable is set to the empty string. A runner following the plan's unset-only rule would expect plain help. The manual, changelog, code and terminal test agree with the public `NO_COLOR` convention. **Cold read 9.** [Plan help convention](tree/docs/plans/2026-11-29-troll-plan.md#L63), [colour selection](tree/crates/troll/src/platform.rs#L22), [full manual](tree/docs/llm-guide-full.md#L5), [NO_COLOR convention](https://no-color.org/)
- **Minor · The README still presents working commands as pending.** Someone reading the feature status at the reviewed version could conclude that `claim`, `lease`, `check` and the embedded guides are unavailable. Root help and the agent guides correctly identify the commands scheduled for later tasks. **Follow-up.** [README status](tree/README.md#L7), [command examples](tree/README.md#L55), [house help](tree/crates/troll/src/help.rs#L18)

#### What the tests establish

- **Informational · The ordinary lock fixture confirms exit 4 and no registry creation.** It holds the lock until the process returns and has no timing assertion. A change that maps immediate contention to 4 would still pass the fixture. **Cold read 10.** [Lock fixture](tree/crates/troll/tests/commands.rs#L494)
- **Informational · The CLI sweep fixture confirms that previews leave a reclaimable lease for the real sweep.** Its kept arrays are always empty, so discarding both arrays in the renderer would pass. A future fixture with a retained lease would exercise that part of the wire shape. **Cold read 10.** [Sweep fixture](tree/crates/troll/tests/commands.rs#L447)
- **Informational · The live drift fixture checks that all three expected rows appear and compares two full machine scans.** A wrong two-hour boundary still passes for the one-hour lease in the fixture. An unrelated listener starting or stopping between scans can also make the equality fail with correct code. The list join unit test does protect the join-before-filter rule. It probes for a socket under the kind that would reveal an erroneous unregistered row. **Follow-up.** [Drift fixture](tree/crates/troll/tests/commands.rs#L888), [join test](tree/crates/troll/src/commands/inspect.rs#L336)
- **Informational · Doctor tests exercise file names and status, with limited coverage of file contents.** The test detects accidentally creating a registry home or leaving hard-link scratch files behind on success. In its backup-only failure scenario, a regression that removes or rewrites the backup after recording the failed check would pass because the backup is never read back by the fixture. The implementation uses store load, which can create `registry.lock`, then tries that lock on independent handles and creates, links and removes only its scratch files. **Follow-up.** [Doctor fixture](tree/crates/troll/tests/commands.rs#L829), [lock and scratch behavior](tree/crates/troll/src/commands/doctor.rs#L184), [store load](tree/crates/troll-core/src/store.rs#L85)

The ordinary typed mapping exhaustively handles refusals, store failures, and usage errors. The lease success fixture pins a single port and newline. Shared-service release and the trusted local user's holder-independent release are covered by integration tests. The list join tracks registration across the full registry before applying filters, and the documented drift filters retain lease rows. The known reviews and backlog were consulted after the cold read. The browser-facing entry point is still pending, and none of the findings relies on an attacker.

## cli-mech review (as returned)

### Cold-read note

### Cold read — Batch A CLI mechanical review

#### Scope and review baseline

Read before opening `change.diff` or any implementation file, as required. This is a pre-source record; no implementation finding is asserted yet.

The plan's CLI acceptance baseline for tasks 2.1–2.4 is:

- Provide the documented command tree, global `--json`, and specified exit codes.
- Match the help layout, color rules, and compile-time embedded short/full guides.
- For `with`, lease and export both port variables, run and wait for the child, forward only eligible received stop signals under the documented exception, release on all exits, and return the child's exit code.
- For `doctor` and `list --drift`, report the specified live drift, including leases expiring within two hours.

The architecture says doctor must not create a missing registry home and that human and versioned JSON output are supported. The signal ADRs specify that terminal-delivered SIGINT/SIGHUP should not be forwarded a second time; SIGTERM is forwarded while the child runs. These are documentation/code consistency checks for the source pass.

#### Independent findings

None at this stage. The implementation and diff have not been opened; findings will be recorded in `review.md` after the source pass.

### Review

Holds

### Mechanical review

**Target:** the supplied `5a95181` / `checkpoint/0.0.16` snapshot, using `change.diff` and `tree/` as provided. **Area:** `crates/troll`.

No independent mechanical findings. The command tree and documented stubs, help and embedded-guide behavior, JSON output and errors, doctor checks, drift categories and filters, and inspected test assertions are consistent with the requested plan rows and the JSON guide. The `with` and signal files were checked only for error handling and documentation consistency; their behavior remains under the separate deep review.

**Verification limits:** I did not build or run tests, as instructed. The coordinator reports `just ci` green; I did not independently verify that result. I also did not verify the snapshot's commit identity against Git metadata.
