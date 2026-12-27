# Reliability and automation checkpoint review · 2026-12-27

- Base `b72617069b734b946395a99fe4a069919a92569a`
- Candidate `c1170295d6d1fd36d24ae879dfe5400eadab68c7`
- Tree `0e01f952603b0b5f0ce94f691769ff02a250fd90`

The mechanical reader (GPT-6.1 Sol high) confirmed the locked tag
comparison, validation before Restore, shared drift assembly, single
scan and pinned browser tools. No findings.

The coordinator ran just ci on Linux with Rust 1.98.1. The first run
caught an invalid port and stack-tag combination that the argument
parser accepted. Explicit conflicts corrected it. The command and MCP
tests also use the public Stale error name. The rerun passed 711 Rust
tests, one installer case and the link check on 154 Markdown files.
[Native and browser CI](https://github.com/michelabboud/troll/actions/runs/52176856171)
passed on Linux, macOS and Windows, with the Node dashboard checks
and all 112 Python browser tests on Linux. Native Windows coverage
only establishes behavior on the runner locale. The translated samples
are fixtures. The reviewers examined Git objects and shared local
receipts. They did not repeat the builds.

## Linux upgrade investigation

With a writer held open on the test copy, Linux refused launch with
OS error 26. Closing the writer allowed the next launch. The fixture
retries only this error before a child starts, up to five retries in
155 milliseconds of requested sleep. A persistent failure remains an
error. No production upgrade logic changed. Five isolated runs of the
original case and five concurrent runs of all eight upgrade scenarios
passed without that error. The writer in the original incident remains
unknown. On recurrence the fixture reports metadata and matching file
descriptors in the test process. It cannot identify every external writer.

## Disposition

The deep reader (GPT-6.1 Sol xhigh) confirmed the holder and stale
membership checks, refusal on incomplete range scans, overflow handling,
the console review flow and the boundary on fixture retries. No blockers.
The coordinator agrees and accepts this batch. The coordinator verified
the hosted results separately from the shared local review receipts.
