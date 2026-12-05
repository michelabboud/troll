# Task R1-B12 deep review — lease and stack release bound to the reviewed scope

**Target commit:** `44e1eba` (branch `lane/r1-b12-release-binding`) · **Base:** `60e4aaf` (0.0.85) · **Dev mode:** mvp · **Date:** 2026-12-05

| Seat | Reviewer | Effort | Reached through |
|---|---|---|---|
| Task deep (Strong tier) | Ari `gpt-6.2-sol` | xhigh | hexe, profile `ari-sol-deep` |

The review ran in its own process with a fresh context, on an extracted tree of
the target and the pinned diff. It wrote a cold-read note before opening the
tree. It did not build or run tests. The coordinator's host gate on the merge
(26 suites, 558 passed, 0 failed) is recorded in the 0.0.86 close-out.

**Verdict: holds.** Rulings: the hardening item and the three minor items are
fixed at 0.0.88. The plan's API inventory came as a planner patch at 0.0.87. The
command-line and MCP gap that the review confirms in its third informational
item is a BACKLOG row.

The reviewer's text follows unchanged.

---

Holds

**CONFIRMED by source inspection** for `60e4aaf..44e1eba`. All 56 new-side diff hunks match the extracted tree. The stale-purpose and stale-membership release paths both refuse before a registry write. Test execution, browser behavior at runtime, and the host gate remain unverified in this lane. The offline results in the brief are developer-lane evidence.

## Blocking

None.

## Hardening

- **Exercise the complete tag on a filtered listing.** `crates/troll/src/commands/inspect.rs:189` computes the full group tag before the listener-kind filter at line 208. The new listing assertions in `crates/troll/src/serve/api.rs:2487` and `crates/troll/tests/serve.rs:753` use unfiltered reads. If a filter retains only one of two members, a regression that hashes the visible rows would send that caller a tag that the server rejects even while the stack is unchanged. A fixture with one visible member could assert that its tag agrees with the unfiltered listing. The console currently fetches the unfiltered listing.

## Minor

- **The guide overstates when a tag changes and omits the single-lease disappearance case.** `docs/guides/json-output.md:827`–`:834` can describe the stack tag as computed from all member tags. Its categorical change guarantee is stronger than the finite digest in `crates/troll-core/src/edit.rs:245`–`:273` and `:302`. If a sweep has already removed a reviewed single lease, its old tag gives `404 NotFound` because lookup runs first, per `crates/troll-core/src/ops.rs:243`–`:267` and `crates/troll/src/serve/api.rs:1004`–`:1009`. A previously reviewed stack whose last member disappears gives `412 Stale` because the comparison uses the empty set before the holder check, per `crates/troll-core/src/lease.rs:406`–`:419`.
- **The plan's API inventory omits the two optional headers.** `docs/plans/2026-11-29-troll-plan.md:163` lists both deletion routes but lists optional `If-Match` only for the earlier claim, component, app and zone routes. A caller using the plan to discover the preconditions can miss both guards. The JSON and full LLM guides document them.
- **The lease guide retains a consequence statement beside the preconditions.** `docs/guides/json-output.md:824`–`:825` repeats what release leaves in place. A caller reading the tagged path needs the lookup, comparison, refusal and removal rules. `CLAUDE.md:16`–`:29` calls for those first-party behaviors and deletion of consequence lists. The new API field and status descriptions concern troll's own behavior and require no attribution to external software.

## Informational

1. **The lock covers the comparison and removal in both paths.** `crates/troll-core/src/store.rs:127`–`:145` locks before reading the registry, runs the closure, and returns on a closure error before validation or persistence. `crates/troll-core/src/ops.rs:243`–`:259` finds the sole lease, compares its entry tag, checks any supplied `leased_at` and holder, then removes it. `crates/troll-core/src/lease.rs:405`–`:428` hashes every current lease with the requested group ID, refuses a mismatch, then checks the holders and extracts the matching rows. Tagged group release passes no pair filter, so the rows hashed and removed come from the same membership under the same lock.

2. **Complete, order-independent member tags.** `crates/troll-core/src/edit.rs:124`–`:147` sorts the tags and feeds a length-prefixed `lease-group` domain, a member count, and each length-prefixed member string to the digest. This distinguishes the framed inputs from the app domain, preserves multiplicity, and prevents ambiguous concatenations. The lease tag includes the port, bind address, project, purpose, holder, holder process ID, both timestamps, component and group (`crates/troll-core/src/edit.rs:194`–`:220`). Adding or removing a member changes the count. Editing a member changes the input to its entry hash. Different member sets can nevertheless collide at the entry or group hash because each reduction uses 64-bit FNV-1a. The framing guarantees distinct input encodings for different member-tag multisets. The digest serves as a content-change detector within the existing authorization boundary. HTTP writes still require loopback, allowed Host and Origin, and the token (`crates/troll/src/serve/mod.rs:69` and `crates/troll/src/serve/api.rs:129`–`:175`).

