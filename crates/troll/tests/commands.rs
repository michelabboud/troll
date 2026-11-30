use std::{
    fs::{self, File},
    path::PathBuf,
    process::{Command, Output},
};

#[cfg(target_os = "linux")]
use std::{
    net::{Ipv4Addr, TcpListener},
    process,
};

use serde_json::{Value, json};
#[cfg(target_os = "linux")]
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
#[cfg(target_os = "linux")]
use troll_core::{DEFAULT_LEASE_RANGE, ListenerCheck};
#[cfg(target_os = "linux")]
use troll_probe::{LinuxProbe, ephemeral_range};

mod support;

struct Fixture(support::TempDir);

impl Fixture {
    fn new() -> Self {
        Self(support::TempDir::new())
    }

    fn home(&self) -> PathBuf {
        self.0.path().join("home")
    }

    fn registry_home(&self) -> PathBuf {
        self.0.path().join("xdg/troll")
    }

    fn config(&self, text: &str) {
        fs::create_dir_all(self.registry_home()).unwrap();
        fs::write(self.registry_home().join("config.toml"), text).unwrap();
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_troll"));
        command
            .env("XDG_CONFIG_HOME", self.0.path().join("xdg"))
            .env("HOME", self.home())
            .env("TROLL_HOLDER", "test-holder");
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command().args(args).output().expect("run troll")
    }

    fn claim(&self, port: u16) -> Output {
        self.run(&[
            "claim",
            &port.to_string(),
            "--project",
            "test",
            "--service",
            "web",
        ])
    }

    #[cfg(target_os = "linux")]
    fn lease(&self, args: &[&str]) -> Output {
        self.command()
            .args(["lease", "--project", "test", "--purpose", "preview"])
            .args(args)
            .output()
            .expect("run troll lease")
    }
}

