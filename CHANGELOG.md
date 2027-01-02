# Changelog

## 0.10.1 — 2027-01-02

Includes the 0.10.0 source checkpoint, which was never released.

- Inspect other visible Linux network namespaces with `troll namespaces`.
  Host allocations remain independent.
- Use `troll serve --private` for an additional loopback login.
- Preserve supervised allocations through durability warnings for cleanup,
  guard registry updates and serialize init configuration publication.
- Bound MCP requests and diagnostic queues. Reject malformed calls earlier.
- Distinguish duplicate sockets and review replacement claims. Lease
  receipts include holder and start time. Setup refuses linked package paths.
- Restore Windows Clippy checks by placing the platform helper before test modules.

Changes to check when upgrading:

- The HTTP API answers 403 to `GET` and `HEAD` requests under `/api/` that
  carry a foreign `Origin`, or a `Sec-Fetch-Site` other than `same-origin`
  or `none`.
- On Linux, `troll with` refuses before allocating when its launcher blocked
  SIGINT, SIGTERM or SIGHUP.
- `troll with` queues its diagnostics. With `--json`, a `diagnostics_dropped`
  event reports any that were dropped.
- `troll mcp` rejects duplicate JSON keys and an explicit `null` for
  `arguments`, `requestState` or `inputResponses`. It accepts at most 16
  outstanding requests and 256 `used_by` entries per call.
- On Unix, registry files that troll creates have mode 0600. Existing files
  keep their mode.
- Git project detection requires a valid `HEAD` with `objects` and `refs`.
- On Linux, when the default app range overlaps the lease range, the derived
  replacement starts at or above `ip_unprivileged_port_start`. A configured
  `app_range` is unchanged.

## 0.9.3 — 2026-12-31

Skill commands show detected clients by default. Add `--all` to include
supported clients without changing write targets. Human terminals group
the results by launcher detection. Scripts can use `--all --json` to
keep the previous full result set. The list now includes `detected`.

## 0.9.2 — 2026-12-30

List supported clients with `troll skills list`. Install and upgrade the shared
skill once across compatible CLIs and desktop agents. Use a named host and
`--skills-dir` for a custom profile or local export. Review `skills status`
before using automatic selection or the expanded `--host all`. Skill paths
containing parent components are rejected before Windows can simplify them.


## 0.9.1 — 2026-12-29

The dashboard shows unclaimed listeners alongside applications, even on
an empty registry. Review detected details when claiming a port and choose
an editable name for supported services. On phones, competing edits show
saved and draft names together. Reactivation keeps replacement ports and
recheck actions visible. The selected navigation item has stronger contrast.
No registry migration is needed to upgrade.

## 0.9.0 — 2026-12-29

Run `troll skills status`, `troll skills install` and `troll skills upgrade`
for standalone Codex and Claude Code skills. Use `--host` to choose a client.
Troll leaves plugin and MCP registrations unchanged.

Configuration saves and skill upgrades retain displaced files. Service
startup checks systemd identity and pins the registry path. Supply a unique
`--request-id` to recover a lease or stack after a lost reply. The console
does this automatically within the same form and can now confirm large
sweeps without raising the HTTP limit. Registry schema 3 is unchanged.
This release includes the 0.8.1 macOS discovery fixes.

## 0.8.3 — 2026-12-29

Keep the displaced skill file after an upgrade so late editor saves remain
recoverable.

## 0.8.2 — 2026-12-29

Install or upgrade standalone Codex and Claude Code skills with automatic
host detection. Protect concurrent configuration edits and check service
identity. Retry allocations with a request ID after a lost response and
confirm large sweeps with a bounded preview tag. Registry schema 3 remains
unchanged.

## 0.8.1 — 2026-12-28

On macOS, a warning from lsof or a failed protocol scan no longer hides
the registry or other observed listeners in the console. Keep using Claim
and Edit during a partial scan. Missing observations are unknown. Visible
launchd jobs can supply a label for an otherwise unidentified listener.
Allocation and sweep checks stay strict. Registry schema 3 is unchanged.

## 0.8.0 — 2026-12-28

Use the reviewed tag when releasing a lease or stack from the command
line or MCP. The console now distinguishes addresses sharing a port,
prevents whole-app release while other projects depend on it and avoids
asking twice about the same sweep preview. See the 0.7.1 checkpoint
below. Registry schema 3 is unchanged.

## 0.7.1 — 2026-12-28

- Check a reviewed lease or stack tag when releasing with the CLI or
  MCP. Keep the original lease timestamp for single-lease release.
- Distinguish addresses on the same port and protocol with a reviewed
  tag, including console edits, releases and lease renewals.
- Explain and block whole-app release when another project depends on
  a member. Avoid repeat confirmation of an unchanged sweep preview.

## 0.7.0

Renew the stack you reviewed, even when another client can change it
between review and submission. The console checks every stack renewal.
Command-line, MCP and HTTP clients can opt in with the group tag.
Refresh and review again on a stale response.

This release includes the 0.6.1 changes below. Clients restoring from
History must send an empty JSON object. The registry stays on schema 3.

## 0.6.1 — 2026-12-27

- Renew a reviewed stack with `--if-tag` on the command line, `if_tag`
  over MCP or `If-Match` over HTTP. The console always checks the tag.
  Review the current members again when a concurrent change invalidates it.
- Send `{}` as JSON to Restore. Other shapes and extra fields now fail
  before recovery. Snapshot applies list and drift filters to those
  sections while retaining the full app and zone inventories.
- Search the detailed views by the documented fields. Hidden paths and
  implicit protocol names no longer produce unexplained matches.
- Read Windows port ranges by table structure across translated labels.
  An incomplete address-family query still blocks allocation.
- Run both Chromium suites in CI and limit retries for busy Linux test
  executables to failed fixture launches.

## 0.6.0 — 2026-12-26

This release combines the 0.5.1–0.5.3 checkpoints below. Check and
Restore now account for operating system exclusions. Sync rejects
conflicting declarations and protects multiline environment values.
The console distinguishes likely links, wraps narrow views and shows
failed History reads. No registry schema migration is required.

## 0.5.3 — 2026-12-26

- Refuse new pinned sync components when the protocol’s OS exclusions
  are unknown. Existing matching claims remain inspectable.
- Keep Linux CLI inspection fixtures separate from host container runtimes.

## 0.5.2 — 2026-12-26

- Reject incomplete socket reports during setup. Check operating system
  exclusions before reporting a free port or restoring a lease.
- Show History read failures, retry safely and review changed recovery
  entries again. Distinguish TCP and UDP actions on the same port.
  Report requested tabs because the browser may block them.
- Match container metadata by host address, protocol and port. Limit
  waiting for optional Docker and Podman metadata to 750 ms.
- Validate sync previews and reject explicit conflicts with existing
  claims. Preserve multiline values, line endings and inline comments
  when updating environment files.
- Verify downloaded binaries before replacing a working installation.

## 0.5.1 — 2026-12-26

- The console labels inferred web links **Likely**, including in Info
  and grouped actions. Configured links keep their scheme and path.
- Long service badges and screen navigation wrap on narrow screens.

## 0.5.0 — 2026-12-20

This release combines the 0.4.2–0.4.6 checkpoints below. It adds the
application dashboard, component parking, separate API and MCP controls,
embedded Swagger UI, service management and the managed upgrade command.

**Compatibility.** Upgrade every client sharing the registry before parking.
The first park changes the registry to schema 4. Back up the registry first.
Parking keeps component settings and frees reservations. Processes continue
running. Review replacement ports and update application settings if needed.

**Rust API changes.** In `troll-core`, pass a listener snapshot callback as
the first argument to `restore_history`. Sweep approvals and skipped entries
now use `(port, protocol, bind, leased_at)`. HTTP sweep requests default to
TCP when the protocol is omitted. Restoring a lease refuses occupied ports.
Recovery history is saved before removals. If a registry write fails, check
the registry before retrying because history may contain an extra entry.

## 0.4.6 — 2026-12-20

- Use Serde 1.0.230 in fresh builds after 1.0.229 was yanked.
- Simplify macOS LaunchAgent and uptime checks to satisfy Clippy.

## 0.4.5 — 2026-12-20

- Restore application and claim filters, collapsible groups, issue summaries,
  multi-interface selection and purpose-specific registry panels.
- Keep system listeners read-only and explain checks by address and protocol.
- Add a mobile drawer, independent appearance and accent controls, refresh
  settings, twelve tool cards, service log filtering and platform guides.
- Browse API operations, policy status and downloadable OpenAPI inside the
  workspace. Swagger UI remains at `/docs`.

## 0.4.4 — 2026-12-20

- Restore About with installation choices, version copying, feedback links
  and expandable verification and upgrade instructions.
- Group Web interfaces by application with collapsible rows, port controls,
  and previews for parking, reactivation and release.

## 0.4.3 — 2026-12-20

- Add managed CLI upgrades for Cargo, Homebrew and standalone installations,
  with backups, service health checks and rollback on activation failure.
- Show upgrade commands in About and use stable Homebrew service paths.

## 0.4.2 — 2026-12-20

- Group claims and leases by application with cards, filters, bulk actions,
  local listener refresh and an explicit web check for owned HTTP services.
- Save parked components with registry schema 4 and review replacement
  allocations before reactivation from the dashboard, CLI or HTTP API.
- Set independent HTTP and MCP permissions, browse embedded Swagger UI at
  `/docs` and inspect the running binary's command reference.
- Review user-service setup and lifecycle commands for Linux, macOS and
  Windows, including an optional Windows service wrapper.

## 0.4.1 — 2026-12-11

### Security

- Updated serde_json from 1.0.154 to 1.0.157 for:
  - RUSTSEC-2026-0650: Parsing Value from untrusted input can overflow stack.
  - RUSTSEC-2026-0649: Deserializing RawValue from Map skips JSON validation.
  - RUSTSEC-2026-0659: Deserialization of `bool` in a map key can produce non-UTF-8 error message.

## 0.4.0 — 2026-12-06

### Added

- **Full UDP protocol support (Schema 3, ADR 0020)** across all three operating
  systems (Linux `/proc/net/udp*`, macOS `lsof -iUDP`, Windows `netstat -p UDP`
  / `UDPv6` + `netsh` excluded UDP port ranges) and all four surfaces:
  - **`troll-core`:** `Protocol::Tcp` / `Protocol::Udp`, Schema 3 (seamlessly
    reading schemas 1–3 and upgrading on write, with TCP entries omitting
    `protocol` for clean TOML and preserved TCP entry tags), protocol-aware
    bindings `(port, protocol, bind)` allowing TCP and UDP to coexist on the
    same port number, optional protocol-scoped red zones, and
    `Policy::excluded_udp_ranges`.
  - **CLI:** `--proto tcp|udp` on `claim`, `edit`, `lease`, `lease-edit`,
    `renew`, `release`, `check`, `explain`, `with`, and `zone add|edit`;
    `--proto all|tcp|udp` and `--include-ephemeral-udp` on `list` (hiding
    unregistered ephemeral-range UDP sockets by default while always showing
    claimed/leased UDP ports); and `/tcp` or `/udp` suffixes in `troll app
    reserve|add --components`.
  - **HTTP API, MCP & Web Console:** protocol query/body fields across all
    endpoints and MCP tools, Protocol filter selector, `UDP` badge pills, and
    protocol selectors in Claim, Lease, and Zone modals.
- **Passive read-only Docker / Podman container attribution**
  (`crates/troll-probe/src/container.rs`): when a container proxy listener
  (`docker-proxy`, `com.docker.*`, `wslrelay`, `rootlessport`) or unowned root
  listener is detected, Troll passively inspects published ports via `docker ps`
  / `podman ps` (read-only, zero subprocesses otherwise, degrading silently if
  unavailable) and surfaces container name, image, runtime, and compose project
  in `list`, `check`, `explain`, JSON/HTTP/MCP output, and the web console Info
  modal.
- **Declarative `troll.toml` sync and atomic `.env` writer**
  (`crates/troll/src/commands/sync.rs`, `crates/troll/src/commands/app.rs`):
  - `troll sync [--file PATH] [--dry-run] [--write-env PATH] [--json]`
    idempotently reserves missing TCP/UDP app components from `troll.toml` in
    one atomic locked update without touching existing claims or running
    processes.
  - `troll env <app> --write <path>` atomically updates matching
    `PORT_<COMPONENT>=...` lines in place (preserving comments, blank lines,
    `export ` prefixes, CRLF endings, and unrelated variables), appends missing
    entries, and refuses symlinks or directories.
- **Linux ARM64 (`aarch64-unknown-linux-gnu`) support & release automation:**
  - Added `ubuntu-24.04-arm` (`aarch64-linux`) to `.github/workflows/release.yml`
    and `scripts/install.sh`.
  - `.github/workflows/release.yml` now generates updated Homebrew (`troll.rb`)
    and WinGet manifests with exact release SHA-256 checksums and includes an
    automated crates.io publish job when `CARGO_REGISTRY_TOKEN` is configured.
- **One-liner installers and package manifests** (`scripts/install.sh`,
  `scripts/install.ps1`, `Formula/troll.rb`, `packaging/winget/`):
  - SHA-256-verified POSIX shell installer for Linux (`x86_64` / `arm64`) and
    macOS (`arm64` / `x86_64`, clearing quarantine automatically).
  - SHA-256-verified PowerShell installer for Windows (`x86_64`).
  - Homebrew formula (`Formula/troll.rb`) and WinGet 1.6 portable manifests in
    `packaging/winget/`, verified live across all three OS CI runners.
- **Local Markdown link and anchor checker** (`scripts/check_links.py`, closing
  `BACKLOG.md` row 77): stdlib-only Python verifier wired into `just ci` and
  `.github/workflows/ci.yml`.
- **Live 3-OS UDP + `sync` + `env --write` QA** in
  `crates/troll-probe/tests/live_bind.rs` and `crates/troll/tests/platform_qa.rs`.

### Fixed

- **MCP tool descriptions (`BACKLOG.md` row 85):** updated four MCP tool
  descriptions in `crates/troll/src/mcp.rs` to recommend the scoped console/HTTP
  sweep or `troll sweep --dry-run` instead of bare `troll sweep`.
- **Console form accessibility & confirmation copy (`BACKLOG.md` rows 111–112):**
  moved form field `<small>` hints outside `<label>` via `aria-describedby` in
  `crates/troll/web/actions.js` and removed the misleading `"Your draft is still
  in the form."` sentence from confirmation dialogs.

## 0.3.2 — 2026-12-06

### Changed

- **Dedicated crates.io READMEs** (`crates/troll/README.md`,
  `crates/troll-core/README.md`, `crates/troll-probe/README.md`): replaced the
  shared relative-path root README on crates.io with per-crate narrow-column
  READMEs using absolute raw GitHub image URLs, absolute doc links, bullet
  lists (no multi-column tables or Mermaid blocks), and explicit cross-links
  between `troll`, `troll-core`, and `troll-probe`.

## 0.3.1 — 2026-12-06

### Added

- **crates.io packaging and publication** (`troll-core`, `troll-probe`, `troll`):
  staged embedded LLM guides and Claude/Codex plugin manifests inside
  `crates/troll/embedded/` (guarded by byte-equality tests against `docs/` and
  `integrations/`), pinned workspace crate versions, and enabled `cargo install
  troll --locked`.

### Fixed

- **Interactive `troll init` background service prompt on macOS & Windows**
  (`crates/troll/src/wizard/mod.rs`): enabled the background-service and
  activation prompts on macOS (`launchd` user agent plist) and Windows (Task
  Scheduler XML), and added `platform_init_yes_with_service_qa` to
  `crates/troll/tests/platform_qa.rs`.

### Changed

- **Documentation & embedded guides synced for Linux, macOS, and Windows**
  (`README.md`, `RUNBOOK.md`, `docs/guides/json-output.md`, `docs/llm-guide.md`,
  `docs/llm-guide-full.md`, `integrations/*/skills/troll/SKILL.md`,
  `docs/plans/2026-12-06-cross-platform-plan.md`): added prebuilt GitHub
  Releases download instructions (including the macOS `xattr` quarantine note),
  documented macOS and Windows config/state paths, ephemeral/excluded range
  inspection commands, `launchd` and Task Scheduler `setup service` behavior,
  cross-platform `serve.status` tokens, and `OsExcluded` diagnostics across
  both embedded agent guides and skills.

