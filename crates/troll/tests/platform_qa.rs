//! Cross-platform end-to-end QA suite running against the real OS on Linux,
//! macOS, and Windows (no fake `/proc` fixtures).

use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    path::Path,
    process::{Child, Command, Output, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use serde_json::{Value, json};
use troll_probe::SystemProbe;

mod support;

const WAIT: Duration = Duration::from_secs(30);

struct QaFixture {
    dir: support::TempDir,
}

impl QaFixture {
    fn new() -> Self {
        Self {
            dir: support::TempDir::new(),
        }
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_troll"));
        // Keep real procfs and socket checks independent of host container storage.
        #[cfg(target_os = "linux")]
        cmd.env("PATH", self.root().join("no-runtimes"));
        cmd.env("HOME", self.root().join("home"))
            .env("XDG_CONFIG_HOME", self.root().join("config"))
            .env("XDG_STATE_HOME", self.root().join("state"))
            .env("XDG_DATA_HOME", self.root().join("data"))
            .env("TROLL_HOLDER", "platform-qa")
            .env_remove("TROLL_TEST_PROC_ROOT")
            .env_remove("NO_COLOR")
            .stdin(Stdio::null());
        cmd
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command()
            .args(args)
            .output()
            .unwrap_or_else(|e| panic!("failed to run troll {args:?}: {e}"))
    }

    fn json(&self, args: &[&str], expected_code: i32) -> Value {
        let out = self.run(args);
        assert_eq!(
            out.status.code(),
            Some(expected_code),
            "args={args:?}\nstdout={}\nstderr={}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let value: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "invalid json for {args:?}: {e}\nstdout={}\nstderr={}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        });
        assert_eq!(value["schema"], 1, "{value}");
        value
    }
}

struct ChildGuard(Option<Child>);

impl ChildGuard {
    fn new(child: Child) -> Self {
        Self(Some(child))
    }

    fn id(&self) -> u32 {
        self.0.as_ref().unwrap().id()
    }

    fn stop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        self.stop();
    }
}

fn http_get(addr: SocketAddr, path: &str) -> (u16, String, String) {
    let mut stream = TcpStream::connect_timeout(&addr, WAIT).expect("connect to troll serve");
    stream.set_read_timeout(Some(WAIT)).unwrap();
    stream.set_write_timeout(Some(WAIT)).unwrap();
    let host = format!("127.0.0.1:{}", addr.port());
    let req = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).unwrap();
    let mut raw = String::new();
    stream.read_to_string(&mut raw).unwrap();
    let (head, body) = raw
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("malformed HTTP response for {path}: {raw:?}"));
    let status_line = head.lines().next().unwrap_or("");
    let code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| panic!("bad status line for {path}: {status_line:?}"));
    (code, head.to_owned(), body.to_owned())
}

#[test]
fn live_listener_check_explain_drift_and_claim() {
    let qa = QaFixture::new();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let port_str = port.to_string();
    let my_pid = std::process::id();

    // 1. Live `check` must detect our listener and owner PID.
    let checked = qa.json(&["check", &port_str, "--json"], 0);
    assert_eq!(checked["verdict"], "in use", "{checked}");
    let listeners = checked["listeners"].as_array().unwrap();
    assert!(!listeners.is_empty(), "expected live listener: {checked}");
    assert!(
        listeners.iter().any(|l| {
            l["owners"]
                .as_array()
                .is_some_and(|owners| owners.iter().any(|o| o["pid"] == my_pid))
        }),
        "expected current PID {my_pid} in check owners: {checked}"
    );

    // 2. Live `explain` must include listener details and a non-empty verdict.
    let explained = qa.json(&["explain", &port_str, "--json"], 0);
    assert_eq!(explained["port"], port, "{explained}");
    assert!(
        !explained["listeners"].as_array().unwrap().is_empty(),
        "{explained}"
    );
    assert!(
        explained["verdict"].as_str().is_some_and(|v| !v.is_empty()),
        "{explained}"
    );

    // 3. Live `list --drift` must show our port in `listening_unclaimed`.
    let drift_before = qa.json(&["list", "--drift", "--json"], 0);
    assert!(
        drift_before["listening_unclaimed"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["port"] == port),
        "expected port {port} in listening_unclaimed: {drift_before}"
    );

    // 4. Claiming the port moves it out of `listening_unclaimed`.
    let claimed = qa.json(
        &[
            "claim",
            &port_str,
            "--project",
            "qa-live",
            "--service",
            "Live QA",
            "--json",
        ],
        0,
    );
    assert_eq!(claimed["port"], port, "{claimed}");
    let drift_after = qa.json(&["list", "--drift", "--json"], 0);
    assert!(
        !drift_after["listening_unclaimed"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["port"] == port),
        "claimed port {port} should no longer be unclaimed: {drift_after}"
    );

    drop(listener);
}