3. **Untagged callers retain their release behavior and the original gaps.** The HTTP parser returns `None` on an absent header, and both handlers forward it (`crates/troll/src/serve/api.rs:516`–`:563` and `:868`–`:890`). The command-line interface and Model Context Protocol handlers likewise pass `None` for lease and group releases (`crates/troll/src/commands/registry.rs:271`–`:318`, `crates/troll/src/cli.rs:306`–`:312`, `crates/troll/src/mcp.rs:149`–`:176` and `:560`–`:582`). A CLI or MCP caller holding the original `leased_at` can still release a retasked lease. A caller releasing by group ID removes the current members permitted by the holder check, including an added member. The CLI's plain port release still uses its generic path, and its `--if-tag` selects a permanent claim. Group deletion retains its previous JSON shape because `group_tag: None` is omitted (`crates/troll/src/commands/registry.rs:282` and `crates/troll/src/output.rs:49`–`:54`).

4. **`troll with` retains identity-based cleanup.** `crates/troll/src/commands/with.rs:350`–`:391` passes `Some(&expected)` with the acquired `(port, leased_at)` pairs. The wrapper supplies no group tag and keeps the pair-filtered removal (`crates/troll-core/src/lease.rs:379`–`:385` and `:419`–`:428`). Cleanup can therefore remove a renewed original member and skip an unrelated addition. The separate single-child lease cleanup and the signal exception in `docs/adr/0004-one-signal-exception-for-troll-with.md:23`–`:35` are untouched by the diff.

5. **The console sends the reviewed tag and requires a fresh confirmation after 412.** `crates/troll/web/actions.js:25`–`:32` captures the displayed scope. Polling updates `scope` and blocks submission when it differs, and only explicit review advances `reviewedScope` (`:149`–`:162`, `:355`–`:379`). Both release callbacks use `reviewedScope`, including its timestamp for single-lease release (`:955`–`:1004`). `submitAction` checks for a tag before the write (`:189`–`:218`), and `crates/troll/web/app.js:116`–`:152` sends it as `If-Match`. If a change lands after preflight, `recoverFromRefusal` and `reloadConfirmation` perform a read and require another review and submit. On a failed read they offer a retry of the read (`crates/troll/web/actions.js:256`–`:295`).

6. **`StaleGroup` follows the common refusal mapping.** Its core message names the group (`crates/troll-core/src/error.rs:141`). The shared mapping returns JSON kind `Stale` and exit code 3, matching claim, app and zone tag refusals (`crates/troll/src/error.rs:240`–`:267`). HTTP maps the kind to 412 (`crates/troll/src/serve/api.rs:1001`–`:1022`). The MCP serializer uses the same kind and code mapping, and its current release inputs have no route to this variant (`crates/troll/src/mcp.rs:560`–`:582` and `:847`–`:874`).

7. **The console's stack source has the full tag on every member row.** `crates/troll/web/app.js:191`–`:202` and `:332`–`:340` build the stack map from the list response. The release dialog uses all rows in that map even when UI filters select a subset of the displayed panels. Creation and group renewal also return a top-level `group_tag` (`crates/troll/src/commands/registry.rs:113`–`:119` and `:179`–`:195`). The port detail response gives the individual `tag` and is used for reloading a lease edit, as shown in `crates/troll/web/actions.js:652`–`:658` and `:912`–`:927`. The JSON field descriptions match those wire shapes (`docs/guides/json-output.md:249`–`:269`, `:400`–`:408` and `:805`–`:812`). `CHANGELOG.md:3`–`:9` records the additions under Unreleased.

8. **The refusal tests exercise the old failure paths.** With the new comparisons bypassed and the rest of the change present, the stale lease request would succeed after the purpose-only edit because the timestamp still matches (`crates/troll-core/tests/lease_operations.rs:824`–`:878`, `crates/troll/tests/serve.rs:683`–`:727`). A stale stack request would release the added or surviving members, or return `GroupNotFound` once the group was empty (`crates/troll-core/tests/lease_groups.rs:218`–`:275`, `crates/troll/tests/serve.rs:731`–`:783`). These tests compare the lease state after refusal. The in-process HTTP test also edits a stack member, then checks byte equality of both the registry and its backup after each refused deletion (`crates/troll/src/serve/api.rs:1414`–`:1438` and `:2461`–`:2530`). The success controls cover reordered input, current tags, a quoted lease tag, and the separate timestamp check (`crates/troll-core/tests/lease_groups.rs:201`–`:215`, `crates/troll-core/tests/lease_operations.rs:862`–`:878`, `crates/troll/tests/serve.rs:722`–`:726` and `:777`–`:782`). The in-process HTTP checks exercise the route handlers. The live tests exercise the socket path, and browser verification remains a host check.
