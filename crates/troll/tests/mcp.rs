#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{self, BufRead, BufReader, Write},
    process::{ChildStdin, Command, Output, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::Duration,
};

use serde_json::{Value, json};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

mod support;

const WAIT: Duration = Duration::from_secs(15);
const INLINE_VERSION: &str = "2026-07-28";
const HANDSHAKE_VERSION: &str = "2025-11-25";
const SUPPORTED_VERSIONS: [&str; 2] = [INLINE_VERSION, HANDSHAKE_VERSION];
const PROTOCOL_VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const CLAIM_PORT: u16 = 8123;
const STALE: &str = "2000-01-01T00:00:00Z";
#[cfg(debug_assertions)]
const TCP_HEADER: &str =
    "  sl  local_address rem_address st tx_queue rx_queue tr tm->when retrnsmt uid timeout inode\n";

struct Fixture(support::TempDir);

impl Fixture {
    fn new() -> Self {
        let dir = support::TempDir::new();
        #[cfg(debug_assertions)]
        {
            let proc = dir.path().join("proc");
            fs::create_dir_all(proc.join("net")).unwrap();
            fs::create_dir_all(proc.join("sys/net/ipv4")).unwrap();
            fs::write(
                proc.join("sys/net/ipv4/ip_local_port_range"),
                "32768\t60999\n",
            )
            .unwrap();
            fs::write(proc.join("net/tcp"), TCP_HEADER).unwrap();
        }
        Self(dir)
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_troll"));
        command
            .env("HOME", self.0.path().join("home"))
            .env("XDG_CONFIG_HOME", self.0.path().join("config"))
            .env("XDG_STATE_HOME", self.0.path().join("state"))
            .env("TROLL_HOLDER", "mcp-test")
            .stdin(Stdio::null());
        #[cfg(debug_assertions)]
        command.env("TROLL_TEST_PROC_ROOT", self.0.path().join("proc"));
        command
    }

    fn cli(&self, args: &[&str], exit: i32) -> Value {
        let output = self.command().args(args).arg("--json").output().unwrap();
        assert_eq!(output.status.code(), Some(exit), "{args:?}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    }

    fn check(&self, port: u16) -> Value {
        self.cli(&["check", &port.to_string()], 0)
    }

    fn registry(&self) -> Option<Vec<u8>> {
        match fs::read(self.0.path().join("config/troll/registry.toml")) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => panic!("reading registry: {error}"),
        }
    }
}

struct Client {
    stdin: ChildStdin,
    stdout: Receiver<io::Result<String>>,
    exit: Receiver<io::Result<Output>>,
    last_id: u64,
}

impl Client {
    fn launch(mut command: Command) -> Self {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let reader = BufReader::new(child.stdout.take().unwrap());
        let (lines, stdout) = mpsc::channel();
        thread::spawn(move || {
            for line in reader.lines() {
                if lines.send(line).is_err() {
                    break;
                }
            }
        });
        let (finish, exit) = mpsc::channel();
        // Reap even if a test assertion fails and drops stdin.
        thread::spawn(move || {
            let _ = finish.send(child.wait_with_output());
        });
        Self {
            stdin,
            stdout,
            exit,
            last_id: 0,
        }
    }

    fn open(fixture: &Fixture) -> Self {
        let mut command = fixture.command();
        command.args(["mcp", "--json"]);
        Self::launch(command)
    }

    fn start(fixture: &Fixture) -> Self {
        Self::start_with_version(fixture, HANDSHAKE_VERSION)
    }

