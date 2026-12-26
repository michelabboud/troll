# Console acceptance and Linux fixture recheck · 2026-12-26

CONFIRMED. The coordinator accepts the console milestone after the
[release review](2026-12-26-console-and-release-gate.md). Both GPT-6
Astra xhigh reviewers independently confirmed the revised tree subject
to local and native CI. The readers relied on coordinator executions.

The original candidate `da1bdbd4b06718f40c72b78f4cad963c995673f2`
passed Windows and macOS. [Linux failed](https://github.com/michelabboud/troll/actions/runs/51960671060)
when removing the HTTP group-release fixture directory, after the CLI
fixtures had been isolated. The revision isolates host runtime discovery
in five more Linux test fixtures. Both reviewers confirmed the new Git
tree `030a2aff2af9446f0f360db33513b79b72a3d336` differs only in
test setup and the preceding review record. No shipping files or
assertions changed. On `54ba415b907267a7bbc37a2013997749f64045f8`,
just ci passed all 699 Rust tests, the installer regression and 151
Markdown files. [Native CI](https://github.com/michelabboud/troll/actions/runs/51961300875)
must also succeed before publication.

## Browser evidence

The same 0.6.0 binary served both browser suites. Its SHA-256 was
`b4e7ab993355270b2ee0c634d341dba795c2422a20b53e6244917ca1b277c422`.
The Node workspace run completed with 12 layout cases, likely links,
same-port protocol actions, History failures, restore review, text
direction, clipboard and urgency boundaries. The Python Chromium suite
passed all 111 tests in 341.456 seconds, covering live requests, writes
and stale confirmations, focus and reflow, dense views and palettes.
Both suites were run separately from just ci.

The table reports minimum rendered ratios rounded to two decimals.
Threshold comparisons used full precision. Each configuration covered
134 pairs. The separate negative control deliberately substituted
canvas ink, producing 1.00 against a required 4.5. The test caught it.

| Configuration | Pairs at 4.5 | Minimum | Pairs at 3.0 | Minimum |
|---|---:|---:|---:|---:|
| Slate | 83 | 4.81 | 51 | 4.58 |
| Graphite | 83 | 5.20 | 51 | 4.70 |
| Harbor | 83 | 4.96 | 51 | 5.05 |
| Daylight | 83 | 4.77 | 51 | 3.18 |
| Meridian | 83 | 4.86 | 51 | 3.29 |
| Parchment | 83 | 4.58 | 51 | 3.22 |
| System light | 83 | 4.77 | 51 | 3.18 |
| System dark | 83 | 4.81 | 51 | 4.58 |
