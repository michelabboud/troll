# Backlog

| Date | Source | Item | Status |
|---|---|---|---|
| 2026-11-29 | plan section 11 | `setup-wizard-core` is private and proprietary while this repository is MIT; a public build needs it public or vendored with a licence. Michel's decision. | done 2026-11-29: vendored by his word, ADR 0003, plan task 3.4 |
| 2026-11-29 | plan section 11 | Reserve the `troll` name on crates.io with an empty placeholder crate. Approved by Michel 2026-11-29; waits on his crates.io login. | open |
| 2026-11-29 | plan section 10 | A dashboard panel in another tool over the HTTP API. | idea, after 0.1.0 |
| 2026-11-29 | plan section 3.3 | A hosted CI workflow running `just ci` on pushes. | open |
| 2026-11-29 | plan section 10 | UDP ports, and ports inside containers or other network namespaces. | idea |
| 2026-11-29 | task 1.2 report | **Decision needed before task 2.3:** task 2.3 asks `troll with` to forward signals to its child, while plan D7 and `CLAUDE.md` say troll never stops or signals a process. Either the rules gain a stated exception for the child `troll with` itself started, or 2.3 relies on process-group delivery and waiting instead of forwarding. A safe Unix send would need `nix`, which is not yet vetted for that use. | decided 2026-11-29: strict exception, ADR 0004 |
| 2026-11-29 | task 1.3 deep review (I5) | The store's directory sync opens a directory with `File::open`, which fails on Windows (needs `FILE_FLAG_BACKUP_SEMANTICS`). Every update would fail there, before staging, so nothing is lost. Decide a directory-sync seam in phase 7 (task 7.3). | open, phase 7 |
| 2026-11-29 | task 1.3 deep review (I8) | Text fields accept whitespace-only values and invisible format characters (U+202E, U+2028). Decide at tasks 2.1 and 3.2 whether the displays refuse or escape them. | open, tasks 2.1/3.2 |
| 2026-11-29 | task 1.3 final re-review (I2) | The first registry write now needs hard-link support in the registry home's filesystem. `troll doctor` (task 2.4) should check it beside the locking self-test. | open, task 2.4 |
| 2026-11-29 | Michel, storage discussion | Registry stays TOML (ADR 0001). Revisit SQLite only if lease history (who held which port, when) is added, and then as a separate history store beside `registry.toml`, not a replacement. | parked |
| 2026-11-29 | Michel, approved | Task 4.1 gains a timing check: a generated 1,000-entry registry (sample data, never real claim files); time a load and a locked update (lease added, safe write); fail only past a generous limit (10–20× the measured time, so a busy host does not flake); README states troll is tested at 1,000 entries. A failure that would force the limit up is the trigger to reopen SQLite. Plan row 4.1 to be updated by the planner at the next revision. | open, task 4.1 |
| 2026-11-29 | coordinator, task 1.5 check | A listener started inside a git worktree is labelled with the worktree folder's name (for example a lane folder) rather than the repository's, because the probe takes the nearest `.git` literally (plan 3.6, "git top-level folder"). Consider resolving a worktree's `.git` file to its main repository name. Display only. | open, tasks 2.1/2.4 |
