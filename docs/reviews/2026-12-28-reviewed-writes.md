# Reviewed writes and sweep previews · 2026-12-28

CONFIRMED. The coordinator accepts the batch. The [release plan](../plans/2026-12-28-troll-0.8.md)
still requires hosted qualification, audit, final reviews and package verification.

- Base `f204748ad33d286907dfe3e76430bd402e4d0154`
- Candidate `b2da55b844bc9da6d896754a0a37bf152c595c1c`
- Tree `95816a9ed32111c9ea93714e643398afc6699cfa`

The mechanical reviewer (GPT-6.1 Sol high) checked CLI and MCP routing,
HTTP renewal, console controls, documentation, tests and the backlog.
The deep reviewer (GPT-6.1 Sol xhigh) verified locked tag selection,
tier and protocol isolation, holder and start-time checks, selected-row
history and the lack of fallback after a stale tag. Both accepted the
changes. Both reviewed Git objects and the same coordinator receipts.

The deep review also confirmed the external dependent rule against
the core app release code. The sweep submits the reviewed identities.
A dry run that changes during review requires another confirmation.
A subsequent identical registry read needs no further review.

The coordinator ran just ci on Linux with Rust 1.98.1. The first run
failed the service lock fixture after closing its file. The test passed
alone. A separate experiment showed that another descriptor can keep
the lock alive after close. The exact holder was not established. The
fixture now explicitly unlocks before the final check. Production locking
is unchanged. The rerun passed 718 Rust tests, one installer test and
links in 158 Markdown files. Seven focused browser cases passed before
the test-only lock change and unused import cleanup. Full [checkpoint CI](https://github.com/michelabboud/troll/actions/runs/52206676376)
was in progress at handback.