    fn start_with_version(fixture: &Fixture, version: &str) -> Self {
        let mut client = Self::open(fixture);
        let reply = client.request(
            "initialize",
            json!({
                "protocolVersion": version,
                "capabilities": {},
                "clientInfo": {"name": "troll-integration-test", "version": "1"}
            }),
        );
        let server = &reply["result"];
        assert_eq!(server["protocolVersion"], HANDSHAKE_VERSION, "{reply}");
        assert_eq!(server["serverInfo"]["name"], "troll");
        assert_eq!(server["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
        assert!(server["capabilities"]["tools"].is_object());
        assert!(server["instructions"].as_str().unwrap().contains("port 0"));
        client.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        client
    }

    fn send(&mut self, message: Value) {
        writeln!(self.stdin, "{message}").unwrap();
        self.stdin.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.last_id += 1;
        let id = self.last_id;
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let line = self.stdout.recv_timeout(WAIT).expect(method).unwrap();
        let reply: Value = serde_json::from_str(&line).unwrap_or_else(|e| {
            panic!("stdout contained a non-JSON line ({e}): {line:?}");
        });
        assert_eq!(reply["jsonrpc"], "2.0", "{reply}");
        assert_eq!(reply["id"], id, "{reply}");
        assert_ne!(reply.get("result").is_some(), reply.get("error").is_some());
        reply
    }

    fn request_inline(&mut self, version: &str, method: &str, mut params: Value) -> Value {
        params["_meta"] = json!({
            (PROTOCOL_VERSION_KEY): version,
            "io.modelcontextprotocol/clientCapabilities": {},
            "io.modelcontextprotocol/clientInfo": {"name": "troll-integration-test", "version": "1"}
        });
        self.request(method, params)
    }

    fn call(&mut self, name: &str, arguments: Value, is_error: bool) -> Value {
        let reply = self.request("tools/call", json!({"name": name, "arguments": arguments}));
        tool_result(&reply, is_error)
    }

    fn call_inline(&mut self, name: &str, arguments: Value) -> Value {
        let reply = self.request_inline(
            INLINE_VERSION,
            "tools/call",
            json!({"name": name, "arguments": arguments}),
        );
        tool_result(&reply, false)
    }

    fn finish(self) {
        drop(self.stdin);
        let output = self
            .exit
            .recv_timeout(WAIT)
            .expect("MCP server did not exit after stdin closed")
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
        assert!(matches!(
            self.stdout.recv_timeout(WAIT),
            Err(RecvTimeoutError::Disconnected)
        ));
    }
}

fn tool_result(reply: &Value, is_error: bool) -> Value {
    let result = &reply["result"];
    assert_eq!(result["isError"], is_error, "{reply}");
    let structured = &result["structuredContent"];
    assert!(structured.is_object(), "{result}");
    assert_eq!(structured["schema"], 1);
    let content = result["content"].as_array().unwrap();
    assert_eq!(content.len(), 1);
    assert_eq!(content[0]["type"], "text");
    let text: Value = serde_json::from_str(content[0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(text, *structured);
    structured.clone()
}

fn entry_with_schema(mut entry: Value) -> Value {
    entry["schema"] = json!(1);
    entry
}

#[test]
fn mutation_tool_descriptions_require_an_identity_from_your_own_lease_reply() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let reply = client.request("tools/list", json!({}));
    let tools = reply["result"]["tools"].as_array().unwrap();
    for name in ["troll_lease", "troll_renew", "troll_release", "troll_claim"] {
        let tool = tools.iter().find(|tool| tool["name"] == name).unwrap();
        let description = tool["description"].as_str().unwrap();
        assert!(
            description
                .contains("If a lease reply was lost, do not renew or release any lease you find."),
            "{name}: {description}"
        );
        assert!(description.contains("Take a new lease if needed and let the unknown one expire."));
        assert!(description.contains("troll sweep"));
        assert!(description.contains("leased_at from your own lease reply"));
        assert!(
            !description.contains("project and purpose"),
            "{name}: {description}"
        );
        for obsolete in ["only know its port", "before the first attempt"] {
            assert!(!description.contains(obsolete), "{name}: {description}");
        }
        if name != "troll_lease" {
            assert!(
                description.contains("lock timeout"),
                "{name}: {description}"
            );
            assert!(
                description.contains("snapshot may precede"),
                "{name}: {description}"
            );
        }
        if matches!(name, "troll_renew" | "troll_release") {
            assert!(description.contains("If you no longer have it, let the lease expire"));
            assert!(description.contains("Retry only with the same leased_at"));
            assert!(description.contains("A different leased_at identifies a replacement"));
        }
    }
    client.finish();
}

fn assert_error(value: &Value, kind: &str, exit_code: u8) {
    assert_eq!(value["error"]["kind"], kind, "{value}");
    assert_eq!(value["error"]["exit_code"], exit_code, "{value}");
    assert!(!value["error"]["message"].as_str().unwrap().is_empty());
}

#[test]
fn lists_exactly_six_tools_with_strict_input_schemas() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let reply = client.request("tools/list", json!({}));
    let tools = reply["result"]["tools"].as_array().unwrap();
    let mut names = Vec::new();
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        names.push(name);
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
        assert_eq!(tool["inputSchema"]["additionalProperties"], false, "{tool}");
        assert!(tool["inputSchema"]["properties"].is_object(), "{tool}");
        let description = tool["description"].as_str().unwrap();
        if name != "troll_release" {
            assert!(description.contains("port 0"), "{tool}");
        }
        if matches!(name, "troll_renew" | "troll_release") {
            let schema = &tool["inputSchema"];
            assert!(
                schema["required"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("leased_at")),
                "{tool}"
            );
            assert_eq!(
                schema["properties"]["leased_at"]["type"], "string",
                "{tool}"
            );
        }
    }
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "troll_check",
            "troll_claim",
            "troll_lease",
            "troll_list",
            "troll_release",
            "troll_renew",
        ]
    );
    client.finish();
}

