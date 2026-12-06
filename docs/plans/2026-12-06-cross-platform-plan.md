# Cross-Platform Port Plan (macOS & Windows)

- **Status:** Completed and released in `v0.3.0` (`2026-12-06`), verified across Linux, macOS, and Windows GitHub Actions CI + live platform QA (`platform_qa.rs`, `live_bind.rs`).
- **Authority:** Follows `docs/plans/2026-11-29-troll-plan.md` (section 3, Phases 6 and 7) and ADR 0004 (strict signal boundary).
- **Constraint:** Zero platform-specific code in `troll-core`. Keep `unsafe_code = "forbid"` across the workspace and add zero new dependencies unless explicitly vetted.
- **Separation rule:** All OS-specific source files live in dedicated per-OS modules (`linux.rs`, `macos.rs`, `windows.rs`, `unsupported.rs`, plus shared `unix.rs` and OS-agnostic parser modules tested on every host).

## Milestone 1 — Cross-Platform Architecture Refactor (Linux parity)
1. **`troll-core` portability without `#[cfg]`:**
   - Add `Store::without_dir_sync` (default `sync_dir: true` for POSIX; `false` injected by Windows platform layer because Win32 rejects `File::open(dir)` + `FlushFileBuffers` for non-admin users).
   - Add `Policy::excluded_ranges: Vec<RangeInclusive<u16>>` and `Refused::OsExcluded { port, range }` so OS-reserved port blocks (Windows WinNAT / Hyper-V) are excluded from `lease`, `lease_group`, `reserve_app`, `add_components`, and reported by `check`/`explain`/`doctor`.
2. **`troll-probe` OS separation (`SystemProbe`):**
   - Expose `SystemProbe` as the platform-selected concrete probe type (retaining `LinuxProbe` on Linux for `with_proc_root` tests).
   - Move Linux-specific `/proc/<pid>/cgroup` reading out of `service.rs` into `linux.rs` (`service_unit(pid)`).
   - Add `excluded_ranges(&self)` and OS-specific `third_party_defaults()` to `troll-probe`.
   - Replace `LinuxProbe` references in `crates/troll/src/` with `SystemProbe`.
3. **`crates/troll/src/platform` and `setup` separation:**
   - Keep `crates/troll/src/platform.rs` as the thin facade holding ADR 0004's sole `forward_stop_signal_to_own_child` function (`signal_boundary.rs` stays strict), delegating to `platform/{unix,linux,macos,windows}.rs`.
   - Lock `.setup.lock` regular files instead of directory handles so setup locking works on Linux, macOS, and Windows.
   - Split `crates/troll/src/setup/` into `mod.rs`, `plugins.rs`, `systemd.rs` (Linux), `launchd.rs` (macOS), and `scheduled_task.rs` (Windows).

## Milestone 2 — macOS Port (Phase 6)
1. **`crates/troll-probe/src/macos_parse.rs` (compiled & tested on all OSes):**
   - Parse `lsof -nP -iTCP -sTCP:LISTEN -F pcnTu`, `lsof -nP -a -p <pids> -d cwd,txt -F pfn`, `sysctl -n net.inet.ip.portrange.first` / `.last`, `kern.bootsessionuuid`, and `ps -o lstart=` / `ps -o etime=`.
2. **`crates/troll-probe/src/macos.rs` (`#[cfg(target_os = "macos")]`):**
   - Implement `SystemProbe`, `ListenerProbe`, `ListenerCheck`, `ProcessCheck`, `service_unit`, and macOS `third_party_defaults` (`com.docker.*`, `mDNSResponder`, `rapportd`, `ControlCenter`, `AirPlayXPCHelper`, `qemu-system-*`, `adb`).
3. **`crates/troll/src/platform/macos.rs` & `crates/troll/src/setup/launchd.rs`:**
   - Paths under `~/Library/Application Support/troll` (honoring explicit `XDG_*` overrides).
   - `troll setup service` writes `~/Library/LaunchAgents/io.troll.serve.plist` (XML-escaped, atomic hard-link/rename, `launchctl bootstrap` / `bootout` instructions), unit-tested on all OSes.

## Milestone 3 — Windows Port (Phase 7)
1. **`crates/troll-probe/src/windows_parse.rs` (compiled & tested on all OSes):**
   - Parse `netstat -ano -p TCP` & `TCPv6`, `netsh int ipv4/ipv6 show excludedportrange protocol=tcp`, `netsh int ipv4 show dynamicport tcp`, and PowerShell/CIM process + OS boot-time JSON.
2. **`crates/troll-probe/src/windows.rs` (`#[cfg(target_os = "windows")]`):**
   - Implement `SystemProbe`, `ListenerProbe`, `ListenerCheck`, `ProcessCheck`, `excluded_ranges`, `boot_id`, `process_start_time`, and Windows `third_party_defaults` (`wslrelay.exe`, `vpnkit.exe`, `com.docker.*`, `qemu-system-*`, `adb.exe`, `System`, `svchost.exe`).
3. **`crates/troll/src/platform/windows.rs` & `crates/troll/src/setup/scheduled_task.rs`:**
   - Paths under `%APPDATA%\troll` (config/data) and `%LOCALAPPDATA%\troll` (state); `Store::without_dir_sync`; `tokio::signal::ctrl_c` service shutdown; stderr cloning via `stderr` handle.
   - `troll setup service` writes a Windows Task Scheduler XML definition (`troll-serve-task.xml`) under the config directory and prints the non-elevated `schtasks /Create /TN TrollServe /XML ...` command, unit-tested on all OSes.
4. **Excluded-range awareness:** surface Windows `excluded_ranges()` in `troll doctor`, `troll check`, `troll explain`, `troll lease`, and `troll app reserve`.
5. **Cross-compilation check:** verify `cargo check --workspace --target x86_64-pc-windows-gnu --locked` passes cleanly on Linux.

## Milestone 4 — 3-OS GitHub Actions CI, Release Workflow & Docs
1. `.github/workflows/ci.yml`: `ubuntu-latest`, `macos-latest`, `windows-latest` running `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked`.
2. `.github/workflows/release.yml`: triggered **only on `v*` tags**, building and attaching Linux, macOS (arm64 + x86_64), and Windows (x86_64) binaries + `SHA256SUMS.txt`.
3. Update `README.md`, `ARCHITECTURE.md`, `RUNBOOK.md`, `docs/llm-guide*.md`, `CHANGELOG.md`, `PROGRESS.md`, `HANDOFF.md`.
