# Dependency vetting through Linux v0.1.0

Date: 2026-11-29. Toolchain: Rust 1.98.1, edition 2024.

Method: crates.io API, fetched 2026-11-29 by the coordinator; GitHub Advisory Database and RustSec advisory-db, fetched 2026-11-29 by the coordinator; live docs.rs, Rust standard-library documentation and GitHub repositories consulted 2026-11-29. The coordinator's supplied API results are the source for versions, release dates, licences, download counts and advisory inventories; they are not a locally repeated API query. Counts below are 90-day downloads and repository-wide open issues, approximate health signals rather than quality guarantees. All MSRVs below are at most 1.98, and all stated licences permit MIT distribution, subject to their applicable notice and licence terms. Transitive dependencies still require lockfile advisory review when resolved; this is not a transitive audit.

| Crate | Pin | Latest stable | Allowed workspace crate | Features (defaults) | Advisories affecting pin | Verdict |
|---|---|---|---|---|---|---|
| clap | `=4.6.10` | 4.6.10 | troll | derive, env, std, help, usage, error-context (off) | none | add |
| serde | `=1.0.229` | 1.0.229 | troll-core, troll-probe, troll | derive, std (off) | none | add |
| toml | `=1.2.3` | 1.2.3+spec-1.1.0 | troll-core | parse, display, serde, std (off) | none | add |
| serde_json | `=1.0.157` | 1.0.157 (2026-12-11) | troll | std (off) | none | add |
| tokio | `=1.54.1` | 1.54.1 | troll | rt, macros, net, time, io-std, io-util, process, signal (off) | none | add |
| axum | `=0.8.9` | 0.8.9 | troll | http1, json, tokio (off) | none | add |
| rmcp | `=3.12.0` | 3.12.0 | troll | server, macros, transport-io (off; server enables schemars) | none | add |
| time | `=0.3.55` | 0.3.55 | troll-core, troll | std, parsing, formatting (off) | none | add |
| getrandom | `=0.4.3` | 0.4.3 | troll | none (off) | none | add |

`=1.2.3` is the Cargo exact version requirement for the published `1.2.3+spec-1.1.0`; Cargo ignores build metadata in version requirements. No house pin exists for toml, time or getrandom. The allowed crates are ceilings, not a requirement to add a dependency everywhere. Never put clap, tokio, axum or rmcp in troll-core.

Note 2026-12-05: the binary crate `troll` also depends on `time`, at the same pin and features (`crates/troll/Cargo.toml`). The allowed column lists it.

The named direct-crate advisory results below use the complete supplied GitHub Advisory Database and RustSec advisory-db inventories fetched 2026-11-29. “None found” means neither source listed an entry for that crate on that date. The listed ranges retain the distinctions between sources; a patched release in one branch does not imply all later branches were patched.

## clap