#[test]
fn inline_discovery_and_lease_flow_without_initialize() {
    let fixture = Fixture::new();
    let mut client = Client::open(&fixture);
    let reply = client.request_inline(INLINE_VERSION, "server/discover", json!({}));
    let discovery = &reply["result"];
    assert_eq!(
        discovery["supportedVersions"],
        json!(SUPPORTED_VERSIONS),
        "{reply}"
    );
    assert_eq!(discovery["resultType"], "complete", "{reply}");
    assert_eq!(discovery["ttlMs"], 0, "{reply}");
    assert_eq!(discovery["cacheScope"], "private", "{reply}");
    assert!(discovery["capabilities"]["tools"].is_object(), "{reply}");
    let server = &discovery["_meta"]["io.modelcontextprotocol/serverInfo"];
    assert_eq!(server["name"], "troll", "{reply}");
    assert_eq!(server["version"], env!("CARGO_PKG_VERSION"), "{reply}");
    assert!(
        discovery["instructions"]
            .as_str()
            .unwrap()
            .contains("port 0")
    );

    let reply = client.request_inline(INLINE_VERSION, "tools/list", json!({}));
    assert_eq!(reply["result"]["resultType"], "complete", "{reply}");
    assert_eq!(reply["result"]["ttlMs"], 0, "{reply}");
    assert_eq!(reply["result"]["cacheScope"], "public", "{reply}");
    let names: Vec<_> = reply["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "troll_check",
            "troll_claim",
            "troll_lease",
            "troll_list",
            "troll_release",
            "troll_renew"
        ]
    );
    let reply = client.request_inline(
        INLINE_VERSION,
        "tools/call",
        json!({"name": "troll_check", "arguments": {"port": CLAIM_PORT}}),
    );
    assert_eq!(reply["result"]["resultType"], "complete", "{reply}");
    tool_result(&reply, false);
    let reply = client.request_inline(
        INLINE_VERSION,
        "tools/call",
        json!({"name": "troll_check", "arguments": {"port": 0}}),
    );
    assert_eq!(reply["result"]["resultType"], "complete", "{reply}");
    assert_error(&tool_result(&reply, true), "InvalidRequest", 2);

    let lease = client.call_inline(
        "troll_lease",
        json!({"project": "demo", "purpose": "preview"}),
    );
    let port = lease["port"].as_u64().unwrap();
    let check = client.call_inline("troll_check", json!({"port": port}));
    assert_eq!(check["verdict"], "claimed");
    assert_eq!(lease, entry_with_schema(check["lease"][0].clone()));
    let released = client.call_inline(
        "troll_release",
        json!({"port": port, "leased_at": check["lease"][0]["leased_at"]}),
    );
    let mut expected = lease;
    expected["tier"] = json!("lease");
    assert_eq!(released, expected);
    let check = client.call_inline("troll_check", json!({"port": port}));
    assert_eq!(check["verdict"], "free");
    assert_eq!(check["lease"], json!([]));
    client.finish();
}

