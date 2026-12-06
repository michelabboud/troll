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
- **Embedded copies:** `crates/troll/embedded/` holds byte-identical copies of
  `docs/llm-guide*.md`, the marketplace files and `integrations/*` plugin files
  so the published `troll` crate is self-contained. After editing an original,
  copy it there too; tests fail when the two differ.
- **Publishing:** publish `troll-core`, then `troll-probe`, then `troll` to
  crates.io, each at the workspace version. Each crate carries its own narrow
  `crates/*/README.md` for crates.io using absolute image and doc URLs.
- **No `unsafe`.** The workspace forbids it.
- **Decisions** with real trade-offs get an ADR under `docs/adr/`.
