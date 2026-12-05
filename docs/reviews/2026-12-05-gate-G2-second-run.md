# Release gate G2, second run — the high deep review for v0.1.0

**Date:** 2026-12-05 · **Kind:** high deep, release gate · **Verdict: No.**
`v0.1.0` does not pass at `0e7310a` (`gate/0.0.90`).

| Seat | Model | Effort | Route | Receipt |
|---|---|---|---|---|
| High deep (Top tier) | Claude Opus 5.5, fresh session | xhigh | headless `claude -p`, read-only tools | success · 29,769,298 cached + 1,234,942 in / 90,718 out |

**Opus 5.5 fallback, Astra unavailable, by Michel's word 2026-10-09.** Astra
was unavailable because Ari's subscription hit its usage limit on 2026-12-05
(it resets 2026-12-11), and the same day the maintainer excluded Astra from the
paid API route as well. A single reviewer, not a dual-blind pair. The reviewer
developed and reviewed nothing on this line.

## Coordinator validation and ruling

Every blocking finding was checked against source at `0e7310a`.

| # | Finding | Validation | Ruling |
|---|---|---|---|
| B-1 | `README.md` promised the token is never logged. The request log writes the raw, percent-encoded path (`crates/troll/src/serve/api.rs`), and `Token::redact` (`crates/troll/src/serve/token.rs`) replaces only the literal token, which security backlog S-010 already records. | Confirmed. | Fixed at 0.0.91: the sentence is deleted, and so is "never logged" in the task 3.1 changelog entry. S-010 stays a hardening entry. |
| B-2 | Two changelog passages still described the state of the maintainer's machine. | Confirmed. | Fixed at 0.0.91: the host clauses are deleted. |
| B-3 | The handoffs written after the first run carried host state, local tooling and routing, and private-notes detail. | Confirmed; a tree-wide sweep found the same class in two design-system READMEs, the task 4.2 report, the console handoff and one changelog branch note. | Fixed at 0.0.91: deleted across the tree. The removed lines are kept outside the repository. Content-free pointers to the maintainer's private notes, the form 0.0.72–0.0.73 chose, stay. |
| M-1, M-2 | Runbook wording and a list of what a restore leaves in place. | Confirmed. | Fixed at 0.0.91. |
| M-3 | Plan D14 miscounted the surface gaps. | Confirmed. | Fixed at 0.0.91 by planner patch. |
| M-4 | A backlog row's status disagreed with its text. | Confirmed. | Fixed at 0.0.91. |
| M-5 | The MCP array refusal was tested on one lifecycle. | Confirmed. | Fixed at 0.0.91: both lifecycles. |
| M-6 | A saved canvas snapshot uses the sample owner `michel`. | Confirmed; the snapshot is recorded as byte-identical to the maintainer's live canvas. | `BACKLOG.md`, the maintainer's call. |
| M-7 | The vetting record's allowed column for `time` missed the binary crate. | Confirmed. | Fixed at 0.0.91. |
| I-3 | Batch R1's disposition. | Batch R1 was reviewed by both seats and ruled on 2026-12-05 on the redesign line. | The backlog row is closed with that reference. |

Finding 5's disputed authorship item was not ruled by the review, at the
brief's instruction, and remains the maintainer's decision. A focused re-check
of 0.0.91 is owed before `v0.1.0`.

## The review, in summary

The returned review is kept with the maintainer's review evidence, outside this
repository, because its blocking section quotes the host detail it asked to
remove. What it found:

**The six earlier findings.** 1 (the registry home resolved once per
transaction, ADR 0019), 2 (MCP object-only nested inputs), 3 (the importer's
live-in-range report) and 4 (the 1,000-entry timing check) are closed, each
pinned by a test, with no defect introduced by the fix. 5 (disclosure) and 6
(published claims) were partly closed; their remainders are B-2 and B-1. The
plan revision makes D4, D8, D12, D15, D17 and the threat sketch match the
code; D14 is M-3.

**Blocking:** B-1 (the README token sentence), B-2 (two changelog passages),
B-3 (host state, local tooling and private-notes detail in three handoffs).

**Minor:** M-1 to M-7, as ruled above.

**Informational:** the release needs a version commit and a dependency audit
before the tag; batch R1's disposition; the importer leaves an in-range record
that fails validation to the unparseable list without a listener check; the
surfaces differ by design on a single-lease release without `leased_at`; the
palette guard's CSS scanner is a test-only lint behind the CSP.

**Confirmed sound:** no data-loss path; the release binding added at 0.0.86
compares the tag under the same lock as the delete; the security floor holds at
mvp (loopback bind, `Host` allowlist on every route, `Origin` and a
constant-time token check on every change, body limit, CSP, owner-only token
and state files, no shell, no secret in code); the only signal troll sends is
ADR 0004's forwarding to its own child; the published claims checked against
source hold apart from B-1.

**Not done by the review:** no build, test run, wire-level call, browser check
or `cargo audit`. It read source only.

## Note added 2026-12-05, after the focused re-check

The focused re-check of 0.0.91 (`gate/0.0.91`) found that two sentences of the
B-3 class remained in `docs/handoffs/2026-12-01-console-phase-start.md`, so the
ruling's "deleted across the tree" was not accurate at 0.0.91. The same check
found that 0.0.91 also deleted several content-free pointers from that handoff,
so "content-free pointers … stay" was not accurate either. Both remaining
sentences, and the minor residue it listed, are removed at 0.0.93.
