# Security backlog

Every security finding gets one entry and leaves only by a fix commit or by
Michel's recorded word. Open entries that are realistic at a mode this
project has reached are kept out of this tracked file once the repository is
public (`docs/security/backlog.local.md`, git-ignored).

| ID | Date | Found by | Attack story | Severity | Likelihood | Due | Status |
|---|---|---|---|---|---|---|---|
| S-001 | 2026-11-29 | plan threat sketch | Another local user on the same machine loads the web page from 127.0.0.1, reads the embedded token, and releases or takes leases. Missing step at mvp: the machine has one user. | low | low | hardening | open, see January 2 scope and mitigations in 189865f |
| S-002 | 2026-11-29 | plan threat sketch | An attacker who already runs code as the user edits the registry file or reads the token file. Missing step: they already have everything troll protects. | low | low | hardening | open, see January 2 scope and mitigations in 189865f |
| S-003 | 2026-11-29 | task 1.3 deep review, `62f96d2` | A registry the user set to 0600 comes back at the umask default after an update, so another local user could read project names and ports. Missing step at mvp: the machine has one user (S-001). | low | low | hardening | fixed in Troll CLI 189865f |
| S-004 | 2026-11-29 | task 1.3 deep review, `62f96d2` | The store checks that a path is a regular file, then opens it (check-then-use), so someone swapping files in the user's home between the two could redirect a read. Missing step: they already write in the user's home (S-002). | low | low | hardening | open, see January 2 scope and mitigations in 189865f |
| S-005 | 2026-11-29 | task 1.3 deep review, `62f96d2` | Deleting `registry.lock` while it is held lets a second writer lock a new inode and write concurrently. Missing step: it needs the user's own shell (S-002). | low | low | hardening | open, see January 2 scope and mitigations in 189865f |
| S-006 | 2026-11-29 | task 1.3 focused re-review, `8e1fb6c` | Another local account with search access to a shared registry directory opens a staging file while it still has default permissions, and reads registry bytes as they are written. Missing step at mvp: the machine has one user (S-001); a fix needs a platform seam for creation mode. | low | low | hardening | fixed in Troll CLI 189865f |
| S-007 | 2026-11-29 | task 1.3 final re-review, `a0e7776` | A process that writes the registry home without taking `registry.lock` (a careless recovery script, or someone already writing as the user) replaces the registry or backup while an update computes, and the update overwrites it. Missing step: cooperating writers serialize on the lock; it needs a writer outside the lock protocol (S-002). The recovery contract is documented in ADR 0001. | low | low | hardening | open, see January 2 scope and mitigations in 189865f |
| S-008 | 2026-11-30 | task 2.3 deep review B9, `f77902f` | On glibc older than 2.24, Rust's spawn falls back to `execvp`, which runs an executable file without a `#!` line through `/bin/sh`. `troll with` would then run such a file as shell code instead of failing with 127. Missing step: the command is the trusted local user's own choice; no untrusted input reaches it. | low | low | hardening | open, see January 2 scope and mitigations in 189865f |
| S-009 | 2026-11-30 | task 2.3 deep review B3, `f77902f` | A launcher that blocks SIGINT, SIGTERM or SIGHUP before starting troll leaves those signals blocked (masks survive exec), so troll cannot pass them to its child. Missing step: a launcher deliberately configured to block stop signals. | low | low | hardening | open, see January 2 scope and mitigations in 189865f |
| S-010 | 2026-11-30 | task 3.1 deep review, `8335e73` | A client that already holds the service token puts a percent-encoded copy of it in a request path; the request log keeps it because redaction matches the literal token only. Missing step: the client already holds the token and misuses it. | low | low | hardening | fixed in Troll CLI 189865f |
| S-011 | 2026-11-30 | task 3.1 deep review, `8335e73` | The token comparison relies on `std::hint::black_box`, a best-effort barrier; a compiler could in principle reintroduce an early exit. Missing step: a measurable secret-dependent timing in the built binary and a caller able to measure it over loopback. | low | low | hardening | fixed in Troll CLI 189865f |
| S-012 | 2026-11-30 | task 3.3 deep review, `754b3d6` | `troll mcp` puts no limit on in-flight requests or on the length of a claim's `used_by` list; a flood or a huge list can tie up workers or produce a reply larger than the host accepts. Missing step: the plan's attacker (a hostile web page) cannot reach the private stdio channel; it needs the same user's own agent to misbehave. | low | low | hardening | fixed in Troll CLI 189865f |
| S-013 | 2026-11-30 | batch B deep review (setup), `dd088d7` | `troll setup claude|codex --force` follows ancestor symlinks in its export directory; if the local user redirects the export's `.agents` directory to another location, a forced export overwrites the marketplace file there, and a FIFO at an expected file name can stall the setup while it holds the marketplace lock. Missing step: the plan's attacker (a hostile web page) has no route to create filesystem entries; the local user arranges them. | low | low | hardening | fixed in Troll CLI 189865f |
| S-014 | 2027-01-02 | 0.10.1 release review, `29dee3d` | A client that already holds the private login puts its Base64 Basic value in a request path, or sends the raw password as the HTTP method; the request log keeps it. Missing step: the client already holds the password and misuses it. | low | low | hardening | open |

## January 2 defensive work

These dispositions distinguish defenses from trust boundaries. Retain the
original entries above for provenance. See the [verification record](../reviews/2027-01-02-backlog.md) for
`189865f`. The table below supersedes the original status labels.

| IDs | Change and remaining scope |
|---|---|
| S-001 | Optional [private loopback login](../../SECURITY.md#private-loopback-access) protects dashboard, static assets and API. Single-account mode remains the default. |
| S-002 | Same-account programs retain the owner's authority. Use separate accounts for isolation. Open trust boundary. |
| S-003, S-006 | Host file policy creates Unix staging files privately and retains registry mode on replacement. Portable library users supply their own creation policy. |
| S-004, S-005, S-007 | Verify file identity and contents, recheck the held lock and detect competing changes. Cooperating writers must still honor the lock. No guarantee against arbitrary same-user swaps between a final check and publication. |
| S-008 | Explicit interpreter guidance for scripts. GNU Linux support starts at glibc 2.24. No new runtime glibc detection. |
| S-009 | Refuse blocked stop signals before allocation on Linux with accessible thread status. Other platforms and inaccessible procfs still depend on the launcher. |
| S-010, S-011 | Omit encoded paths from logs, redact long hexadecimal credentials in diagnostics and use a dedicated constant-time comparison. |
| S-012 | Enforce per-frame, reply, active job and dependent list limits. Wait for writes already publishing at shutdown and prevent later publication. |
| S-013 | Reject redirected package directories and non-regular destinations before reading, including forced upgrades. Keep the data root private while installing. |
