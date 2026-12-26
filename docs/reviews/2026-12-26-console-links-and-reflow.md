# Console links and narrow layouts · 2026-12-26

CONFIRMED. Both reviews returned without blocking or minor findings.
The coordinator accepts this batch on main for checkpoint 0.5.1.

- Base `27a18f5aee396a813ca9b4045203517c567d2f20`
- Candidate `2539508651fb393a7359d78372443a82f560ce3f`
- Tree `b5f9de7c0d485d8301c12b8ab33c8da172a77f11`

Two implementation agents used gpt-6.1-sol at high. Separate fresh
sessions reviewed Git objects and shared receipts on the same filesystem.
The mechanical review used gpt-6.1-sol at high and the deep review used
gpt-6.1-sol at xhigh. Neither reran the tests. Both checked the candidate
against the recorded file hashes. Exit codes came from the coordinator's
run record.

## Findings and ruling

- **Mechanical.** Link eligibility and explicit configuration precedence
  remain intact. Individual and grouped controls disclose guesses. The
  browser checks cover both detailed screens and the dashboard.
- **Deep.** The implementation matches [ADR 0023](../adr/0023-likely-web-links.md).
  Invalid configured fields suppress guessing. The page introduces no
  automatic probes. It uses text nodes and isolates new tabs.
- **Coordinator.** Both findings from the December review (B1 and B2)
  are resolved for the tested cases. No findings required a repair commit.

## Verification

On 0.5.0 the label assertion failed and a 120-character service name
made a 360 px page 1,028 px wide. On the candidate web assets,
`node tests/browser/workspace.cjs` with Playwright 1.65.2 exited 0.
Chromium covered detected and configured links, Info, the chooser and
12 layout cases. Cards and List each ran on three screens at 360 CSS
pixels and at 640 × 450 with device scale 2. The latter models 200%
desktop reflow without changing browser zoom controls.

The first `just ci` run failed two tests on stale plugin versions and
the design CSS mirror. Synchronizing those files left the served assets
and browser test unchanged. On the resulting tree, `just ci` with Rust
1.98.1 exited 0. Formatting, Clippy, 680 tests (0 failed, 0 ignored)
and Markdown links in 143 tracked files passed. This review record was
added after that run.
