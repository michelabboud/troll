# Skills and reliable writes · 2026-12-29

CONFIRMED for the [implementation batch](../plans/2026-12-29-troll-0.9.md).

The two independent reviewers inspected Git objects from `f060458` through
`3eec29a` and the follow-up through `a49777aff605870bfffe35319a324bd0e998bbe6`
(tree `2a5c7f2ace4664d7d1120298956180ebaf4112d5`). Both used the coordinator's
receipts. Neither ran the tests independently.

The mechanical review (GPT-6.1 Sol high) confirmed the CLI, HTTP, browser
and MCP changes, platform handling and documentation. The deep review
(GPT-6.1 Sol xhigh) checked the registry lock, receipt replay, sweep drift,
service and configuration identity and file publication. It identified a
late editor save lost when an upgrade unlinked a displaced skill. The new
test reproduced the loss before the fix. Keeping the previous file preserved
the edit and the installed skill. Both reviewers confirmed the repair.

The coordinator ran 12 focused browser tests on the implementation and
`just ci` on both checkpoints. Earlier failures exposed a missing help
entry and a test that treated filesystem calls as signal sends. The test
now distinguishes the necessary file and identity APIs while continuing
to enforce a single child signal call. The final Linux run passed 749 Rust
tests, formatting, Clippy, installer and link checks. Hosted qualification,
package verification and release review are separate gates.
