# Pinned component recheck · 2026-12-26

CONFIRMED. The coordinator accepts the correction to the
[checkpoint finding](2026-12-26-reliability-checkpoint.md).

- Base `2458f6a67c38190c64b2568eee6ba0f92827c6b6`
- Candidate `141b277da1e1e2b3f7e1633465e93a5473e2f3f8`
- Tree `7fa1cc1b90887f211076c65341c9f9831c0834ac`

Both Git-object reviewers (GPT-6.1 Sol high mechanical and xhigh deep)
confirmed that preview and apply check the protocol of each new pinned
claim before insertion. Matching claims do not require a new reservation.
The coordinator confirmed both paths in commands/sync.rs and the
no-write-on-error path in the store.

At 0.5.2 Windows and macOS passed. Linux failed to remove two CLI
fixture directories with permission denied. Host container tools could
initialize storage under the fixture HOME. The logs did not identify
the exact file. The reviewers confirmed the new PATH isolation for
Linux inspection fixtures, which still use procfs. Native rerun pending.

The coordinator ran just ci on this tree. All 699 Rust tests, the
installer test and the 149-file Markdown check passed. An earlier run
encountered OS error 26 launching the copied upgrade fixture. The same
case passed in the final suite and five isolated repetitions. Cause
unconfirmed. No installer on a running service was changed.
