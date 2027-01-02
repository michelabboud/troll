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
            // Host runtime CLIs can initialize container storage under the fixture HOME.
            .env("PATH", self.0.path().join("no-runtimes"))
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

    fn registry_backup(&self) -> Vec<u8> {
        fs::read(self.0.path().join("config/troll/registry.toml.bak")).unwrap()
    }
}

struct Client {
    pid: u32,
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
        let pid = child.id();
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
            pid,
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
    assert!(entry["tag"].is_string());
    entry.as_object_mut().unwrap().remove("link");
    entry["schema"] = json!(1);
    entry
}

#[test]
fn persisted_access_policy_reaches_running_mcp_clients_and_leaves_cli_independent() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    client.call("troll_check", json!({"port": CLAIM_PORT}), false);
    let before = fixture.registry();
    let state = fixture.0.path().join("state/troll");
    fs::create_dir_all(&state).unwrap();
    let policy_path = state.join("access-policy.json");
    let policy = |http_api: &str, mcp: &str| {
        fs::write(
            &policy_path,
            json!({"schema":1,"http_api":http_api,"mcp":mcp}).to_string(),
        )
        .unwrap();
    };
    policy("off", "read-only");
    client.call("troll_check", json!({"port": CLAIM_PORT}), false);
    client.call("troll_zone", json!({"action":"list"}), false);
    client.call("troll_history", json!({"action":"list"}), false);
    let refused = client.call(
        "troll_claim",
        json!({"port":CLAIM_PORT,"project":"policy","service":"web"}),
        true,
    );
    assert_eq!(refused["error"]["kind"], "AccessDenied");
    assert_eq!(refused["error"]["exit_code"], 3);
    assert_eq!(fixture.registry(), before);

    policy("read-write", "off");
    let refused = client.call("troll_check", json!({"port":CLAIM_PORT}), true);
    assert_eq!(refused["error"]["kind"], "AccessDenied");
    // CLI reads remain usable while MCP is Off.
    fixture.check(CLAIM_PORT);
    client.finish();

    // A client-launched replacement observes the persisted setting too.
    let mut client = Client::start(&fixture);
    let refused = client.call("troll_check", json!({"port":CLAIM_PORT}), true);
    assert_eq!(refused["error"]["kind"], "AccessDenied");
    policy("off", "read-write");
    client.call(
        "troll_claim",
        json!({"port":CLAIM_PORT,"project":"policy","service":"web"}),
        false,
    );
    assert!(fixture.registry().is_some());
    fs::write(&policy_path, b"{").unwrap();
    let invalid = client.call("troll_check", json!({"port":CLAIM_PORT}), true);
    assert_eq!(invalid["error"]["kind"], "AccessPolicyError");
    client.finish();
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
            assert!(description.contains("retry only with the same leased_at"));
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

fn claim_shared_component(client: &mut Client) -> Value {
    client.call(
        "troll_claim",
        json!({"port": CLAIM_PORT + 1, "project": "consumer", "service": "api"}),
        false,
    );
    client.call(
        "troll_claim",
        json!({
            "port": CLAIM_PORT, "project": "demo", "service": "web", "role": "service",
            "component": "web", "used_by": ["consumer"]
        }),
        false,
    )
}

fn positional_clear_used_by() -> Value {
    // The fifth slot of the full EditFields sequence was clear_used_by.
    json!([
        null, null, null, null, true, null, null, null, false, null, false
    ])
}

#[test]
fn release_rejects_array_claim() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let claim = claim_shared_component(&mut client);
    let primary = fixture.registry().unwrap();
    let backup = fixture.registry_backup();

    let error = client.call(
        "troll_release",
        json!({"claim": [CLAIM_PORT, true, claim["tag"]]}),
        true,
    );
    assert_error(&error, "InvalidRequest", 2);
    assert_eq!(fixture.registry().unwrap(), primary);
    assert_eq!(fixture.registry_backup(), backup);

    let released = client.call(
        "troll_release",
        json!({"claim": {"port": CLAIM_PORT, "force_shared": true, "tag": claim["tag"]}}),
        false,
    );
    assert_eq!(released["port"], CLAIM_PORT);
    assert_eq!(fixture.check(CLAIM_PORT)["permanent"], json!([]));
    client.finish();
}

#[test]
fn edit_rejects_array_changes() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let claim = claim_shared_component(&mut client);
    let primary = fixture.registry().unwrap();
    let backup = fixture.registry_backup();

    let error = client.call(
        "troll_edit",
        json!({"port": CLAIM_PORT, "tag": claim["tag"], "changes": positional_clear_used_by()}),
        true,
    );
    assert_error(&error, "InvalidRequest", 2);
    assert_eq!(fixture.registry().unwrap(), primary);
    assert_eq!(fixture.registry_backup(), backup);

    let edited = client.call(
        "troll_edit",
        json!({"port": CLAIM_PORT, "tag": claim["tag"], "changes": {"clear_used_by": true}}),
        false,
    );
    assert!(edited.get("used_by").is_none(), "{edited}");
    assert_ne!(edited["tag"], claim["tag"]);
    client.finish();
}