## 0.3.0 — 2026-12-06

Cross-platform minor release over `0.2.8`, shipping full Linux, macOS, and
Windows support (`0.2.1`–`0.2.8`):

- **macOS & Windows support:** separated per-OS platform modules (`unix.rs`,
  `linux.rs`, `macos.rs`, `windows.rs`, `unsupported.rs`), zero-`unsafe` and
  zero-new-dependency `MacosProbe` (`lsof`/`sysctl`/`ps`/`id`) and
  `WindowsProbe` (`netstat`/`netsh`/PowerShell CIM with `CREATE_NO_WINDOW`),
  `launchd` user agent plist (`~/Library/LaunchAgents/io.troll.serve.plist`)
  and Windows Task Scheduler XML (`troll-serve-task.xml` via `schtasks`), and
  first-class Windows OS-excluded TCP port range handling (`OsExcluded`,
  `troll explain`, `troll doctor`).
- **Console & red zone polish:** running version badge in the console masthead
  (`0.2.1`), case-preserving red zone labels with lowercase canonical keys
  (`0.2.2`), and `troll.exe --help` house-help support on Windows (`0.2.6`).
- **3-OS CI, live platform QA & prebuilt releases:** GitHub Actions CI +
  live end-to-end platform QA (`platform_qa.rs`, `live_bind.rs`) verified
  across `ubuntu-latest`, `macos-latest`, and `windows-latest`, plus automated
  4-target `v*` binary releases (`x86_64-linux`, `aarch64-macos`,
  `x86_64-macos`, `x86_64-windows` with `SHA256SUMS.txt`).

## 0.2.8 — 2026-12-06

### Added

- **Cross-platform live end-to-end QA suite**
  (`crates/troll/tests/platform_qa.rs`, `.github/workflows/ci.yml`): exercises
  live OS listener detection (`check`, `explain`, `list --drift`, `claim`),
  `lease`/`renew`/`release`/`history restore`, real `troll serve` HTTP API +
  web console + `serve.status` verification via `troll doctor`, real `troll mcp`
  stdio JSON-RPC, and native `setup service` validation (`plutil -lint` on
  macOS, PowerShell `[xml]` on Windows, systemd unit check on Linux) across
  `ubuntu-latest`, `macos-latest`, and `windows-latest` in GitHub Actions CI.

### Fixed

- Added explicit `--repo "$REPO"` to `.github/workflows/release.yml`'s
  checkout-free `publish` job so `gh release create`/`upload` targets the
  repository reliably on `v*` tags.

## 0.2.7 — 2026-12-06

### Fixed

- Aligned the Windows `third_party` default assertion in
  `crates/troll-probe/tests/classify.rs` with `crates/troll-probe/src/windows.rs`.

## 0.2.6 — 2026-12-06

### Fixed

- **Windows `troll.exe --help` house help detection** (`crates/troll/src/help.rs`):
  `is_root_help` now matches both `Usage: troll [OPTIONS]` and
  `Usage: troll.exe [OPTIONS]` so Windows prints the styled house help banner
  and LLM section instead of falling back to raw clap usage.