#[test]
fn inline_protocol_errors_keep_the_server_running() {
    let fixture = Fixture::new();
    let mut client = Client::open(&fixture);
    let unsupported = "2025-06-18";
    // Check both stdio startup and requests after the inline lifecycle starts.
    for _ in 0..2 {
        let reply = client.request_inline(unsupported, "tools/list", json!({}));
        assert_eq!(reply["error"]["code"], -32022, "{reply}");
        assert_eq!(reply["error"]["data"]["requested"], unsupported, "{reply}");
        assert_eq!(
            reply["error"]["data"]["supported"],
            json!(SUPPORTED_VERSIONS),
            "{reply}"
        );
        let reply = client.request("tools/list", json!({}));
        assert_eq!(reply["error"]["code"], -32602, "{reply}");
        assert!(
            reply["error"]["message"]
                .as_str()
                .unwrap()
                .contains(PROTOCOL_VERSION_KEY)
        );
        let reply = client.request_inline(INLINE_VERSION, "tools/list", json!({}));
        assert!(reply["result"]["tools"].is_array(), "{reply}");
    }

    for params in [
        json!({"name": "troll_check", "arguments": []}),
        json!({"name": "troll_unknown", "arguments": {}}),
    ] {
        let reply = client.request_inline(INLINE_VERSION, "tools/call", params);
        assert_eq!(reply["error"]["code"], -32602, "{reply}");
    }
    let reply = client.request_inline(INLINE_VERSION, "troll/unknown", json!({}));
    assert_eq!(reply["error"]["code"], -32601, "{reply}");
    let reply = client.request_inline(INLINE_VERSION, "tools/list", json!({}));
    assert!(reply["result"]["tools"].is_array(), "{reply}");
    client.finish();
}

#[test]
fn initialize_counters_the_oldest_version_with_2025_11_25() {
    let fixture = Fixture::new();
    let mut client = Client::start_with_version(&fixture, "2024-11-05");
    let reply = client.request("tools/list", json!({}));
    assert!(reply["result"]["tools"].is_array(), "{reply}");
    client.finish();
}

#[test]
fn ping_before_lifecycle_selection_bypasses_version_validation() {
    let fixture = Fixture::new();
    let mut client = Client::open(&fixture);
    let reply = client.request_inline("2025-06-18", "ping", json!({}));
    assert_eq!(reply["result"], json!({}), "{reply}");
    let reply = client.request_inline(INLINE_VERSION, "tools/list", json!({}));
    assert!(reply["result"]["tools"].is_array(), "{reply}");
    let reply = client.request_inline(INLINE_VERSION, "ping", json!({}));
    assert_eq!(reply["error"]["code"], -32601, "{reply}");
    client.finish();
}