#[test]
fn app_edit_rejects_array_changes() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let claim = claim_shared_component(&mut client);
    let primary = fixture.registry().unwrap();
    let backup = fixture.registry_backup();

    let error = client.call(
        "troll_app",
        json!({
            "action": "edit", "app": "demo", "component": "web", "tag": claim["tag"],
            "changes": positional_clear_used_by()
        }),
        true,
    );
    assert_error(&error, "InvalidRequest", 2);
    assert_eq!(fixture.registry().unwrap(), primary);
    assert_eq!(fixture.registry_backup(), backup);

    let edited = client.call(
        "troll_app",
        json!({
            "action": "edit", "app": "demo", "component": "web", "tag": claim["tag"],
            "changes": {"clear_used_by": true}
        }),
        false,
    );
    assert!(edited.get("used_by").is_none(), "{edited}");
    assert_ne!(edited["tag"], claim["tag"]);
    client.finish();
}

#[test]
fn nested_object_errors_do_not_echo_submitted_values() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let submitted = "private-nested-value";
    for (tool, arguments) in [
        ("troll_release", json!({"claim": submitted})),
        ("troll_release", json!({"claim": {"port": submitted}})),
        (
            "troll_edit",
            json!({"port": CLAIM_PORT, "tag": "unused", "changes": submitted}),
        ),
        (
            "troll_app",
            json!({
                "action": "edit", "app": "demo", "component": "web", "tag": "unused",
                "changes": {"clear_used_by": submitted}
            }),
        ),
    ] {
        let error = client.call(tool, arguments, true);
        assert_error(&error, "InvalidRequest", 2);
        assert!(
            !error["error"]["message"]
                .as_str()
                .unwrap()
                .contains(submitted),
            "{tool}: {error}"
        );
    }
    client.finish();
}

#[test]
fn nested_object_schemas_include_the_dependent_limit() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let reply = client.request("tools/list", json!({}));
    let tools = reply["result"]["tools"].as_array().unwrap();
    let schema =
        |name: &str| &tools.iter().find(|tool| tool["name"] == name).unwrap()["inputSchema"];
    let release = schema("troll_release");
    let edit = schema("troll_edit");
    let app = schema("troll_app");
    let app_edit = app["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["properties"]["action"]["const"] == "edit")
        .unwrap();

    // Preserve nested object types and publish the same limit enforced by edits.
    let claim =
        json!({"$ref": "#/$defs/ReleaseClaimInput", "description": "Release a permanent claim."});
    let release_defs = json!({
        "ProtocolArg": {"enum": ["tcp", "udp"], "type": "string"},
        "ReleaseClaimInput": {
            "additionalProperties": false,
            "properties": {
                "force_shared": {
                    "default": false,
                    "description": "Permit release of a service with dependent projects.",
                    "type": "boolean"
                },
                "port": {"format": "uint16", "maximum": 65535, "minimum": 1, "type": "integer"},
                "protocol": {
                    "anyOf": [{"$ref": "#/$defs/ProtocolArg"}, {"type": "null"}],
                    "description": "Transport protocol (\"tcp\" or \"udp\"). Defaults to \"tcp\"."
                },
                "tag": {
                    "description": "Optional tag returned by troll_check for the confirmed claim.",
                    "type": ["string", "null"]
                }
            },
            "required": ["port"],
            "type": "object"
        }
    });
    let changes = json!({"$ref": "#/$defs/EditFields"});
    let edit_fields = json!({
        "additionalProperties": false,
        "properties": {
            "bind": {"format": "ip", "type": ["string", "null"]},
            "clear_used_by": {"default": false, "type": "boolean"},
            "component": {"type": ["string", "null"]},
            "container": {
                "default": null,
                "description": "Set the container name or pass null to clear it.",
                "type": ["string", "null"]
            },
            "no_component": {"default": false, "type": "boolean"},
            "no_web": {"default": false, "type": "boolean"},
            "role": {"anyOf": [{"$ref": "#/$defs/PortRole"}, {"type": "null"}]},
            "service": {"type": ["string", "null"]},
            "used_by": {"default": null, "items": {"type": "string"}, "type": ["array", "null"], "maxItems": 256},
            "web": {"description": "Local web path, such as /admin.", "type": ["string", "null"]},
            "web_scheme": {"anyOf": [{"$ref": "#/$defs/WebScheme"}, {"type": "null"}]}
        },
        "type": "object"
    });
    let edit_defs = json!({
        "EditFields": edit_fields,
        "PortRole": {"enum": ["app", "service"], "type": "string"},
        "ProtocolArg": {"enum": ["tcp", "udp"], "type": "string"},
        "WebScheme": {"enum": ["http", "https"], "type": "string"}
    });
    let app_edit_defs = json!({
        "EditFields": edit_fields,
        "PortRole": {"enum": ["app", "service"], "type": "string"},
        "WebScheme": {"enum": ["http", "https"], "type": "string"}
    });
    for (field, actual, expected) in [
        (
            "troll_release.claim",
            [&release["properties"]["claim"], &release["$defs"]],
            [&claim, &release_defs],
        ),
        (
            "troll_edit.changes",
            [&edit["properties"]["changes"], &edit["$defs"]],
            [&changes, &edit_defs],
        ),
        (
            "troll_app.edit.changes",
            [&app_edit["properties"]["changes"], &app["$defs"]],
            [&changes, &app_edit_defs],
        ),
    ] {
        assert_eq!(
            serde_json::to_string(&actual).unwrap(),
            serde_json::to_string(&expected).unwrap(),
            "{field}"
        );
    }
    client.finish();
}