fn assert_status(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

fn human(output: Output) -> String {
    assert_status(&output, 0);
    assert!(output.stderr.is_empty(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn success(output: Output) -> Value {
    let json: Value = serde_json::from_str(&human(output)).expect("parse JSON reply");
    assert_eq!(json["schema"], 1);
    json
}

fn failure(output: Output, code: i32, kind: &str) -> Value {
    assert_status(&output, code);
    let json: Value = serde_json::from_slice(&output.stdout).expect("parse JSON error");
    let error = &json["error"];
    assert_eq!(error["exit_code"], code);
    assert_eq!(error["kind"], kind);
    assert_eq!(
        String::from_utf8(output.stderr).unwrap().trim_end(),
        error["message"].as_str().expect("error message"),
    );
    json
}

#[test]
fn claim_human_and_json_register_permanent_entries() {
    let fixture = Fixture::new();
    assert!(human(fixture.claim(8123)).contains("Claimed port 8123 (127.0.0.1) for test"));
    let reply = success(fixture.run(&[
        "--json",
        "claim",
        "8124",
        "--project",
        "cache",
        "--service",
        "Redis",
        "--bind",
        "::1",
        "--role",
        "service",
        "--container",
        "cache-local",
        "--used-by",
        "test,blog",
    ]));
    assert_eq!(reply["port"], 8124);
    assert_eq!(reply["bind"], "::1");
    assert_eq!(reply["project"], "cache");
    assert_eq!(reply["service"], "Redis");
    assert_eq!(reply["role"], "service");
    assert_eq!(reply["container"], "cache-local");
    assert_eq!(reply["used_by"], json!(["test", "blog"]));
    assert_eq!(reply["claimed_by"], "test-holder");
    assert_eq!(reply["claimed"].as_str().unwrap().len(), "2026-11-29".len());
}

#[test]
fn claim_refuses_an_overlapping_entry() {
    let fixture = Fixture::new();
    assert_status(&fixture.claim(8123), 0);
    let reply = failure(
        fixture.run(&[
            "claim",
            "8123",
            "--project",
            "other",
            "--service",
            "web",
            "--bind",
            "::",
            "--json",
        ]),
        3,
        "PortTaken",
    );
    assert!(
        reply["error"]["message"]
            .as_str()
            .unwrap()
            .contains("registered to 'test'")
    );
}

#[test]
fn claim_uses_user_then_unknown_when_the_holder_is_unset() {
    let fixture = Fixture::new();
    for (port, user, expected) in [
        ("8123", Some("local-user"), "local-user"),
        ("8124", None, "unknown"),
    ] {
        let mut command = fixture.command();
        command.env_remove("TROLL_HOLDER");
        match user {
            Some(user) => command.env("USER", user),
            None => command.env_remove("USER"),
        };
        let reply = success(
            command
                .args([
                    "claim",
                    port,
                    "--project",
                    "test",
                    "--service",
                    "web",
                    "--json",
                ])
                .output()
                .unwrap(),
        );
        assert_eq!(reply["claimed_by"], expected);
    }
}

#[cfg(target_os = "linux")]
fn silent_ports(count: usize) -> Vec<u16> {
    let probe = LinuxProbe::new();
    let ports: Vec<_> = DEFAULT_LEASE_RANGE
        .filter(|&port| !probe.is_listening(port).expect("probe listeners"))
        .take(count)
        .collect();
    assert_eq!(
        ports.len(),
        count,
        "need silent ports for isolated registry fixtures"
    );
    ports
}

#[cfg(target_os = "linux")]
fn utc_timestamp(value: &Value) -> OffsetDateTime {
    let value = value.as_str().expect("a timestamp string");
    assert!(value.ends_with('Z'), "{value} is not UTC");
    OffsetDateTime::parse(value, &Rfc3339).unwrap()
}

#[cfg(target_os = "linux")]
#[test]
fn lease_human_is_exactly_the_port_and_json_is_the_full_lease() {
    let fixture = Fixture::new();
    let ports = silent_ports(2);
    fixture.config(&format!(
        "lease_range = [{}, {}]\nlease_default = '2h'\nlease_max = '3h'\n",
        ports[0], ports[1]
    ));
    assert_eq!(human(fixture.lease(&[])), format!("{}\n", ports[0]));
    let pid = process::id();
    let reply =
        success(fixture.lease(&["--json", "--pid", &pid.to_string(), "--bind", "127.0.0.1"]));
    assert_eq!(reply["port"], ports[1]);
    assert_eq!(reply["bind"], "127.0.0.1");
    assert_eq!(reply["project"], "test");
    assert_eq!(reply["purpose"], "preview");
    assert_eq!(reply["holder"], "test-holder");
    assert_eq!(reply["holder_pid"], pid);
    assert_eq!(
        (utc_timestamp(&reply["expires_at"]) - utc_timestamp(&reply["leased_at"])).whole_seconds(),
        7200
    );
}

#[cfg(target_os = "linux")]
#[test]
fn lease_refuses_an_exhausted_range() {
    let fixture = Fixture::new();
    fixture.config("lease_range = [20000, 20000]");
    assert_status(&fixture.claim(20000), 0);
    failure(fixture.lease(&["--json"]), 3, "RangeExhausted");
}

#[cfg(target_os = "linux")]
#[test]
fn lease_refuses_a_duration_over_the_maximum() {
    let fixture = Fixture::new();
    failure(
        fixture.lease(&["--for", "8d", "--json"]),
        3,
        "DurationTooLong",
    );
}

fn seed_lease(fixture: &Fixture, port: u16, leased_at: &str, expires_at: &str) {
    fs::create_dir_all(fixture.registry_home()).unwrap();
    fs::write(
        fixture.registry_home().join("registry.toml"),
        format!(
            "schema = 1\n\n[[lease]]\nport = {port}\nproject = 'seeded'\n             purpose = 'fixture'\nholder = 'different-holder'\n             leased_at = '{leased_at}'\nexpires_at = '{expires_at}'\n"
        ),
    ).unwrap();
}

#[test]
fn renew_human_and_json_use_the_local_user() {
    let fixture = Fixture::new();
    seed_lease(
        &fixture,
        20000,
        "2000-01-01T00:00:00Z",
        "2000-01-02T00:00:00Z",
    );
    assert!(
        human(fixture.run(&["renew", "20000", "--for", "1h"]))
            .contains("Renewed lease on port 20000 until")
    );
    let reply = success(fixture.run(&["renew", "20000", "--for", "1d", "--json"]));
    assert_eq!(reply["port"], 20000);
    assert_eq!(reply["holder"], "different-holder");
    assert_eq!(reply["leased_at"], "2000-01-01T00:00:00Z");
    assert!(reply["expires_at"].as_str().unwrap().ends_with('Z'));
    assert_ne!(reply["expires_at"], "2000-01-02T00:00:00Z");
}

#[test]
fn renew_refuses_a_missing_lease() {
    let fixture = Fixture::new();
    failure(fixture.run(&["renew", "8123", "--json"]), 3, "NotFound");
}

#[test]
fn release_human_and_json_cover_both_tiers() {
    let fixture = Fixture::new();
    seed_lease(
        &fixture,
        20000,
        "2000-01-01T00:00:00Z",
        "2000-01-02T00:00:00Z",
    );
    assert_status(&fixture.claim(8123), 0);
    assert!(human(fixture.run(&["release", "8123"])).contains("Released claim on port 8123"));
    let reply = success(fixture.run(&["release", "20000", "--json"]));
    assert_eq!(reply["tier"], "lease");
    assert_eq!(reply["holder"], "different-holder");
    assert_eq!(reply["port"], 20000);
    failure(fixture.run(&["release", "20000", "--json"]), 3, "NotFound");
}

#[test]
fn release_refuses_shared_services_unless_forced() {
    let fixture = Fixture::new();
    assert_status(
        &fixture.run(&[
            "claim",
            "6379",
            "--project",
            "cache",
            "--service",
            "Redis",
            "--role",
            "service",
            "--used-by",
            "test,blog",
        ]),
        0,
    );
    failure(
        fixture.run(&["release", "6379", "--json"]),
        3,
        "SharedService",
    );
    let reply = success(fixture.run(&["release", "6379", "--force-shared", "--json"]));
    assert_eq!(reply["tier"], "permanent");
    assert_eq!(reply["port"], 6379);
    assert_eq!(reply["role"], "service");
    assert_eq!(reply["used_by"], json!(["test", "blog"]));
}

#[test]
fn release_refuses_ambiguous_binds_in_a_hand_edited_registry() {
    let fixture = Fixture::new();
    fs::create_dir_all(fixture.registry_home()).unwrap();
    fs::write(
        fixture.registry_home().join("registry.toml"),
        r#"schema = 1

[[permanent]]
port = 8123
bind = "127.0.0.1"
project = "test"
service = "web"
claimed = "2026-11-29"
claimed_by = "test-holder"

[[permanent]]
port = 8123
bind = "127.0.0.2"
project = "other"
service = "web"
claimed = "2026-11-29"
claimed_by = "test-holder"
"#,
    )
    .unwrap();
    failure(fixture.run(&["release", "8123", "--json"]), 3, "Ambiguous");
}

#[cfg(target_os = "linux")]
#[test]
fn check_reports_free_and_claimed_as_success() {
    let fixture = Fixture::new();
    let port = silent_ports(1)[0];
    let port_arg = port.to_string();
    let free = success(fixture.run(&["check", &port_arg, "--json"]));
    assert_eq!(free["port"], port);
    assert_eq!(free["verdict"], "free");
    for key in ["permanent", "lease", "listeners"] {
        assert_eq!(free[key], json!([]));
    }

    assert_status(&fixture.claim(port), 0);
    assert!(
        human(fixture.run(&["check", &port_arg])).contains(&format!("Port {port} is claimed."))
    );
    let claimed = success(fixture.run(&["check", &port_arg, "--json"]));
    assert_eq!(claimed["verdict"], "claimed");
    assert_eq!(claimed["permanent"][0]["project"], "test");
    assert_eq!(claimed["listeners"], json!([]));
}

#[cfg(target_os = "linux")]
#[test]
fn list_orders_sections_and_entries_and_filters_by_role() {
    let fixture = Fixture::new();
    let ports = silent_ports(4);
    seed_lease(
        &fixture,
        ports[3],
        "2000-01-01T00:00:00Z",
        "9999-01-01T00:00:00Z",
    );
    assert_status(&fixture.claim(ports[1]), 0);
    assert_status(&fixture.claim(ports[0]), 0);
    assert_status(
        &fixture.run(&[
            "claim",
            &ports[2].to_string(),
            "--project",
            "cache",
            "--service",
            "Redis",
            "--role",
            "service",
        ]),
        0,
    );
    let text = human(fixture.run(&["list"]));
    let headings: Vec<_> = text
        .lines()
        .filter(|line| matches!(*line, "Services" | "Apps" | "Leases" | "Unregistered"))
        .collect();
    assert_eq!(headings, ["Services", "Apps", "Leases", "Unregistered"]);
    assert!(text.contains("active / 9999-01-01T00:00:00Z"));
    let reply = success(fixture.run(&["list", "--json"]));
    assert_eq!(reply["services"][0]["port"], ports[2]);
    assert_eq!(reply["apps"][0]["port"], ports[0]);
    assert_eq!(reply["apps"][1]["port"], ports[1]);
    assert_eq!(reply["apps"][0]["role"], "app");
    assert_eq!(reply["apps"][0]["status"], "silent");
    assert_eq!(reply["apps"][0]["listeners"], json!([]));
    assert_eq!(reply["leases"][0]["port"], ports[3]);
    assert_eq!(reply["leases"][0]["state"], "active");
    assert_eq!(reply["leases"][0]["expires_at"], "9999-01-01T00:00:00Z");
    let filtered = success(fixture.run(&["list", "--role", "service", "--json"]));
    assert_eq!(filtered["services"], reply["services"]);
    for key in ["apps", "leases", "unregistered"] {
        assert_eq!(filtered[key], json!([]));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn sweep_previews_and_removes_only_reclaimable_leases() {
    let fixture = Fixture::new();
    let port = silent_ports(1)[0];
    seed_lease(
        &fixture,
        port,
        "2000-01-01T00:00:00Z",
        "2000-01-02T00:00:00Z",
    );
    let text = human(fixture.run(&["sweep", "--dry-run"]));
    for heading in ["Would remove (1)", "Kept overdue (0)", "Kept unknown (0)"] {
        assert!(text.contains(heading), "{text}");
    }
    let preview = success(fixture.run(&["sweep", "--dry-run", "--json"]));
    assert_eq!(preview["dry_run"], true);
    assert_eq!(preview["removed"][0]["port"], port);
    assert_eq!(preview["kept_overdue"], json!([]));
    assert_eq!(preview["kept_unknown"], json!([]));
    let removed = success(fixture.run(&["sweep", "--json"]));
    assert_eq!(removed["dry_run"], false);
    assert_eq!(removed["removed"], preview["removed"]);
    let again = success(fixture.run(&["sweep", "--json"]));
    assert_eq!(again["removed"], json!([]));
}

#[test]
fn usage_errors_follow_clap_and_can_emit_json() {
    let fixture = Fixture::new();
    let output = fixture.run(&["claim", "8123"]);
    assert_status(&output, 2);
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--project"));
    for args in [
        &["lease", "--json"][..],
        &["renew", "8123", "--for", "0h", "--json"],
        &["check", "0", "--json"],
        &["--json", "--full"],
        &["--llm-guide", "doctor", "--json"],
        &["setup", "docker", "--json"],
        &["help", "--json"],
    ] {
        failure(fixture.run(args), 2, "Usage");
    }
}

#[test]
fn a_held_registry_lock_exits_four_after_the_store_timeout() {
    let fixture = Fixture::new();
    let registry_home = fixture.registry_home();
    fs::create_dir_all(&registry_home).unwrap();
    let lock = File::create_new(registry_home.join("registry.lock")).unwrap();
    lock.lock().unwrap();
    let reply = failure(
        fixture.run(&[
            "claim",
            "8123",
            "--project",
            "test",
            "--service",
            "web",
            "--json",
        ]),
        4,
        "Locked",
    );
    assert!(
        reply["error"]["message"]
            .as_str()
            .unwrap()
            .contains("registry.lock")
    );
    assert!(!registry_home.join("registry.toml").exists());
    lock.unlock().unwrap();
}

#[test]
fn missing_config_uses_standard_defaults() {
    let fixture = Fixture::new();
    let reply = success(fixture.run(&[
        "claim",
        "8123",
        "--project",
        "test",
        "--service",
        "web",
        "--json",
    ]));
    assert_eq!(reply["bind"], "127.0.0.1");
    assert_eq!(reply["role"], "app");
    assert!(fixture.registry_home().join("registry.toml").is_file());
    assert!(!fixture.registry_home().join("config.toml").exists());
}

#[test]
fn rejects_unknown_config_fields_by_name() {
    let fixture = Fixture::new();
    fixture.config("lease_lifetime = '1h'");
    let reply = failure(
        fixture.run(&["release", "8123", "--json"]),
        1,
        "InvalidConfig",
    );
    assert!(
        reply["error"]["message"]
            .as_str()
            .unwrap()
            .contains("lease_lifetime")
    );
}

#[test]
fn rejects_bad_config_durations_and_an_inverted_range() {
    let fixture = Fixture::new();
    for (config, diagnostic) in [
        ("lease_default = 'tomorrow'", "invalid lease_default"),
        ("lease_max = 'zero'", "invalid lease_max"),
        (
            "lease_range = [24999, 20000]",
            "lease range must contain at least one port",
        ),
    ] {
        fixture.config(config);
        let reply = failure(
            fixture.run(&["release", "8123", "--json"]),
            1,
            "InvalidConfig",
        );
        assert!(
            reply["error"]["message"]
                .as_str()
                .unwrap()
                .contains(diagnostic),
            "{reply}"
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn overlap_is_a_startup_error_with_both_ranges() {
    let fixture = Fixture::new();
    let ephemeral = ephemeral_range().expect("read the operating system's ephemeral range");
    let port = ephemeral.start();
    fixture.config(&format!("lease_range = [{port}, {port}]"));
    let reply = failure(
        fixture.run(&["release", "8123", "--json"]),
        1,
        "InvalidConfig",
    );
    let message = reply["error"]["message"].as_str().unwrap();
    assert!(
        message.contains(&format!("lease range {port}-{port}")),
        "{message}"
    );
    assert!(
        message.contains(&format!(
            "ephemeral range {}-{}",
            ephemeral.start(),
            ephemeral.end()
        )),
        "{message}"
    );
}

#[test]
fn registry_home_redirect_is_resolved_from_the_config_home() {
    let fixture = Fixture::new();
    fixture.config("registry_home = 'registry-here'");
    assert_status(&fixture.claim(8123), 0);
    assert!(
        fixture
            .registry_home()
            .join("registry-here/registry.toml")
            .is_file()
    );
    assert!(!fixture.registry_home().join("registry.toml").exists());
}

#[test]
fn empty_xdg_config_home_falls_back_to_home() {
    let fixture = Fixture::new();
    let out = fixture
        .command()
        .env("XDG_CONFIG_HOME", "")
        .args(["claim", "8123", "--project", "test", "--service", "web"])
        .output()
        .unwrap();
    assert_status(&out, 0);
    assert!(fixture.home().join(".config/troll/registry.toml").is_file());
    assert!(!fixture.registry_home().exists());
}

#[test]
fn missing_config_and_home_environment_variables_are_reported() {
    let fixture = Fixture::new();
    let out = fixture
        .command()
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("HOME")
        .args(["release", "8123", "--json"])
        .output()
        .unwrap();
    let reply = failure(out, 1, "MissingConfigHome");
    assert!(
        reply["error"]["message"]
            .as_str()
            .unwrap()
            .contains("XDG_CONFIG_HOME or HOME")
    );
}

#[test]
fn pending_commands_name_their_plan_tasks() {
    for (args, command, task) in [
        (&["init"][..], "init", "3.4"),
        (&["setup", "claude"], "setup", "3.4"),
        (&["setup", "codex"], "setup", "3.4"),
        (&["setup", "service"], "setup", "3.4"),
        (
            &["import-legacy", "legacy", "--dry-run"],
            "import-legacy",
            "4.1",
        ),
        (&["serve", "--port", "8123"], "serve", "3.1"),
        (&["mcp"], "mcp", "3.3"),
    ] {
        let fixture = Fixture::new();
        let expected =
            format!("`troll {command}` is not built yet; it arrives in plan task {task}.");
        let out = fixture.run(args);
        assert_status(&out, 1);
        assert!(out.stdout.is_empty());
        assert_eq!(
            String::from_utf8(out.stderr).unwrap(),
            format!("{expected}\n")
        );
        let json_args = [&["--json"][..], args].concat();
        let reply = failure(fixture.run(&json_args), 1, "NotBuilt");
        assert_eq!(reply["error"]["message"], expected);
        assert!(!fixture.registry_home().exists());
    }
}

#[test]
fn color_is_accepted_in_either_position() {
    let fixture = Fixture::new();
    for args in [
        &["--color", "always", "check", "--help"][..],
        &["check", "--color", "never", "--help"],
        &["--color", "auto", "--help"],
    ] {
        let text = human(fixture.run(args));
        assert!(
            (text.contains("Usage:") || text.contains("IF YOU ARE AN LLM:"))
                && !text.contains('\x1b')
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn live_check_reports_in_use_and_the_owner_pid() {
    let fixture = Fixture::new();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let text = human(fixture.run(&["check", &port.to_string()]));
    assert!(text.contains(&format!("Port {port} is in use.")), "{text}");
    let reply = success(fixture.run(&["check", &port.to_string(), "--json"]));
    assert_eq!(reply["verdict"], "in use");
    assert_eq!(reply["permanent"], json!([]));
    assert!(
        array(&reply["listeners"]).iter().any(|listener| {
            listener["bind"] == "127.0.0.1"
                && array(&listener["owners"])
                    .iter()
                    .any(|owner| owner["pid"] == process::id())
        }),
        "{reply}"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn live_list_moves_a_listener_from_unregistered_to_apps_after_claim() {
    let fixture = Fixture::new();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();

    let exe = std::env::current_exe().unwrap();
    let pattern = serde_json::to_string(exe.file_name().unwrap().to_str().unwrap()).unwrap();
    fixture.config(&format!("project_roots = []\nthird_party = [{pattern}]\n"));

    let unregistered = success(fixture.run(&["list", "--kind", "third-party", "--json"]));
    assert!(
        array(&unregistered["unregistered"]).iter().any(|listener| {
            listener["port"] == port
                && listener["kind"] == "third-party"
                && array(&listener["owners"])
                    .iter()
                    .any(|owner| owner["pid"] == process::id())
        }),
        "{unregistered}"
    );
    assert_status(&fixture.claim(port), 0);
    let registered = success(fixture.run(&["list", "--json"]));
    assert!(
        !array(&registered["unregistered"])
            .iter()
            .any(|listener| listener["port"] == port)
    );
    let app = array(&registered["apps"])
        .iter()
        .find(|app| app["port"] == port)
        .unwrap();
    assert_eq!(app["status"], "listening");
    assert_eq!(app["bind"], "127.0.0.1");
    assert_eq!(app["listeners"][0]["kind"], "third-party");
    let filtered = success(fixture.run(&["list", "--kind", "system", "--json"]));
    assert_eq!(filtered["apps"], json!([]));
}

#[cfg(target_os = "linux")]
fn array(value: &Value) -> &[Value] {
    value.as_array().expect("a JSON array")
}

#[cfg(not(target_os = "linux"))]
#[test]
fn probe_commands_report_that_the_platform_is_unsupported() {
    let fixture = Fixture::new();
    for args in [
        &["check", "8123", "--json"][..],
        &["list", "--json"],
        &["lease", "--project", "test", "--purpose", "web", "--json"],
        &["sweep", "--json"],
    ] {
        let reply = failure(fixture.run(args), 1, "Probe");
        assert!(
            reply["error"]["message"]
                .as_str()
                .unwrap()
                .contains("not supported on this platform")
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn doctor_warns_when_registry_lock_is_held_then_recovers() {
    let fixture = Fixture::new();
    fixture.config("");
    let lock = File::create_new(fixture.registry_home().join("registry.lock")).unwrap();
    lock.lock().unwrap();

    let reply = success(fixture.run(&["doctor", "--json"]));
    assert_eq!(reply["checks"][2]["status"], "warning");
    assert!(reply["counts"].is_null());
    let row = reply["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "locking self-test")
        .unwrap();
    assert_eq!(row["status"], "warning");
    assert_eq!(
        row["detail"],
        "registry lock is held by another troll process; self-test skipped"
    );

    lock.unlock().unwrap();
    let reply = success(fixture.run(&["doctor", "--json"]));
    let row = reply["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "locking self-test")
        .unwrap();
    assert_eq!(row["status"], "ok");
}

#[cfg(target_os = "linux")]
#[test]
fn doctor_healthy_missing_home_and_recovery() {
    let fixture = Fixture::new();
    let reply = success(fixture.run(&["doctor", "--json"]));
    assert_eq!(reply["checks"].as_array().unwrap().len(), 8);
    assert!(
        reply["checks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["status"] != "failed")
    );
    assert!(!fixture.registry_home().exists());
    assert_eq!(reply["checks"][3]["status"], "warning");
    assert_eq!(reply["checks"][4]["status"], "warning");

    fixture.config("");
    let reply = success(fixture.run(&["doctor", "--json"]));
    assert!(
        reply["checks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["status"] == "ok"),
        "{reply}"
    );
    let mut names = fs::read_dir(fixture.registry_home())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect::<Vec<_>>();
    names.sort();
    assert_eq!(names, vec!["config.toml", "registry.lock"]);
    fs::write(fixture.registry_home().join("registry.toml.bak"), "backup").unwrap();
    let output = fixture.run(&["doctor", "--json"]);
    assert_status(&output, 1);
    let reply: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(reply["checks"][2]["status"], "failed");
    assert!(
        reply["checks"][2]["detail"]
            .as_str()
            .unwrap()
            .contains("backup")
    );
    assert!(reply["counts"].is_null());
}

#[cfg(target_os = "linux")]
#[test]
fn doctor_invalid_config_fails_with_rows() {
    let fixture = Fixture::new();
    fixture.config("unexpected = true");
    let output = fixture.run(&["doctor", "--json"]);
    assert_status(&output, 1);
    let reply: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(reply["checks"][0]["status"], "failed");
    assert_eq!(reply["checks"].as_array().unwrap().len(), 8);
}

#[cfg(target_os = "linux")]
#[test]
fn live_drift_and_doctor_share_counts() {
    use time::Duration;
    let fixture = Fixture::new();
    fixture.config("");
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let silent = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let silent_port = silent.local_addr().unwrap().port();
    let lease_socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let lease_port = lease_socket.local_addr().unwrap().port();
    drop(silent);
    drop(lease_socket);
    let now = OffsetDateTime::now_utc();
    let ts = |v: OffsetDateTime| v.format(&Rfc3339).unwrap();
    fs::write(fixture.registry_home().join("registry.toml"), format!("schema = 1\n[[permanent]]\nport = {silent_port}\nbind = '127.0.0.1'\nproject = 'test'\nservice = 'web'\nclaimed = '2026-11-29'\nclaimed_by = 'test'\nrole = 'app'\n[[lease]]\nport = {lease_port}\nbind = '127.0.0.1'\nproject = 'test'\npurpose = 'preview'\nholder = 'test'\nleased_at = '{}'\nexpires_at = '{}'\n", ts(now), ts(now + Duration::hours(1)))).unwrap();
    let list = success(fixture.run(&["list", "--drift", "--json"]));
    assert!(
        list["listening_unclaimed"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["port"] == port)
    );
    assert!(
        list["claimed_silent"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["port"] == silent_port)
    );
    assert!(
        list["leases_expiring"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["port"] == lease_port)
    );
    let doctor = success(fixture.run(&["doctor", "--json"]));
    assert_eq!(
        list["counts"]["claimed_silent"],
        doctor["counts"]["claimed_silent"]
    );
    assert_eq!(
        list["counts"]["leases_expiring"],
        doctor["counts"]["leases_expiring"]
    );
    // Machine-wide listeners can change between the two snapshots.
    assert!(list["counts"]["listening_unclaimed"].as_u64().unwrap() >= 1);
    assert!(doctor["counts"]["listening_unclaimed"].as_u64().unwrap() >= 1);
}

#[cfg(target_os = "linux")]
#[test]
fn doctor_reports_overlapping_ranges() {
    let fixture = Fixture::new();
    let range = ephemeral_range().expect("system ephemeral range");
    fixture.config(&format!(
        "lease_range = [{}, {}]",
        range.start(),
        range.end()
    ));
    let output = fixture.run(&["doctor", "--json"]);
    assert_status(&output, 1);
    let reply: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(reply["checks"][0]["status"], "ok");
    assert_eq!(reply["checks"][1]["status"], "failed");
}
