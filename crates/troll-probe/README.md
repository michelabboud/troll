# troll-probe

Read-only operating-system listener, port-range, and process-classification library for [`troll`](https://crates.io/crates/troll), implementing [`troll-core`](https://crates.io/crates/troll-core)'s `ListenerCheck` and `ProcessCheck` traits with **zero `unsafe` code**.

> Looking for the CLI, web console, or MCP server? Install the binary crate instead:
>
> ```sh
> cargo install troll --locked
> ```

## Platform backends

Each OS backend lives in a dedicated module behind a platform-selected `SystemProbe`:

- **Linux (`linux.rs`):** reads `/proc/net/tcp*` and `/proc/net/udp*`, matches socket inodes to visible process file descriptors, and reads `/proc/<pid>/stat`, `/proc/<pid>/cgroup`, `/proc/sys/net/ipv4/ip_local_port_range`, and `/proc/sys/kernel/random/boot_id`.
- **macOS (`macos.rs` + `macos_parse.rs`):** queries `lsof` (TCP & UDP listeners, `cwd`, and `exe`), `sysctl` (`net.inet.ip.portrange.*`, `kern.bootsessionuuid`), `ps -o lstart=`, and `id -u`.
- **Windows (`windows.rs` + `windows_parse.rs`):** queries `netstat -ano -p TCP`/`TCPv6`/`UDP`/`UDPv6`, `netsh` dynamic and excluded TCP/UDP port ranges (Hyper-V / WinNAT blocks), and PowerShell CIM (`Win32_Process`, `Win32_OperatingSystem`) with `CREATE_NO_WINDOW`.
- **Other platforms (`unsupported.rs`):** returns a structured unsupported probe error.

## Classification & passive inspection

- **Owner classification (`classify.rs`):** maps listening processes to project roots (resolving linked Git worktrees to their main repository name), third-party patterns, or system ownership.
- **Passive service & container inspection (`service.rs`, `container.rs`):** identifies web UIs, databases, caches, proxies, containers (passive read-only `docker ps` / `podman ps` attribution when container proxies are detected), service units, and manifest/config files without active network probing or reading `.env` files or command-line arguments.

## Workspace crates

- **[`troll`](https://crates.io/crates/troll)** — CLI, `troll serve` HTTP API + embedded web console, `troll mcp` stdio server, setup wizard, and OS service installers.
- **[`troll-core`](https://crates.io/crates/troll-core)** — platform-free registry model, locked store, allocations, history, drift, and sweep logic.
- **[`troll-probe`](https://crates.io/crates/troll-probe)** *(this crate)* — read-only OS listener, ephemeral/excluded range, process liveness, and owner-classification probe for Linux, macOS, and Windows.

## Documentation

- [GitHub repository](https://github.com/michelabboud/troll)
- [Architecture](https://github.com/michelabboud/troll/blob/main/ARCHITECTURE.md)
- [Cross-platform design notes](https://github.com/michelabboud/troll/blob/main/docs/plans/2026-12-06-cross-platform-plan.md)

## Licence

MIT — see [LICENSE](https://github.com/michelabboud/troll/blob/main/LICENSE).