#[test]
fn lists_console_tools_with_strict_input_schemas() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let reply = client.request("tools/list", json!({}));
    let tools = reply["result"]["tools"].as_array().unwrap();
    let mut names = Vec::new();
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        names.push(name);
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
        if matches!(name, "troll_app" | "troll_zone" | "troll_history") {
            assert!(tool["inputSchema"]["oneOf"].is_array(), "{tool}");
        } else {
            assert_eq!(tool["inputSchema"]["additionalProperties"], false, "{tool}");
            assert!(tool["inputSchema"]["properties"].is_object(), "{tool}");
        }
        if matches!(name, "troll_edit" | "troll_lease_edit") {
            assert!(
                tool["inputSchema"]["required"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("tag")),
                "{tool}"
            );
        }
        let description = tool["description"].as_str().unwrap();
        if name != "troll_release" {
            assert!(description.contains("port 0"), "{tool}");
        }
        if matches!(name, "troll_renew" | "troll_release") {
            let schema = &tool["inputSchema"];
            let targets = schema["oneOf"].as_array().unwrap();
            assert!(
                targets
                    .iter()
                    .any(|target| target["required"] == json!(["port", "leased_at"]))
            );
            assert!(
                targets
                    .iter()
                    .any(|target| target["required"] == json!(["group"]))
            );
            assert_eq!(
                targets
                    .iter()
                    .any(|target| target["required"] == json!(["claim"])),
                name == "troll_release"
            );
            assert_eq!(
                schema["properties"]["leased_at"]["type"], "string",
                "{tool}"
            );
            if name == "troll_renew" {
                assert_eq!(schema["properties"]["if_tag"]["type"], "string");
                let port_target = targets
                    .iter()
                    .find(|target| target["required"] == json!(["port", "leased_at"]))
                    .unwrap();
                assert!(
                    port_target["not"]["anyOf"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|target| target["required"] == json!(["if_tag"]))
                );
            }
        }
    }
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "troll_app",
            "troll_check",
            "troll_claim",
            "troll_edit",
            "troll_history",
            "troll_lease",
            "troll_lease_edit",
            "troll_list",
            "troll_release",
            "troll_renew",
            "troll_zone",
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
    assert_eq!(
        &reply["result"]["_meta"]["io.modelcontextprotocol/serverInfo"],
        server
    );
    let names: Vec<_> = reply["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "troll_app",
            "troll_check",
            "troll_claim",
            "troll_edit",
            "troll_history",
            "troll_lease",
            "troll_lease_edit",
            "troll_list",
            "troll_release",
            "troll_renew",
            "troll_zone",
        ]
    );
    let reply = client.request_inline(
        INLINE_VERSION,
        "tools/call",
        json!({"name": "troll_check", "arguments": {"port": CLAIM_PORT}}),
    );
    assert_eq!(reply["result"]["resultType"], "complete", "{reply}");
    tool_result(&reply, false);
    assert_eq!(
        &reply["result"]["_meta"]["io.modelcontextprotocol/serverInfo"],
        server
    );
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
    expected.as_object_mut().unwrap().remove("tag");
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
fn ping_before_lifecycle_selection_checks_version_without_selecting_a_lifecycle() {
    let fixture = Fixture::new();
    let mut client = Client::open(&fixture);
    let reply = client.request_inline("2025-06-18", "ping", json!({}));
    assert_eq!(reply["error"]["code"], -32022, "{reply}");
    let reply = client.request_inline(INLINE_VERSION, "ping", json!({}));
    assert_eq!(reply["error"]["code"], -32601, "{reply}");
    let reply = client.request("ping", json!({}));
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
    cli_release_shape.as_object_mut().unwrap().remove("tag");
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
        // Positional arrays where the schema advertises objects are refused on
        // both lifecycles, with the primary and the backup untouched.
        let tag = before["permanent"][0]["tag"].clone();
        for (name, arguments) in [
            ("troll_release", json!({"claim": [CLAIM_PORT, true, tag]})),
            (
                "troll_edit",
                json!({"port": CLAIM_PORT, "tag": tag, "changes": positional_clear_used_by()}),
            ),
            (
                "troll_app",
                json!({
                    "action": "edit", "app": "demo", "component": "web", "tag": tag,
                    "changes": positional_clear_used_by()
                }),
            ),
        ] {
            let primary = fixture.registry();
            let backup = fixture.registry_backup();
            let params = json!({"name": name, "arguments": arguments});
            let reply = if inline {
                client.request_inline(INLINE_VERSION, "tools/call", params)
            } else {
                client.request("tools/call", params)
            };
            let error = tool_result(&reply, true);
            assert_error(&error, "InvalidRequest", 2);
            assert_eq!(fixture.registry(), primary, "{name}");
            assert_eq!(fixture.registry_backup(), backup, "{name}");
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

#[test]
fn console_tools_edit_in_place_and_refuse_stale_or_missing_tags() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    client.call(
        "troll_claim",
        json!({
            "port": CLAIM_PORT, "project": "demo", "service": "original",
            "component": "web", "web": "/old", "web_scheme": "https"
        }),
        false,
    );
    let checked = client.call("troll_check", json!({"port": CLAIM_PORT}), false);
    let claim = &checked["permanent"][0];
    assert_eq!(claim["component"], "web");
    assert_eq!(claim["link"], "https://127.0.0.1:8123/old");
    let tag = &claim["tag"];
    let changed = client.call(
        "troll_edit",
        json!({"port": CLAIM_PORT, "tag": tag, "changes": {"service": "updated", "web": "/new"}}),
        false,
    );
    assert_eq!(changed["port"], CLAIM_PORT);
    assert_eq!(changed["service"], "updated");
    assert_eq!(changed["link"], "https://127.0.0.1:8123/new");
    assert_ne!(&changed["tag"], tag);
    let before = fixture.registry();
    let stale = client.call(
        "troll_edit",
        json!({"port": CLAIM_PORT, "tag": tag, "changes": {"service": "stale"}}),
        true,
    );
    assert_error(&stale, "Stale", 3);
    assert!(
        stale["error"]["message"]
            .as_str()
            .unwrap()
            .contains("entry tag for port 8123")
    );
    let missing = client.call(
        "troll_edit",
        json!({"port": CLAIM_PORT, "changes": {"service": "unguarded"}}),
        true,
    );
    assert_error(&missing, "InvalidRequest", 2);
    assert!(
        missing["error"]["message"]
            .as_str()
            .unwrap()
            .contains("tag")
    );
    assert_eq!(fixture.registry(), before);

    let lease = client.call(
        "troll_lease",
        json!({"project": "demo", "purpose": "before"}),
        false,
    );
    let port = &lease["port"];
    let checked = client.call("troll_check", json!({"port": port}), false);
    let tag = &checked["lease"][0]["tag"];
    let edited = client.call(
        "troll_lease_edit",
        json!({"port": port, "tag": tag, "purpose": "after", "duration": "2h"}),
        false,
    );
    assert_eq!(edited["purpose"], "after");
    assert_eq!(edited["leased_at"], lease["leased_at"]);
    assert_ne!(&edited["tag"], tag);
    assert_error(
        &client.call(
            "troll_lease_edit",
            json!({"port": port, "tag": tag, "purpose": "stale"}),
            true,
        ),
        "Stale",
        3,
    );
    assert_error(
        &client.call(
            "troll_lease_edit",
            json!({"port": port, "purpose": "unguarded"}),
            true,
        ),
        "InvalidRequest",
        2,
    );
    client.finish();
}

#[test]
fn zone_tool_reports_conflicts_and_preserves_existing_claims() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    client.call(
        "troll_claim",
        json!({"port": CLAIM_PORT, "project": "demo", "service": "web"}),
        false,
    );

    let result = client.call(
        "troll_zone",
        json!({
            "action": "add", "label": "reserved", "ports": ["8123-8124"], "reason": "test zone"
        }),
        false,
    );
    assert_eq!(result["zone"]["enabled"], true);
    assert_eq!(
        result["conflicts"],
        json!([{
            "label": "reserved", "tier": "permanent", "project": "demo", "port": CLAIM_PORT
        }])
    );
    let listed = client.call("troll_zone", json!({"action": "list"}), false);
    assert_eq!(listed["zones"][0], result["zone"]);
    assert_eq!(listed["conflicts"], result["conflicts"]);
    let blocked = client.call(
        "troll_claim",
        json!({"port": 8124, "project": "other", "service": "web"}),
        true,
    );
    assert_error(&blocked, "InZone", 3);
    assert!(
        blocked["error"]["message"]
            .as_str()
            .unwrap()
            .contains("reserved")
    );

    let disabled = client.call(
        "troll_zone",
        json!({"action": "disable", "label": "reserved"}),
        false,
    );
    assert_eq!(disabled["zone"]["enabled"], false);
    assert_eq!(disabled["conflicts"], json!([]));
    let enabled = client.call(
        "troll_zone",
        json!({"action": "enable", "label": "reserved"}),
        false,
    );
    assert_eq!(enabled["conflicts"], result["conflicts"]);
    client.call(
        "troll_zone",
        json!({"action": "disable", "label": "reserved"}),
        false,
    );
    let removed = client.call(
        "troll_zone",
        json!({"action": "remove", "label": "reserved"}),
        false,
    );
    assert_eq!(removed["zone"]["label"], "reserved");
    assert_eq!(removed["conflicts"], json!([]));
    assert_eq!(
        client.call("troll_zone", json!({"action": "list"}), false)["zones"],
        json!([])
    );
    assert_eq!(
        client.call("troll_check", json!({"port": CLAIM_PORT}), false)["permanent"][0]["project"],
        "demo"
    );
    client.finish();
}