#[test]
fn live_lease_renew_release_and_history_restore() {
    let qa = QaFixture::new();
    let excluded = SystemProbe::new().excluded_ranges().unwrap_or_default();

    // 1. Acquire a real lease using live OS ephemeral + excluded ranges.
    let leased = qa.json(
        &[
            "lease",
            "--project",
            "qa-lease",
            "--purpose",
            "smoke",
            "--json",
        ],
        0,
    );
    let port = leased["port"].as_u64().unwrap() as u16;
    let leased_at = leased["leased_at"].as_str().unwrap().to_owned();
    assert!((20000..=24999).contains(&port), "{leased}");
    assert!(
        !excluded.iter().any(|r| r.contains(&port)),
        "leased port {port} fell inside OS excluded ranges {excluded:?}"
    );

    // 2. Renew with matching `--leased-at`.
    let port_str = port.to_string();
    let renewed = qa.json(
        &[
            "renew",
            &port_str,
            "--leased-at",
            &leased_at,
            "--for",
            "2h",
            "--json",
        ],
        0,
    );
    assert_eq!(renewed["port"], port, "{renewed}");

    // 3. Release with matching `--leased-at`.
    let released = qa.json(
        &["release", &port_str, "--leased-at", &leased_at, "--json"],
        0,
    );
    assert_eq!(released["port"], port, "{released}");

    // 4. Verify 30-day history captured the release and atomic restore works.
    let history = qa.json(&["history", "list", "--json"], 0);
    let entry_id = history["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| {
            e["lease"]
                .as_array()
                .is_some_and(|leases| leases.iter().any(|l| l["port"] == port))
        })
        .and_then(|e| e["id"].as_str())
        .unwrap_or_else(|| panic!("expected port {port} in history: {history}"))
        .to_owned();

    let restored = qa.json(&["history", "restore", &entry_id, "--json"], 0);
    assert_eq!(restored["history_id"], entry_id, "{restored}");
    let after = qa.json(&["check", &port_str, "--json"], 0);
    assert!(
        after["lease"]
            .as_array()
            .is_some_and(|leases| !leases.is_empty()),
        "expected restored lease: {after}"
    );
}

#[test]
fn live_serve_http_api_console_and_doctor_status() {
    let qa = QaFixture::new();
    let mut child = qa
        .command()
        .args(["serve", "--port", "0", "--json"])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn troll serve");
    let stderr = child.stderr.take().unwrap();
    let mut guard = ChildGuard::new(child);
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let reader = BufReader::new(stderr);
        for line in reader.lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });

    let line = rx
        .recv_timeout(WAIT)
        .expect("timed out waiting for troll serve listening event");
    let event: Value = serde_json::from_str(&line)
        .unwrap_or_else(|e| panic!("bad serve stderr JSON ({e}): {line:?}"));
    assert_eq!(event["event"], "listening", "{event}");
    let addr: SocketAddr = event["addr"].as_str().unwrap().parse().unwrap();
    assert_eq!(addr.ip(), Ipv4Addr::LOCALHOST);
    assert_ne!(addr.port(), 0);

    // 1. `/healthz` returns 200 OK.
    let (code, _, health_body) = http_get(addr, "/healthz");
    assert_eq!(code, 200, "{health_body}");

    // 2. `/` returns console HTML with running version badge and CSP header.
    let (code, headers, html) = http_get(addr, "/");
    assert_eq!(code, 200);
    assert!(
        headers
            .to_ascii_lowercase()
            .contains("content-security-policy:"),
        "missing CSP header: {headers}"
    );
    let expected_version = format!("v{}", env!("CARGO_PKG_VERSION"));
    assert!(
        html.contains(&expected_version),
        "console HTML missing version badge {expected_version}"
    );

    // 3. `/api/v1/snapshot` returns combined live snapshot JSON.
    let (code, _, snap_body) = http_get(addr, "/api/v1/snapshot");
    assert_eq!(code, 200, "{snap_body}");
    let snap: Value = serde_json::from_str(&snap_body).unwrap();
    assert!(
        snap["ports"].is_object() && snap["drift"].is_object(),
        "{snap}"
    );

    // 4. `troll doctor --json` verifies live `serve.status` (PID + start_time + boot_id!).
    let doctor = qa.json(&["doctor", "--json"], 0);
    let status_row = doctor["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "service")
        .unwrap_or_else(|| panic!("missing service row: {doctor}"));
    assert_eq!(
        status_row["status"],
        "ok",
        "expected running service status for pid {} on port {}: {status_row}",
        guard.id(),
        addr.port()
    );
    assert!(
        status_row["detail"]
            .as_str()
            .unwrap()
            .contains(&format!("running on port {}", addr.port())),
        "{status_row}"
    );

    guard.stop();
}

