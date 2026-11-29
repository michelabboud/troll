# Security backlog

Every security finding gets one entry and leaves only by a fix commit or by
Michel's recorded word. Open entries that are realistic at a mode this
project has reached are kept out of this tracked file once the repository is
public (`docs/security/backlog.local.md`, git-ignored).

| ID | Date | Found by | Attack story | Severity | Likelihood | Due | Status |
|---|---|---|---|---|---|---|---|
| S-001 | 2026-11-29 | plan threat sketch | Another local user on the same machine loads the web page from 127.0.0.1, reads the embedded token, and releases or takes leases. Missing step at mvp: the machine has one user. | low | low | hardening | open, unverified |
| S-002 | 2026-11-29 | plan threat sketch | An attacker who already runs code as the user edits the registry file or reads the token file. Missing step: they already have everything troll protects. | low | low | hardening | open, unverified |
| S-003 | 2026-11-29 | task 1.3 deep review, `62f96d2` | A registry the user set to 0600 comes back at the umask default after an update, so another local user could read project names and ports. Missing step at mvp: the machine has one user (S-001). | low | low | hardening | fix dispatched in the task 1.3 fix batch |
| S-004 | 2026-11-29 | task 1.3 deep review, `62f96d2` | The store checks that a path is a regular file, then opens it (check-then-use), so someone swapping files in the user's home between the two could redirect a read. Missing step: they already write in the user's home (S-002). | low | low | hardening | open, unverified |
| S-005 | 2026-11-29 | task 1.3 deep review, `62f96d2` | Deleting `registry.lock` while it is held lets a second writer lock a new inode and write concurrently. Missing step: it needs the user's own shell (S-002). | low | low | hardening | open, unverified |
| S-006 | 2026-11-29 | task 1.3 focused re-review, `8e1fb6c` | Another local account with search access to a shared registry directory opens a staging file while it still has default permissions, and reads registry bytes as they are written. Missing step at mvp: the machine has one user (S-001); a fix needs a platform seam for creation mode. | low | low | hardening | open |
| S-007 | 2026-11-29 | task 1.3 final re-review, `a0e7776` | A process that writes the registry home without taking `registry.lock` (a careless recovery script, or someone already writing as the user) replaces the registry or backup while an update computes, and the update overwrites it. Missing step: cooperating writers serialize on the lock; it needs a writer outside the lock protocol (S-002). The recovery contract is documented in ADR 0001. | low | low | hardening | open |
| S-008 | 2026-11-30 | task 2.3 deep review B9, `f77902f` | On glibc older than 2.24, Rust's spawn falls back to `execvp`, which runs an executable file without a `#!` line through `/bin/sh`. `troll with` would then run such a file as shell code instead of failing with 127. Missing step: the command is the trusted local user's own choice; no untrusted input reaches it. | low | low | hardening | open |
| S-009 | 2026-11-30 | task 2.3 deep review B3, `f77902f` | A launcher that blocks SIGINT, SIGTERM or SIGHUP before starting troll leaves those signals blocked (masks survive exec), so troll cannot pass them to its child. Missing step: a launcher deliberately configured to block stop signals. | low | low | hardening | open |