#[test]
fn zone_list_reports_overlapping_conflicts() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    client.call(
        "troll_claim",
        json!({"port": CLAIM_PORT, "project": "demo", "service": "web"}),
        false,
    );
    let mut conflicts = Vec::new();
    for (label, ports) in [("development", "8120-8130"), ("restricted", "8123")] {
        let result = client.call(
            "troll_zone",
            json!({"action": "add", "label": label, "ports": [ports]}),
            false,
        );
        assert_eq!(result["conflicts"][0]["port"], CLAIM_PORT);
        conflicts.push(result["conflicts"][0].clone());
    }
    let listed = client.call("troll_zone", json!({"action": "list"}), false);
    assert_eq!(listed["conflicts"], json!(conflicts));
    assert_eq!(listed["conflict_count"], 1);
    client.finish();
}

#[test]
fn zone_add_rejects_dot_segment_labels() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    for label in [".", ".."] {
        let error = client.call(
            "troll_zone",
            json!({"action": "add", "label": label, "ports": ["8123"]}),
            true,
        );
        assert_error(&error, "InvalidRequest", 2);
    }
    assert!(fixture.registry().is_none());
    client.finish();
}

#[test]
fn app_tool_reserves_and_releases_the_app_with_confirmation() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let result = client.call("troll_app", json!({
        "action": "reserve", "app": "demo", "components": ["web", "db:service"], "pins": ["web=8123"]
    }), false);
    assert_eq!(result["app"], "demo");
    assert_eq!(result["entries"][0]["port"], CLAIM_PORT);
    assert_eq!(result["entries"][1]["role"], "service");
    assert_eq!(result["contiguous"], true);
    let current = client.call("troll_app", json!({"action": "show", "app": "demo"}), false);
    assert_eq!(current["entries"], result["entries"]);

    let added = client.call(
        "troll_app",
        json!({"action": "add", "app": "demo", "components": ["api"], "pins": ["api=8124"]}),
        false,
    );
    assert_eq!(added["entries"][0]["port"], 8124);
    let edited = client.call(
        "troll_app",
        json!({
            "action": "edit", "app": "demo", "component": "api", "tag": added["entries"][0]["tag"],
            "changes": {"component": "backend"}
        }),
        false,
    );
    assert_eq!(edited["component"], "backend");
    let removed = client.call(
        "troll_app",
        json!({
            "action": "remove", "app": "demo", "component": "backend"
        }),
        false,
    );
    assert_eq!(removed["entries"][0]["port"], 8124);

    let before = fixture.registry();
    assert_error(
        &client.call(
            "troll_app",
            json!({"action": "release", "app": "demo"}),
            true,
        ),
        "InvalidRequest",
        2,
    );
    assert_error(
        &client.call(
            "troll_app",
            json!({"action": "release", "app": "demo", "confirm": "other"}),
            true,
        ),
        "ConfirmationMismatch",
        3,
    );
    assert_eq!(fixture.registry(), before);
    for target in [
        json!({"action": "remove", "app": "demo", "component": result["entries"][0]["component"], "tag": "stale"}),
        json!({"action": "release", "app": "demo", "confirm": "demo", "tag": "stale"}),
    ] {
        assert_error(&client.call("troll_app", target, true), "Stale", 3);
        assert_eq!(fixture.registry(), before);
    }
    let released = client.call(
        "troll_app",
        json!({"action": "release", "app": "demo", "confirm": "demo"}),
        false,
    );
    assert_eq!(released["entries"], result["entries"]);
    assert_error(
        &client.call("troll_app", json!({"action": "show", "app": "demo"}), true),
        "AppNotFound",
        3,
    );
    client.finish();
}

