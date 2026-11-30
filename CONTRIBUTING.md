# Contributing

## Setup

Rust 1.98.1 (pinned in `rust-toolchain.toml`, installed by `rustup` on first
use) and [`just`](https://github.com/casey/just).

## The gate

```
just ci
```

It runs the format check, clippy with warnings denied, and the tests. A change
is not done until it is green.

## Conventions

- **Version:** the root `VERSION` file is the source of truth. Bump it and the
  workspace version in `Cargo.toml` together; a test fails when they differ.
- **Tags:** `checkpoint/<VERSION>` for each finished task; `v<VERSION>` for a
  release only.
- **Protected refs (GitHub rulesets):** `main` refuses force pushes and
  deletion; `v*` and `checkpoint/*` tags can be created but never moved or
  deleted. Pull requests merge with a merge commit only (no squash or rebase).
  Secret scanning with push protection is on: a push containing a recognised
  secret is rejected.
- **Dependencies:** pinned with `=`. A new direct dependency needs a vetting
  note under `docs/reports/` first.
- **No `unsafe`.** The workspace forbids it.
- **Decisions** with real trade-offs get an ADR under `docs/adr/`.
