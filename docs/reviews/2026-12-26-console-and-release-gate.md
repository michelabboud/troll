# Console milestone and 0.6.0 release review · 2026-12-26

CONFIRMED source review. Both independent readers voted yes for the
console milestone subject to a complete passing detailed browser run,
and yes for release subject to that result and native CI success.
Publication must wait for those two results.

- Base `bd32706496734aa4f9577155555db2631853692c` (v0.5.0)
- Candidate `da1bdbd4b06718f40c72b78f4cad963c995673f2` (gate/0.6.0)
- Tree `5851d7fc00426ee847537ef137a8cee4393883fc`

Two separate GPT-6 Astra xhigh sessions examined the Git objects and
recorded independent cold notes before consulting the December 11
milestone and the four December 26 review records. Both used the same
model family. They inspected shared coordinator receipts and did not
independently execute the checks.

Both confirmed ADR 0023 and visible likely-link disclosure, narrow
reflow, protocol-bearing sweep identity, history publication before
removal, and live listener and OS exclusion checks before lease Restore.
They found no remaining source blocker in the platform reliability
changes, pinned sync correction, dotenv edits, installer checks or
bounded container metadata. The second reader also checked the revised
plan against post-redesign controls and ADR 0024. The coordinator agrees.

Local just ci passed 699 Rust tests, the installer regression and the
150-file link check. Node workspace checks passed, including 12 layout
cases, protocol pairs, directional isolation and History failures.
Cargo audit scanned 129 dependencies without a reported advisory.
The detailed browser and [native CI](https://github.com/michelabboud/troll/actions/runs/51960671060)
results were still pending at review handback. The coordinator owns
verification of both conditions and the separate publication checks.