#[test]
fn lease_tools_allocate_renew_and_release_a_temporary_group() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let group = client.call(
        "troll_lease",
        json!({
            "project": "demo", "purpose": "preview", "group": ["web", "db"]
        }),
        false,
    );
    assert_eq!(group["leases"][0]["component"], "web");
    assert_eq!(group["leases"][1]["component"], "db");
    assert!(group["group"].as_str().unwrap().starts_with("g-"));
    let before = fixture.registry();
    let first = &group["leases"][0];
    for tool in ["troll_renew", "troll_release"] {
        for target in [
            json!({"group": group["group"], "port": first["port"], "leased_at": first["leased_at"]}),
            json!({"group": group["group"], "port": first["port"]}),
            json!({"group": group["group"], "port": null}),
            json!({"leased_at": first["leased_at"]}),
            json!({}),
        ] {
            assert_error(&client.call(tool, target, true), "InvalidRequest", 2);
            assert_eq!(fixture.registry(), before);
        }
    }
    let renewed = client.call(
        "troll_renew",
        json!({"group": group["group"], "duration": "30m"}),
        false,
    );
    assert_eq!(renewed["group"], group["group"]);
    assert_eq!(renewed["leases"].as_array().unwrap().len(), 2);
    assert_eq!(
        renewed["leases"][0]["expires_at"],
        renewed["leases"][1]["expires_at"]
    );
    assert_ne!(renewed["leases"][0]["expires_at"], first["expires_at"]);
    let mut expected = renewed["leases"].clone();
    for lease in expected.as_array_mut().unwrap() {
        assert_eq!(lease["group"], group["group"]);
        assert!(
            lease
                .as_object_mut()
                .unwrap()
                .remove("tag")
                .unwrap()
                .is_string()
        );
    }
    let released = client.call("troll_release", json!({"group": group["group"]}), false);
    assert_eq!(released["leases"], expected);
    assert_eq!(fixture.cli(&["list"], 0)["leases"], json!([]));
    client.finish();
}

