# Signal-forwarding dependency vetting — 2026-11-30

Use `rustix = "=1.1.6"` in the binary on Unix with defaults disabled and
`std`, `process`, and `termios` enabled. It provides a typed child PID,
one safe call to signal that process, and safe terminal and process-group
queries. Tokio `=1.54.1` handles signal receipt. Its features for this task
are a subset of those in the [workspace vetting report](2026-11-29-dependency-vetting.md).

| Candidate | Stable release and maintenance | Minimum Rust and licence | Linux lockfile additions beyond Tokio |
|---|---|---|---|
| [rustix](https://github.com/bytecodealliance/rustix) | 1.1.6, released 2026-10-27, about 405 million recent downloads | 1.65, Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | `rustix`, `bitflags 2.13.2`, `linux-raw-sys 0.12.1` |
| [nix](https://github.com/nix-rust/nix) | 0.32.0, released 2026-11-14, 0.31.4 backport on 2026-11-17, about 275 million recent downloads | 1.69, MIT | `nix`, `bitflags 2.13.2`, `cfg-if 1.0.5`, `cfg_aliases 0.2.2` or compatible. It shares `libc 0.2.191` with Tokio. |

Both expose the required safe APIs and have recent releases. Rustix adds three
packages to the Linux resolution and nix adds four. Rustix's
`kill_process` takes a concrete `Pid` and the exact `Signal` to deliver.
The API distinguishes a single process from a process group.

## Advisory results

- **Rustix 1.1.6** is outside the affected ranges of GHSA-c827-hfw6-qwvm
  (`fs::Dir` with the Linux raw backend, fixed in 0.35.15, 0.36.16, 0.37.25,
  and 0.38.19 within their respective affected branches). It contains the
  fix for RUSTSEC-2026-0486 / GHSA-jh2m-fhpj-3vr7 (zero-length buffers in
  extended-attribute functions, affected `>=1.0.0,<1.1.6`). This use leaves
  the `fs` feature disabled.
- **Nix 0.32.0** is outside the affected ranges of GHSA-76w9-p8mg-j927 /
  GHSA-wgrg-5h56-jg27 / RUSTSEC-2021-0119 (CVE-2021-45707,
  out-of-bounds write in `getgrouplist`). The affected branches are
  `>=0.16.0,<0.20.2`, `>=0.21.0,<0.21.2`, and `>=0.22.0,<0.22.2`.

Release, dependency, and advisory facts come from the coordinator's
2026-11-30 appendix, fetched from crates.io, the GitHub Advisory Database,
and RustSec. The comparison covers the supplied advisories for the direct
candidates.