#[test]
fn leases_checks_renews_and_releases_with_cli_json() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let lease = client.call(
        "troll_lease",
        json!({
            "project": "demo",
            "purpose": "preview",
            "duration": "30m",
            "pid": std::process::id(),
            "bind": "::1"
        }),
        false,
    );
    let port = u16::try_from(lease["port"].as_u64().unwrap()).unwrap();
    let leased_at = lease["leased_at"].as_str().unwrap();
    let check = client.call("troll_check", json!({"port": port}), false);
    assert_eq!(check, fixture.check(port));
    assert_eq!(check["verdict"], "claimed");
    assert_eq!(lease, entry_with_schema(check["lease"][0].clone()));
    assert_eq!(lease["holder"], "mcp-test");
    assert_eq!(lease["holder_pid"], std::process::id());
    assert_eq!(lease["bind"], "::1");
    assert_eq!(lease["project"], "demo");
    assert_eq!(lease["purpose"], "preview");
    let timestamp =
        |value: &Value| OffsetDateTime::parse(value.as_str().unwrap(), &Rfc3339).unwrap();
    assert_eq!(
        timestamp(&lease["expires_at"]) - timestamp(&lease["leased_at"]),
        Duration::from_secs(30 * 60)
    );

    let renewed = client.call(
        "troll_renew",
        json!({"port": port, "duration": "2h", "leased_at": leased_at}),
        false,
    );
    assert_eq!(renewed["leased_at"], leased_at);
    assert!(timestamp(&renewed["expires_at"]) > timestamp(&lease["expires_at"]));
    assert_eq!(
        renewed,
        entry_with_schema(fixture.check(port)["lease"][0].clone())
    );

    let registry_before = fixture.registry();
    let refused = client.call(
        "troll_renew",
        json!({"port": port, "leased_at": STALE}),
        true,
    );
    assert_eq!(fixture.registry(), registry_before);
    assert_error(&refused, "Changed", 3);

    let released = client.call(
        "troll_release",
        json!({"port": port, "leased_at": leased_at}),
        false,
    );
    let mut cli_release_shape = renewed;
    cli_release_shape["tier"] = json!("lease");
    assert_eq!(released, cli_release_shape);
    let check = client.call("troll_check", json!({"port": port}), false);
    assert_eq!(check, fixture.check(port));
    assert_eq!(check["verdict"], "free");
    assert_eq!(check["lease"], json!([]));
    client.finish();
}

#[test]
fn renew_and_release_require_identity_and_preserve_replacement_lease() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let lease = client.call(
        "troll_lease",
        json!({"project": "demo", "purpose": "preview"}),
        false,
    );
    let port = u16::try_from(lease["port"].as_u64().unwrap()).unwrap();
    let original_identity = lease["leased_at"].as_str().unwrap();
    client.call(
        "troll_release",
        json!({"port": port, "leased_at": original_identity}),
        false,
    );
    let replacement = client.call(
        "troll_lease",
        json!({"project": "replacement", "purpose": "preview", "duration": "2h"}),
        false,
    );
    assert_eq!(replacement["port"], port);
    assert_ne!(replacement["leased_at"], original_identity);
    let before = fixture.check(port);
    assert_eq!(replacement, entry_with_schema(before["lease"][0].clone()));
    for name in ["troll_renew", "troll_release"] {
        let registry_before = fixture.registry();
        let error = client.call(name, json!({"port": port}), true);
        assert_eq!(fixture.registry(), registry_before);
        assert_error(&error, "InvalidRequest", 2);
        assert!(
            error["error"]["message"]
                .as_str()
                .unwrap()
                .contains("leased_at")
        );
        assert_eq!(fixture.check(port), before);

        let registry_before = fixture.registry();
        let error = client.call(
            name,
            json!({"port": port, "leased_at": original_identity}),
            true,
        );
        assert_eq!(fixture.registry(), registry_before);
        assert_error(&error, "Changed", 3);
        assert_eq!(fixture.check(port), before);
    }
    client.finish();
}

#[test]
fn release_refuses_permanent_claim() {
    let fixture = Fixture::new();
    fixture.cli(&["lease", "--project", "demo", "--purpose", "fixture"], 0);
    let mut client = Client::start(&fixture);
    let claim = client.call(
        "troll_claim",
        json!({
            "port": CLAIM_PORT,
            "project": "shared-cache",
            "service": "Redis",
            "role": "service",
            "bind": "::1",
            "container": "redis",
            "used_by": ["demo"]
        }),
        false,
    );
    assert_eq!(claim["role"], "service");
    assert_eq!(claim["bind"], "::1");
    assert_eq!(claim["container"], "redis");
    assert_eq!(claim["used_by"], json!(["demo"]));
    let registry_before = fixture.registry();
    let error = client.call(
        "troll_release",
        json!({"port": CLAIM_PORT, "leased_at": STALE}),
        true,
    );
    assert_eq!(fixture.registry(), registry_before);
    assert_error(&error, "NotFound", 3);
    let check = client.call("troll_check", json!({"port": CLAIM_PORT}), false);
    assert_eq!(check, fixture.check(CLAIM_PORT));
    assert_eq!(claim, entry_with_schema(check["permanent"][0].clone()));

    let listed = client.call("troll_list", json!({"role": "service"}), false);
    assert_eq!(listed, fixture.cli(&["list", "--role", "service"], 0));
    assert_eq!(listed["services"][0]["port"], CLAIM_PORT);
    let drift = client.call(
        "troll_list",
        json!({"kind": "third-party", "role": "service", "drift": true}),
        false,
    );
    assert_eq!(
        drift,
        fixture.cli(
            &[
                "list",
                "--kind",
                "third-party",
                "--role",
                "service",
                "--drift"
            ],
            0
        )
    );
    client.finish();
}