#[test]
fn group_renew_if_tag_checks_membership_and_rejects_invalid_targets_without_writing() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let group = client.call(
        "troll_lease",
        json!({"project": "demo", "purpose": "preview", "group": ["web", "db"]}),
        false,
    );
    let first = &group["leases"][0];
    client.call(
        "troll_release",
        json!({"port": first["port"], "leased_at": first["leased_at"]}),
        false,
    );
    let before = (fixture.registry(), fixture.registry_backup());
    assert_error(
        &client.call(
            "troll_renew",
            json!({"group": group["group"], "if_tag": group["group_tag"], "duration": "30m"}),
            true,
        ),
        "Stale",
        3,
    );
    assert_eq!((fixture.registry(), fixture.registry_backup()), before);
    for arguments in [
        json!({"port": first["port"], "leased_at": first["leased_at"], "if_tag": group["group_tag"]}),
        json!({"if_tag": group["group_tag"]}),
        json!({"group": group["group"], "if_tag": null}),
        json!({"group": group["group"], "if_tag": 7}),
        json!({"group": group["group"], "if_tag": {"tag": group["group_tag"]}}),
    ] {
        assert_error(
            &client.call("troll_renew", arguments, true),
            "InvalidRequest",
            2,
        );
        assert_eq!((fixture.registry(), fixture.registry_backup()), before);
    }

    let current = client.call(
        "troll_renew",
        json!({"group": group["group"], "duration": "1h"}),
        false,
    );
    assert_eq!(current["leases"].as_array().unwrap().len(), 1);
    let renewed = client.call(
        "troll_renew",
        json!({"group": group["group"], "if_tag": current["group_tag"], "duration": "30m"}),
        false,
    );
    assert_eq!(renewed["group"], group["group"]);
    assert_eq!(renewed["leases"].as_array().unwrap().len(), 1);
    assert_ne!(renewed["group_tag"], current["group_tag"]);
    client.call("troll_release", json!({"group": group["group"]}), false);
    let before = (fixture.registry(), fixture.registry_backup());
    assert_error(
        &client.call(
            "troll_renew",
            json!({"group": group["group"], "if_tag": renewed["group_tag"]}),
            true,
        ),
        "Stale",
        3,
    );
    assert_eq!((fixture.registry(), fixture.registry_backup()), before);
    client.finish();
}

