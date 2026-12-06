# Plan: UDP Protocol Support & v0.4.0 Enhancements

- **Status:** Approved 2026-12-06, running.
- **Authority:** Extends `docs/plans/2026-11-29-troll-plan.md` (section 3), `docs/plans/2026-12-06-cross-platform-plan.md`, ADR 0004 (strict signal boundary), and ADR 0020 (UDP protocol support & noise filtering).
- **Invariants:** Zero `unsafe` across the workspace, zero `#[cfg]` platform code in `troll-core`, zero unvetted Cargo dependencies, never stop/signal arbitrary processes.

## Milestone A — Core & Probe UDP + Container Attribution (`0.3.3`)
1. **`crates/troll-core` (Schema 3, backward compatible with Schema 1 & 2):**
   - Add `Protocol { Tcp, Udp }` (`#[default] Tcp`, skipped in TOML serialization when `Tcp`).
   - Raise `SCHEMA_VERSION` to `3`; read `schema = 1` and `schema = 2` transparently as `Protocol::Tcp` and write `schema = 3` on mutation (`.bak` retains prior schema).
   - Key conflict checks, lookups, tags, history restore, and sweep by `(port, protocol, bind)` so e.g. `443/tcp` and `443/udp` coexist cleanly.
   - Add optional `protocol: Option<Protocol>` on `Zone` (`None` = blocks both TCP and UDP).
   - Add `Policy.excluded_udp_ranges: Vec<RangeInclusive<u16>>` beside TCP `excluded_ranges` (`excluded_range_for_proto(port, proto)`).
   - Add protocol-aware `ListenerCheck::is_listening_proto(port, protocol)` (defaulting to TCP for existing impls) and `/udp` suffix on `ComponentSpec` (`dns:service/udp`).
2. **`crates/troll-probe` (Linux, macOS, Windows — zero `unsafe`, zero new deps):**
   - Add `protocol: Protocol` to `Listener` and `unparsed_udp_listening_ports` / UDP parsing diagnostics.
   - **Linux (`linux.rs`):** parse `/proc/net/udp` and `/proc/net/udp6` keeping unconnected server sockets (`st == 07`, `rem_address == 0:0`), reusing existing inode→PID/owner resolution.
   - **macOS (`macos.rs` + `macos_parse.rs`):** parse `lsof -nP -iUDP -F pcuftn`, keeping unconnected sockets (no `->`), plus pure parser tests.
   - **Windows (`windows.rs` + `windows_parse.rs`):** parse `netstat -ano -p UDP`/`UDPv6` (foreign `*:*`), plus `netsh int ipv4/ipv6 show excludedportrange protocol=udp`, plus pure parser tests.
   - **Read-only container attribution (`container.rs`):** passively match `docker-proxy` / `com.docker.*` / `wslrelay` listeners against published host port bindings from read-only `docker ps` / `podman ps` (best-effort when CLI unavailable; never signals or mutates).
   - **Ephemeral UDP noise filter:** claimed/leased UDP ports always match live sockets; unregistered UDP sockets inside the OS ephemeral range are excluded by default unless `--include-ephemeral-udp` is requested.

## Milestone B — CLI, HTTP API, MCP, Web Console & Backlog Polish (`0.3.4`)
1. **CLI:** `--proto tcp|udp` (default `tcp`) on `claim`, `lease`, `renew`, `release`, `edit`, `lease-edit`, `check`, `explain`, `with`; `--proto tcp|udp|all` & `--include-ephemeral-udp` on `list`; `app reserve` / `with --group` `/udp` suffix; `doctor` checks TCP + UDP.
2. **HTTP API:** optional `protocol` in JSON bodies and `?proto=` query param on `/api/v1/ports`, `/api/v1/ports/{port}`, `/api/v1/claims/{port}`, `/api/v1/leases/{port}`, `/api/v1/snapshot`, `/api/v1/drift`.
3. **MCP:** optional `protocol` across tools + update the 4 MCP tool descriptions that still suggest bare `troll sweep` (`BACKLOG.md` row 85).
4. **Web Console:** `All / TCP / UDP` protocol filter pill, `UDP` badge on UDP rows/cards, protocol selector in Claim/Lease/App modals, move field hints out of `<label>` via `aria-describedby` (`BACKLOG.md` row 111), and fix `"Your draft is still in the form."` copy on confirmation dialogs (`BACKLOG.md` row 112).

## Milestone C — Declarative `troll.toml` & `troll env --write` (`0.3.5`)
1. **`troll env <app> --write <path>`:** safely updates only `PORT_<COMPONENT>=<port>` lines in an existing `.env` file (creating it if absent), preserving comments and all other variables atomically.
2. **`troll sync [--file troll.toml] [--dry-run] [--json]`:** reads a repo-local `troll.toml` declaring `app` and `[ports.<component>]` (`role`, `proto`, optional `port`, `service`, `web`, `container`), verifies existing claims, and claims/allocates missing ports under one lock.

## Milestone D — Linux ARM64, Release Automation, Link Checker & 3-OS QA (`0.3.6` → `v0.4.0`)
1. **Linux ARM64 (`aarch64-unknown-linux-gnu`):** add native `ubuntu-24.04-arm` build target in `.github/workflows/release.yml`, `scripts/install.sh`, and `Formula/troll.rb`.
2. **Release automation:** add conditional crates.io publish job (`CARGO_REGISTRY_TOKEN`) and checksum-updated Homebrew/WinGet asset generation in `.github/workflows/release.yml`.
3. **Markdown link/anchor checker:** add `scripts/check_links.py` wired into `justfile` / CI (`BACKLOG.md` row 77).
4. **Live 3-OS UDP QA:** add real `UdpSocket::bind` tests to `crates/troll-probe/tests/live_bind.rs` and `crates/troll/tests/platform_qa.rs`, verified across Linux, macOS, and Windows in GitHub Actions, then release `v0.4.0` on GitHub Releases & crates.io.
