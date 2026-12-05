# Progress

| Phase | Task | State | Checkpoint |
|---|---|---|---|
| 1 core | 1.1 repository skeleton | done 2026-11-29 | `checkpoint/0.0.1` |
| 1 core | 1.2 dependency vetting report | done 2026-11-29 | `checkpoint/0.0.2` |
| 1 core | 1.3 registry model and locked store | done 2026-11-29, deep review ruled | `checkpoint/0.0.6`, fixes `checkpoint/0.0.8` |
| 1 core | 1.4 claims, leases, sweep | done 2026-11-29, batch A ruled 2026-11-30 | `checkpoint/0.0.10` |
| 1 core | 1.5 Linux listener probe | done 2026-11-29, batch A ruled 2026-11-30 | `checkpoint/0.0.11` |
| 2 command line | 2.1 command tree, `--json`, exit codes | done 2026-11-30, batch A ruled 2026-11-30 | `checkpoint/0.0.13` |
| 2 command line | 2.2 house help, colour, agent guides | done 2026-11-30, batch A ruled 2026-11-30 | `checkpoint/0.0.14` |
| 2 command line | 2.3 `troll with` and the signal exception | done 2026-11-30, deep review ruled 2026-11-30 | `checkpoint/0.0.15`, fixes `checkpoint/0.0.17`–`0.0.18` |
| 2 command line | 2.4 doctor and drift | done 2026-11-30, batch A ruled 2026-11-30 | `checkpoint/0.0.16` |
| batch A fixes | six rounds after the batch A review | done 2026-11-30, batch A ruled | `checkpoint/0.0.19`–`0.0.26` |
| 3 service, page, MCP | 3.1 `troll serve` | done 2026-11-30, deep review ruled | `checkpoint/0.0.27` |
| 3 service, page, MCP | 3.2 the web page | done 2026-11-30, deep review ruled | `checkpoint/0.0.28` |
| 3 service, page, MCP | 3.4 `troll init` and `troll setup service` | done 2026-11-30, batch B ruled 2026-11-30 | `checkpoint/0.0.29` |
| 3 service, page, MCP | 3.3 `troll mcp` | done 2026-11-30, deep review ruled | `checkpoint/0.0.30` |
| 4 skills, migration, rules | 4.2 Claude and Codex plugins | done 2026-11-30, batch B ruled 2026-11-30 | `checkpoint/0.0.31` |
| 4 skills, migration, rules | 4.1 `import-legacy` | done 2026-11-30, batch B ruled 2026-11-30 | `checkpoint/0.0.32` |
| 3–4 | batch B review (3.1–3.4, 4.1, 4.2) | reviews returned 2026-11-30; ruled by the maintainer 2026-11-30 after seven fix rounds | `checkpoint/0.0.33`, `0.0.35`–`0.0.41` |
| 4 skills, migration, rules | 4.3 to 4.5 | 4.3 done 2026-11-30 (gate G1, maintainer rollout); letters 4.4 and 4.5 sent 2026-12-04; 4.5 acknowledged by both recipients and inside its verification window; 4.4 with the playbook session, which puts the rule to the maintainer. Recipients, addresses and dates are in the maintainer's private rollout record | — |
| maintainer request | default service port 7201 (ADR 0009) | done 2026-11-30, batch C | `checkpoint/0.0.42` |
| 4W web console | 4.6 console core (schema 2, edits, new fields) | done 2026-12-04; deep review ruled 2026-12-04, blocking finding fixed in 0.0.45 | `checkpoint/0.0.44` |
| 4W web console | 4.6 fix round 1 (blank zone reason, tag pins, plan example) | done 2026-12-04 | `checkpoint/0.0.45` |
| 4W web console | 4.7 apps and stacks (core, app range, `with --group`) | done 2026-12-04 | `checkpoint/0.0.46` |
| 4W web console | 4.8 red-zone enforcement, zone operations, init offer | done 2026-12-04 | `checkpoint/0.0.47` |
| 4W web console | 4.11 console design (brief and mockup) | done 2026-12-04; gate G3 approved by the maintainer 2026-12-04 | `checkpoint/0.0.48` |
| 4W web console | 4.9 command line and MCP parity | done 2026-12-04 | `checkpoint/0.0.49` |
| 4W web console | 4.10 HTTP routes and guards; deep review ruled, fixes in | done 2026-12-04 | `checkpoint/0.0.50` |
| 4W web console | 4.12 the console page; browser-checked, deep review ruled, fixes in | done 2026-12-04 | `checkpoint/0.0.51` |
| 4W web console | 4.13 docs and skills (console guide, HTTP reference, README screenshots, skills) | done 2026-12-04 | `checkpoint/0.0.52` |
| 4W web console | batch D review (tasks 4.6–4.13 and 0.0.42), three slices, mechanical and deep; four fix rounds | ruled 2026-12-04 | `checkpoint/0.0.53` |
| maintainer request | console design system saved to the repository (`docs/design/console-design-system/`); three console defects recorded | done 2026-12-04 | `checkpoint/0.0.54` |
| maintainer request | console contrast, field-hint and zero-ink fixes; listener filter and manual refresh (batch E) | done 2026-12-04; **batch E ruled 2026-12-05** after four fix rounds, the last at `checkpoint/0.0.59` | `checkpoint/0.0.55` |
| 5 release | 5.1 to 5.2 | 5.1 done 2026-12-05 (`checkpoint/0.0.60`), verified on the host. Batch F's review fixes have landed across `checkpoint/0.0.61` to `0.0.75`, with the evidence the `0.0.65` citation conversion damaged repaired at `113b08c`. Eleven focused reviews have run; their records are `docs/reviews/2026-12-05-batch-F-review.md` and `-6.md` through `-11.md`. Five reviews running found the target-establishment instruction class in a section the round before had not opened, and the sixth argued it cannot be closed by enumeration at all, so **the maintainer ruled on 2026-12-05 that batch F rules on source contradictions**, with instruction-shape findings recorded in `BACKLOG.md` instead of fixed — the sixth review contributed nine rows there, eight of them instruction-shape and one a source follow-up. The sixth, seventh and eighth reviews each ruled **No** on the round before, every time because that round's own fixes carried new contradictions; the eighth also found machine-specific detail the coordinator had put in `HANDOFF.md`, removed at `0.0.70`. The class the eighth review held for a decision — troll's docs restating systemd, git and path-resolution semantics — was decided by the maintainer on 2026-12-05 in favour of citing the upstream manuals, and `checkpoint/0.0.71` carries that rewrite, with the convention now in the project's `CLAUDE.md` so it does not come back. The ninth review read 0.0.70 and 0.0.71 together and ruled **No** on seven blocking findings, all validated against source and fixed at `checkpoint/0.0.72`, including local review-lane bindings still in the public plan and console handoff. The tenth review ruled **No** on eight more, fixed at `checkpoint/0.0.73`: two private artifact links in a tracked file, a token-revocation claim the API's in-memory check contradicts, an invented launch diagnostic, the sweep's per-access path resolution, the `registry_home` condition, the plugin force and partial-update scope, a repeated false inventory claim, and the state records again. The maintainer then chose a **subtractive** round over another restating one, and `checkpoint/0.0.74` is it: the sentence class five rounds had found wrong — enumerating what a command leaves untouched — is deleted rather than reworded, 36 instances of it, with the duplicate sweep-scope statements, and the method recorded in the project's `CLAUDE.md`. The eleventh review then ruled **No** on nine findings — three of them facts the subtraction had removed that operators and agents needed at the point of action, plus a wrong bind claim in the plan's threat sketch and an absolute no-signal claim in the changelog that contradicted ADR 0004 — all fixed at `checkpoint/0.0.75`. It also reported the subtractive diff as cleaner than the five restating rounds, and expects a twelfth review to find fewer new issues. Batch F is **not ruled**: a twelfth focused review of 0.0.75 is owed. Gate 5.2 / G2 and `v0.1.0` follow. 4.4 sent, response pending. 4.5 acknowledged, verification pending. 5.2 pending | `checkpoint/0.0.60` |
| 6 macOS | 6.1 to 6.3 | | |
| 7 Windows | 7.1 to 7.4 | | |