#[test]
fn stack_mutations_use_the_mcp_servers_holder() {
    let fixture = Fixture::new();
    let leased = fixture
        .command()
        .env("TROLL_HOLDER", "other-holder")
        .args([
            "lease",
            "--project",
            "demo",
            "--purpose",
            "preview",
            "--group",
            "web,db",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(leased.status.success(), "{leased:?}");
    let group: Value = serde_json::from_slice(&leased.stdout).unwrap();
    let before = fixture.registry();
    let mut client = Client::start(&fixture);
    for tool in ["troll_renew", "troll_release"] {
        assert_error(
            &client.call(tool, json!({"group": group["group"]}), true),
            "NotHolder",
            3,
        );
        assert_eq!(fixture.registry(), before);
    }
    client.finish();
}

#[test]
fn release_tool_checks_claim_tag_before_force_and_keeps_lease_only_ports() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let claim = client.call(
        "troll_claim",
        json!({"port": CLAIM_PORT, "project": "demo", "service": "web", "role": "service"}),
        false,
    );
    let changed = client.call(
        "troll_edit",
        json!({"port": CLAIM_PORT, "tag": claim["tag"], "changes": {"used_by": ["consumer"]}}),
        false,
    );
    let lease = client.call(
        "troll_lease",
        json!({"project": "demo", "purpose": "preview"}),
        false,
    );
    let before = fixture.registry();
    for (request, kind, code) in [
        (
            json!({"claim": {"port": CLAIM_PORT, "tag": claim["tag"], "force_shared": true}}),
            "Stale",
            3,
        ),
        (json!({"claim": {"port": CLAIM_PORT}}), "SharedService", 3),
        (json!({"claim": {"port": lease["port"]}}), "NotFound", 3),
        (
            json!({"claim": {"port": CLAIM_PORT}, "port": lease["port"], "leased_at": lease["leased_at"]}),
            "InvalidRequest",
            2,
        ),
        (
            json!({"claim": {"port": CLAIM_PORT}, "group": "g-unknown"}),
            "InvalidRequest",
            2,
        ),
    ] {
        assert_error(&client.call("troll_release", request, true), kind, code);
        assert_eq!(fixture.registry(), before);
    }
    let result = client.call(
        "troll_release",
        json!({"claim": {"port": CLAIM_PORT, "force_shared": true, "tag": changed["tag"]}}),
        false,
    );
    assert_eq!(result["port"], CLAIM_PORT);
    assert_eq!(result["tier"], "permanent");
    assert_eq!(fixture.check(CLAIM_PORT)["permanent"], json!([]));
    client.finish();
}

#[test]
fn zone_tool_edits_and_removes_only_the_confirmed_tag() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let made = client.call(
        "troll_zone",
        json!({"action": "add", "label": "reserved", "ports": ["8123"], "reason": "old"}),
        false,
    );
    let before = fixture.registry();
    assert_error(
        &client.call(
            "troll_zone",
            json!({"action": "edit", "label": "reserved", "ports": ["8124"]}),
            true,
        ),
        "InvalidRequest",
        2,
    );
    assert_eq!(fixture.registry(), before);
    let updated = client.call(
        "troll_zone",
        json!({"action": "edit", "label": "reserved", "tag": made["zone"]["tag"], "ports": ["8123-8130"], "reason": null}),
        false,
    );
    assert_eq!(updated["zone"]["ports"], json!(["8123-8130"]));
    assert!(updated["zone"].get("reason").is_none());
    let before = fixture.registry();
    for action in ["edit", "remove"] {
        assert_error(
            &client.call(
                "troll_zone",
                json!({"action": action, "label": "reserved", "tag": made["zone"]["tag"]}),
                true,
            ),
            "Stale",
            3,
        );
        assert_eq!(fixture.registry(), before);
    }
    let removed = client.call(
        "troll_zone",
        json!({"action": "remove", "label": "reserved", "tag": updated["zone"]["tag"]}),
        false,
    );
    assert_eq!(removed["zone"], updated["zone"]);
    client.finish();
}

#[test]
fn edit_tool_can_clear_container_with_null() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let claim = client.call(
        "troll_claim",
        json!({"port": CLAIM_PORT, "project": "demo", "service": "app", "container": "demo-web"}),
        false,
    );
    let edited = client.call(
        "troll_edit",
        json!({"port": CLAIM_PORT, "tag": claim["tag"], "changes": {"container": null}}),
        false,
    );
    assert!(edited.get("container").is_none());
    assert_ne!(edited["tag"], claim["tag"]);
    assert!(
        fixture.check(CLAIM_PORT)["permanent"][0]
            .get("container")
            .is_none()
    );
    client.finish();
}

#[test]
fn reviewed_release_refuses_stale_tags_and_malformed_guards() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    let group = client.call(
        "troll_lease",
        json!({"project":"demo","purpose":"preview","group":["web","db"]}),
        false,
    );
    let first = &group["leases"][0];
    let current = client.call(
        "troll_renew",
        json!({"group":group["group"],"duration":"30m"}),
        false,
    );
    let before = (fixture.registry(), fixture.registry_backup());
    for args in [
        json!({"claim":{"port":8123},"if_tag":"misplaced"}),
        json!({"group":group["group"],"if_tag":null}),
        json!({"group":group["group"],"if_tag":42}),
        json!({"port":first["port"],"if_tag":first["tag"]}),
    ] {
        assert_error(
            &client.call("troll_release", args, true),
            "InvalidRequest",
            2,
        );
        assert_eq!((fixture.registry(), fixture.registry_backup()), before);
    }
    assert_error(
        &client.call(
            "troll_release",
            json!({"port":first["port"],"leased_at":first["leased_at"],"if_tag":first["tag"]}),
            true,
        ),
        "Stale",
        3,
    );
    assert_eq!((fixture.registry(), fixture.registry_backup()), before);
    let row = current["leases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["port"] == first["port"])
        .unwrap();
    client.call(
        "troll_release",
        json!({"port":first["port"],"leased_at":first["leased_at"],"if_tag":row["tag"]}),
        false,
    );
    let before = (fixture.registry(), fixture.registry_backup());
    assert_error(
        &client.call(
            "troll_release",
            json!({"group":group["group"],"if_tag":current["group_tag"]}),
            true,
        ),
        "Stale",
        3,
    );
    assert_eq!((fixture.registry(), fixture.registry_backup()), before);
    let remaining = client.call("troll_list", json!({}), false);
    let removed = client.call(
        "troll_release",
        json!({"group":group["group"],"if_tag":remaining["leases"][0]["group_tag"]}),
        false,
    );
    assert_eq!(removed["leases"].as_array().unwrap().len(), 1);
    client.finish();
}