#[test]
fn live_mcp_stdio_initialize_and_tool_call() {
    let qa = QaFixture::new();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();

    let mut child = qa
        .command()
        .args(["mcp", "--json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn troll mcp");
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });

    let mut send = |msg: Value| {
        writeln!(stdin, "{msg}").unwrap();
        stdin.flush().unwrap();
    };

    // 1. Initialize handshake.
    send(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": {"name": "platform-qa", "version": "1"}
        }
    }));
    let init: Value = serde_json::from_str(&rx.recv_timeout(WAIT).unwrap()).unwrap();
    assert_eq!(init["result"]["serverInfo"]["name"], "troll", "{init}");
    assert_eq!(
        init["result"]["serverInfo"]["version"],
        env!("CARGO_PKG_VERSION"),
        "{init}"
    );
    send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));

    // 2. `tools/list` advertises all expected tools.
    send(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}));
    let listed: Value = serde_json::from_str(&rx.recv_timeout(WAIT).unwrap()).unwrap();
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    for expected in ["troll_check", "troll_list", "troll_lease", "troll_history"] {
        assert!(
            names.contains(&expected),
            "missing MCP tool {expected}: {names:?}"
        );
    }

    // 3. `tools/call` `troll_check` sees our real live listener.
    send(json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {"name": "troll_check", "arguments": {"port": port}}
    }));
    let called: Value = serde_json::from_str(&rx.recv_timeout(WAIT).unwrap()).unwrap();
    assert_ne!(called["result"]["isError"], true, "{called}");
    let structured = &called["result"]["structuredContent"];
    assert_eq!(structured["verdict"], "in use", "{called}");

    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success(), "troll mcp exit status: {status}");
    drop(listener);
}

#[test]
fn platform_setup_service_and_native_validator() {
    let qa = QaFixture::new();
    let first = qa.json(&["setup", "service", "--json"], 0);
    assert_eq!(first["status"], "written", "{first}");
    let path = first["path"].as_str().unwrap();
    assert!(Path::new(path).is_file(), "missing service file at {path}");
    let content = fs::read_to_string(path).unwrap();

    // Idempotent second run must report `unchanged`.
    let second = qa.json(&["setup", "service", "--json"], 0);
    assert_eq!(second["status"], "unchanged", "{second}");

    #[cfg(target_os = "linux")]
    {
        assert!(path.ends_with("systemd/user/troll.service"), "{path}");
        assert!(content.contains("[Unit]") && content.contains("[Service]"));
        assert!(content.contains("ExecStart=") && content.contains("Restart=on-failure"));
        assert!(
            first["next_commands"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c.as_str().is_some_and(|s| s.contains("systemctl --user"))),
            "{first}"
        );
    }

    #[cfg(target_os = "macos")]
    {
        assert!(
            path.ends_with("Library/LaunchAgents/io.troll.serve.plist"),
            "{path}"
        );
        assert!(content.contains("<string>io.troll.serve</string>"));
        // Validate the generated plist using macOS's native `plutil -lint`.
        let lint = Command::new("plutil")
            .args(["-lint", path])
            .output()
            .expect("run plutil -lint");
        assert!(
            lint.status.success(),
            "plutil -lint failed:\nstdout={}\nstderr={}",
            String::from_utf8_lossy(&lint.stdout),
            String::from_utf8_lossy(&lint.stderr)
        );
    }

    #[cfg(target_os = "windows")]
    {
        assert!(path.ends_with("troll-serve-task.xml"), "{path}");
        assert!(content.contains("<RunLevel>LeastPrivilege</RunLevel>"));
        assert!(content.contains("<LogonTrigger>"));
        assert!(content.contains("<RestartOnFailure>"));
        assert!(
            first["next_commands"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c.as_str().is_some_and(|s| s.contains("schtasks /Create"))),
            "{first}"
        );
        // Validate well-formed XML using native PowerShell `[xml]` parser.
        let ps = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!(
                    "$doc = [xml](Get-Content -LiteralPath '{}' -Raw); if ($doc.Task.version -ne '1.2') {{ exit 1 }}",
                    path.replace('\'', "''")
                ),
            ])
            .output()
            .expect("run PowerShell XML validator");
        assert!(
            ps.status.success(),
            "PowerShell XML validation failed:\nstdout={}\nstderr={}",
            String::from_utf8_lossy(&ps.stdout),
            String::from_utf8_lossy(&ps.stderr)
        );
    }
}