- **Cross-platform test suite portability (macOS & Windows):**
  - Canonicalized `TestHome::new()` paths in `troll-core` tests so assertions
    match `Store`'s canonicalized paths on macOS (`/private/var`) and Windows
    (`\\?\C:\`).
  - Added macOS BSD `script -q /dev/null` PTY invocation in `tests/help.rs`,
    macOS `Library/Application Support` expectation in `tests/setup.rs`, and
    per-OS `third_party` / `USERPROFILE` assertions in `troll-probe/tests/classify.rs`.

## 0.2.5 — 2026-12-06

### Fixed

- **Cross-platform CI test portability (macOS & Windows):**
  - Added `.gitattributes` (`* text=auto eol=lf`) so embedded assets (`style.css`,
    `index.html`, `llm-guide*.md`, `SKILL.md`) preserve deterministic LF line
    endings on Windows checkouts.
  - Canonicalized expected paths in `commands::tests` and `commands::with::tests`
    for macOS (`/var` → `/private/var`) and Windows (`\\?\`) temp paths.
  - Validated macOS POSIX absolute paths (`starts_with('/')`) in
    `launchd::plist_contents` so cross-platform plist tests pass on Windows.
  - Added `--no-fail-fast` to `.github/workflows/ci.yml` `cargo test`.

## 0.2.4 — 2026-12-06

### Added

- **macOS support (Milestone 2)** (`crates/troll-probe/src/macos.rs`,
  `macos_parse.rs`, `crates/troll/src/setup/launchd.rs`,
  `crates/troll/src/platform/macos.rs`):
  - Zero-`unsafe`, zero-new-dependency listener and process probe built on
    `lsof`, `sysctl` (`net.inet.ip.portrange.*`, `kern.bootsessionuuid`),
    `ps -o lstart=`, and `id -u`, with pure OS-agnostic parser unit tests.
  - `troll setup service` renders and installs a `launchd` user agent plist
    (`~/Library/LaunchAgents/io.troll.serve.plist`) with XML escaping and
    optional `launchctl bootstrap` activation.
- **Windows support (Milestone 3)** (`crates/troll-probe/src/windows.rs`,
  `windows_parse.rs`, `crates/troll/src/setup/scheduled_task.rs`,
  `crates/troll/src/platform/windows.rs`):
  - Zero-`unsafe`, zero-new-dependency listener and process probe built on
    `netstat -ano -p TCP`/`TCPv6`, `netsh int ipv4/ipv6 show excludedportrange`,
    `netsh int ipv4 show dynamicport tcp`, and PowerShell CIM
    (`Win32_Process`, `Win32_OperatingSystem`) with `CREATE_NO_WINDOW`, plus
    pure OS-agnostic parser unit tests.
  - First-class OS-excluded TCP port range handling (Hyper-V / WinNAT blocks):
    skipped during lease and app allocation, refused with `OsExcluded` (exit 3)
    on explicit claims, surfaced in `troll explain` (`os_excluded_range`), and
    checked in `troll doctor` (`os excluded ranges`).
  - `troll setup service` writes a Task Scheduler XML definition
    (`troll-serve-task.xml`) with `LeastPrivilege`, `LogonTrigger`, and
    `RestartOnFailure` and prints/runs `schtasks /Create` and `/Run`.
  - Holder fallback now checks `TROLL_HOLDER`, `USER`, then `USERNAME`.
- **Cross-platform CI and release workflows (Milestone 4)**
  (`.github/workflows/ci.yml`, `.github/workflows/release.yml`):
  - 3-OS GitHub Actions CI matrix (`ubuntu-latest`, `macos-latest`,
    `windows-latest`) running `cargo fmt --check`, `cargo clippy --all-targets
    -D warnings`, `cargo test --workspace --locked`, and `node --check`.
  - Tag-only (`v*`) GitHub Release workflow building Linux `x86_64`, macOS
    `arm64` + `x86_64`, and Windows `x86_64` archives with `SHA256SUMS.txt`.

### Fixed

- Boxed `toml::de::Error` and `toml::ser::Error` inside `StoreError::Parse` and
  `StoreError::Serialize` (`crates/troll-core/src/error.rs`), keeping `Result`
  error sizes below Clippy's `result_large_err` threshold on Windows and
  reducing stack usage on all platforms.

## 0.2.3 — 2026-12-06

### Changed

- **Cross-platform architecture refactor (Milestone 1):**
  - Separated OS-specific code into dedicated per-OS modules:
    `crates/troll/src/platform/{unix,linux,macos,windows,unsupported}.rs` and
    `crates/troll/src/setup/systemd.rs`, keeping `platform.rs` as the thin
    facade holding ADR 0004's signal boundary.
  - Replaced `LinuxProbe` with platform-selected `SystemProbe` across the CLI,
    moved Linux `/proc/<pid>/cgroup` inspection out of `service.rs` into
    `troll-probe/src/linux.rs`, and moved `third_party` defaults per OS.
  - Added `Store::without_dir_sync` (so Windows avoids unsupported directory
    `FlushFileBuffers` without adding any `#[cfg]` code to `troll-core`) and
    `Policy::excluded_ranges` / `Refused::OsExcluded` for OS-reserved TCP port
    blocks.

## 0.2.2 — 2026-12-06

### Changed

- **Case-preserving red zone labels with lowercase canonical keys**
  (`crates/troll-core/src/validate.rs`, `zone.rs`, `crates/troll/web/`): red
  zone labels now allow uppercase ASCII letters (`[A-Za-z0-9._-]`, 1–64 chars)
  and preserve their display casing, while uniqueness checks, CLI/HTTP/MCP
  lookups, and console DOM anchor IDs match case-insensitively on the lowercase
  canonical key.
- **Documentation & embedded guides synced** (`README.md`, `ARCHITECTURE.md`,
  `docs/llm-guide.md`, `docs/llm-guide-full.md`, `docs/guides/command-line.md`,
  `docs/guides/console.md`, `docs/guides/json-output.md`, and bundled Claude
  Code / Codex `SKILL.md`): updated to document styled vs. plain CLI output,
  30-day removal history and restore (`troll history`, `troll_history`, HTTP
  history endpoints, console History screen), `troll explain`,
  `GET /api/v1/snapshot`, named `[pools]`, opt-in bounded `troll with
  --heartbeat`, passive service/file inspection, console version badge, and
  case-preserving red zone labels.

## 0.2.1 — 2026-12-06

### Added

- **Console version badge** (`crates/troll/web/index.html`, `style.css`,
  `crates/troll/src/serve/web.rs`): displays the running `troll` version
  (`v<CARGO_PKG_VERSION>`) in the masthead beside the brand mark.

## 0.2.0 — 2026-12-06

Minor release for Linux over `0.1.2`, shipping the redesigned multi-screen web
console (0.1.1) together with styled human/machine CLI output, 30-day removal
history and restore, passive service and directory file inspection, state-tinted
console cards and list rows, Extra Info copy actions, App `.env` copy and
multi-UI open, `troll explain`, `GET /api/v1/snapshot`, named `[pools]`, Git
worktree and `troll serve` attribution, and opt-in bounded `troll with
--heartbeat` (0.1.2). This commit updates only the version number and release
records.

## 0.1.2 — 2026-12-06

CLI styling, 30-day removal history and restore, passive service detection,
console UX upgrades, named lease pools, `troll explain`, atomic console
snapshots, Git worktree attribution, and optional bounded heartbeats for
`troll with`.

### Added

- **Human vs. machine CLI output** (`crates/troll/src/style.rs`, `help.rs`):
  terminal sessions get a styled `TROLL` banner, quick-start guidance, aligned
  ANSI tables, and semantic status colors (`list`, `doctor`, `check`, `explain`,
  `history`), while pipes, `NO_COLOR`, `TERM=dumb`, `--no-ansi-colors`,
  `TROLL_OUTPUT=plain`, `--json`, and detected agent environments emit clean raw
  text with zero ANSI escapes.
- **30-day removal history and restore** (`crates/troll-core/src/history.rs`,
  `crates/troll/src/commands/history.rs`): released claims, removed components,
  released apps, released leases/stacks, and swept leases are recorded
  atomically in `history.toml` under `registry.lock` for 30 days and can be
  inspected or atomically restored via `troll history [list|show|restore]`,
  `GET /api/v1/history`, `POST /api/v1/history/{id}/restore`, MCP
  `troll_history`, and the console's **History (30d)** tab.
- **Passive service identification and process file inspection**
  (`crates/troll-probe/src/service.rs`): identifies Web UIs, frontends,
  databases, caches, brokers, APIs, proxies, and containers passively from
  `/proc` metadata, cgroups, and bounded `package.json` reads without active
  network probing or reading `.env` files or command-line arguments. Lists
  service directory manifest/config files in JSON output and the console's
  **Info** modal.
- **Console visual and workflow upgrades** (`crates/troll/web/`): bridge-gate
  favicon and brand logo, state-driven card and list-row accents (live, silent,
  warning, danger, unregistered, history), service category icons and badges,
  new-tab **Open** links for configured and detected loopback web UIs, Extra
  Info modal with one-click copy buttons for URLs, ports, PIDs, paths, and
  tags, and App header **Copy .env** and **Open web UIs** actions.
- **`troll explain <port>`** (`crates/troll/src/commands/inspect.rs`): combines
  verdict, permanent claims, leases, live listeners, detected service identity,
  red zones, 30-day removal history, and a recommended next step in one view.
- **Atomic snapshot endpoint** (`GET /api/v1/snapshot`): returns `ports`,
  `drift`, `apps`, and `zones` from one registry load and one listener scan.
- **Named port pools** (`[pools]` in `config.toml`): allocate leases and stacks
  within named sub-ranges of `lease_range` via `troll lease --pool NAME`,
  `troll with --pool NAME`, HTTP `POST /api/v1/leases`, and MCP `troll_lease`.
- **Optional bounded heartbeat for `troll with`** (`--for DURATION`,
  `--heartbeat`): periodically renews the acquired lease or stack while the
  child runs, strictly capped at `lease_max` from the original `leased_at`,
  disabled by default.
- **Git worktree and self-service attribution**: linked Git worktree listeners
  resolve to their main repository name, and `troll serve`'s own live listener
  is classified as `ours` (`project: "troll"`).

## 0.1.1 — 2026-12-06

The console redesign lands on `main` (`docs/plans/2026-12-04-console-redesign-plan.md`,
phases 8–10); the redesign milestone review runs on this candidate.

- The console has a second screen, **Apps and local ports**, at
  `/?screen=apps` on the same page route, with Console and Apps links above
  the heading. It shows one section per project, holding the project's claims
  and its leases, with stacks grouped by their ID, and a **No claim** section
  for unregistered listeners. **Release app** appears only on a project in the
  `/api/v1/apps` member set and confirms that set; a project with only leases
  has no app-wide action. Back and Forward switch screens; while an action
  dialog is open, the switch waits until the dialog closes. A URL fragment
  names an entry or group heading to focus. When a filter hides that entry,
  the filters are cleared; a fragment that names nothing on the screen leaves
  them unchanged. Console app and stack groups have a **Show in Apps** link to
  the same group.
- Console layout fixes from the batch R2a review: in List, a focused row shows
  its full values on a panel over the rows below and keeps its height, and on
  narrow screens List rows show their full values; a lease's expiry pills come
  before its owners and zone links; in Cards a red zone's ranges have their own
  line; a failed refresh no longer outlines the Cards grid; and an entry's
  accessible name includes its bind when another entry has the same port.
- Console search and summaries: a search box matches port, service or purpose,
  project, component, stack, owner and process name together with every
  filter, and the page shows how many rows matched apart from the context rows
  kept for their groups; the summary tiles show claims, leases and sockets, a
  lease's under-five-minutes marker is counted apart from the two-hour
  expiring count, and a zero count is not shown as a warning. The page gains
  the cube wordmark, an isometric rack, a shadow-only card lift (a card no
  longer moves under the pointer), aligned List rows, reduced-motion and
  forced-colour rules, a labelled **Standalone leases** region, the bind in
  action and dialog names on a shared port, and **Release app** only for a
  project the apps read lists.
- Console fixes from the batch R2b review: a focused stack or app group
  heading keeps focus across a refresh; Back or Forward from a control on the
  screen being hidden moves focus to the main region; **Release app** and
  **Add components** keep focus on the same project across Back and Forward;
  `.bind` wraps anywhere, and the Cards port column is at most 9rem wide; a
  lease's expiry block comes before its listener state; the **Show in Apps**
  link's accessible name starts with "Show in Apps"; a project's Claims and
  Leases on the Apps screen are groups, not regions; and the Apps empty state
  reads "No projects."
- Console fixes from the batch R2c and R2d reviews: the **Listening now** tile
  no longer shows a "hold no claim" note; component Edit and Remove dialog
  titles name the port, with its bind on a shared port; the **Zone conflicts**
  tile is as tall as the tiles in its row; a zone conflict link names the bind
  on a shared port; and on the Apps screen a project's standalone leases are a
  group, not a region.
- Correction to 0.0.79 (2026-12-05): the palette test checks the table in
  [`docs/design/console-design-system/project/accessibility.md`](docs/design/console-design-system/project/accessibility.md),
  not `docs/design/console-redesign/README.md`.
- The console guide states what a shared-service release from the console
  sends (`force_shared=true`, after the confirmation lists the dependent
  projects), when the stale-edit refusal appears, what **Review draft on
  current version** and **Use current values** each do, that the save button
  stays disabled until one is chosen, and that an open claim edit keeps the
  title it opened with until a refused save reads the entry again.
- The console guide's claim walkthrough says **Open** is a link, that
  **Search** narrows **Listening with no claim** to the port, what the status
  reads after **Claim port**, why the claim is listed under **Services and
  single claims**, and under which key `troll list --json` lists it; the red
  zone, summary tile and lease timing rows state which zones block and which
  leases get **Expiring soon** and the warm meter.

## 0.1.0 — 2026-12-06

The first release: troll for Linux. The source is 0.0.93, which release gate
G2 passed (`docs/reviews/2026-12-05-gate-G2-second-run.md`); this version
changes only the version number and these records.

## 0.0.93 — 2026-12-05

Fixes for the focused re-check of 0.0.91 (release gate G2), which returned No
on two sentences the 0.0.91 sweep missed.

### Documentation

- `docs/handoffs/2026-12-01-console-phase-start.md` no longer states the
  host's free-space condition or how task 4.4's letter travelled between the
  maintainer's sessions.
- `docs/design/console-design-system/project/README.md` no longer describes
  the maintainer's registry. The gate G2 failed handoff no longer gives lane
  directory sizes or says a branch had been local only. A dangling "(below)"
  in the paused handoff is deleted.
- Correction to 0.0.91: its entry did not mention that it also deleted task
  4.4's status clause from `PROGRESS.md`. `PROGRESS.md` now records 4.4 as
  awaiting a response. `PLAN.md` records batch R1 as ruled. The gate G2 second
  run record carries a dated note on what 0.0.91 left.

## 0.0.92 — 2026-12-05

### Dependencies

- The pre-release dependency audit (`cargo audit`, 129 crates) found no
  vulnerability and two yanked transitive crates. `Cargo.lock` moves them to
  their patch releases: `sha2` 0.11.2 → 0.11.3 (through `rmcp`) and
  `pin-project-lite` 0.2.18 → 0.2.19 (through `axum`). No `Cargo.toml`
  changed.

## 0.0.91 — 2026-12-05

Fixes for the second run of release gate G2, which returned No at
`gate/0.0.90` on three documentation findings.

### Documentation

- The README no longer says the service token is never logged. The request
  log replaces the token's literal text only (security backlog S-010); the
  task 3.1 entry below no longer says "never logged" either.
- Two released entries in this file, a branch note, three handoffs, two
  design-system READMEs and the task 4.2 acceptance report no longer describe
  the maintainer's machine, its disk or processes, or local tooling.
- `RUNBOOK.md`: the restore step names the per-operation rule (ADR 0019) and
  no longer lists what a restore leaves in place.
- Plan decision D14 names all four places where the HTTP API checks something
  the command line or MCP cannot (planner patch).
- The dependency vetting record lists the binary crate as a `time` user.

### Tests

- The MCP both-lifecycles test refuses the three positional-array payloads
  (release `claim`, edit `changes`, app edit `changes`) on both lifecycles,
  with the registry unchanged.

## 0.0.90 — 2026-12-05

### Documentation

- Plan row 4.1 records the timing check built at 0.0.89 (planner patch).

## 0.0.89 — 2026-12-05

Release review (gate G2) finding 4: the 1,000-entry timing check the
maintainer approved for task 4.1 on 2026-11-29.

### Tests

- Added a timing check for loading a generated 1,000-entry registry and adding
  a lease in a locked update. The test checks both median timings and reloads
  the registry to verify the lease was saved.

## 0.0.88 — 2026-12-05

Follow-ups from the task deep review of 0.0.86, now recorded in
`docs/reviews/2026-12-05-task-R1-B12-deep-review.md`.

### Changed

- **`docs/guides/json-output.md`** states that a tagged single-lease deletion
  whose lease is gone returns `404 NotFound` before any tag comparison, and
  that a tagged stack deletion whose members are all gone compares the
  supplied tag with the empty set's tag and returns `412 Stale` when they
  differ. Two sentences were deleted: one saying when the group tag changes,
  one listing what a deletion leaves in place.

### Tests

- `filtered_port_listing_keeps_full_stack_group_tag`: a listing filtered down
  to one member of a two-member stack returns the same `group_tag` as the
  unfiltered listing.

## 0.0.87 — 2026-12-05

### Changed

- **`docs/plans/2026-11-29-troll-plan.md`**, a patch from the planner applied
  as written, replacing the earlier stale-rows patch: row 1.3's store wording
  (the first write publishes by hard link with no backup, later writes keep
  `.bak` and rename), row 3.2's section order (Apps, then "Services and single
  claims"), the section 8 rmcp note (built on 3.9.0, troll pins `=3.12.0`),
  and the HTTP API inventory's optional `If-Match` on `DELETE
  /api/v1/leases/{port}` and `DELETE /api/v1/lease-groups/{group}` (0.0.86).

## 0.0.86 — 2026-12-05

The three blocking findings of the console redesign's batch R1 deep review
that were also present on `main` are fixed here (record:
`docs/reviews/2026-12-05-console-redesign-R1.md` on the redesign line). The
lease and stack fix had its own deep review, which held.

### Fixed

- The console sends the reviewed lease or stack tag on release. Troll
  compares a supplied tag under the registry lock and refuses a mismatch
  with `412 Stale`. Stack replies include a tag for the full member set.
- The offline console palette guard reports the line of any unquoted `url()`
  token in the shipped stylesheet and continues to accept quoted URLs.

## 0.0.85 — 2026-12-05

### Changed

- **The two console screenshots are recaptured** with the 2026-12-05 palette,
  against a throwaway registry seeded with demo data and inside a private
  network namespace, so every claim, lease, listener and count in them is
  synthetic. `docs/assets/README.md` records how they were made and their
  hashes. This closes the screenshot part of gate G2's fifth finding.

## 0.0.84 — 2026-12-05

Gate G2's third finding is fixed. It is not ruled until the gate re-runs.

### Fixed

- **`troll import-legacy` reports old claims inside the lease range whose
  port has a listener**, as decision D6 requires. The classifier receives the
  configured lease range and the listener probe and checks each lease-range
  port once. Two new report categories: `live_lease_range_claims` (human:
  "Live listeners in the lease range") and `unknown_lease_range_claims`
  ("Unknown listener state in the lease range"), the second carrying the
  probe's error in `listener_check_error`. Each entry names the claim's source,
  port and project. Allocation still excludes those ports; no claim is moved or
  dropped. Documented in the command-line, JSON and both LLM guides.

## 0.0.83 — 2026-12-05

The troll plan is revised where gate G2 found it wrong about the code.

### Changed

- **`docs/plans/2026-11-29-troll-plan.md`**, a patch from the planner applied
  as written: the threat sketch (the Host allowlist's bare loopback names on
  port 80, the first write by hard link with no backup, the injection and
  token-redaction limits), decisions D4, D8, D12, D14, D15 and D17, the rmcp
  pin, the `unknown` lease state, the command summary, rows 4.1, 4.2, 4.8 and
  4.12, the manual checklist's per-operation registry resolution (ADR 0019),
  and the redesign line. Decision D6 is unchanged; the code is being brought
  to it (gate G2 finding 3). Row 4.1's 1,000-entry timing check is marked as
  awaiting the maintainer's decision.

## 0.0.82 — 2026-12-05

Gate G2's findings 5 (confirmed items) and 6 are fixed. They are not ruled
until the gate re-runs.

### Fixed

- **Release and field-clear guidance names `troll check PORT --json` or MCP
  `troll_check`.** Plain `troll check` does not print `used_by`, container or
  component, the fields those two operations need.
- **The registry's write path is described as it runs.** The first write
  publishes by hard link and creates no backup; later writes stage a backup and
  rename the new registry into place (`README.md`, `ARCHITECTURE.md`,
  `docs/llm-guide-full.md`).
- **`.env.example` lists the eight operator variables troll reads**:
  `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_DATA_HOME`, `HOME`, `NO_COLOR`,
  `TROLL_HOLDER`, `USER`, `GIT_CEILING_DIRECTORIES`.
- The JSON-RPC `-32602` statement in the JSON and full LLM guides carries the
  rmcp exception for explicit `null` arguments.
- `ARCHITECTURE.md` states when the console refreshes and that a stack renews
  and releases as a group.
- Three passages no longer describe the maintainer's machine or local tooling.

## 0.0.81 — 2026-12-05

Gate G2's second finding is fixed. It is not ruled until the gate re-runs.

### Fixed

- **Three nested MCP fields accept only a JSON object**, as their published
  input schemas already said: `troll_release`'s `claim`, `troll_edit`'s
  `changes`, and the `changes` of `troll_app`'s edit action
  (`crates/troll/src/mcp.rs`). A derived Serde struct also deserializes from a
  JSON array, so before this change a client could send these fields
  positionally, `force_shared` and `clear_used_by` included. The call now
  returns `InvalidRequest` with exit code 2 and leaves the registry and its
  backup unchanged. The error message does not repeat the submitted
  arguments. The published schemas are byte-identical.
- The HTTP API's object-only wrapper moved to `crates/troll/src/json_object.rs`
  and serves both surfaces; HTTP behaviour is unchanged.

## 0.0.80 — 2026-12-05

Gate G2's first finding is fixed. It is not ruled until the gate re-runs.

### Fixed

- **One store operation now works on one registry folder**
  (`crates/troll-core/src/store.rs`, ADR 0019). `Store::load` and
  `Store::update` resolve the configured registry home once, on entry, take
  `registry.lock` under the resolved path, and read, stage, replace and sync
  through that path for the rest of the operation. Before, every step joined
  the configured path again, so a symlink repointed during an update sent its
  staged files, backup replacement and registry replacement to another folder.
  A failure to resolve the home still names the path as configured; errors
  after resolution name the resolved folder. An absent home still loads as an
  empty registry.
- Two regression tests pause an update after the change and after the
  registry is staged, repoint the home, and check that the second folder's
  registry and backup are byte-for-byte unchanged. Both failed on the unfixed
  store and pass with the fix.

### Changed

- `RUNBOOK.md` states that each registry operation resolves the configured
  path once, when it starts, in the three passages that described per-access
  resolution.

## 0.0.79 — 2026-12-05

The first two console-redesign tasks land in the v0.1.0 candidate, at the
maintainer's instruction.

### Added

- **Six colour palettes in the shipped console** — three dark, three light —
  behind a `data-theme` attribute on the root element
  (`crates/troll/web/style.css`). With no explicit choice, the stylesheet
  selects a dark palette under `@media (prefers-color-scheme: dark)` for
  `:root:not([data-theme])` and a light one otherwise. There is no picker in
  the page yet; where an explicit choice is stored is ADR 0015.
- **A test module that measures every palette** (`mod palettes` in
  `crates/troll/src/serve/web.rs`, ADR 0016). It parses the embedded
  stylesheet's blocks, computes WCAG 2.x contrast for every text and
  operable-boundary pair in all six palettes, and checks that the measurement
  table published in `docs/design/console-redesign/README.md` still matches the
  stylesheet. It supersedes the single-palette test, which parsed the sheet
  with `split_once(":root {")` — a form that holds only while there is one
  light root and one dark media block.

### Changed

- **Every release confirmation in the console names what it removes**, and
  states that anything listening on the affected port keeps running
  (`crates/troll/web/actions.js`). Decision 7 forbids troll from stopping or
  signalling a process, and the word "Release" implies otherwise to a reader
  who does not know that. Interpolated values go through the existing
  `isolatedText` helper.
- The saved design system's `tokens.json`, `accessibility.md`, `bundle.css` and
  `ActionDialog` component are kept in step with the above.

### Decided

- **ADR 0018** records the maintainer's instruction to merge console tasks 8.2
  and 8.3 into the v0.1.0 candidate, against the coordinator's recommendation
  to hold them. It supersedes only the sentence in ADR 0017 that excluded an
  early partial merge; ADR 0017's release order stands for every remaining
  redesign task. The accepted ADR itself is not rewritten.

### Known gaps this introduces

- `docs/assets/console/console-light.png` and `console-dark.png`, published in
  `docs/guides/console.md`, were captured on 2026-12-04, before the palette
  change. Recapturing them needs `troll serve` against a fixture registry, so
  it is a task of its own, recorded in `BACKLOG.md`.
- Batch R1 is open and unruled with these two tasks in it. Neither was reviewed
  before landing; both owe their task-level deep review, and the batch owes its
  mechanical and deep review.

Gate: 26 suites, 541 passed, 0 failed, exit 0 — 537 before, and the four are
the five new palette tests minus the one superseded. Links: 202 local across
105 files, 0 broken. Measured before the build: load 0.85 on 28 cores.

## 0.0.78 — 2026-12-05

Documentation only. The release gate's verdict, the design canvas, and a
handoff written for a fresh session.

- **The v0.1.0 release gate (5.2 / G2) returned No**, and its record is
  `docs/reviews/2026-12-05-gate-G2-release-review.md`: six blocking findings,
  each validated against source by the coordinator before it reached the
  maintainer. Two are defects in source rather than documentation — the
  registry store re-resolving its configured home at every step of one
  transaction, and three nested MCP fields accepting a positional array where
  they advertise an object. No `v*` tag exists and none may be created until
  the gate passes.
- **The maintainer's design canvas is in the repository.** The current
  artboards are `docs/design/console-redesign/canvas-2026-12-05/`, brought onto
  `main` from the redesign line; the approved 2026-12-04 copies stay beside
  them unchanged. The three files were re-read from the live canvas on
  2026-12-05 and are byte-identical to the committed copy. The canvas's own
  address stays in the maintainer's local notes.
- **A handoff for a fresh session**,
  `docs/handoffs/2026-12-05-gate-G2-failed-handoff.md`: the exact commit state,
  all six findings with their file and line, what each fix needs, the five
  decisions owed by the maintainer, the branch and worktree inventory, and what
  batch F cost. `HANDOFF.md` is repointed to it and reduced to the pointer and
  three lines the repository layout asks for; the narrative it had accumulated
  now lives in the tape.
- `redesign/r1` is pushed.

## 0.0.77 — 2026-12-05

**Batch F is ruled.** The maintainer ruled it on 2026-12-05 on his stated bar —
source contradictions — after twelve focused re-reviews on the deep seat, every
finding validated against source first. Documentation only; this entry and the
records are the whole of it.

- The ruling is written into `docs/reviews/2026-12-05-batch-F-review.md` as a
  dated section that changes nothing above it: the pinned target `025ec36`, its
  base `367c22a`, the twenty fix commits in order, the reviews owed and
  settled, and what stays open with a `BACKLOG.md` row for each.
- **The ruling reaches `main` only.** The console redesign line `redesign/r1`
  was cut at `307bcfa`, inside this batch, so it inherits batch F as it stood at
  that cut and carries it until the fixes are reachable from it. The merge base
  confirms the cut point.
- Two of the maintainer's decisions from this batch are already conventions in
  the project's `CLAUDE.md`: troll's docs state troll's own behaviour and cite
  the systemd, git and path-resolution manuals rather than restating them, and
  a sentence that infers what the reader should conclude is deleted rather than
  reworded.
- The release gate (5.2 / G2) may now start. It owes a high deep review that
  re-reads the plan against reality, which is where the two recorded
  contradictions in the 2026-11-29 plan are due.

## 0.0.76 — 2026-12-05

Documentation only. The twelfth batch F review's findings, each validated
against source first. **Four of its nine were introduced by 0.0.75; five
predate batch F.** The newly-introduced count across this sequence is 8, 8, 3,
4 — the reduction the eleventh review expected. The five standing ones are
recorded rather than fixed: two are errors in the 2026-11-29 plan, due at the
release gate's high deep review, which re-reads the plan against reality.

- **Two facts about the registry path, which 0.0.75 ran together into one
  wrong one.** The `registry_home` setting is read once into the command
  context, so editing it reaches a running service on its next start, like
  every other setting. The path it already holds is re-resolved on every
  registry access, so a symlink repointed along that path redirects a later
  sweep with no configuration change at all. 0.0.75 called the second an
  exception to the first, which reads as editing the setting redirecting a
  running service.
- **The bind rule no longer claims anything about when a token exists.** A
  previous run's `serve.token` persists after shutdown. Validation accepts
  exactly `127.0.0.1` whatever the state directory holds, and runs before this
  invocation generates its session token.
- **The cleanup inventory lists every entry, not only regular files.** `find
  … -type f` skips a symlink, a directory and a socket, each of which the
  cleanup can still remove. It is `find -P "$verified_target" -print` now, with
  the omission named.
- **The counts for the surviving sweep summaries are gone.** Both the 0.0.74
  and 0.0.75 entries gave figures for how many places repeat the sweep's
  remove-and-keep contract, and both were wrong. A count that changes with
  every round is a claim each round has to re-verify; what the repetitions are
  for is stated without one.
- **The console handoff's never-list carries ADR 0004's exception.** Its
  absolute "never signal a process" contradicted the one documented case:
  `troll with` forwards a stop signal it received to its own child. Fixed
  regardless of round scope, because an orchestrator instruction that
  contradicts a project rule is not a scope question.
- Recorded in `BACKLOG.md` against gate G2: the plan's threat sketch
  understating the Host allowlist and calling the first registry write a
  rename, and decisions D8 and D17 giving the wrong app-range fallback
  ordering and promising release at exit where the code attempts it and can
  report failure. The shipped guides are right in every case; the plan is not.

## 0.0.75 — 2026-12-05

Documentation only. The nine blocking findings of the eleventh batch F review,
each validated against source first. **Three are facts the subtractive round
removed that operators and agents needed at the point of action** — the risk
that round carried, found by the review that was asked to look for it.

- **Restored: how a configuration replacement is published, and what a running
  service keeps.** Init reads an existing `config.toml` through any symlink and
  publishes the replacement at that entry by rename, and a service already
  running keeps the settings it loaded at launch — with the registry path as
  the exception, since every access resolves it again. The runbook had been
  left telling operators to preserve the file without saying either. The README
  now links there.
- **Restored: the omitted-field contract for MCP edits.** Every field of
  `troll_edit`'s `changes` object is optional, so an agent sends only what it
  is changing and the rest of the claim is left alone. The full guide's entry
  had lost that sentence; `troll_app` edits refer back to it.
- **Corrected: setup does not "write only five files".** It publishes to at
  most five package destinations, and it also creates a staging file beside
  each destination it writes and creates missing parent directories. Both
  guides also said a publication failure means earlier entries were already
  written; it can happen at the first destination.
- The recovery runbook and the acceptance plan each summarised which registry
  a sweep evaluates, both differently and both now superseded by the per-access
  rule they now point at. The short agent guide presented
  `ServiceIdentityUnknown` as an older-service case; the registry can be
  unknown for any version, since the status file omits `registry_home`
  whenever troll cannot resolve or represent that path.
- **The plan's threat sketch had two wrong claims, one of them a security
  claim.** It said a non-loopback bind is refused "unless a token is
  configured": `validate_bind` refuses any address but IPv4 loopback,
  unconditionally and before a token exists. It also said the API exposes
  process paths; listener replies carry the process ID and name.
- **The 0.0.74 entry overstated its own round**, in the way that round was
  meant to stop. Its "troll never signals or stops a process" is absolute and
  contradicts ADR 0004, the one exception: `troll with` forwards a stop signal
  it received to its own child. Its "once per document" claim about the sweep
  contract was wrong, and those repetitions are now described rather than
  claimed away, on the same reasoning that keeps the release contract at each
  point of use. The counts this entry first gave for them were themselves
  wrong; 0.0.76 drops them. The 40-line
  reduction is the documentation; counting the entry itself it is one line.
- The cleanup note's inventory was depth-limited, so anything left deeper in a
  Cargo output directory was absent from it. It is recursive now.
- The console handoff named the maintainer's local build and review routing,
  and the browser report named that lane's sandbox; both now say what they are
  without naming the setup.
- The redesign plan pointed at `PLAN.md` for the rollout letters, which
  `PROGRESS.md` actually tracks, and the plan index's row carried a stale
  update date.

**Recorded, not fixed:** both tracked console screenshots keep the capture
host's **Listening unclaimed** count. A correct fix is a fresh capture against
a fixture registry with synthetic listener data, which needs the service
running and a rebuild — a task rather than a documentation edit, so it is a
`BACKLOG.md` row.

## 0.0.74 — 2026-12-05

Documentation only, and **subtractive**: the maintainer's call after ten review
rounds, five of which found an error in a sentence the round before had
written. Rather than restate those sentences more carefully again, this round
removes the class they belong to: 40 lines fewer across the documentation, or
one line fewer counting this entry.

**What went.** Thirty-six sentences that enumerated what a command leaves
untouched — "the registry, configuration and running services stay in place",
"other allocations and unrelated processes stay in place", and the rest. They
were not checkable against source: they described the absence of code, and
every strong form of them depended on path resolution or process state troll
does not control. Five review rounds attacked members of this class. Also gone:
the duplicate statements of the sweep's scope, which the runbook repeated four
times and two guides twice; the launch diagnostic built from the startup order
(already removed at 0.0.73); the inference that a unit resembling a rendering
cannot be troll's, which the four-branch list shows anyway; and the causal
story attached to token replacement, whose code fact is enough.

**What stayed, deliberately.** "Release leaves any process on the port
running", everywhere it appears. That is not reassurance: it is troll's
defining contract — no registry operation signals or stops a process; the one
place troll signals anything is `troll with` forwarding a stop signal it
received to its own child (ADR 0004) — it is backed by a test, and an agent
needs it at the point of use. The narrow scope statements that follow directly
from what the code touches stayed too: a dry run leaves the registry
unchanged, importing legacy files leaves the sources untouched, releasing a
lease leaves permanent claims intact. The sweep's remove-and-keep contract
stayed at each point of use, on the same reasoning as the release contract: an
operator or agent reads one section, not the whole document. This entry first
gave counts for those repetitions and miscounted them; 0.0.76 drops the
counts.

**The method, now a line in the project's `CLAUDE.md`:** state what troll
writes, refuses, skips or replaces; do not add what the reader should conclude
from it. When a sentence has to go, delete it — a deletion cannot introduce a
new false claim, and a rewrite can. Most of this round is deletion. Four
places needed a short replacement instead, because deleting the whole sentence
would have dropped an operator requirement with it: the plugin
resolve-the-paths instruction in the JSON guide, the full guide, `AGENTS.md`
and both plugin READMEs now say that until the five destinations are resolved,
which files a run can reach is *not established* — a weaker claim than the
list of things that supposedly stay put, and one an operator can act on.

## 0.0.73 — 2026-12-05

Documentation only. The eight blocking findings of the tenth batch F review,
each validated against source first. Several correct the previous round's own
sentences, which is the pattern worth naming: four rounds running, the fixes
have carried the next round's findings.

- **Two private artifact links were tracked in a public repository**, in a
  file that labelled them private itself. They are in the maintainer's ignored
  notes now, and the saved design-system copy is the public record of the same
  content. The console handoff's start line, which named the maintainer's local
  orchestrator, moved to the git-ignored companion beside it; two state files
  no longer name that tool either. The backlog row marked this class done after
  0.0.72, when only two files had been swept.
- **Replacing `serve.token` is not a revocation, and the previous round said it
  was.** A running service validates requests against the token it holds in
  memory from its own startup; the file is where a new process publishes one.
  A previous instance's tokens stop working because that instance is gone.
- **The launch diagnostic invented last round is gone.** "A token newer than
  `serve.status` means a failed launch" is not sound: a healthy startup passes
  through the same window, and a first launch that fails can leave a token with
  no status file at all. The identity check, which matches the process and its
  listener, is the way to establish whether a service runs.
- **The unit decision is stated as four ordered branches** — nothing at the
  path (hard link, `written`), contents equal to the template (kept,
  `unchanged`, through a symlink too, force or not), a differing regular file
  matching a known rendering (rename, `updated`), anything else (`UnitExists`,
  or a forced rename reported `written`). The previous round omitted the create
  branch, claimed a symlink differs at every step while its own `unchanged`
  branch treats links and files alike, and called the three statuses ordered
  when `written` covers the first branch and the last. A status is reported
  only after the write succeeds.
- **Each registry access resolves the configured path again.** The previous
  round said every sweep uses "the registry the launch opened"; the store
  reopens the configured path, so a parent symlink repointed under a running
  service sends a later sweep elsewhere. The path must stay stable, and the
  preservation assurance covers the registry established at startup.
- **`registry_home` is present when troll can resolve *and represent* the
  path.** The previous round's condition — an unresolvable canonical directory
  — was wrong on both halves: the helper appends missing components to a
  canonical ancestor and makes no directory-type check, and a path that
  resolves but is not UTF-8 is omitted because JSON cannot carry it. The JSON
  guide already had this right.
- **`--force` suppresses one refusal, not every failure.** A read or metadata
  check in the plugin preflight can still fail with `SetupIo`, and publication
  afterwards can still fail — `PluginExists` included, for a path that appeared
  between the check and the write, by which point earlier entries are written.
  The no-partial-update guarantee covers a conflict found in preflight, where
  nothing has been written yet. A skipped entry is not published at all.
- **The cleanup note still used a status listing as an inventory**, the same
  false claim the worktree section had already been corrected for and the
  backlog had already recorded. It inventories the resolved directory directly
  now, and uses git only to classify paths inside the checkout.
- `HANDOFF.md` still reported version 0.0.71 and named the ninth review as the
  next step after recording its result, and the revised 0.0.68 entry credited
  0.0.70 with closing findings it had explicitly held. Both corrected, with the
  three other 0.0.72 entries that overstated what that round established.

**Not changed, with the reason:** the task 3.2 browser report names the model
that produced it, and the console handoff names a lane's worktree and lock
owner. The review grouped these with the disclosures. A model that produced an
evidence record is provenance, like a reviewer's model in a review record, and
the lane path follows the project's own published convention — neither is a
machine detail. Said here rather than silently declined.

## 0.0.72 — 2026-12-05

Documentation only. The seven blocking findings of the ninth batch F review,
each validated against source first.

- **Local review-lane bindings were still in two tracked public files.** The
  console redesign plan named three of the maintainer's local review lanes, one
  with its effort, and the console handoff carried a private routing order and
  named reviewer models outside `docs/reviews/`. The plan and handoff now name
  tiers and seats; the bindings live in the maintainer's ignored notes;
  reviewer models stay in the review records, where the provenance belongs.
  The backlog row that had recorded this said the plan held "bare profile
  names with no path, model or effort" — itself wrong, since one line stated
  an effort.
- **The unit outcomes are stated in the order troll decides them, and the
  symlink case is no longer wrong.** Contents matching the current template are
  kept `unchanged` — read *through* a symlink, so a link whose target matches
  is left alone, and `--force` does not replace it either, because that
  decision is reached before the force branch. An automatic upgrade needs a
  **regular file** at the path, so a symlink never qualifies even when its
  target matches a known rendering. Everything else is `UnitExists` without
  `--force` and a rename with it. The runbook had said a symlink to a
  rendering is refused unless forced, which is wrong in both halves. This
  entry's own summary was still incomplete — it omitted the create branch and
  left a sentence claiming a symlink behaves differently at every step, which
  contradicts the `unchanged` branch — so 0.0.73 restates all four branches.
- **The startup sequence publishes its two state files separately.** The
  process binds, writes the session token, opens its log writer and starts its
  logger, and only then writes `serve.status`. A failure in between leaves the
  new token with no matching status. The runbook had promised both replacements
  together. This entry then added that a token newer than `serve.status` means
  a failed launch; that inference is wrong, and 0.0.73 removes it.
- **Sweeping is not a one-off at launch.** The service keeps sweeping on its
  configured interval, the first a full interval after startup, so a
  reclaimable lease can be removed at any point while it runs. The runbook had
  described only the sweep "on the next launch".
- **`registry_home` can be absent from a status file written by any version**,
  not only an older one. The full guide had implied only older binaries omit
  it. This entry gave the wrong condition — "could not resolve a canonical
  directory" — which 0.0.73 replaces with the JSON guide's existing and correct
  formulation: the field is present when troll can both resolve and represent
  the startup path.
- **Plugin setup's refusal is conditional on `--force`.** The preflight checks
  all five destinations before writing any of them and returns `PluginExists`
  only for an entry that exists, differs **and** is not forced — so a conflict
  aborts before the first write and cannot half-update the package. Each
  entry's own preflight result then decides skip, hard link or rename, and the
  contents comparison follows a symlink. Both guides said an existing differing
  file returns `PluginExists` without that condition, and `AGENTS.md` promised
  the other packages stay in place without the resolved-path qualification the
  JSON guide requires.
- **`InvalidExecutablePath` is troll's own refusal**, raised by the renderer
  before any `systemctl` command exists. The JSON guide had attributed it to
  systemd failing to load the executable.
- **A status listing is not an inventory.** The console handoff told a reader
  to list a worktree's tracked, untracked and ignored files with
  `git status --short --ignored --untracked-files=all`; a clean tracked file
  appears in no status output. It now takes the inventory in two steps, with
  `git ls-files` for the tracked side — a limitation the backlog had already
  recorded and the note repeated anyway.
- **The redesign line started before the order the maintainer approved.**
  ADR 0017 has R1 starting from a tip containing the released v0.1.0
  candidate; `redesign/r1` was cut at `307bcfa`, which predates it. The work is
  preserved and merged into nothing. The handoff says so now, and the choice
  between re-cutting, rebasing and superseding the ADR is recorded for the
  maintainer.
- The 0.0.71 entry overstated which properties each systemd check gained; the
  0.0.70 entry claimed corrections to 0.0.67 and 0.0.68 that it never made,
  and those two entries are corrected here, along with 0.0.68's claim that
  0.0.69 closed the seventh review's findings.
- The state files now report one fix range, the real backlog composition
  (nine rows from the sixth review, eight instruction-shape and one a source
  follow-up), and the ninth review.

## 0.0.71 — 2026-12-05

Documentation only. The class held at 0.0.70 is closed the way the eighth
review advised and the maintainer decided: where troll's documentation was
restating systemd, git or kernel semantics, it now states what troll itself
decides and cites the manual for the rest.

- **The runbook's activation section is divided at the boundary of what troll
  knows.** What troll writes into the unit, and when troll will replace an
  existing one, are troll's own and stay stated in full. What `enable` and
  `start` then do, and how the `[Install]` section, the dependency directives
  and the `Exec*=` hooks take effect, now point at `systemctl(1)`,
  `systemd.unit(5)` and `systemd.service(5)`. The restated effects of `Also=`,
  `Requires=`, `Wants=`, `BindsTo=` and `PartOf=` are gone — three rounds found
  one of them wrong each time.
- **The activation and stop checks now read the reverse direction too.** The
  activation list gained `WantedBy`, `RequiredBy`, `BoundBy`, `ConsistsOf` and
  `ConflictedBy`; the stop list gained `PartOf`, `BindsTo`, `ConsistsOf`,
  `BoundBy` and `ConflictedBy`, which is what that procedure needs and not the
  same five — this entry first claimed both lists gained all five. The reason
  is that an install link in a `.wants/` or `.requires/`
  directory and a relation another unit declares toward `troll.service` belong
  to the effective unit without appearing in the file troll wrote. The eighth
  review's blocking finding was that the procedure could not see them; it can
  now, and the manual says what they mean.
- **The environment precedence rules are cited, not restated** —
  `systemd.exec(5)` — and the warning about `systemctl show` and environment
  files is now an instruction with a pointer rather than a claim about which
  properties exist.
- **The console handoff's lane teardown keeps its checks and cites git for the
  rest.** What must be preserved before a worktree is removed, and
  establishing reachability yourself instead of trusting `git branch -d`'s own
  refusal, are this project's requirements and stay. What `-d` tests, what it
  removes with the ref, and how `git config` reads a key are left to
  `git-branch(1)`, `git-config(1)`, `git-worktree(1)`, `git-reflog(1)` and
  `git-status(1)`.
- **The plugin publication rules keep troll's decisions and cite the system
  calls.** Skipping a matching destination, hard-linking a new path, renaming
  to replace one, and resolving each parent on its own are troll's; what they
  mean on disk is `path_resolution(7)`, `link(2)` and `rename(2)`, in both
  guides and both plugin READMEs. The same citation replaces the two
  "replacing a link leaves its target intact" sentences, for the plugin
  destinations and for a forced unit replacement.

Nothing in troll's own behaviour changed, and no first-party statement was
dropped: the sentences removed were all about software troll calls rather than
software troll is.

## 0.0.70 — 2026-12-05

Documentation only. The eighth batch F review's findings, except one class held
for the maintainer's decision (below).

- **Machine-specific detail had entered a tracked file.** `HANDOFF.md` carried
  a local review-lane name with its configured model and effort, and a rule from the
  maintainer's private notes. The project's own `CLAUDE.md` forbids that, and
  the coordinator put it there at `d61504d`. It is gone; the milestone it was
  attached to stays, pointing at the local notes without quoting them.
- **The wizard description is structural now, not a count.** Interactive init
  asks nine questions, five of them conditional, and the unit and activation
  questions come before the configuration-replacement one — so the README's and
  runbook's "four questions, in this order" was wrong twice. Both now say what
  actually matters: every answer is a plan until the final summary
  confirmation, which gates the whole run, and the one thing an earlier step
  leaves behind is `registry.lock`, created by reading an existing registry.
- **An automatic unit upgrade needs an exact byte match**, in a regular file,
  to a rendering troll recognises. A unit that merely lacks one `Environment=`
  assignment is refused with `UnitExists`, not upgraded.
- **The token and status files are replaced only by a start that launches a new
  process.** Starting an already-active unit writes neither, and a launch that
  fails before it binds never reaches either write.
- **Both plugin guides contradicted themselves**, stating the skip, hard-link
  and rename rule and then keeping an older sentence that called publication a
  rename. The older sentences are gone.
- The console handoff's branch-cleanup note looked up a branch's settings with
  a pattern match, which misses its own keys for a branch name containing
  regular-expression characters. It reads the exact keys now.
- `PLAN.md`, `PROGRESS.md`, `HANDOFF.md` and the console handoff's historical
  note disagreed with each other about which review round was current. They
  describe the state rather than counting rounds now, which is what kept going
  stale.
- The 0.0.69 entry is corrected on four points. This line first said 0.0.67
  and 0.0.68 were corrected too; that round edited neither, and 0.0.72 makes
  those corrections.

**Held, not fixed:** the eighth review's remaining findings are all cases where
troll's documentation restates systemd, git or kernel semantics rather than
citing them — a stock fragment acquiring a `Wants=` relation from a `.wants/`
directory, another unit's `Conflicts=`, what `enable` reloads. Three review
rounds running have found that class of sentence wrong, and the review's own
advice is to replace those passages with pointers to `systemctl(1)`,
`systemd.unit(5)`, `systemd.service(5)`, `git branch`, `git config` and
`path_resolution(7)`, keeping only what troll itself decides. That is a
maintainer's call and it is open.

## 0.0.69 — 2026-12-05

Documentation only. The seven source contradictions the seventh batch F review
found, every one of them an imprecision in 0.0.67's or 0.0.68's own fixes.

- **Nothing interactive init plans is written until its final confirmation.**
  **Summary — apply these settings?** gates the whole run, and a no there
  cancels it. 0.0.67's README and 0.0.68's runbook had both missed that
  question. Both also now say that a unit already matching the current template
  is kept **unchanged** rather than rewritten. This entry first said init asks
  four questions, in an order beginning with the configuration replacement; it
  asks nine, five of them conditional, and the unit and activation questions
  come *before* the replacement one. 0.0.70 describes the structure instead of
  counting, and adds that a pre-summary registry read can create
  `registry.lock`.
- **`PartOf=` does not propagate start**, only stop and restart, and an
  `[Install] Also=` *can* change another unit's enablement rather than making
  it so — the units it names may already be in the state `enable` would put
  them in. 0.0.68 stated both too strongly. The runbook also no longer lets the
  customized-unit paragraph run into the stock template's `start` guarantee.
- **The stock unit's two `Environment=` assignments are not optional.** A unit
  troll generates today always carries both, and the runbook had called them
  optional in the current template. The replacement went too far the other way:
  it said a unit with one assignment or neither is one of the renderings troll
  recognises for upgrade. Missing an assignment is not what makes a unit
  eligible — troll offers an upgrade only for a regular file whose bytes
  exactly match a known rendering, and refuses anything else with
  `UnitExists`. 0.0.70 says that.
- **Plugin publication was described wrong three ways.** Setup skips every
  destination whose contents already match, so the five paths are the ones it
  *may* write rather than the ones it will; a path that does not exist yet is
  published by hard link and only a replacement by rename; and each parent is
  resolved on its own, so a symlinked directory redirects the paths beneath it
  and no others. Both plugin READMEs say so. Both guides stated the new rule
  and kept an older sentence describing publication as a rename, which
  contradicted it; 0.0.70 removed those. The "writes the link's target too"
  case is conditional on that target differing.
- **`git branch -d` removes the branch's `branch.<name>` configuration section**
  as well as the ref and the reflog, and its refusal tests the upstream its
  configuration names when that resolves. The console handoff said "and nothing
  more".
- **The console handoff still dispatched from a historical step.** Its opening
  instructions to the orchestrator said to start at "Next steps" step 1; 0.0.68
  marked that step historical but left the instruction pointing at it.
- Both bundled skills told an agent to send a tag for a zone edit on either
  surface. `troll zone edit` takes no tag; only MCP, HTTP and the console
  carry one on an edit.
- Two `BACKLOG.md` rows named their sites loosely, and the sixth review's
  finding about staging a plugin package before inspecting it had no row at
  all. Both corrected, and the row added. This entry first said three rows.

## 0.0.68 — 2026-12-05

Documentation only. The source contradictions the sixth batch F review found,
validated against source first. The maintainer ruled on 2026-12-05 that batch F
rules on source contradictions, with the review's instruction-shape findings
recorded in `BACKLOG.md` rather than fixed; eight such findings are recorded
there. This entry first said it closed *every* remaining source contradiction.
The seventh review found seven more, all of them imprecisions in these very
fixes. This entry first said 0.0.69 closed those; 0.0.69 addressed all seven
and the eighth review then found eight errors inside that round's own fixes.
0.0.70 closed all but one class of those, holding the third-party-semantics
findings for the maintainer, and 0.0.71 closed that class by citing the
manuals.

- **A tagged zone toggle does not exist outside the page and the HTTP API.**
  0.0.66's D14 note said an agent needing one must use the command line.
  `troll zone enable` and `troll zone disable` take a label alone, exactly as
  `troll_zone`'s `enable` and `disable` actions do. The plan now says the
  tagged toggle is a `PATCH` with `If-Match` and nothing else, and the five
  pieces of guidance that cautioned about label-only *disable* now cover
  **enable** too, which was equally label-only all along.
- **The runbook conflated the wizard's two systemd questions**, as the README
  did before 0.0.67. The unit question reads the same whether or not a unit is
  installed, so the unit-file review belongs *before* answering it; and
  declining **Enable the service now** does not spare the unit file. That last
  clause was still too strong: the final summary confirmation gates every
  write, and a unit already matching the template is kept unchanged. 0.0.69
  says so. Both entries then called that confirmation "a fourth question";
  interactive init has nine prompt sites, five of them conditional, and the
  summary is the last — 0.0.70 established the count and 0.0.72 corrects the
  wording here.
- **The activation guarantees were the stock template's, stated as though they
  were systemd's.** On a unit that adds anything they do not carry over, and
  the runbook no longer implies otherwise. Two of the effects this entry listed
  were wrong: `[Install] Also=` *can* change another unit's enablement rather
  than making it so, and `PartOf=` propagates stop and restart, not start.
  0.0.69 corrected both.
- **The symlink-target claim held for one rename, not for the run.** Replacing
  a link at one of the five plugin destinations leaves its target intact at
  that step — but if the link points at another of the five, that destination
  is written too *when it differs from what setup would put there*. This entry
  dropped that condition, and the guides needed two more corrections besides;
  0.0.69 has them. The JSON guide and the full agent guide say to check the
  five resolved paths against each other, not only against the directory
  around them.
- **`git branch -d` was described wrongly** in the console handoff, by 0.0.66.
  It refuses when the branch is not merged into its upstream, or into `HEAD`
  when it has none — which is not the question of whether the work survives: a
  tag can hold every commit and `-d` will still refuse. The note now has the
  reader establish reachability themselves and says the deletion takes the
  branch's reflog with it — and, as 0.0.69 adds, its `branch.<name>`
  configuration section too.
- **The console handoff's "Next steps, in order" still dispatched a finished
  task.** Steps 1 to 3 are marked historical: task 4.6 landed at 0.0.44, its
  blocking finding was fixed at 0.0.45, tasks 4.7 to 4.13 are done, batch D was
  ruled on 2026-12-04, and gate G3 was approved the same day. The note points
  at `PROGRESS.md` and `HANDOFF.md` for the live state — which those two files
  did not yet carry when this version shipped; `d61504d` brought them up to
  date. The handoff's own opening instructions still dispatched from step 1,
  which 0.0.69 fixed.
- The app-pin example in the command-line guide pinned a literal `8300` one
  sentence after telling the reader to use the port their own check cleared.

## 0.0.67 — 2026-12-05

Documentation only. The three things the sixth batch F review confirmed against
source, two of them errors 0.0.66 introduced.

- **The README gave the wrong effect for init's activation answer.** The wizard
  asks whether to write the unit *first*, and only then whether to enable it,
  so answering no to **Enable the service now** does not spare the unit file.
  That replacement was itself incomplete — the final summary confirmation
  gates every write, and a unit matching the current template is kept
  unchanged — which 0.0.69 corrected. This entry called that confirmation "a
  fourth question"; init has nine prompt sites and the summary is the last, as
  0.0.70 established and 0.0.72 corrects here. 0.0.66 said answering no to either prompt left the file
  untouched. The README now separates all three questions and says which thing
  each one governs.
- **Starting the stock unit does not leave the verified state alone.** The
  launched process generates a fresh session token and overwrites the token
  file, and overwrites `serve.status`, so a token a previously running instance
  handed out stops working. The runbook's activation section said what `start`
  preserves and omitted both.
- **The two plugin READMEs pointed at an inventory the installed reader cannot
  reach.** They sent the reader to `troll --llm-guide --full` for the five
  destination entries, but the embedded guide names them only through a link to
  a repository file that is not in the installed package. Each README now lists
  its own five paths inline, and the guide is cited for the resolution rules
  rather than the list.

## 0.0.66 — 2026-12-05

Documentation only; no code and no pixel changes. Batch F's fifth fix round.
This round stopped fixing the lines a review cited and instead enumerated every
instruction of the recurring class across the tracked tree, then worked the
closed list — the method that finally settled the citations.

- **The two plugin packages and the agent brief told the reader to run setup's
  printed host commands with nothing established first.** `AGENTS.md` and both
  `integrations/*/README.md` now send the reader through the plugin package
  review before either command, and say what it preserves: only five files are
  written, and the other host's package, every other marketplace and plugin,
  the rest of the host's configuration and all running services stay as they
  are. The two package READMEs ship inside the installed plugin, where a
  repository-relative link resolves to nothing, so they name
  `troll --llm-guide --full` instead of linking.
- **The preservation claim for a forced plugin replacement was
  unconditional.** Setup renames each file into the *resolved* parent of its
  destination, so a symlinked parent — the plugin directory, `troll/`, or
  anything above them — puts those five writes inside whichever installation
  the link leads to. The JSON guide and the full agent guide now make the
  claim conditional on having resolved all five destinations and shown they
  land inside the intended package.
- **The README's init advice covered `--yes` and not the interactive path**,
  which can replace `config.toml` and write or upgrade the unit. It now
  establishes both targets first and states the confirmations init shows, the
  one condition under which it re-renders the file, and what survives either
  way.
- **Activation was scoped by reading the main `ExecStart` alone.** `enable`
  and `start` run whatever the loaded unit declares, so the runbook now lists
  the generated template in full — one `ExecStart`, `Restart=on-failure`, the
  two optional `Environment=` lines, `WantedBy=default.target`, and no hook,
  relation or `Also=` of any kind — has the operator compare the unit against
  it, and says that anything added is theirs to establish before either
  command. It also says what `enable` and `start` each leave alone.
- **0.0.65 reintroduced a check that cannot fail.** Rewriting the activation
  section put `-p EnvironmentFiles` back into the `systemctl show` list and
  dropped 0.0.64's explanation that systemd has no such property and answers an
  unknown name with no output and a success status. Both are restored, and the
  property list now also reads the start, stop and reload hooks and the unit
  relations it tells the operator to check.
- **`troll app release` does not preview, and checks the tag only when one is
  passed.** The ideas note said it previews its members and requires the tag;
  the command mutates and then prints, and `--if-tag` is optional. It now sends
  the reader to `troll app show` first, says to pass the reviewed tag, and
  states what the release leaves in the registry. The adjacent `troll with
  --group` sentence now says cleanup is an attempt on that invocation's own
  leases, and names what it never touches.
- **The plan promised that an agent can do anything the page can.** Two gaps
  are open: `troll_zone`'s disable action takes a label where the page sends a
  label and a tag, and there is no MCP sweep tool. D14 says so, and names
  closing either as its own task.
- The plan's verification walkthrough now runs its fixture launch through the
  startup preflight, and picks its console-exercise port by the runbook's
  fixed-port check rather than checking zones alone.
- The console handoff's cleanup note required an inventory of the exact Cargo
  output directory before cleaning it, because `cargo clean --target-dir`
  removes the whole directory and cannot tell a lane's own evidence from build
  output. Its teardown note no longer tells the reader to restore a modified
  tracked file without preserving the change first, and it states what worktree
  removal and `git branch -d` each leave in place.
- A hard-coded checkout path left the console handoff's start line; it resolves
  the checkout instead, because that argument decides which repository every
  later instruction acts on.
- The task 1.3 review record's cleanup paragraph is marked historical and
  points at the current procedure, and the size it measured now reads
  qualitatively. Its declaration note says which figures changed.
- **The citation repair.** 0.0.65's conversion matched a `[` inside an inline
  code span and swallowed text to the next `]`, damaging the evidence in two
  records; its checker shared the same blind spot, which is why it reported
  nothing broken. All twelve records were restored and reconverted by a script
  that masks inline code before looking for links, and checks its own work the
  same way. One dead citation 0.0.65 missed is converted. Verified against the
  pre-conversion commit: no record lost an original code span, no fenced block
  changed, all 184 rendered external links survive, and no dead local citation
  remains.
- Two changelog entries claimed more than their version shipped: 0.0.63 said
  the rollout dates went to private notes, where the handoff deliberately
  keeps them; and 0.0.65 misdescribed what the runbook's teardown had got
  wrong, overstated how many startup paths it had routed through the preflight,
  and gave the wrong figure and the wrong outcome for the citation work.

## 0.0.65 — 2026-12-05

Documentation only; no code and no pixel changes. Batch F's fourth fix round,
split by file between the coordinator and a lane so each file had one writer.

- **Activation establishes where the registry actually is.** troll resolves
  its configuration and state from an XDG base only when that base is
  absolute, and otherwise from the launched process's own absolute `HOME`,
  failing outright when neither is. The runbook had told the reader to assume
  the service user's home defaults. The operator now establishes the effective
  environment of the launched process and leaves activation pending when they
  cannot, because the automatic sweep acts on the registry that process opens.
- **Stop and disable are bounded to the unit troll generates**, whose template
  has no stop hook and no `Also=` entry. A unit the operator did not generate,
  or one carrying drop-ins or other processes in its control group, has a scope
  the procedure cannot establish by reading, and the runbook now says so
  instead of promising it.
- **Teardown matches the whole service-claim identity.** troll recognises its
  own claim by four fields and the bind is one of them; the runbook named the
  other three correctly and left the bind out.
- The printed activation commands are labelled as troll's output rather than
  restated as a procedure, the startup paths in the runbook and the guides
  route through the runbook's preflight, and `--force` says what it replaces:
  a forced unit replacement
  renames over the reviewed entry so an existing symlink target survives, and
  plugin setup can replace several differing files in one run.
- Port advice agrees across the README, both agent guides, the console and
  command-line guides and the ideas note: enabled zones, the configured lease
  range, the operating system's own ephemeral range, and a live listener check
  where the operator picks the port.
- The console design record and the plan state the shipped
  Content-Security-Policy, which starts `default-src 'none'` and grants each
  source on its own. Both had said `default-src 'self'`.
- **2,482 citations in the review records were dead links** — a `tree/` prefix
  into reviewers' lane worktrees that were never committed, or a `:line`
  suffix no path resolver accepts. None had ever resolved. Each became plain
  text naming the same file and line, and the fenced code samples came through
  unchanged. Three things this entry first claimed were wrong, and 0.0.66
  repaired them: one more dead citation remained, whose label contained
  brackets; the conversion damaged an inline code sample in two records; and
  the figure given for external links counted occurrences of `http`, not
  rendered links — there are 184, and they are untouched.
- Measured details of one machine left the plan, the archived README, the
  console handoff and two review records. Every review record whose text
  changed says what changed. In the two records where the point was to change
  a figure, the note now says so rather than claiming nothing moved.
- **Five changelog entries claimed more than their version shipped**, each
  checked against its commit: 0.0.60 documented six failure modes, not seven;
  the zone-label check landed at 0.0.62, not 0.0.61; 0.0.64 fixed the full
  agent guide's MCP fallback, not scoped-sweep guidance in both guides, which
  the short guide and that guide's own command-line section already carried at
  0.0.63; 0.0.53 gave MCP three of the page's abilities rather than parity,
  since its zone disable took only a label and there was no MCP sweep tool,
  which is still true; and 0.0.63's own entry overstated what it had removed
  from the plan and the archived README.
- One dated note in the console handoff now supersedes every cleanup
  instruction in that file rather than only the command beneath it, and
  worktree removal requires preserving ignored files that are not regenerable
  build output first, because `git worktree remove` deletes them silently.

Still open: the runbook's systemd procedures are verified by reading only —
nothing was enabled, started or stopped during that verification. The setup
binary still introduces its printed commands with "To start the service,
run". Both are in `BACKLOG.md`.
Batch F's fifth focused review has not run, so the batch is not ruled.

## 0.0.64 — 2026-12-05

Documentation only; no code and no pixel changes. The third round of batch F
review fixes, in the sections the earlier rounds had not opened.

- The runbook gained procedures for activating and stopping a systemd user
  service, each starting from the unit the manager has actually loaded rather
  than from the unit file you think it loaded, and each saying what it leaves
  running. It also gained a registry recovery procedure and a path for a
  service whose startup identity cannot be established.
- The full agent guide's advice for a lost lease reply sent the reader to a
  bare `troll sweep`, which re-evaluates the whole registry. It now points at
  the scoped sweep instead, as that guide's own command-line section and the
  short guide already did at 0.0.63.
- A renew or release that omits `leased_at` acts on whichever lease occupies
  the port at that moment, which the HTTP reference now states rather than
  implies.
- Advice to pin or prefer a particular port — the app guide, both agent
  guides, the ideas note and the README's 7201 paragraph — now checks enabled
  zones as well as allocations. `troll init` skips a port an enabled zone
  covers and refuses one you name yourself.
- The console guide names the buttons the page actually renders, and the
  console design record describes the lease edit that shipped instead of the
  stack edit that was ruled out at gate G3.
- The plan's refusal exercise names the zone, the headers and the tags it
  needs, and ends by re-reading the zone to prove nothing changed.
- The record that the registry file under a lock is the source of truth keeps
  its decision, with a dated note pointing recovery at the runbook. Two older
  documents whose cleanup and teardown commands were never verified now say
  so and point at the verified procedures.
- Two earlier entries in this file were corrected where they described more
  than their version delivered.

The unit procedures were checked only as far as reading goes: every property
name they tell you to require resolves, and each read-only command exits zero.
Nothing was enabled, started or stopped during that verification. One
check they prescribed could not fail and is gone: `systemctl show` has no
property for environment files and answers an unknown property name with
silence and a success status. Batch F's focused re-review has not run yet, so
the batch is not ruled.

## 0.0.63 — 2026-12-05

Documentation only; no code and no pixel changes.

- The figures in the README's opening ledger are now illustrative. They used to
  be the real inventory of one development machine, which a public repository
  should not carry. The proportions that motivated this program — claims far
  outnumbering listeners, and listeners nobody claimed — are unchanged, because
  they are the point.
- The plan's opening paragraph and the archived README had their exact counts
  replaced with rounded ones. They still attributed those figures to a real
  machine, and the plan still named the services it runs; 0.0.65 finished
  that.
- Two review records cited their findings by absolute path under a home
  directory; those are repository-relative now. No finding, figure or sentence
  changed, and each record says so.
- The handoffs and the progress log record what state the rollout tasks are in,
  and leave their recipients, addresses and message identifiers to the
  maintainer's private notes. The dates a letter was sent and acknowledged
  stay, because they are the state of the work rather than anything private.
- `HANDOFF.md` points at the current state again rather than at version 0.0.53.

## 0.0.62 — 2026-12-05

The second Batch F documentation pass added target and scope checks to the
runbook, guides, both agent guides, both bundled editor skills, the HTTP and
MCP references, and the release walkthrough. These checks identify the port,
entry, service or registry an operation will affect and describe its effects.

- The runbook added a service check that compares the listener and process
  with the status file's startup metadata, including the registry path
  recorded at startup when available. Console writes and the automatic sweep
  depend on the configured path continuing to resolve to that registry.
- The port examples added checks for enabled red zones. `troll check` reads
  the registry and listeners, so a port it calls free can still be refused by
  a zone. On a fresh `troll init`, the `well-known` zone for 0–1023 is enabled
  by default. The interactive wizard lets the operator decline it.
- The guides' exercises can be followed on a machine that already has a
  `maintenance` zone, an app, or a claim of its own, without touching any of
  them.
- The console's sweep and the command line's are no longer described as
  equivalent. The browser submits the lease identities you reviewed; the command
  line re-evaluates the whole registry and can remove a lease that was not in
  the preview.
- An entry tag is a fingerprint of an entry's contents, not a name for it, so
  the guard means "the contents still match" rather than "this is the entry I
  checked".
- The references document which guard fields the interfaces accept. The
  updated procedures use the applicable entry tag or original lease timestamp.

## 0.0.61 — 2026-12-05

Documentation only; no code and no pixel changes. Batch F review fixes.

- The command-line guide uses a private registry and keeps the first
  permanent claim registered through the app and zone exercises. It explains
  that an app includes every permanent claim whose project matches its name.
- The README, runbook, command-line and console guides, agent guides, MCP
  procedures and bundled skills describe how to identify the claim, lease or
  group before releasing it. They use the applicable tag or lease identity
  and explain that processes keep running.
- The runbook treats "address in use" and "another service holds the state lock"
  as the different problems they are: the service takes its state lock before it
  binds, so choosing another port does not clear a lock. Recovery checks the
  running service's startup registry and actual bound port. The console guide
  explains how its reviewed sweep scope differs from the registry-wide CLI sweep.
- The quick start names the C build tools you need beyond rustup, and says what
  `--locked` needs from the network or your Cargo cache.
- The demo servers in the console guide and the plan's release walkthrough bind
  to loopback and serve a dedicated demo directory.
- Smaller corrections: `troll init --yes` keeps an existing configuration
  untouched and claims no service port for it; lease durations and ranges are
  defaults, not fixed limits; a sweep removes only leases; an entry tag is a
  64-bit fingerprint for catching concurrent edits, not a cryptographic one;
  `troll with` attempts to release its lease when the child exits; and stopping
  the service stops the HTTP API as well as the page.

## 0.0.60 — 2026-12-05

Documentation only; no code and no pixel changes.

- A new `RUNBOOK.md` covers running the local service: how to start and stop it
  in a terminal or as a systemd user service, which port it uses and how one is
  chosen, what to check after a reboot, six failure modes with their fixes,
  and how to tear the whole thing down.
- A new [command-line guide](docs/guides/command-line.md) walks through claiming
  a port, taking and renewing a lease, running a child with `troll with`, seeing
  drift, sweeping, editing an entry, reserving an app's ports together, and
  blocking a range.
- The quick start in `README.md` now takes you from a fresh checkout to a live
  lease without assuming a port number the lease may not hand you.
- `ARCHITECTURE.md` had fallen behind the code in three places: the MCP server
  has ten tools rather than six, the console can do far more than release and
  sweep, and the HTTP API and MCP do not treat a missing lease identity the
  same way.

## 0.0.59 — 2026-12-04

- When a console action needs to refresh the registry, repeated **Refresh now**
  clicks share the same read, so clicking again can no longer make the action
  report a read failure that did not happen. A successful read lets the action
  go ahead — or tells you the target is gone, if it disappeared meanwhile. If
  the read fails, the console still asks you to retry.
- The contrast check now covers the counts on pressed **Leases expiring within
  2 h** and **Zone conflicts** tiles and the text on hovered danger buttons,
  in both themes.

## 0.0.58 — 2026-12-04

Documentation only; no code and no pixel changes.

- The approved direction for the console's redesign is saved under
  `docs/design/console-redesign/`: both artboards, the measured contrast of all
  six colour themes, the two details in it that the plan requires rather than
  taste, and what in the mockup cannot be copied into a page served under the
  console's Content-Security-Policy. The page itself is unchanged.

## 0.0.57 — 2026-12-04

- After several rapid **Refresh now** clicks interrupted an action's refresh,
  the action could continue if the console already had fresh registry data.
  It could still report a read failure while the latest refresh was running.
- The contrast check now covers two more text and background combinations used
  by the console, in both themes.

## 0.0.56 — 2026-12-04

The two controls added in 0.0.55 were reviewed and both had a defect. This
fixes them.

- **Refresh now** could make an action report a failure that had not happened.
  Pressing it cancelled the registry read an action was waiting on, and the
  cancelled read was reported as a failed one — so the page said it could not
  read the registry while the replacement read was succeeding behind it. Both
  places this could happen, opening a dialog and submitting one, followed a
  superseding read through a small number of replacements.
- The **Listener** filter claimed to know more than troll does. It offered
  listening and *not* listening, and put ports whose listener state could not
  be determined — an unreadable row in the socket table — under "not
  listening". It now offers **Listening**, **Silent** and **Listener
  unknown**, and every port falls under exactly one of them.
- The saved design system described the header as it was before 0.0.55, and
  one contrast figure in it was wrong. Both corrected. The contrast test now
  covers every pair the accessibility table lists, the primary button's hover
  among them, and the zero-count check can no longer pass with its condition
  inverted.

## 0.0.55 — 2026-12-04

Console accessibility fixes, and two controls the page was missing.

- The border around a button, input or select was too faint to see in the
  light theme: it measured 2.84:1 against the page, below the 3:1 a visible
  control boundary needs. It is darker now, and a test computes the contrast
  of every colour pair the console uses, in both themes, so this cannot come
  back unnoticed.
- A hint under a dialog field was drawn in full-strength text at the same
  weight as its label, so the two competed. Hints are muted again, as they
  were meant to be.
- A count of zero no longer takes its warning or danger colour: on a machine
  with nothing expiring and no conflicts, the two calmest numbers on the page
  were the two loudest.
- A **Listener** filter shows only the ports that are listening, or only
  those that are not.
- A **Refresh now** button refreshes the registry without waiting for the
  five-second cycle, and works while refreshing is paused.

## 0.0.54 — 2026-12-04

Documentation only; no code and no pixel changes.

- The console's design system is saved under
  `docs/design/console-design-system/`: the tokens with a usage note each, the
  component stylesheet, eleven component cards, and the measured WCAG contrast
  for every colour pair the console uses, in both themes. It records what
  shipped in 0.0.53 and is derived from `crates/troll/web/style.css`, which
  stays the source of truth.
- It also records three defects found while writing it — the `--control`
  border falls below the 3:1 non-text contrast minimum in the light theme, the
  `.field .small` rule matches no element so dialog hints render at label
  weight, and a drift count of zero still takes its warning or danger ink.
  Their fixes are the next task.

## 0.0.53 — 2026-12-04

Fixes from the review of the whole console batch (batch D, ruled).

- Releasing a claim, a component, an app or a red zone acts only on what was
  confirmed: the page sends the entry's tag (an app's member-set tag) and the
  server compares it under the lock. The command line (`--if-tag`) and MCP
  (`tag`) also support tagged deletion. A confirmed console sweep removes
  only the leases shown in its preview.
- Agents gained three of the page's abilities: `troll_renew` and
  `troll_release` take a stack's group ID, `troll_release` can release one
  claim, and `troll_zone` can edit a zone. This was not parity: the page sent
  a tag with a zone disable where `troll_zone` took only a label, and there
  was no MCP sweep tool — which is still true today.
- Every HTTP write needs the page's `Origin`; a missing one is refused, as
  the plan says.
- When someone else edits a claim first, the page keeps recognising it after
  a bind or component change, and shows what changed.
- Setup: init re-checks its configuration before writing the registry; a
  service port inside a red zone no longer blocks choosing a new one; an
  older custom lease range no longer locks troll out after upgrading (the app
  range is chosen around it, from port 1024 up, and troll says so).
- Port allocation reads the socket tables once per request; a stack's
  members must share a project and holder; an edit can clear a container.
- Review record: `docs/reviews/2026-12-04-batch-D-review.md`. Plan section
  3.5 updated by the planner to match.

## 0.0.52 — 2026-12-04

Docs and skills for the console.

- New guide, `docs/guides/console.md`: open the console, claim a port with a
  web link and open it, edit a claim (never release and re-claim), reserve an
  app, take a lease or a stack, set a red zone, sweep, and recover a stale
  edit. Every browser step sits beside its command-line equivalent.
- The HTTP reference (`docs/guides/json-output.md`) covers every console
  route, the token, the `Origin` rule, `If-Match` (428 and 412), the 64 KiB
  limit and how errors map.
- README: what the web page now does, with a screenshot of the console.
- The agent skill and guides teach app reservations and `troll env`,
  temporary stacks with `troll with --group`, red zones, web links, and
  editing in place; they name all ten MCP tools.

## 0.0.51 — 2026-12-04

The console page, built from the design the maintainer approved (gate G3).

- One page shows apps (grouped with their components), services and single
  claims, leases and temporary stacks (grouped), unregistered listeners and
  red zones with their conflicts, under the four summary counts.
- Every console action works in the page: claim, edit and release a port
  (a shared service needs a named confirmation); reserve an app, add or
  remove components, release the whole app by typing its name; take, edit,
  renew and release a lease, or renew and release a stack; add, edit, enable, disable and remove
  a red zone; sweep with a preview.
- Edits send the entry's tag; when someone else changed the entry first, the
  page shows the server's message, the current values beside the draft, and
  lets the operator resume on the fresh version. A replaced entry is reported
  as gone, never edited in its place.
- The five-second refresh never disturbs an open form. A failed refresh keeps
  the last rows, marked stale, with Retry.
- Registry text is always shown as text; web links open only on loopback
  (`127.0.0.1`, or `[::1]` for IPv6) in a new tab.
- Browser check: `docs/reviews/2026-12-04-task-4.12-browser-check.md`. Deep
  review: `docs/reviews/2026-12-04-task-4.12-deep-review.md`.

## 0.0.50 — 2026-12-04

The console's HTTP routes.

- Routes for the web page: create, edit and release permanent claims; edit
  leases; red zones (list, add, edit, enable, disable, remove); apps
  (list, show, reserve, add and remove components, release with the app's
  name as confirmation); temporary stacks (lease, renew and release by group
  id). Reads and the replies to changes carry each entry's tag and web link.
- Guards: the page token on every change, now including `PATCH`; a request
  from another site's page (a foreign, `null` or repeated `Origin`) is
  refused; every edit needs the entry's current tag in `If-Match` (428 when
  missing, 412 when stale); request bodies are capped at 64 KiB.
- An edit that would break the registry's rules is now reported as an
  invalid request (exit 2, HTTP 400), never as a corrupt registry.
- Each red zone lists all of its own conflicts, also where zones overlap.
  New zones cannot be named `.` or `..`.
- Deep review record: `docs/reviews/2026-12-04-task-4.10-deep-review.md`.

## 0.0.49 — 2026-12-04

The console's command line and MCP tools.

- New commands: `troll edit` and `troll lease-edit` (in place, checked by the
  entry's tag; without `--tag` they edit the entry as it is now), `troll zone
  add|list|enable|disable|edit|remove`, `troll app
  reserve|list|show|add|remove|edit|release`, and `troll env <app>` for
  `PORT_<COMPONENT>` lines.
- `--group` on `troll lease`, `troll renew` and `troll release` for temporary
  stacks; `--web`, `--web-scheme` and `--component` on `troll claim`.
- `troll check` and `troll list` show each entry's tag and, where a claim has
  a web page, its local link.
- MCP tools `troll_edit` and `troll_lease_edit` (tag required), `troll_zone`,
  `troll_app`, and a `group` argument on `troll_lease`.
- Help and both agent guides cover apps, stacks, zones, links and the rule
  "edit, never release and re-claim".

## 0.0.48 — 2026-12-04

- Design for the web console redesign, for the maintainer's approval (gate
  G3): `docs/design/2026-12-04-console-design.md` and a static mockup with
  invented data, `docs/design/2026-12-04-console-mockup.html`. No product
  code changes.

## 0.0.47 — 2026-12-04

Red zones are enforced.

- A claim inside an enabled red zone is refused, naming the zone; a lease
  never lands in one. Existing claims inside a zone are reported, never
  released.
- Core operations add, edit, enable, disable and remove a zone, each in one
  locked update; they report the claims and leases the zone covers (the
  `troll zone` commands follow with the command-line task).
- `troll list --drift` and `troll doctor` show zone conflicts.
- `troll init` skips zoned service ports and offers a `well-known` red zone
  over ports 0–1023. Its default is yes only when nothing is claimed there,
  so an unattended run never turns a working claim into a conflict (ADR 0014).

## 0.0.46 — 2026-12-04

Apps and temporary stacks (the engine; the `troll app` and `troll env`
commands follow with the command-line task).

- An app is every permanent claim of one project, each port labelled by a
  component such as `frontend`, `backend`, `pgdb` or `redis`. Reserving an
  app takes one free port per component under one lock, all or nothing, from
  a separate app range (10000–19999 by default, `app_range` in the config;
  troll refuses a range that overlaps the lease range or the system's
  ephemeral range). It prefers the lowest run of adjacent free ports and skips
  claimed, listening and red-zone ports. Components can be added and removed;
  releasing a whole app needs its name typed back and is refused while
  another project depends on one of its ports (ADR 0013).
- Lease groups: one temporary port per component with a shared group id,
  renewed and released together.
- `troll with --group frontend,backend -- <command>` gives the command
  `PORT_FRONTEND`, `PORT_BACKEND` and `TROLL_GROUP`, and releases exactly
  those leases when it exits, fails or is stopped.
- The setup wizard refuses a lease range that overlaps the app range, and
  keeps a hand-set `app_range` when it rewrites the config.
- Plan: the lease `group` format is stated in the data model.

## 0.0.45 — 2026-12-04

Fix round for the console core, from its deep review.

- A red zone with a blank reason (`reason = ""`) no longer makes troll refuse
  the whole registry. The reason is optional and capped at 120 characters, as
  the plan says; troll keeps it exactly as written.
- Entry tag tests now pin a reference tag for a permanent claim and a lease,
  and check that field boundaries cannot collide.
- Plan: the console phase is marked approved (2026-12-01), and the example
  registry now says `schema = 2`, with the rule that a schema-1 file carrying
  a schema-2 field is refused.
- Review record: `docs/reviews/2026-12-04-task-4.6-deep-review.md`.

## 0.0.44 — 2026-12-04

First task of the web console phase: the registry groundwork.

- The registry file moves to schema 2. troll still reads schema-1 files and
  rewrites them as schema 2 on their next change; the backup keeps the
  original. JSON replies keep `"schema": 1`.
- New fields, validated but not yet used by any command: red zones, a web
  link on permanent claims, a component label on claims and leases, and a
  lease group.
- Core edit operations for a permanent claim and a lease, done in place
  under the lock and refused if the entry changed since it was read, so a
  port is never free during an edit (ADRs 0010–0012).

## 0.0.43 — 2026-12-01

- Plan: revision for the web console (phase 4W, tasks 4.6–4.12, new gate G3
  for the redesign), written by the planner at the maintainer's request. It
  supersedes D10 with D14 (full console), and adds D15 (red zones in the
  registry, schema 2) and D16 (web links built from a field, never stored as a
  URL). **Draft:** no work starts on it before the maintainer approves it.

## 0.0.42 — 2026-11-30

- `troll init` suggests **7201** for troll's own service port (`troll
  serve`: HTTP API and dashboard) when it is free; 7201 reads like "TROL".
  It is only a starting point: a claimed, listening or reserved 7201 is
  skipped, `--port` and `service_port` still win, and an existing
  configuration keeps its saved port (ADR 0009).

## 0.0.41 — 2026-11-30

Wording fixes from the focused review of 0.0.40 (no blocking finding left).

- `troll init`: the `ServiceIdentityUnknown` refusal tells a terminal user to
  enter the reported port at the service port prompt to keep it; the guides
  add that if init refuses that port, the old dashboard is restarted with its
  original command and the port decision is left to the user.
- Guides: in a fenced Markdown file, a bullet whose port token is a standalone
  number still gets its own unparseable entry when the number is not a valid
  port (for example `65536`).

## 0.0.40 — 2026-11-30

Batch B fix round 7, after the focused review of 0.0.39 (import held).

- `troll init`: the `ServiceIdentityUnknown` refusal distinguished terminal
  recovery from noninteractive failure. For current recovery guidance, see the
  [runbook](RUNBOOK.md#failure-modes). `init --yes` keeps an existing
  configuration without setting a missing `service_port`.
- Guides: a fenced Markdown bullet with an unreadable port token gets no
  entry of its own in the `import-legacy` report.

## 0.0.39 — 2026-11-30

Batch B fix round 6, after the focused review of 0.0.38.

- `import-legacy`: Markdown lines sent to review (in a fenced file, or a
  bullet missing its closing bold marker) always dispute their readable port;
  a description such as `ReleasedBuilds dashboard` no longer reads as a
  release. A `status` counts as released only when it is the whole word
  `released` (`released 2026-11-01` yes, `releasedBuilds` no). The full agent
  guide states the Markdown rules.
- `troll init`: the `ServiceIdentityUnknown` refusal gained a recovery hint.
  The guides say configuration, claims and the unit remain in place on this
  refusal (init may create the empty registry lock). The current
  [runbook](RUNBOOK.md#failure-modes) describes how the operator verifies
  ownership and the startup registry before recovering the service.

## 0.0.38 — 2026-11-30

Batch B fix round 5, after the focused review of 0.0.37. Both fixes replace
growing special cases with a conservative rule.

- `import-legacy`: the hand-written Markdown fence tracking is gone. A
  Markdown legacy file that contains any code-fence marker is never imported
  automatically: each claim-looking line is reported for review, and its
  readable live port still disputes that port, so a conflicting claim from
  another file is not written. Fence-free files keep the column-0 bullet rule.
- `troll init`: when a troll service started by an earlier version (whose
  status does not record its registry) is running on a port init would use,
  init writes nothing and refuses with `ServiceIdentityUnknown` (exit 3),
  saying how to relaunch the service with the upgraded troll before rerunning
  init. It no longer prints a `systemctl` restart command.
- An untouched `troll.service` unit written by 0.0.33 upgrades without
  `--force` under any combination of exported XDG overrides.
- README: the lease examples guard both `renew` and `release` with
  `--leased-at` from your own lease reply.

## 0.0.37 — 2026-11-30

Batch B fix round 4, after the focused review of 0.0.36.

- `troll with`: when its own release fails, it prints `troll release <port>
  --leased-at <time>` for the exact lease, or says to let the lease expire.
  The README shows the guarded release for leases.
- `troll init` with a service started by troll 0.0.35 or earlier (whose
  status does not record its registry) keeps the configured port and claim,
  prints the restart command and asks to rerun init, instead of moving to a
  new port.
- A `troll.service` unit written by 0.0.33 and never edited upgrades
  without `--force`, whichever XDG overrides were set.
- `import-legacy`: a top-level Markdown code fence indented up to three
  spaces ends only at its closing marker; only a fence inside a list item
  ends when the indentation drops. The JSON guide states the Markdown and
  TOML claim rules.

## 0.0.36 — 2026-11-30

Batch B fix round 3, after the final focused review of 0.0.35.

- `troll release` and `troll renew` accept `--leased-at <time>`: the same
  guard the HTTP API and the MCP tools already had, so the command line can
  act on exactly one lease and never on a replacement.
- Agents take a lease's identity only from their own lease reply (lease
  with `--json` or through MCP); without it they leave the lease to expire.
  A failed `troll with` cleanup releases with the reported `leased_at`.
- `troll serve` records the registry it serves in its status file; `troll
  init` treats a running service as its own only for the selected registry,
  and any running service keeps its port out of a new lease range.
- A `troll.service` unit written by 0.0.33 and never edited upgrades
  without `--force`.
- `doctor`, the registry file header and the guides: repairing a duplicate
  port is the maintainer's job; an agent reports it and stops.
- `import-legacy`: Markdown claims are top-level bullets only, with simpler
  fence rules; a complete claim table named after a flat field (such as
  `[service]` with its own port) stays a separate claim.

## 0.0.35 — 2026-11-30

Batch B fix round 2, after the focused re-review of 0.0.33.

- `import-legacy`: Markdown code fences follow CommonMark indentation and
  end with their list item; a bullet missing its bold closer, or a JSON
  file that fails to decode, still disputes its readable port; a table
  under a flat claim's own field name (such as `bind = { … }`) makes that
  claim invalid instead of being read as a separate table; a project path
  ending in `/.` maps to its directory name; disputes among invalid rows
  alone are reported as conflicts.
- Agents never adopt a lease after a lost reply: they take a new lease and
  let the unknown one expire (skills, MCP descriptions, guides).
- The systemd unit always pins the config and state homes `troll` resolved,
  including the defaults, and escapes control characters instead of
  refusing them; executable paths with `*`, `?` or `[` are refused.
- `troll init` recognises its own running service by the identity it
  publishes in its state home, refuses a lease range that would contain the
  running service's port, says that a running service keeps its startup
  settings until restarted, and asks for a port by hand when no suggestion
  is left.
- Guides: repairing a duplicate port by hand is the maintainer's job; an
  agent reports it and stops.
- `Cargo.toml` and the plugin manifests catch up with `VERSION` (0.0.34
  had bumped only `VERSION`).

## 0.0.34 — 2026-11-30

Plan revisions from the coordinator (planner's pen, no code change).

- `troll init` synopsis: the wizard shows the resolved registry home and
  asks to use it; skills are installed by `troll setup`.
- Task 4.1 states `--apply` (one locked, all-or-nothing batch, deletes
  nothing) with its acceptance test.
- `NO_COLOR` follows no-color.org: present and non-empty disables colour,
  empty does not, as the shipped code already does.

## 0.0.33 — 2026-11-30

Batch B review fixes (tasks 3.4, 4.1, 4.2).

- `import-legacy`:
  - A row that names a live port but cannot be imported (a bad project
    name, no service) still disputes that port: every candidate for it
    becomes a conflict and nothing is written for it.
  - Files that mix shapes (an array with a flat claim or named tables)
    no longer drop the extra claims; a named table with a port and no
    description is listed as skipped.
  - Example bullets inside Markdown code fences are ignored.
  - A claimed year outside 0000–9999 is a row diagnostic instead of a
    failed batch; files over 1 MiB are reported and not read.
  - A non-numeric `pid` no longer hides a released or high-port claim.
  - A shared service's `container` is carried into the claim.
  - A `project` given as a directory path maps to its last component.
- `troll init` keeps the port of its own running service instead of
  moving to a new one, and the port search no longer dead-ends at 65535.
- `troll setup service` pins `XDG_CONFIG_HOME` and `XDG_STATE_HOME` in the
  unit when they were set, so the service uses the same homes as setup, and
  refuses an executable path systemd cannot load (`InvalidExecutablePath`,
  exit 3).
- Plugin skills and MCP tool descriptions: retry a renew or release only
  with the lease's original `leased_at`, never act on a replacement lease,
  and bind port 0 for any throwaway server that can report its port.
- `AGENTS.md` gives the full plugin install sequence; the full guide
  documents `service_port` and `sweep_interval`; the vendored wizard's
  provenance lists every deleted line.

## 0.0.32 — 2026-11-30

- Task 4.1: `troll import-legacy <dir>`, for moving from a folder of
  hand-written per-project claim files to the registry.
  - Reads every legacy shape the old convention drifted into: `[[port]]` and
    `[[ports]]` arrays, flat keys, a table per service, Markdown bullets,
    harness-written JSON leases, and run-scoped files. The folder's
    `README.md` is skipped.
  - Sorts every row into permanent candidates, dead claims (marked released,
    port 32768 or above, or a recorded process that is gone, judged by
    process start time so a reused PID is not mistaken for the original),
    unparseable files, conflicts (two files for one port, or a port the
    registry already gives to someone else) and already registered. Every
    row keeps its source file and position.
  - A dry run is the default and writes nothing. `--apply` prints the same
    report, then writes the candidates in one locked update: one refusal
    leaves the whole batch unwritten. Legacy dates are kept. The legacy
    folder is never modified.
- Core: a batch claim operation (`claim_batch`) beside `claim`, sharing its
  validation and port check.
- Every command is now built: the "coming later" help section and the
  `NotBuilt` error kind are gone. `mcp` was still listed as coming later;
  it now sits under COMMANDS.

## 0.0.31 — 2026-11-30

- Task 4.2: plugins for Claude Code and Codex.
  - `integrations/claude-code/` and `integrations/codex/` each carry a
    `troll` plugin: the MCP server (`troll mcp`) and one skill that tells an
    agent when to reach for troll: tests bind port 0, a temporary process
    takes a lease (or runs under `troll with`), a long-lived app or shared
    service is a permanent claim, check before binding a fixed port, and
    never hand-write a claim file.
  - Marketplace files for both hosts at the repository root
    (`.claude-plugin/marketplace.json`, `.agents/plugins/marketplace.json`).
  - `troll setup claude` and `troll setup codex` write the plugin, embedded
    in the binary, as a local marketplace under troll's data home and print
    the two commands that install it. They never run `claude` or `codex` and
    never edit their configuration. Identical files are left alone; a
    changed file is refused without `--force`.
  - Checked: both Claude manifests validate, a fresh Claude session lists
    the skill and the six MCP tools, and Codex installs the plugin
    (`docs/reports/2026-11-30-task-4.2-plugin-acceptance.md`).
- The plugin manifests carry the crate version; a test keeps them equal.

## 0.0.30 — 2026-11-30

- Task 3.3: `troll mcp`, the Model Context Protocol server over standard
  input and output, for coding agents such as Claude Code and Codex.
  - Six tools: `troll_check`, `troll_list`, `troll_lease`, `troll_renew`,
    `troll_release` and `troll_claim`. Each returns exactly the JSON the
    command line prints with `--json`.
  - Releasing and renewing require the lease's start time, so an agent can
    never act on someone else's replacement lease; release covers leases
    only (a permanent claim is released from the command line).
  - Follows the current MCP specification, 2026-07-28 (no handshake, a
    version on every request, `server/discover`), and still accepts clients
    on the 2025-11-25 handshake (ADR 0008).
  - A wrong argument comes back as a tool error the agent can read and fix;
    a domain refusal carries the command line's error object and exit code.
  - The tool descriptions tell agents when to lease, when to claim, that
    tests bind port 0, and to check a port before retrying a failed call.
- The strict lease timestamp parser is now shared by the HTTP API and the MCP
  server (no behaviour change for HTTP).
- Dependency: rmcp 3.12.0 (server, macros and standard I/O only), as vetted;
  `cargo audit` clean.

## 0.0.29 — 2026-11-30

- Task 3.4: `troll init` and `troll setup service`.
  - `troll init` is a setup wizard: it shows where troll keeps its files,
    proposes the lease range (20000–24999, checked against the kernel's
    ephemeral range), picks a free port for `troll serve` and claims it as
    the first permanent entry, and offers a systemd user unit for the
    service. Nothing is written until the summary is confirmed; an existing
    `config.toml` is never replaced silently. Off a terminal it stops and
    suggests `troll init --yes`, which takes every default.
  - `troll setup service` writes the systemd user unit and prints the two
    `systemctl` commands to enable it; it never enables anything itself, and
    a changed unit is only replaced with `--force`. Linux only for now.
  - The wizard's card renderer is copied from the maintainer's setup wizard
    library (tag `v0.1.4`) under the grant in ADR 0003; `PROVENANCE.md` lists
    exactly what was taken. No wizard dependency.
  - `troll setup claude` and `troll setup codex` arrive with task 4.2.

## 0.0.28 — 2026-11-30

- Task 3.2: the web page. `troll serve` now serves a dashboard at `/`.
  - Four tables (Services, Apps, Leases, Unregistered) with port, status,
    claim (project and service, or project and purpose), owning process,
    kind, tier and lease expiry; three drift counters that filter the tables;
    a filter by kind; refresh every 5 seconds, paused while a confirmation is
    open or the tab is hidden; light and dark themes.
  - Two actions only: release a lease and run the sweep, each behind an
    in-page confirmation. Release names the lease's start time, so a lease
    replaced in the meantime is refused and the page says so; the sweep shows
    a preview first.
  - When a refresh fails the page keeps its last data and shows the error.
    When a scan could not read every row, the page says the view may be
    missing ports.
  - The session token sits in a meta tag of the page, which is never cached.
    A strict content security policy allows no inline script, no outside
    loads and no framing; every value from `/proc` or the registry is written
    as plain text. A page left open across a service restart tells you to
    reload.
- Security headers (`Content-Security-Policy`, `X-Content-Type-Options`,
  `Referrer-Policy`, `X-Frame-Options`) on every response the service's
  router produces, the JSON API included.

## 0.0.27 — 2026-11-30

- Task 3.1: `troll serve`, the local HTTP API.
  - Listens on 127.0.0.1 only; any other address is refused at start.
  - Every request must name `127.0.0.1:<port>` or `localhost:<port>` as its
    host (this defeats DNS rebinding), and every change needs the session
    token in the `X-Troll-Token` header. No cross-site access is granted.
  - The token is random and written to the state folder with owner-only
    permissions.
  - The eight routes from the plan return the same JSON as the command line.
    Releasing or renewing a lease can name the lease's start time, so a page
    can never act on a replacement lease.
  - An hourly sweep, a clean shutdown with a 10-second limit, logging that can
    never stall the service, one service per state folder, and `doctor`
    reporting whether a service is running.
- Config: `service_port` and `sweep_interval` (1 hour by default, at most 7
  days).

## 0.0.26 — 2026-11-30

- Sixth round of batch A fixes: a registry saved with a byte order mark (as
  some editors do) keeps its backup when an update changes nothing; a test
  now proves the public liveness check runs its confirming second check.

## 0.0.25 — 2026-11-30

- Fifth round of batch A fixes:
  - an update that changes nothing leaves the registry and backup alone
    whatever comments or blank lines open the file;
  - troll treats a lease holder as dead only when two complete checks in a
    row agree, so a momentary kernel handover cannot get a live holder's
    lease reclaimed.

## 0.0.24 — 2026-11-30

- Fourth round of batch A fixes:
  - an update that changes nothing leaves the registry and its backup
    untouched, even when the file still carries an older header comment;
  - a socket table header must match the kernel's columns exactly;
  - an empty thread listing no longer counts as proof that a holder died.

## 0.0.23 — 2026-11-30

- Third round of batch A fixes:
  - a socket table whose header line is cut short is an error, not an empty
    table;
  - a process shown as fully dead (`X`) is checked again before its lease
    can be reclaimed, since another thread may have just taken over its
    process number;
  - the registry file's header comment explains the one case for editing it
    by hand;
  - plain `list` also says when the socket scan was incomplete.

## 0.0.22 — 2026-11-30

- Second round of batch A fixes, from the focused re-review:
  - `list` shows a port as `unknown`, not silent, whenever the socket scan
    could not see its address, and `list --drift` says when the scan was
    incomplete (`complete`, `skipped_rows`);
  - a socket table without its header line is an error, not an empty table;
  - a holder process counts as dead only on proof: its `/proc` entry is gone
    on a mount known not to hide processes, or the kernel's thread count
    shows no live thread;
  - a registry folder written with a trailing `/` no longer hides a broken
    link;
  - the guides describe Ctrl-C at startup precisely, and say how to repair a
    port number held twice.

## 0.0.21 — 2026-11-30

- Command-line fixes from the batch A review:
  - every JSON error now carries `"schema": 1`;
  - a relative `XDG_CONFIG_HOME`, or a `config.toml` link that points
    nowhere, can no longer make troll quietly use a second registry;
  - `check`, `list` and `doctor` say when the socket scan was incomplete
    instead of calling a port free or a lease silent;
  - `check`, `list` and `sweep --dry-run` no longer create the registry
    folder on a fresh machine;
  - `doctor` exits 4 when the registry stays locked, flags a broken
    registry-folder link, and warns about a port number held twice;
  - `lease` and `with` refuse to run when Linux's own port range cannot be
    read, so troll's range can never silently overlap it;
  - the README says which commands work today.

## 0.0.20 — 2026-11-30

- Core fixes from the batch A review:
  - `claim` and `lease` never give out a port number another entry already
    holds, even on a different address, so every lease number is unique and
    every entry can be renewed or released by its number (ADR 0007);
  - a lease-only release for the planned HTTP route, which can never remove
    a permanent claim;
  - when the listener probe fails, `lease` says so instead of reporting the
    range as full;
  - a bad project name or other field is a usage error (exit 2), not a
    corrupt registry;
  - reading a registry folder that does not exist yet no longer creates it.

## 0.0.19 — 2026-11-30

- Listener probe fixes from the batch A review:
  - a partly unreadable socket table no longer reads as "nothing listening":
    a damaged row that still shows a listening port counts as in use, and an
    unreadable row makes the answer uncertain, so troll will not lease that
    port or sweep a lease on it;
  - a holder whose main thread exited while other threads still run counts
    as alive, and a process hidden by `/proc`'s `hidepid` option counts as
    unknown, so its lease is kept;
  - addresses are decoded correctly on big-endian Linux.

## 0.0.18 — 2026-11-30

- `troll with` follow-ups from its focused re-review:
  - a `GIT_CEILING_DIRECTORIES` entry equal to the current folder no longer
    stops the project search, matching git;
  - the cleanup-failure hint shows `troll check <port> --json` directly;
  - the signal guard test also catches `kill` utilities called by path,
    `Child::kill`, and signal crates declared for the whole workspace;
  - the guides explain that a Ctrl-C arriving around spawn can leave the
    child running under troll's supervision.
- The drift and doctor count test no longer fails when an unrelated program
  starts or stops listening between its two scans.

## 0.0.17 — 2026-11-30

- `troll with` fixes from its deep review:
  - a Ctrl-C (or other stop signal) during startup now cancels it: no child
    starts and the port is released;
  - troll rechecks its child every second, so it can never wait forever on a
    child that already exited;
  - after a failed cleanup it shows the lease and asks you to check it is
    still yours, instead of suggesting a release that could remove someone
    else's later lease;
  - the guard test now catches any other way of sending a signal.
- Project names from git follow git's own rules, including
  `GIT_CEILING_DIRECTORIES`.

## 0.0.16 — 2026-11-30

- Task 2.4: `troll doctor` checks the configuration, the lease range against
  the system's own port range, the registry, file locking and hard links where
  the registry lives, the listener probe, and drift. It exits 1 only when a
  check fails; a lock held by another troll command is a warning.
- `troll list --drift` shows listeners nobody claimed, claims nobody listens
  on, and leases expiring within two hours, with counts (`--json` too).

## 0.0.15 — 2026-11-30

- Task 2.3: `troll with -- <command>` leases a port, runs the command with
  `PORT` and `TROLL_PORT` set, and releases the port when the command ends,
  passing its exit code through. troll waits for its child whatever happens.
- The one signal exception (ADR 0004): troll passes a stop signal it received
  to the child it started, unchanged and never escalated, from a single
  function. A Ctrl-C in a terminal reaches the child once, not twice (ADR
  0006). A test fails if signal-sending code appears anywhere else.
- New dependencies, vetted: `tokio` (signal receipt and child waiting) and
  `rustix` (sending the signal safely on Unix).
- Fix: a `.git` entry now counts as a repository only when git would agree
  (a folder holding `HEAD`, or a worktree's `gitdir:` file); `troll with`
  honours `GIT_CEILING_DIRECTORIES`.

## 0.0.14 — 2026-11-30

- Task 2.2: `troll --help` opens with an `IF YOU ARE AN LLM:` section, then
  commands, commands coming later, global options, exit codes and files. Bare
  `troll` prints a short form. Subcommand help is unchanged.
- `--llm-guide` prints a one-screen guide for AI agents and `--llm-guide
  --full` the complete manual; both are built into the binary.
- Colour: `--color auto|always|never`. `auto` colours titles only on a
  terminal with `NO_COLOR` unset or empty (the no-color.org convention).
  Pipes and agents get plain text.

## 0.0.13 — 2026-11-30

- Task 2.1: the first usable command line. `troll claim`, `lease`, `renew`,
  `release`, `check`, `list` and `sweep` work, each with `--json` (every reply
  carries `"schema": 1`; see `docs/guides/json-output.md`).
- Exit codes: 0 success, 1 failure, 2 usage error, 3 refused, 4 registry
  locked.
- `troll lease` prints only the port, so `PORT=$(troll lease ...)` works.
- `troll list` shows Services, Apps, Leases and Unregistered listeners, with
  `--kind` and `--role` filters.
- Commands built in later tasks (`init`, `setup`, `doctor`, `with`,
  `import-legacy`, `serve`, `mcp`, `list --drift`, `--llm-guide`) say which
  task brings them and exit 1.
- Optional `config.toml` sets the registry home, lease range and durations,
  project roots and the third-party list. A lease range that overlaps the
  system's ephemeral range stops troll at startup.

## 0.0.12 — 2026-11-30

- Fix: the listener probe sometimes (about 1 scan in 25 on a busy machine)
  showed a live port with no owner. It identified a process by a `/proc`
  folder number that Linux does not keep stable; it now uses the process's
  start time, which never changes for a live process. A test repeats the
  real-socket check 200 times so this cannot come back unnoticed.

## 0.0.11 — 2026-11-29

- Task 1.5: the Linux listener probe reads `/proc/net/tcp` and `/proc/net/tcp6`
  and finds every process holding each listening socket. A cheap port check
  reads only the tables. Process liveness treats zombies as dead and a read
  error as unknown, never as dead.
- The classifier labels each listener ours, system, third-party or unknown
  (plan section 3.6). The executable decides third-party; the process's short
  name is used only when the executable cannot be read.
- Other platforms build and report that probing is not supported yet.
- 108 tests, including a real socket on IPv4 and IPv6 that the probe finds as
  its own.

## 0.0.10 — 2026-11-29

- Task 1.4: permanent claims, leases with lowest-free-port allocation in the
  lease range, renew, release (shared services need `force_shared`), computed
  lease states (active, overdue, reclaimable, unknown) and a sweep that removes
  only reclaimable leases. Duration parsing (`90s`, `30m`, `24h`, `7d`).
  Refusals are one typed enum, kept apart from storage failures so the command
  line can map them to exit code 3. Probe and clock seams keep `troll-core`
  platform-free; troll never signals a process here.
- Recovery instructions now say to hold `registry.lock` or keep every troll
  writer stopped, and that first access creates the lock.
- 77 tests, including 32 threads and 4 processes leasing at once with no
  duplicate port.

## 0.0.9 — 2026-11-29

- README links the illustrated tour, an interactive explainer page, from the
  status note and the document list.

## 0.0.8 — 2026-11-29

- Task 1.3 review fixes, after a deep review and two focused re-reviews:
  - a missing `registry.toml` beside an existing backup is refused, never
    treated as a new registry;
  - the store decides under the lock, re-checks before publishing, and
    installs the first registry without clobbering;
  - IPv4-mapped IPv6 binds conflict with their IPv4 form, and `::` covers both
    families on a port (ADR 0005);
  - a no-op update writes nothing;
  - abandoned staging files are removed;
  - a failed final sync reports `CommittedNotDurable`;
  - the registry's permissions carry over;
  - each error layer prints once.
  52 tests.

## 0.0.7 — 2026-11-29

- README redesigned as a seven-chapter storybook starring Troll, a chibi anime
  bridge guardian, at the maintainer's request. Every chapter still states the
  facts: the problem, the three tiers, the planned commands, the lease
  lifecycle and the strict signal exception, the four surfaces, the safety
  promises and the roadmap. Five WebP illustrations (435 KB in total), with
  their prompts in `docs/assets/README.md`.
- The previous plain README is kept at `docs/archive/2026-11-29-README-plain.md`.

## 0.0.6 — 2026-11-29

- Registry model, validation and locked store in `troll-core` (plan task 1.3):
  the `registry.toml` format of plan section 3.4 with unknown fields refused,
  typed validation of every field and of port and bind-address overlap across
  both tiers, and a store that locks a separate `registry.lock`, refuses to
  overwrite a file that does not load, and writes by temporary file, fsync,
  `.bak`, rename and directory sync. 30 new tests.
- Decision records 0001 (the registry file under a lock is the source of
  truth) and 0002 (three tiers).
- First dependencies in a manifest: `serde`, `toml` and `time` in
  `troll-core`, at the pins of the vetting report.

## 0.0.5 — 2026-11-29

- Plan revised by the planner at the coordinator's request: D7, task 2.3 and
  section 10 cite ADR 0004 (the one `troll with` signal exception); task 2.3
  needs a vetted signal-sending crate first; section 12's `troll with` example
  now quotes `$PORT` correctly.

## 0.0.4 — 2026-11-29

- Decision (ADR 0004): troll still never stops, kills or signals a process,
  with one strict exception decided by the maintainer: `troll with` passes a
  stop signal that troll itself received on to the child it started, through
  its child handle, unchanged and never escalated, so an interrupted run leaves
  no orphan holding a port. `CLAUDE.md`, `AGENTS.md`, `ARCHITECTURE.md` and the
  README state it; the backlog decision is closed.

## 0.0.3 — 2026-11-29

- README rewritten for first-time visitors: a hero illustration, the problem in
  four sentences, the three tiers with a decision diagram, the planned commands,
  the lease lifecycle (troll never kills a process), the four surfaces over one
  core, and the security defaults. Diagrams are Mermaid, rendered by GitHub.
- `docs/assets/troll-hero.png` with its prompt, generator and processing recorded
  in `docs/assets/README.md`.

## 0.0.2 — 2026-11-29

- Dependency vetting report (plan task 1.2):
  `docs/reports/2026-11-29-dependency-vetting.md`. Nine direct dependencies
  approved with exact pins and minimal features: clap 4.6.10, serde 1.0.229,
  toml 1.2.3, serde_json 1.0.154, tokio 1.54.1, axum 0.8.9, rmcp 3.12.0,
  time 0.3.55, getrandom 0.4.3. No advisory affects any pin.
- Changes from the plan's starting shape: rmcp moves from 3.9.0 to 3.12.0 and
  clap from 4.6.7 to 4.6.10 (newer stable releases); `time` is chosen for
  timestamps because `chrono` is marked unmaintained (RUSTSEC-2026-0543).
- Kept to the standard library: error types, file locking (`File::lock`),
  terminal detection, embedded web files, test temporary directories and
  binary tests. No dependency has been added to a manifest yet; each lands
  with the task that first uses it.

- Repository created, public from its first commit (plan task 1.1): the
  approved plan, an MIT licence, a three-crate workspace (`troll-core`,
  `troll-probe`, `troll`), the local gate `just ci`, and the documents every
  repository carries. The binary answers `troll --version` only.
- Decision recorded (ADR 0003): the setup wizard is vendored into this
  repository under MIT by its author's grant, instead of a dependency on a
  private library.