#[test]
fn handshake_protocol_errors_keep_the_server_running() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    for params in [
        json!({"name": "troll_check", "arguments": []}),
        json!({"name": "troll_unknown", "arguments": {}}),
        json!({"arguments": {}}),
    ] {
        let reply = client.request("tools/call", params);
        assert_eq!(reply["error"]["code"], -32602, "{reply}");
        let check = client.call("troll_check", json!({"port": CLAIM_PORT}), false);
        assert_eq!(check, fixture.check(CLAIM_PORT));
    }
    let reply = client.request("troll/unknown", json!({}));
    assert_eq!(reply["error"]["code"], -32601, "{reply}");
    let check = client.call("troll_check", json!({"port": CLAIM_PORT}), false);
    assert_eq!(check, fixture.check(CLAIM_PORT));
    client.finish();
}

#[test]
fn invalid_tool_arguments_are_results_and_preserve_registry_on_both_lifecycles() {
    for inline in [false, true] {
        let fixture = Fixture::new();
        let lease = fixture.cli(&["lease", "--project", "demo", "--purpose", "fixture"], 0);
        let lease_port = lease["port"].as_u64().unwrap();
        fixture.cli(
            &[
                "claim",
                &CLAIM_PORT.to_string(),
                "--project",
                "demo",
                "--service",
                "web",
            ],
            0,
        );
        let mut client = if inline {
            Client::open(&fixture)
        } else {
            Client::start(&fixture)
        };
        let before = fixture.check(CLAIM_PORT);
        assert!(fixture.registry().is_some());
        for (name, arguments, field) in [
            ("troll_check", json!({"port": 0}), "port"),
            (
                "troll_check",
                json!({"port": CLAIM_PORT, "extra": true}),
                "extra",
            ),
            ("troll_check", json!({"port": "8123"}), "port"),
            ("troll_list", json!({"kind": "nope"}), "kind"),
            ("troll_release", json!({"port": lease_port}), "leased_at"),
            (
                "troll_renew",
                json!({"port": lease_port, "leased_at": null}),
                "leased_at",
            ),
            (
                "troll_release",
                json!({"port": lease_port, "leased_at": "bad"}),
                "leased_at",
            ),
            (
                "troll_renew",
                json!({"port": lease_port, "leased_at": "2026-01-01T00:00:00.1234567890Z"}),
                "leased_at",
            ),
            (
                "troll_lease",
                json!({"project": "demo", "purpose": "preview", "duration": "0h"}),
                "duration",
            ),
            ("troll_lease", json!({"purpose": "preview"}), "project"),
        ] {
            let registry_before = fixture.registry();
            let params = json!({"name": name, "arguments": arguments});
            let reply = if inline {
                client.request_inline(INLINE_VERSION, "tools/call", params)
            } else {
                client.request("tools/call", params)
            };
            assert_eq!(fixture.registry(), registry_before, "{name}");
            let error = tool_result(&reply, true);
            assert_error(&error, "InvalidRequest", 2);
            assert!(
                error["error"]["message"].as_str().unwrap().contains(field),
                "{error}"
            );
            let params = json!({"name": "troll_check", "arguments": {"port": CLAIM_PORT}});
            let check = if inline {
                client.request_inline(INLINE_VERSION, "tools/call", params)
            } else {
                client.request("tools/call", params)
            };
            assert_eq!(tool_result(&check, false), before);
        }
        for params in [
            json!({"name": "troll_check", "arguments": []}),
            json!({"name": "troll_unknown", "arguments": {}}),
            json!({"arguments": {}}),
        ] {
            let registry_before = fixture.registry();
            let reply = if inline {
                client.request_inline(INLINE_VERSION, "tools/call", params)
            } else {
                client.request("tools/call", params)
            };
            assert_eq!(fixture.registry(), registry_before);
            assert_eq!(reply["error"]["code"], -32602, "{reply}");
            let params = json!({"name": "troll_check", "arguments": {"port": CLAIM_PORT}});
            let check = if inline {
                client.request_inline(INLINE_VERSION, "tools/call", params)
            } else {
                client.request("tools/call", params)
            };
            assert_eq!(tool_result(&check, false), before);
        }
        client.finish();
    }
}