#[test]
fn retry_cli_allocation_from_mcp_after_reply_loss() {
    let fixture = Fixture::new();
    let id = "abcdeabcdeabcdeabcdeabcdeabcde12";
    let created = fixture.cli(
        &[
            "lease",
            "--project",
            "demo",
            "--purpose",
            "recovery",
            "--request-id",
            id,
        ],
        0,
    );
    let before = fixture.registry();
    let mut client = Client::start(&fixture);
    let mut request = json!({"project":"demo","purpose":"recovery","request_id":id});
    assert_eq!(client.call("troll_lease", request.clone(), false), created);
    request["purpose"] = json!("other");
    client.call("troll_lease", request, true);
    assert_eq!(fixture.registry(), before);
    client.finish();
}

#[test]
fn discovery_cancellation_does_not_abort_negotiation() {
    let fixture = Fixture::new();
    let mut client = Client::open(&fixture);
    client.request_inline(INLINE_VERSION, "server/discover", json!({}));
    client
        .send(json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":1}}));
    let reply = client.request_inline(INLINE_VERSION, "tools/list", json!({}));
    assert!(reply["result"]["tools"].is_array(), "{reply}");
    client.finish();

    // Handshake clients must receive a version with an initialize lifecycle.
    Client::start_with_version(&fixture, INLINE_VERSION).finish();
}

#[test]
fn rejects_ambiguous_envelopes_before_dispatch_and_keeps_reading() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    for field in ["arguments", "requestState", "inputResponses"] {
        let reply = client.request("tools/call", json!({"name":"troll_list", (field):null}));
        assert_eq!(reply["error"]["code"], -32602, "{reply}");
    }
    let duplicate = r#"{"jsonrpc":"2.0","id":123,"method":"tools/call","params":{"name":"troll_claim","arguments":{"project":"demo","service":"web","port":8122,"p\u006frt":8123}}}"#;
    writeln!(client.stdin, "{duplicate}").unwrap();
    let line = client.stdout.recv_timeout(WAIT).unwrap().unwrap();
    let reply: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(reply["id"], 123);
    assert_eq!(reply["error"]["code"], -32602, "{reply}");

    let dependents: Vec<_> = (0..257).map(|n| format!("project-{n}")).collect();
    let result = client.call(
        "troll_claim",
        json!({
            "project":"demo","service":"web","role":"service","port":8123,"used_by":dependents
        }),
        true,
    );
    assert_error(&result, "InvalidRequest", 2);
    assert!(fixture.registry().is_none());
    client.finish();
}

#[test]
fn cancellation_while_waiting_for_registry_lock_prevents_claim() {
    for inline in [false, true] {
        let fixture = Fixture::new();
        let mut client = if inline {
            Client::open(&fixture)
        } else {
            Client::start(&fixture)
        };
        let home = fixture.0.path().join("config/troll");
        fs::create_dir_all(&home).unwrap();
        let path = home.join("registry.lock");
        let lock = fs::File::create(&path).unwrap();
        lock.lock().unwrap();
        let mut params = json!({"name":"troll_claim","arguments":{"project":"demo","service":"web","port":CLAIM_PORT}});
        if inline {
            params["_meta"] = json!({
                (PROTOCOL_VERSION_KEY): INLINE_VERSION,
                "io.modelcontextprotocol/clientCapabilities": {},
                "io.modelcontextprotocol/clientInfo": {"name":"test","version":"1"}
            });
        }
        client.send(json!({"jsonrpc":"2.0","id":100,"method":"tools/call","params":params}));
        // Observe the child's lock descriptor instead of guessing at scheduling.
        let descriptors = format!("/proc/{}/fd", client.pid);
        let deadline = std::time::Instant::now() + WAIT;
        while !fs::read_dir(&descriptors)
            .unwrap()
            .flatten()
            .filter_map(|entry| fs::read_link(entry.path()).ok())
            .any(|p| p == path)
        {
            assert!(
                std::time::Instant::now() < deadline,
                "child never attempted the registry lock"
            );
            thread::sleep(Duration::from_millis(10));
        }
        client.send(
            json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":100}}),
        );
        // Wait for a later request to round-trip before releasing the lock.
        let reply = if inline {
            client.request_inline(INLINE_VERSION, "tools/list", json!({}))
        } else {
            client.request("tools/list", json!({}))
        };
        assert!(reply["result"]["tools"].is_array(), "{reply}");
        drop(lock);
        client.finish();
        assert!(fixture.registry().is_none());
    }
}

#[test]
fn oversized_frame_does_not_poison_next_request() {
    let fixture = Fixture::new();
    let mut client = Client::start(&fixture);
    writeln!(client.stdin, "{}", " ".repeat(1024 * 1024 + 100)).unwrap();
    let line = client.stdout.recv_timeout(WAIT).unwrap().unwrap();
    let reply: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(reply["error"]["code"], -32600);
    let reply = client.request("tools/list", json!({}));
    assert!(reply["result"]["tools"].is_array(), "{reply}");
    client.finish();
}
