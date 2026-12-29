# Console discovery and recovery · 2026-12-29

CONFIRMED for the [0.9.1 patch](../plans/2026-12-29-troll-0.9.1.md).

A mechanical reader (GPT-6.1 Sol high) and deep reader (GPT-6.1 Sol xhigh)
independently inspected the changes from `ce723e1` through tree
`a3b673e1d1c43097bf5017566512b6c7b1b15ea9`. Both reconciled the delta to
`0b92616266cdf8f852000d5fa38e0c2437d07f4e` (tree
`e50f18e0656c148312e292ea3d914b8c3be916d6`). Neither found a blocker.
They checked explicit name selection, the distinction between system and
unclaimed ports, the revision check, keyboard focus, navigation contrast
and the replacement mapping validated under the registry lock.

The coordinator ran the checks. The first local gate caught an outdated
design stylesheet and a browser fixture passed a request object in place
of an error message. Synchronizing the CSS and fixing the callback restored
both checks. The final Linux run passed 749 Rust tests, Clippy, formatting,
installer and link checks. Four polling tests passed including competing
edits at 320 and 390 CSS pixels, failed reads and keyboard review.

The browser walkthrough used a disposable home and a real loopback listener.
The browser filtered unrelated listeners and supplied separate fixtures for
a database label, partial scans and zero visible results. The first fixture
switch required a reload because hash navigation alone reused the snapshot.
The repeated walkthrough passed, including both port checks. Native release
qualification and distribution remain separate from this review.