- **Release:** `=4.6.10`, latest, 2026-11-24; house `=4.6.7` is behind. Rust 1.85; MIT OR Apache-2.0.
- **Features:** defaults off; `std`, `derive`, `env`, `help`, `usage`, `error-context`: typed commands and environment handling with useful help and error messages. Enable colour only if required by the existing colour policy; do not let clap bypass it.
- **Advisories:** none found in either named database on 2026-11-29.
- **Health:** [clap-rs/clap](https://github.com/clap-rs/clap), clap-rs, 2026-11-24; six releases from July to November, three in November; roughly 309 million downloads; 379 open issues.
- **Alternative:** manual `std::env::args` parsing loses generated subcommand help, validation and consistent diagnostics. **Allowed:** troll.

## serde

- **Release:** `=1.0.229`, latest and house, 2026-07-18; Rust 1.56; MIT OR Apache-2.0.
- **Features:** defaults off, `std` and `derive` for model derives and standard collections.
- **Advisories:** none found in either named database on 2026-11-29.
- **Health:** [serde-rs/serde](https://github.com/serde-rs/serde), serde-rs, 2026-07-18; previous stable releases clustered September 2025; roughly 473 million downloads, 321 open issues.
- **Alternative:** handwritten per-format serialization duplicates model mapping and validation. **Allowed:** troll-core, troll-probe, troll when actually needed.

## toml

- **Release:** `=1.2.3`, published as `1.2.3+spec-1.1.0`, latest, 2026-11-25; Rust 1.85; MIT OR Apache-2.0.
- **Features:** defaults off, `parse`, `display`, `serde`, `std`; reading and rewriting typed TOML needs all four. The same four are the current defaults; explicit selection makes the intent clear.
- **Advisories:** none found in either named database on 2026-11-29.
- **Health:** [toml-rs/toml](https://github.com/toml-rs/toml), toml-rs, 2026-11-25; six releases in October–November, three in November; roughly 349 million downloads, 56 open repository issues.
- **Alternatives:** `toml_edit` preserves formatting/comments unnecessarily for a managed, fully rewritten registry. `basic-toml` is marked unmaintained by RUSTSEC-2026-0374 (no patched version); it loses on maintenance and purpose. The registry writer must explicitly emit the managed-file header. **Allowed:** troll-core.

## serde_json

- **Release:** `=1.0.154`, latest and house, 2026-10-11; Rust 1.71; MIT OR Apache-2.0.
- **Features:** defaults off, `std`; ordinary JSON output and bodies need no arbitrary precision or raw-value features.
- **Advisories:** none found in either named database on 2026-11-29.
- **Health:** [serde-rs/json](https://github.com/serde-rs/json), serde-rs, 2026-10-11; releases in January, May, July and October, with an October cluster; roughly 477 million downloads, 191 open issues.
- **Alternative:** manual JSON escaping and parsing is fragile and duplicates serde integration. **Allowed:** troll.
- **Note 2026-12-11:** pin moved to `=1.0.157` (published 2026-12-07, latest stable, Rust 1.71, MIT OR Apache-2.0) for RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659, which affect 1.0.154; its dependency requirements are unchanged.

## tokio

- **Release:** `=1.54.1`, latest and house, 2026-10-21; Rust 1.85; MIT.
- **Features:** defaults off; `rt`, `macros`, `net`, `time`, `io-std`, `io-util`, `process`, `signal`. A current-thread runtime and macros drive HTTP/MCP; `net` is for the listener, `time` for sweeping, `io-std`/`io-util` for stdio, and `process`/`signal` support child waiting and signal receipt. `rt-multi-thread` and `full` are unnecessary for this design. Feature unification may enable additional transitive features. Signal receipt does not itself forward a signal; see below.
- **Health:** [tokio-rs/tokio](https://github.com/tokio-rs/tokio), tokio-rs, 2026-10-21; multiple maintained branches released July–October; roughly 337 million downloads, 297 open issues.
- **Alternative:** a separate runtime duplicates the runtime already expected by axum and rmcp. **Allowed:** troll.
- **Advisories:** pin unaffected by every entry below (GHSA ranges are as supplied; RustSec ranges include its explicit branch bounds):

| ID | Affected | Patched |
|---|---|---|
| GHSA-5wjr-9356-4wc8; RUSTSEC-2026-0384 | `=1.54.0` | `>=1.54.1` |
| GHSA-rr8g-9fpq-6wmg | `>=0.2.5,<1.38.2`; `>=1.39.0,<1.43.1`; `>=1.44.0,<1.44.2` | 1.38.2, 1.43.1, 1.44.2 respectively |
| RUSTSEC-2025-0023 | `>=0.2.5` excluding patched branches | `>=1.38.2,<1.39.0`; `>=1.42.1,<1.43.0`; `>=1.43.1,<1.44.0`; `>=1.44.2` |
| GHSA-4q83-7cq4-p6wg; RUSTSEC-2023-0005 | `>=0.2.0` excluding patched branches | `>=1.18.5,<1.19.0`; `>=1.20.4,<1.21.0`; `>=1.24.2` |
| GHSA-7rrj-xr53-82p7; RUSTSEC-2023-0001 | `>=1.7.0` excluding patched branches | `>=1.18.4,<1.19.0`; `>=1.20.3,<1.21.0`; `>=1.23.1` |
| GHSA-fg7r-2g4j-5cgr; RUSTSEC-2021-0124 | `>=0.1.14` excluding patched branches | `>=1.8.4,<1.9.0`; `>=1.13.1` |
| GHSA-2grh-hm3w-w7hv; RUSTSEC-2021-0072 | `>=0.3.0` excluding patched branches | `>=1.5.1,<1.6.0`; `>=1.6.3,<1.7.0`; `>=1.7.2,<1.8.0`; `>=1.8.1` |
| RUSTSEC-2026-0386 | `>=0.3.2` excluding patched branches | `>=1.51.6,<1.52.0`; `>=1.53.3` |

## axum

- **Release:** `=0.8.9`, latest and house, 2026-04-14; Rust 1.80; MIT.
- **Features:** defaults off, `http1`, `json`, `tokio` for the loopback HTTP server and JSON bodies. No HTTP/2, forms, WebSockets or static file server needed.
- **Advisories:** none found in either named database on 2026-11-29.
- **Health:** [tokio-rs/axum](https://github.com/tokio-rs/axum), tokio-rs, 2026-04-14; previous stable releases April–December 2025; roughly 183 million downloads, 32 open issues.
- **Alternative:** bare HTTP handling requires more protocol and routing work. **Allowed:** troll.

## rmcp

- **Release:** `=3.12.0`, latest, 2026-11-26; Rust 1.88; Apache-2.0. House `=3.9.0` exists, was published 2026-11-05 and is not yanked; it is behind three stable releases. Both were published by the crates.io account `alexhancock`; the [repository](https://github.com/modelcontextprotocol/rust-sdk) identifies itself as the official Model Context Protocol Rust SDK. Recommend latest for current fixes, subject to integration validation.
- **Features:** defaults off, `server`, `macros`, `transport-io`: tool server, macros and standard I/O; `server` enables `schemars` for schema generation. The 3.9.0 documentation confirms the same named server/macros/transport-io features. rmcp re-exports `schemars`; derive schemas through that re-export rather than add a direct dependency. Other notable transitive components include `rmcp-macros`, tokio and serde_json. Exact resolved versions await a lockfile. The feature pages do not prove this set is minimal or builds together; verify at implementation.
- **Health:** modelcontextprotocol/rust-sdk, official MCP organisation, 2026-11-26; six releases in October–November at roughly weekly intervals; roughly 33 million downloads, 41 open issues.
- **Alternative:** hand-written JSON-RPC/MCP needs protocol maintenance and schema generation. **Allowed:** troll.
- **Advisories:** pin unaffected by all supplied entries:

| ID | Affected | Patched |
|---|---|---|
| GHSA-c9xm-49cp-xcr9 | `<2.0.0` | 2.0.0 |
| GHSA-9g45-5xwm-f3wc | `<2.1.0` | 2.1.0 |
| GHSA-9pj6-vhgr-3mwh; GHSA-33f5-2c5q-wgwj | `<2.0.0` | 2.0.0 |
| GHSA-89vp-x53w-74fx; RUSTSEC-2026-0189 | `<1.4.0` | 1.4.0 |
| RUSTSEC-2026-0457 | `>=2.0.0,<3.7.0` | 3.7.0 |
| RUSTSEC-2026-0461 | `>=3.0.0,<3.6.0` | 3.6.0 |
| RUSTSEC-2026-0462 | `>=0.2.0,<3.9.0` | 3.9.0 |

### rmcp at implementation (2026-11-30)

The offline lane build resolved `rmcp 3.12.0`, `rmcp-macros 3.12.0` and
`schemars 1.2.3`. With default features disabled, `server`, `macros` and
`transport-io` built the standard-input/output server. Tool argument
schemas derive through the rmcp re-export of Schemars.

Notable transitive additions include `jiff 1.0.3`, `sha2 0.11.2`,
`uuid 1.29.3`, `tracing 0.1.44`, `futures 0.3.34` and `tokio-util 0.7.20`.
The lockfile includes `wasm-bindgen 0.2.130` for WebAssembly targets only.
The coordinator ran `cargo audit` on the host against the resolved lockfile.
All 129 crates passed the audit.

## time

- **Release:** `=0.3.55`, latest, 2026-08-01; Rust 1.88; MIT OR Apache-2.0. This replaces the sibling house choice `chrono =0.4.45`.
- **Features:** defaults off; `std`, `parsing`, `formatting`. Use `OffsetDateTime` in UTC with RFC 3339, `Date`, checked duration arithmetic and `now_utc`; parse user-facing durations such as `24h` with a small validated parser. No local-time or timezone database feature is needed.
- **Health:** [time-rs/time](https://github.com/time-rs/time), time-rs, 2026-08-01; six releases June–August, including several in July; roughly 271 million downloads, 10 open issues.
- **Alternatives:** `chrono =0.4.45` is marked unmaintained by RUSTSEC-2026-0543, with no patched version; GHSA-cqpr-pcm7-m3jc was withdrawn and RUSTSEC-2020-0159 affected `<0.4.20`, patched `>=0.4.20`. `jiff` is a maintained, capable alternative, but its richer civil/time-zone focus is unnecessary for UTC-only needs; the supplied advisory searches found none for jiff. `SystemTime` can obtain and compare wall-clock instants and add/subtract `Duration`, but provides neither RFC 3339 parsing/formatting nor calendar dates; hand-rolling those creates avoidable correctness risk. **Allowed:** troll-core, troll (formatting lease times), same pin.
- **Advisories:** pin unaffected: GHSA-r6v5-fh4h-64xc and RUSTSEC-2026-0009 affect `>=0.3.6,<0.3.47`, patched `>=0.3.47`; GHSA-wcg3-cvx6-7396 affects `>=0.1.0,<0.2.0` and `>=0.2.7,<0.2.23`, patched `0.2.23`; RUSTSEC-2020-0071 has patched `>=0.2.23` and explicitly unaffected `0.2.0`–`0.2.6` (other older versions affected).

## getrandom

- **Release:** `=0.4.3`, latest, 2026-06-17; Rust 1.85; MIT OR Apache-2.0.
- **Features:** defaults off, no additional features: `getrandom::fill` obtains OS random bytes and reports failure; `sys_rng` is for the optional `SysRng` trait interface, not `fill`. Generate a sufficiently long random token and fail closed on error.
- **Advisories:** none found in either named database on 2026-11-29.
- **Health:** [rust-random/getrandom](https://github.com/rust-random/getrandom), rust-random, 2026-06-17; releases January–June across maintained branches; roughly 903 million downloads, 5 open issues.
- **Alternative:** reading `/dev/urandom` with `std::fs` is Unix-specific and does not carry forward to Windows; use the platform abstraction. **Allowed:** troll.

## Not added, and why

- **Errors:** hand-write `Display`, `Error`, and appropriate conversions for the small number of public error types; `thiserror` saves boilerplate but adds a direct derive dependency. Revisit if error complexity warrants it.
- **Assets:** `include_str!` and `include_bytes!` embed known files without an asset crate. **Terminal:** `std::io::IsTerminal` plus the specified `NO_COLOR` and explicit override policy needs no detection crate.
- **Locks:** `std::fs::File::lock` has been stable since Rust 1.89. It blocks and may be advisory or mandatory; interactions with reads/writes and non-lockholders are platform-specific. Re-locking the same handle or a clone has unspecified behavior and can deadlock; inherited or duplicated handles keep the lock until all are closed or it is explicitly unlocked. It currently maps to Unix `flock` and Windows `LockFileEx`, subject to change. Windows append-only handles cannot be locked; a file not open for writing has unspecified error behavior. Use a stable separate lock file across registry replacement and `try_lock` with a bounded wait for the specified timeout. No locking crate is needed.
- **Signal forwarding:** Tokio `signal` and `process` safely receive signals and manage children without unsafe application code, but `Child::kill` sends SIGKILL on Unix, not the received SIGTERM or SIGINT. `nix` offers safe Unix signal APIs; `libc` calls require unsafe application code; `signal-hook` handles receipt but does not by itself provide faithful child-directed forwarding. A direct nix dependency would be necessary for an explicit safe Unix send unless another safe mechanism is selected. However the project AGENTS rule says never signal a process from troll's code, and plan D7 says never stop or kill a process; task 2.3 asks to forward signals. The brief describes an own-child exception that those rules do not state. Do not add nix or implement forwarding until the coordinator reconciles this conflict; keep Linux-specific handling outside troll-core. Terminal process-group delivery can also produce duplicate signals if forwarding is added without a designed process-group policy.
- **Tests:** use `std::env::temp_dir`, atomic `create_dir` with unique names and a guard that removes only directories created by that test; explicitly handle collisions and cleanup failures. `tempfile` offers robust automatic handling but adds a direct dependency. Use `std::process::Command` and `env!("CARGO_BIN_EXE_troll")` in Cargo integration tests; `assert_cmd` is convenience rather than a requirement.
- **HTTP middleware:** axum `middleware::from_fn` or `from_fn_with_state` can check the exact Host allowlist on every request and the session token on each mutation. Neither `tower` nor `tower-http` needs to be direct; they may be transitive. Avoid enabling unneeded HTTP/2: the supplied advisory data includes RUSTSEC-2026-0258 for h2 before 0.4.16, so audit any resolved h2 if another feature enables it.
- **schemars:** rmcp's re-export supplies tool schema derives; do not add a separate direct dependency unless integration shows it necessary. `toml_edit`, `basic-toml`, `chrono`, `jiff`, `nix`, `libc`, and `signal-hook` are alternatives discussed above, not approved direct dependencies.

## Vendored: setup wizard

- Source: `github.com/michelabboud/rust-setup-wizard` (private upstream), crate `setup-wizard-core`
- Tag: `v0.1.4`, commit `34f929fcb2994c237601dda0218f04819a7a0619`
- Its `[dependencies]` table is empty: vendoring it adds no third-party crate.
- Licence for the copy: MIT, by the author's grant recorded in ADR 0003.
- The copy itself and its `PROVENANCE.md` are plan task 3.4, not this task.

## Could not verify

- The initial review did not build rmcp. The 2026-11-30 implementation addendum records the feature combination, schema derive and resolved lockfile audit.
- The exact minimal combined Tokio feature set for the eventual implementation is conditional on its runtime and API choices; the listed set is a documented starting point, not build-verified.
- Faithful child signal forwarding cannot be prescribed as permitted until the conflicting project rules and task acceptance are reconciled.

## Sources

- Coordinator-supplied crates.io API facts, fetched 2026-11-29; coordinator-supplied GitHub Advisory Database and RustSec advisory-db facts, fetched 2026-11-29. Database locations: https://github.com/advisories and https://github.com/rustsec/advisory-db. No direct crates.io request was made in this lane.
- Repositories linked in the crate sections above, read 2026-11-29.
- https://docs.rs/crate/clap/latest/features
- https://docs.rs/crate/toml/latest/features
- https://docs.rs/crate/tokio/latest/features
- https://docs.rs/crate/axum/latest/features
- https://docs.rs/crate/rmcp/latest/features
- https://docs.rs/rmcp/3.9.0/rmcp/
- https://docs.rs/rmcp/latest/rmcp/
- https://github.com/modelcontextprotocol/rust-sdk/blob/main/crates/rmcp/README.md
- https://docs.rs/time/latest/time/
- https://docs.rs/getrandom/latest/getrandom/
- https://docs.rs/getrandom/0.4.3/getrandom/fn.fill.html
- https://docs.rs/axum/latest/axum/middleware/fn.from_fn.html
- https://docs.rs/tokio/latest/tokio/process/struct.Child.html
- https://docs.rs/tokio/latest/tokio/signal/index.html
- https://docs.rs/nix/latest/nix/sys/signal/fn.kill.html
- https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html
- https://doc.rust-lang.org/std/fs/struct.File.html#method.lock