#[test]
fn platform_doctor_and_cli_surface_qa() {
    let qa = QaFixture::new();

    // 1. Seed a claim so the registry home exists, then `doctor --json` passes core OS checks.
    qa.json(
        &[
            "claim",
            "8765",
            "--project",
            "qa-doctor",
            "--service",
            "Doctor QA",
            "--json",
        ],
        0,
    );
    let doctor = qa.json(&["doctor", "--json"], 0);
    let checks = doctor["checks"].as_array().unwrap();
    for required in ["config", "ranges sane", "locking self-test", "probe"] {
        let row = checks
            .iter()
            .find(|r| r["name"] == required)
            .unwrap_or_else(|| panic!("missing doctor check {required}: {doctor}"));
        assert_eq!(row["status"], "ok", "check {required} not ok: {row}");
    }

    // 2. CLI `--version`, `--help`, and `--llm-guide` match on all OSes (including troll.exe).
    let version = qa.run(&["--version"]);
    assert!(version.status.success());
    assert_eq!(
        String::from_utf8(version.stdout).unwrap().trim(),
        format!("troll {}", env!("CARGO_PKG_VERSION"))
    );

    let help = qa.run(&["--help"]);
    assert!(help.status.success());
    let help_text = String::from_utf8(help.stdout).unwrap();
    assert!(
        help_text.contains("IF YOU ARE AN LLM:") && help_text.contains("COMMANDS:"),
        "{help_text}"
    );

    let guide = qa.run(&["--llm-guide"]);
    assert!(guide.status.success());
    assert!(
        String::from_utf8(guide.stdout)
            .unwrap()
            .contains("# troll: agent guide")
    );
}

#[test]
fn platform_init_yes_with_service_qa() {
    let qa = QaFixture::new();
    let init = qa.json(&["init", "--yes", "--service", "--json"], 0);
    assert_eq!(init["config"]["status"], "written", "{init}");
    let config_path = init["config"]["path"].as_str().unwrap();
    assert!(Path::new(config_path).is_file(), "missing config: {init}");
    let service = &init["service"];
    assert_eq!(service["status"], "written", "{init}");
    let service_path = service["path"].as_str().unwrap();
    assert!(
        Path::new(service_path).is_file(),
        "missing service file: {init}"
    );

    #[cfg(target_os = "macos")]
    {
        let lint = Command::new("plutil")
            .args(["-lint", service_path])
            .output()
            .expect("run plutil -lint");
        assert!(
            lint.status.success(),
            "plutil -lint failed on init plist: {}",
            String::from_utf8_lossy(&lint.stderr)
        );
    }

    // Re-running `init --yes` must preserve config.toml unchanged.
    let before = fs::read(config_path).unwrap();
    let again = qa.json(&["init", "--yes", "--json"], 0);
    assert_eq!(again["config"]["status"], "kept", "{again}");
    assert_eq!(fs::read(config_path).unwrap(), before);
}

