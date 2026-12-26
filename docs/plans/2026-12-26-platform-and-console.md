# Platform reliability and console qualification

Dev mode: mvp. Written, authorized and updated 2026-12-26. Running; target
0.6.0. Tasks run back to back. The 0.5.2 reliability checkpoint records
existing behavior and outstanding qualification; it is not a release or a
passing console milestone verdict.
The local operator owns reservations and history. A failed OS read must
never turn an occupied or excluded port into an available one. CLI, MCP
and HTTP share restore rules. Browser clients consume untrusted labels
and retain the existing origin, token and entry checks. Release only
reviewed source and synthetic examples. Preserve local services and data.

## Execution

1. Two fresh OpenAI sessions review the console milestone on bbd5a11.
   A separate reviewer checks the platform implementation against the
   cross-platform and UDP plans. Return findings to the coordinator.
2. The platform owner addresses incomplete reports and lease recovery
   in the probes, core and command adapters. Test failed reads, exclusions,
   and retained history. The browser owner migrates the detailed console
   fixtures and tests to the dashboard API alongside the workspace suite.
   These changes form one integrated reliability checkpoint.
3. The coordinator reconciles the backlog and plan index, documents the
   current mark and preserves anonymized field feedback. Integrate both
   changes and validate with just ci, Chromium and native CI. Review the
   pinned batch and resolve findings before release.
4. Audit dependencies, run final independent release reviews, publish
   0.6.0 to GitHub and crates.io and verify packages and installer pins.
   Do not upgrade a running installation as part of publication.

Use scoped sessions with message handbacks and one build owner. The
coordinator takes over work locally if a session is unavailable. Earlier
release pins remain in place until the replacement archives are verified.

## Post-0.1.1 console feature coverage

The [2026-12-11 milestone review](../reviews/2026-12-11-console-redesign-milestone.md)
found that features added after the 0.1.1 redesign merge lacked plan coverage.
The rows below reconcile that omission against current source; they do not
claim that an old browser suite or a published release accepted these features.
The [0.1.2 changelog](../../CHANGELOG.md#012--2026-12-06) and
[0.2.1 changelog](../../CHANGELOG.md#021--2026-12-06) record their introduction.
Later application-console behavior follows
[ADR 0021](../adr/0021-application-console.md), and UDP behavior follows the
[UDP plan](2026-12-06-udp-and-v04-plan.md).

| Feature | Current implementation and decision | Qualification owed by this plan |
|---|---|---|
| History and Restore | [Core history](../../crates/troll-core/src/history.rs), [store](../../crates/troll-core/src/store.rs), [HTTP routes](../../crates/troll/src/serve/api.rs), and the detailed console retain 30-day removal records. Restore rechecks registry conflicts and enabled zones under the lock. Lease restore also needs complete protocol-specific listener evidence; claims may restore over listeners. Recovery history precedes registry removal; the two files are not one atomic commit. | Platform owner verifies failed scans, exclusions and retained recovery entries. Browser owner covers loading, stale/error states, counts, restore success and refusal. Coordinator resolves and reviews the integrated result. |
| Info and copy actions | [Info dialog](../../crates/troll/web/actions.js) presents the snapshot's service identity, protocol/bind, process and container details, available directory filenames and registry fields. It offers Copy URL or Copy port, component assignments, and copies for available details. It does not read a service's secrets or contact its web interface to render details. | Browser owner covers registered claims, leases, UDP and unregistered listeners, missing details, long and directional labels, copy results and focus restoration. |
| Copy .env | [Detailed console helpers](../../crates/troll/web/app.js) derive `PORT_<COMPONENT>=<port>` lines from labeled components, sort by component and copy on demand. Info can copy one component assignment. This clipboard action does not write a filesystem `.env`; CLI `env --write` and `sync --write-env` are separate operations. | Browser owner verifies copied assignments, component naming, single-component Info and failure feedback. |
| Open all / Open web UIs | [Detailed console helpers](../../crates/troll/web/app.js) collect distinct eligible project URLs and open them only after a click. Configured links retain validated scheme and path. Passive guesses use loopback HTTP `/` and disclose **Likely**, including grouped actions, under [ADR 0023](../adr/0023-likely-web-links.md). | Existing [0.5.1 link checks](../reviews/2026-12-26-console-links-and-reflow.md) are focused evidence. Browser owner adds grouped URL counts, duplicate URLs, TCP/UDP eligibility, configured precedence and new-tab behavior to the migrated suite. |
| Service badges | [Service identification](../../crates/troll-probe/src/service.rs) supplies category/name metadata; [console rendering](../../crates/troll/web/app.js) maps it to icons and badges in rows and Info. A web category is passive evidence, not a verified HTTP response. | Browser owner covers absent and long metadata, narrow layouts and directional text. The coordinator separately resolves the container lookup findings in the milestone record. |
| State accents and lease urgency | [Entry rendering](../../crates/troll/web/app.js) and [styles](../../crates/troll/web/style.css) distinguish live, silent, warning, danger, unregistered and history states. The browser clock selects the two-hour expiry warning and the separate five-minute urgency. Core state determines overdue and reclaimable. Text and pills accompany color. | Browser owner verifies state precedence, two-hour and five-minute boundaries, Cards/List, themes and accessible non-color status. A browser clock never authorizes a sweep or reclaim. |
| Running version pill | [Embedded page](../../crates/troll/web/index.html) and [web handler](../../crates/troll/src/serve/web.rs) substitute the running binary version into the masthead; the application dashboard also links its version to About. | Browser owner verifies the served version in both views and the About destination. This identifies the running binary, not the newest published package. |
| Brand marks | [ADR 0024](../adr/0024-console-marks.md) records the shipped bridge in the detailed masthead and troll face in the application dashboard. Historical cube artboards remain design history. Marks are inline assets. | Coordinator reconciles current design cards with the decision; browser owner verifies palette, reduced-motion and forced-color behavior. Record evidence before a new milestone ruling. |
| Shared console snapshot | [Snapshot builder](../../crates/troll/src/commands/inspect.rs) and [HTTP route](../../crates/troll/src/serve/api.rs) return ports, drift, apps and zones from one registry load and listener scan. History is loaded separately. This route does not imply that every endpoint applies the console's display filters. | Browser owner migrates detailed fixtures to the dashboard route and retains checks for coherent snapshot rendering, filtering and failed reads. Coordinator resolves the review's endpoint-contract findings against source. |

The coordinator owns this documentation reconciliation in task 3, limited to
`PLAN.md` and this plan. The platform and browser owners retain their task 2
file boundaries and report through the coordinator. Task 3 integrates their
evidence, then task 4 performs independent release qualification. The failed
milestone remains the last recorded verdict until a fresh pinned review is
validated and recorded; 0.5.0 publication and 0.5.1 focused checks do not replace it.

## Platform review follow-up

The platform review extended the reliability checkpoint to cover three
ways an operator could act on misleading information.

- Preserve unrelated assignments, quoted multiline values, line endings
  and comments during environment-file updates. Refuse ambiguous syntax.
  Compare declared metadata to existing claims and validate dry runs.
- Match runtime publications to the listener address as well as port
  and protocol. Bound the caller's wait and allow only one outstanding
  query per runtime per process. Never signal a slow runtime.
- Validate the extracted executable before replacing an installation.
  Test a failed version probe and wrong version against a disposable
  working installation. Exercise first install and replacement in Windows CI.