#[test]
fn domain_errors_match_cli_and_keep_the_server_running() {
    let fixture = Fixture::new();
    fixture.cli(&["lease", "--project", "demo", "--purpose", "fixture"], 0);
    let mut client = Client::start(&fixture);
    let registry_before = fixture.registry();
    let error = client.call(
        "troll_claim",
        json!({"port": CLAIM_PORT, "project": "Invalid Project", "service": "web"}),
        true,
    );
    assert_eq!(fixture.registry(), registry_before);
    assert_error(&error, "InvalidRequest", 2);
    assert_eq!(
        error,
        fixture.cli(
            &[
                "claim",
                &CLAIM_PORT.to_string(),
                "--project",
                "Invalid Project",
                "--service",
                "web"
            ],
            2,
        )
    );
    let claim = client.call(
        "troll_claim",
        json!({"port": CLAIM_PORT, "project": "demo", "service": "web"}),
        false,
    );
    assert_eq!(claim["role"], "app");
    let registry_before = fixture.registry();
    let duplicate = client.call(
        "troll_claim",
        json!({"port": CLAIM_PORT, "project": "other", "service": "web"}),
        true,
    );
    assert_eq!(fixture.registry(), registry_before);
    assert_error(&duplicate, "PortTaken", 3);
    assert_eq!(
        duplicate,
        fixture.cli(
            &[
                "claim",
                &CLAIM_PORT.to_string(),
                "--project",
                "other",
                "--service",
                "web"
            ],
            3,
        )
    );
    client.finish();
}

#[cfg(debug_assertions)]
#[test]
fn probe_failure_matches_cli_and_keeps_the_server_running() {
    let fixture = Fixture::new();
    let tcp = fixture.0.path().join("proc/net/tcp");
    fs::write(&tcp, "invalid TCP header\n").unwrap();
    let mut client = Client::start(&fixture);
    let error = client.call("troll_check", json!({"port": CLAIM_PORT}), true);
    assert_error(&error, "Probe", 1);
    assert_eq!(error, fixture.cli(&["check", &CLAIM_PORT.to_string()], 1));
    fs::write(tcp, TCP_HEADER).unwrap();
    let check = client.call("troll_check", json!({"port": CLAIM_PORT}), false);
    assert_eq!(check, fixture.check(CLAIM_PORT));
    client.finish();
}

#[test]
fn eof_before_initialization_exits_successfully() {
    let fixture = Fixture::new();
    let mut command = fixture.command();
    command.arg("mcp");
    Client::launch(command).finish();
}

#[test]
fn help_explains_json_and_usage_errors_use_stderr() {
    let fixture = Fixture::new();
    let help = fixture.command().args(["mcp", "--help"]).output().unwrap();
    assert_eq!(help.status.code(), Some(0), "{help:?}");
    assert!(help.stderr.is_empty());
    let help = String::from_utf8(help.stdout).unwrap();
    assert!(help.contains("The MCP protocol is always JSON. --json has no effect."));
    for args in [["mcp", "--json", "--bogus"], ["--json", "mcp", "--bogus"]] {
        let error = fixture.command().args(args).output().unwrap();
        assert_eq!(error.status.code(), Some(2), "{error:?}");
        assert!(error.stdout.is_empty(), "{error:?}");
        assert!(String::from_utf8_lossy(&error.stderr).contains("--bogus"));
    }
}