#[test]
fn live_udp_bind_check_explain_claim_sync_and_env_qa() {
    let qa = QaFixture::new();
    let udp = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind localhost UDP socket");
    let port = udp.local_addr().unwrap().port();
    let port_str = port.to_string();

    // 1. Live UDP `check --proto udp` must report `in use` with a UDP listener.
    let checked = qa.json(&["check", &port_str, "--proto", "udp", "--json"], 0);
    assert_eq!(checked["verdict"], "in use", "{checked}");
    assert_eq!(checked["protocol"], "udp", "{checked}");
    let listeners = checked["listeners"].as_array().unwrap();
    assert!(
        listeners.iter().any(|l| l["protocol"] == "udp"),
        "expected UDP listener in check output: {checked}"
    );

    // 2. Live UDP `explain --proto udp` must report protocol `udp` and the live listener.
    let explained = qa.json(&["explain", &port_str, "--proto", "udp", "--json"], 0);
    assert_eq!(explained["protocol"], "udp", "{explained}");
    assert!(
        !explained["listeners"].as_array().unwrap().is_empty(),
        "expected UDP listener in explain output: {explained}"
    );

    // 3. Same port can hold both a TCP claim and a UDP claim simultaneously.
    let tcp_claim = qa.json(
        &[
            "claim",
            &port_str,
            "--project",
            "qa-dual",
            "--service",
            "Dual TCP",
            "--proto",
            "tcp",
            "--json",
        ],
        0,
    );
    assert_eq!(tcp_claim["port"], port, "{tcp_claim}");
    let udp_claim = qa.json(
        &[
            "claim",
            &port_str,
            "--project",
            "qa-dual",
            "--service",
            "Dual UDP",
            "--proto",
            "udp",
            "--json",
        ],
        0,
    );
    assert_eq!(udp_claim["port"], port, "{udp_claim}");
    assert_eq!(udp_claim["protocol"], "udp", "{udp_claim}");

    // 4. `list --proto udp` shows our claimed UDP port even if it is in the ephemeral range.
    let listed = qa.json(&["list", "--proto", "udp", "--json"], 0);
    assert!(
        listed["apps"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["port"] == port && row["protocol"] == "udp"),
        "expected claimed UDP port {port} in list --proto udp: {listed}"
    );

    // 5. `troll sync` reserves TCP + UDP components from `troll.toml` and writes `.env` atomically.
    let manifest_path = qa.root().join("troll.toml");
    let env_path = qa.root().join(".env");
    fs::write(
        &env_path,
        "# existing header\nKEEP_ME=unchanged\nexport PORT_API=9999\n",
    )
    .unwrap();
    fs::write(
        &manifest_path,
        r#"app = "qa-sync"

[ports.api]
service = "API server"

[ports.metrics]
role = "service"
proto = "udp"
service = "StatsD sink"
"#,
    )
    .unwrap();

    let manifest_str = manifest_path.to_str().unwrap();
    let env_str = env_path.to_str().unwrap();

    let dry = qa.json(&["sync", "--file", manifest_str, "--dry-run", "--json"], 0);
    assert_eq!(dry["dry_run"], true, "{dry}");
    let dry_entries = dry["entries"].as_array().unwrap();
    assert_eq!(dry_entries.len(), 2, "{dry}");
    assert!(
        dry_entries.iter().all(|e| e["action"] == "would_create"),
        "{dry}"
    );

    let synced = qa.json(
        &[
            "sync",
            "--file",
            manifest_str,
            "--write-env",
            env_str,
            "--json",
        ],
        0,
    );
    assert_eq!(synced["dry_run"], false, "{synced}");
    let synced_entries = synced["entries"].as_array().unwrap();
    assert_eq!(synced_entries.len(), 2, "{synced}");
    assert!(
        synced_entries.iter().all(|e| e["action"] == "created"),
        "{synced}"
    );
    assert_eq!(synced["env_written"]["path"], env_str, "{synced}");

    // Re-running `troll sync` is idempotent.
    let synced_again = qa.json(&["sync", "--file", manifest_str, "--json"], 0);
    let again_entries = synced_again["entries"].as_array().unwrap();
    assert_eq!(again_entries.len(), 2, "{synced_again}");
    assert!(
        again_entries.iter().all(|e| e["action"] == "unchanged"),
        "{synced_again}"
    );

    // `.env` preserved header, KEEP_ME, and `export ` prefix while updating PORT_API and appending PORT_METRICS.
    let env_contents = fs::read_to_string(&env_path).unwrap();
    assert!(env_contents.contains("# existing header"), "{env_contents}");
    assert!(env_contents.contains("KEEP_ME=unchanged"), "{env_contents}");
    assert!(env_contents.contains("export PORT_API="), "{env_contents}");
    assert!(!env_contents.contains("PORT_API=9999"), "{env_contents}");
    assert!(env_contents.contains("PORT_METRICS="), "{env_contents}");

    // `troll env qa-sync --write` works standalone too.
    let env_out = qa.json(&["env", "qa-sync", "--write", env_str, "--json"], 0);
    assert_eq!(env_out["written"]["path"], env_str, "{env_out}");

    drop(udp);
}
