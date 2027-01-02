use std::{
    fs::{self, File},
    path::PathBuf,
    process::{Command, Output},
    time::Instant,
};

#[cfg(target_os = "linux")]
use std::{
    net::{Ipv4Addr, TcpListener},
    process,
};

use serde_json::{Value, json};
#[cfg(target_os = "linux")]
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use troll_core::DEFAULT_LOCK_TIMEOUT;
#[cfg(target_os = "linux")]
use troll_core::{DEFAULT_LEASE_RANGE, ListenerCheck};
#[cfg(target_os = "linux")]
use troll_probe::{LinuxProbe, ephemeral_range};

mod support;

#[cfg(all(target_os = "linux", debug_assertions))]
const TEST_PROC_ROOT: &str = "TROLL_TEST_PROC_ROOT";
#[cfg(all(target_os = "linux", debug_assertions))]
const EPHEMERAL_RANGE_FILE: &str = "sys/net/ipv4/ip_local_port_range";
#[cfg(all(target_os = "linux", debug_assertions))]
const BOOT_ID_FILE: &str = "sys/kernel/random/boot_id";
#[cfg(all(target_os = "linux", debug_assertions))]
const FIXTURE_BOOT_ID: &str = "bc1e97f4-08a6-451a-b68f-2c428cdbfb80";
#[cfg(all(target_os = "linux", debug_assertions))]
const TCP_HEADER: &str =
    "  sl  local_address rem_address st tx_queue rx_queue tr tm->when retrnsmt uid timeout inode\n";

struct Fixture {
    dir: support::TempDir,
    #[cfg(all(target_os = "linux", debug_assertions))]
    use_proc_fixture: bool,
}

impl Fixture {
    fn new() -> Self {
        Self {
            dir: support::TempDir::new(),
            #[cfg(all(target_os = "linux", debug_assertions))]
            use_proc_fixture: false,
        }
    }

    fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }

    fn registry_home(&self) -> PathBuf {
        self.dir.path().join("xdg/troll")
    }

    #[cfg(target_os = "linux")]
    fn state_home(&self) -> PathBuf {
        self.dir.path().join("state/troll")
    }

    #[cfg(target_os = "linux")]
    fn write_service_status(&self, pid: u32, start_time: u64, boot_id: &str, port: u16) {
        let status = json!({"schema": 1, "pid": pid, "start_time": start_time, "boot_id": boot_id, "port": port});
        let home = self.state_home();
        fs::create_dir_all(&home).unwrap();
        fs::write(home.join("serve.status"), status.to_string()).unwrap();
    }

    fn config(&self, text: &str) {
        fs::create_dir_all(self.registry_home()).unwrap();
        fs::write(self.registry_home().join("config.toml"), text).unwrap();
    }

    #[cfg(all(target_os = "linux", debug_assertions))]
    fn with_tcp_rows(rows: &str) -> Self {
        let mut fixture = Self::new();
        let root = fixture.proc_root();
        fs::create_dir_all(root.join("self")).unwrap();
        fs::create_dir_all(root.join("net")).unwrap();
        fs::write(root.join("net/tcp"), format!("{TCP_HEADER}{rows}")).unwrap();
        let range = root.join(EPHEMERAL_RANGE_FILE);
        fs::create_dir_all(range.parent().unwrap()).unwrap();
        fs::write(range, "32768\t60999\n").unwrap();
        fixture.use_proc_fixture = true;
        fixture
    }

    #[cfg(all(target_os = "linux", debug_assertions))]
    fn proc_root(&self) -> PathBuf {
        self.dir.path().join("proc")
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_troll"));
        command
            .env("XDG_CONFIG_HOME", self.dir.path().join("xdg"))
            .env("XDG_STATE_HOME", self.dir.path().join("state"))
            .env("HOME", self.home())
            .env("TROLL_HOLDER", "test-holder");
        #[cfg(all(target_os = "linux", debug_assertions))]
        if self.use_proc_fixture {
            command.env(TEST_PROC_ROOT, self.proc_root());
        } else {
            command.env_remove(TEST_PROC_ROOT);
        }
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        let mut command = self.command();
        // Linux uses procfs directly. Do not let optional runtime CLIs
        // initialize real container storage under the disposable HOME.
        #[cfg(target_os = "linux")]
        if args
            .iter()
            .any(|arg| matches!(*arg, "list" | "check" | "explain"))
        {
            command.env("PATH", self.dir.path().join("no-runtimes"));
        }
        command.args(args).output().expect("run troll")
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
    json_reply(human(output).as_bytes())
}

fn json_reply(bytes: &[u8]) -> Value {
    let json: Value = serde_json::from_slice(bytes).expect("parse JSON reply");
    assert_eq!(json["schema"], 1);
    json
}

fn failure(output: Output, code: i32, kind: &str) -> Value {
    assert_status(&output, code);
    let json = json_reply(&output.stdout);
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
    let registry = fs::read_to_string(fixture.registry_home().join("registry.toml")).unwrap();
    for guidance in [
        "troll refuses to choose which entry moves",
        "maintainer decides and repairs this file with other troll writers stopped",
        "Agents report the duplicate and stop",
    ] {
        assert!(
            registry
                .lines()
                .any(|line| line.starts_with('#') && line.contains(guidance))
        );
    }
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
fn claim_invalid_project_is_usage_and_preserves_registry_bytes() {
    let fixture = Fixture::new();
    assert_status(&fixture.claim(8124), 0);
    let registry = fixture.registry_home().join("registry.toml");
    let before = fs::read(&registry).unwrap();
    failure(
        fixture.run(&[
            "claim",
            "8123",
            "--project",
            "Demo",
            "--service",
            "web",
            "--json",
        ]),
        2,
        "InvalidRequest",
    );
    assert_eq!(fs::read(registry).unwrap(), before);
}

#[test]
fn claim_uses_user_then_unknown_when_the_holder_is_unset() {
    let fixture = Fixture::new();
    for (port, user, expected) in [
        ("8123", Some("local-user"), "local-user"),
        ("8124", None, "unknown"),
    ] {
        let mut command = fixture.command();
        command.env_remove("TROLL_HOLDER").env_remove("USERNAME");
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
        format!("schema = 1\n{}", lease_entry(port, leased_at, expires_at)),
    )
    .unwrap();
}

fn lease_entry(port: u16, leased_at: &str, expires_at: &str) -> String {
    format!(
        "\n[[lease]]\nport = {port}\nproject = 'seeded'\npurpose = 'fixture'\n\
         holder = 'different-holder'\nleased_at = '{leased_at}'\nexpires_at = '{expires_at}'\n"
    )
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
fn renew_and_release_require_the_matching_lease_when_given_its_start_time() {
    let fixture = Fixture::new();
    let original = "2000-01-01T00:00:00.123456788Z";
    let replacement = "2000-01-01T00:00:00.123456789Z";
    let expiry = "2000-01-02T00:00:00Z";
    seed_lease(&fixture, 20000, replacement, expiry);
    let registry = fixture.registry_home().join("registry.toml");
    let before = fs::read(&registry).unwrap();
    for command in ["renew", "release"] {
        assert!(human(fixture.run(&[command, "--help"])).contains("--leased-at <RFC 3339>"));
        failure(
            fixture.run(&[command, "20000", "--leased-at", original, "--json"]),
            3,
            "Changed",
        );
        for malformed in ["yesterday", "2000-01-01T00:00:00.1234567890Z"] {
            failure(
                fixture.run(&[command, "20000", "--leased-at", malformed, "--json"]),
                2,
                "Usage",
            );
        }
        assert_eq!(fs::read(&registry).unwrap(), before);
    }

    let renewed = success(fixture.run(&[
        "renew",
        "20000",
        "--leased-at",
        replacement,
        "--for",
        "1h",
        "--json",
    ]));
    assert_eq!(renewed["leased_at"], replacement);
    assert_ne!(renewed["expires_at"], expiry);
    let released =
        success(fixture.run(&["release", "20000", "--leased-at", replacement, "--json"]));
    assert_eq!(released["tier"], "lease");
    assert_eq!(released["leased_at"], replacement);
    failure(fixture.run(&["renew", "20000", "--json"]), 3, "NotFound");
}

#[test]
fn release_with_a_lease_identity_leaves_permanent_claims_alone() {
    let fixture = Fixture::new();
    assert_status(&fixture.claim(8123), 0);
    let registry = fixture.registry_home().join("registry.toml");
    let before = fs::read(&registry).unwrap();
    failure(
        fixture.run(&[
            "release",
            "8123",
            "--leased-at",
            "2000-01-01T00:00:00Z",
            "--force-shared",
            "--json",
        ]),
        3,
        "NotFound",
    );
    assert_eq!(fs::read(&registry).unwrap(), before);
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
fn release_and_edit_refuse_ambiguous_binds_in_a_hand_edited_registry() {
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
    let result = failure(
        fixture.run(&["edit", "8123", "--service", "other", "--json"]),
        3,
        "Ambiguous",
    );
    assert!(
        result["error"]["message"]
            .as_str()
            .unwrap()
            .contains("8123")
    );
    #[cfg(target_os = "linux")]
    {
        let reply = success(fixture.run(&["doctor", "--json"]));
        let row = doctor_check(&reply, "duplicate ports");
        assert_eq!(row["status"], "warning");
        let detail = row["detail"].as_str().unwrap();
        assert!(detail.contains("port 8123 is held by more than one entry"));
        let human = human(fixture.run(&["doctor"]));
        for message in [
            "troll refuses to choose",
            "maintainer decides which entry moves",
            "repairs the registry with other troll writers stopped",
            "Agents report the duplicate and stop",
        ] {
            assert!(detail.contains(message), "{detail}");
            assert!(human.contains(message), "{human}");
        }
    }
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn check_distinguishes_partial_positive_evidence_from_an_unreadable_scan() {
    let partial_listener = "0: 00000000:1FBB 00000000:0000 0A\n";
    let fixture = Fixture::with_tcp_rows(partial_listener);
    let known = success(fixture.run(&["check", "8123", "--json"]));
    assert_eq!(known["verdict"], "in use");
    assert_eq!(known["listeners"], json!([]));
    let absent = success(fixture.run(&["check", "8124", "--json"]));
    assert_eq!(absent["verdict"], "free");

    fs::write(
        fixture.proc_root().join("net/tcp"),
        format!("{TCP_HEADER}{partial_listener}unreadable row\n"),
    )
    .unwrap();
    let known = success(fixture.run(&["check", "8123", "--json"]));
    assert_eq!(known["verdict"], "in use");
    assert_eq!(known["listeners"], json!([]));
    let error = failure(fixture.run(&["check", "8124", "--json"]), 1, "Probe");
    assert!(
        error["error"]["message"]
            .as_str()
            .unwrap()
            .contains("incomplete")
    );
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn list_marks_an_expired_lease_unknown_on_an_unreadable_scan() {
    let fixture = Fixture::with_tcp_rows("unreadable row\n");
    seed_lease(
        &fixture,
        8123,
        "2000-01-01T00:00:00Z",
        "2000-01-02T00:00:00Z",
    );
    let reply = success(fixture.run(&["list", "--json"]));
    assert_eq!(reply["leases"][0]["status"], "unknown");
    assert_eq!(reply["leases"][0]["state"], "unknown");
    assert_eq!(reply["leases"][0]["listeners"], json!([]));
    let text = human(fixture.run(&["list"]));
    assert!(text.contains("unknown / 2000-01-02T00:00:00Z"), "{text}");
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn list_uses_bind_evidence_independent_of_lease_state() {
    let other_loopback = if cfg!(target_endian = "big") {
        "7F000002"
    } else {
        "0200007F"
    };
    let fixture = Fixture::with_tcp_rows(&format!(
        "0: {other_loopback}:1FBC 0:0 0A 0:0 00:0 0 1000 0 12345\n\
         1: 00000000:1FBE 0:0 0A 0:0 00:0 0 1000 0 12346\n\
         unreadable row\n"
    ));
    fixture.config("");
    fs::write(
        fixture.registry_home().join("registry.toml"),
        format!(
            "schema = 1\n{}{}",
            lease_entry(8123, "2000-01-01T00:00:00Z", "9999-01-01T00:00:00Z"),
            lease_entry(8124, "2000-01-01T00:00:00Z", "2000-01-02T00:00:00Z"),
        ),
    )
    .unwrap();
    assert_status(&fixture.claim(8125), 0);
    assert_status(&fixture.claim(8126), 0);

    let reply = success(fixture.run(&["list", "--json"]));
    for (row, port, state) in [
        (&reply["leases"][0], 8123, "active"),
        (&reply["leases"][1], 8124, "overdue"),
    ] {
        assert_eq!(row["port"], port);
        assert_eq!(row["bind"], "127.0.0.1");
        assert!(row.get("holder_pid").is_none());
        assert_eq!(row["state"], state);
        assert_eq!(row["status"], "unknown");
        assert_eq!(row["listeners"], json!([]));
    }
    assert_eq!(reply["unregistered"][0]["port"], 8124);
    assert_eq!(reply["unregistered"][0]["bind"], "127.0.0.2");
    assert_eq!(reply["apps"][0]["port"], 8125);
    assert_eq!(reply["apps"][0]["status"], "unknown");
    assert_eq!(reply["apps"][1]["port"], 8126);
    assert_eq!(reply["apps"][1]["status"], "listening");

    let text = human(fixture.run(&["list"]));
    for port in ["8123", "8124", "8125"] {
        assert!(
            text.lines().any(|line| {
                let mut columns = line.split_whitespace();
                columns.next() == Some(port)
                    && columns.next() == Some("127.0.0.1")
                    && columns.next() == Some("unknown")
            }),
            "{text}"
        );
    }
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn list_limits_partial_listen_evidence_to_its_port() {
    let fixture = Fixture::with_tcp_rows("0: 00000000:1FBB 0:0 0A\n1: 00000000:1FBC 0:0 01\n");
    seed_lease(
        &fixture,
        8125,
        "2000-01-01T00:00:00Z",
        "2000-01-02T00:00:00Z",
    );
    assert_status(&fixture.claim(8123), 0);
    assert_status(&fixture.claim(8124), 0);

    let reply = success(fixture.run(&["list", "--json"]));
    assert_eq!(reply["apps"][0]["status"], "unknown");
    assert_eq!(reply["apps"][1]["status"], "silent");
    assert_eq!(reply["leases"][0]["status"], "silent");
    assert_eq!(reply["leases"][0]["state"], "reclaimable");
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn list_reports_scan_completeness_with_an_empty_registry() {
    let fixture = Fixture::with_tcp_rows("0: 00000000:1FBB 0:0 0A\n");
    let reply = success(fixture.run(&["list", "--json"]));
    assert_eq!(reply["complete"], false);
    assert_eq!(reply["skipped_rows"], 1);
    assert_eq!(reply["unregistered"], json!([]));

    let text = human(fixture.run(&["list"]));
    let drift = human(fixture.run(&["list", "--drift"]));
    let mut lines = text.lines();
    let warning = lines.next().unwrap();
    assert!(
        warning.starts_with("Warning: listener scan skipped 1 "),
        "{text}"
    );
    assert_eq!(Some(warning), drift.lines().next());
    assert_eq!(lines.next(), Some("Services"));

    let fixture = Fixture::with_tcp_rows("");
    let reply = success(fixture.run(&["list", "--json"]));
    assert_eq!(reply["complete"], true);
    assert_eq!(reply["skipped_rows"], 0);
    let text = human(fixture.run(&["list"]));
    assert_eq!(text.lines().next(), Some("Services"));
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn list_drift_reports_scan_completeness_and_warns_before_buckets() {
    let fixture = Fixture::with_tcp_rows("unreadable row\n0: 00000000:1FBB 0:0 0A\n");
    assert_status(&fixture.claim(8123), 0);

    let reply = success(fixture.run(&["list", "--drift", "--json"]));
    assert_eq!(reply["complete"], false);
    assert_eq!(reply["skipped_rows"], 2);
    assert_eq!(reply["counts"]["claimed_silent"], 1);
    let text = human(fixture.run(&["list", "--drift"]));
    let mut lines = text.lines();
    let warning = lines.next().unwrap();
    assert!(
        warning.starts_with("Warning:") && warning.contains("skipped 2 malformed rows"),
        "{text}"
    );
    assert_eq!(lines.next(), Some("Listening but unclaimed"));

    let fixture = Fixture::with_tcp_rows("");
    let reply = success(fixture.run(&["list", "--drift", "--json"]));
    assert_eq!(reply["complete"], true);
    assert_eq!(reply["skipped_rows"], 0);
    let text = human(fixture.run(&["list", "--drift"]));
    assert_eq!(text.lines().next(), Some("Listening but unclaimed"));
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn doctor_warns_when_drift_counts_use_a_partial_scan() {
    let fixture = Fixture::with_tcp_rows("unreadable row\nanother unreadable row\n");
    let reply = success(fixture.run(&["doctor", "--json"]));
    let row = doctor_check(&reply, "drift counts");
    assert_eq!(row["status"], "warning");
    assert!(
        row["detail"]
            .as_str()
            .unwrap()
            .contains("skipped 2 malformed rows")
    );
    assert!(reply["counts"].is_object());
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn read_only_commands_leave_a_fresh_registry_home_absent() {
    let fixture = Fixture::with_tcp_rows("");
    for args in [
        &["check", "8123", "--json"][..],
        &["list", "--json"],
        &["sweep", "--dry-run", "--json"],
    ] {
        success(fixture.run(args));
        assert!(!fixture.registry_home().exists(), "{args:?}");
    }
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

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn sweep_previews_and_removes_only_reclaimable_leases() {
    let fixture = Fixture::with_tcp_rows(
        "0: 00000000:1FBC 00000000:0000 0A 00000000:00000000 00:00000000 00000000 1000 0 12345\n",
    );
    let (port, overdue_port, unknown_port) = (8123, 8124, 8125);
    let leased_at = "2000-01-01T00:00:00Z";
    let expired_at = "2000-01-02T00:00:00Z";
    let process = fixture.proc_root().join("12345");
    fs::create_dir(&process).unwrap();
    fs::write(process.join("stat"), "unreadable process state").unwrap();
    fs::create_dir_all(fixture.registry_home()).unwrap();
    let registry = fixture.registry_home().join("registry.toml");
    let backup = fixture.registry_home().join("registry.toml.bak");
    let before = format!(
        "schema = 1\n{}{}{}holder_pid = 12345\n",
        lease_entry(port, leased_at, expired_at),
        lease_entry(overdue_port, leased_at, expired_at),
        lease_entry(unknown_port, leased_at, "9999-01-01T00:00:00Z")
    );
    fs::write(&registry, &before).unwrap();
    fs::write(&backup, "schema = 1\n").unwrap();
    let text = human(fixture.run(&["sweep", "--dry-run"]));
    for heading in ["Would remove (1)", "Kept overdue (1)", "Kept unknown (1)"] {
        assert!(text.contains(heading), "{text}");
    }
    let preview = success(fixture.run(&["sweep", "--dry-run", "--json"]));
    assert_eq!(preview["dry_run"], true);
    assert_eq!(preview["removed"][0]["port"], port);
    assert_eq!(preview["kept_overdue"][0]["port"], overdue_port);
    assert_eq!(preview["kept_unknown"][0]["port"], unknown_port);
    for key in ["removed", "kept_overdue", "kept_unknown"] {
        assert_eq!(array(&preview[key]).len(), 1);
    }
    assert_eq!(fs::read(&registry).unwrap(), before.as_bytes());
    assert_eq!(fs::read(backup).unwrap(), b"schema = 1\n");
    let removed = success(fixture.run(&["sweep", "--json"]));
    assert_eq!(removed["dry_run"], false);
    assert_eq!(removed["removed"], preview["removed"]);
    assert_eq!(removed["kept_overdue"], preview["kept_overdue"]);
    assert_eq!(removed["kept_unknown"], preview["kept_unknown"]);
    let again = success(fixture.run(&["sweep", "--json"]));
    assert_eq!(again["removed"], json!([]));
    assert_eq!(again["kept_overdue"], preview["kept_overdue"]);
    assert_eq!(again["kept_unknown"], preview["kept_unknown"]);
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
    let start = Instant::now();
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
    assert!(start.elapsed() >= DEFAULT_LOCK_TIMEOUT);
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
    let ephemeral = ephemeral_range()
        .unwrap()
        .expect("read the Linux ephemeral range");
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
fn empty_or_relative_xdg_config_home_falls_back_to_home() {
    for xdg in ["", "relative-config"] {
        let fixture = Fixture::new();
        let mut command = fixture.command();
        command
            .current_dir(fixture.dir.path())
            .env("XDG_CONFIG_HOME", xdg);
        #[cfg(windows)]
        let expected_registry = {
            let appdata = fixture.dir.path().join("appdata");
            command.env("APPDATA", &appdata);
            appdata.join("troll/registry.toml")
        };
        #[cfg(target_os = "macos")]
        let expected_registry = fixture
            .home()
            .join("Library/Application Support/troll/registry.toml");
        #[cfg(all(not(windows), not(target_os = "macos")))]
        let expected_registry = fixture.home().join(".config/troll/registry.toml");
        let out = command
            .args(["claim", "8123", "--project", "test", "--service", "web"])
            .output()
            .unwrap();
        assert_status(&out, 0);
        assert!(expected_registry.is_file());
        assert!(!fixture.dir.path().join("relative-config").exists());
        assert!(!fixture.registry_home().exists());
    }
}

#[test]
fn relative_home_cannot_supply_the_config_home() {
    let fixture = Fixture::new();
    let out = fixture
        .command()
        .current_dir(fixture.dir.path())
        .env("XDG_CONFIG_HOME", "relative-config")
        .env("HOME", "relative-home")
        .env("APPDATA", "relative-appdata")
        .args([
            "claim",
            "8123",
            "--project",
            "test",
            "--service",
            "web",
            "--json",
        ])
        .output()
        .unwrap();
    failure(out, 1, "MissingConfigHome");
    assert!(!fixture.dir.path().join("relative-config").exists());
    assert!(!fixture.dir.path().join("relative-home").exists());
    assert!(!fixture.dir.path().join("relative-appdata").exists());
}

#[cfg(unix)]
#[test]
fn dangling_config_symlink_is_a_read_error_in_commands_and_doctor() {
    let fixture = Fixture::new();
    fs::create_dir_all(fixture.registry_home()).unwrap();
    let path = fixture.registry_home().join("config.toml");
    std::os::unix::fs::symlink("missing-config.toml", &path).unwrap();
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
        1,
        "ConfigIo",
    );
    assert!(
        reply["error"]["message"]
            .as_str()
            .unwrap()
            .contains("could not read configuration")
    );
    assert!(!fixture.registry_home().join("registry.lock").exists());
    assert!(!fixture.registry_home().join("registry.toml").exists());

    let reply = doctor_report(fixture.run(&["doctor", "--json"]), 1);
    let row = doctor_check(&reply, "config");
    assert_eq!(row["status"], "failed");
    assert!(
        row["detail"]
            .as_str()
            .unwrap()
            .contains("could not read configuration")
    );
    assert!(fs::symlink_metadata(path).unwrap().is_symlink());
}

#[test]
fn missing_config_and_home_environment_variables_are_reported() {
    let fixture = Fixture::new();
    let out = fixture
        .command()
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("HOME")
        .env_remove("APPDATA")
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

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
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

#[cfg(unix)]
fn doctor_report(output: Output, code: i32) -> Value {
    assert_status(&output, code);
    assert!(output.stderr.is_empty(), "{output:?}");
    json_reply(&output.stdout)
}

#[cfg(unix)]
fn doctor_check<'a>(reply: &'a Value, name: &str) -> &'a Value {
    reply["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == name)
        .unwrap_or_else(|| panic!("missing check {name:?} in {reply}"))
}

#[cfg(target_os = "linux")]
#[test]
fn doctor_exits_four_after_the_registry_lock_timeout_then_recovers() {
    let fixture = Fixture::new();
    fixture.config("");
    let lock = File::create_new(fixture.registry_home().join("registry.lock")).unwrap();
    lock.lock().unwrap();

    let start = Instant::now();
    let reply = doctor_report(fixture.run(&["doctor", "--json"]), 4);
    assert!(start.elapsed() >= DEFAULT_LOCK_TIMEOUT);
    assert_eq!(reply["checks"].as_array().unwrap().len(), 9);
    assert_eq!(
        doctor_check(&reply, "registry readable")["status"],
        "failed"
    );
    assert!(reply["counts"].is_null());
    let row = doctor_check(&reply, "locking self-test");
    assert_eq!(row["status"], "warning");
    assert_eq!(
        row["detail"],
        "registry lock is held by another troll process; self-test skipped"
    );

    lock.unlock().unwrap();
    let reply = success(fixture.run(&["doctor", "--json"]));
    let row = doctor_check(&reply, "locking self-test");
    assert_eq!(row["status"], "ok");
}

#[cfg(target_os = "linux")]
#[test]
fn doctor_healthy_missing_home_and_recovery() {
    let fixture = Fixture::new();
    let reply = success(fixture.run(&["doctor", "--json"]));
    assert_eq!(reply["checks"].as_array().unwrap().len(), 9);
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
    let service = doctor_check(&reply, "service");
    assert_eq!(service["status"], "ok");
    assert_eq!(service["detail"], "not running");
    assert!(!fixture.state_home().exists());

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
    let backup = fixture.registry_home().join("registry.toml.bak");
    let backup_bytes = b"schema = 1\n# previous registry\n";
    fs::write(&backup, backup_bytes).unwrap();
    let reply = doctor_report(fixture.run(&["doctor", "--json"]), 1);
    assert_eq!(reply["checks"][2]["status"], "failed");
    assert!(
        reply["checks"][2]["detail"]
            .as_str()
            .unwrap()
            .contains("backup")
    );
    assert!(reply["counts"].is_null());
    assert_eq!(fs::read(backup).unwrap(), backup_bytes);
    assert!(!fixture.registry_home().join("registry.toml").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn doctor_reports_the_bound_port_when_service_pid_start_time_and_boot_id_match() {
    let fixture = Fixture::new();
    fixture.config("service_port = 8123");
    let pid = process::id();
    let probe = LinuxProbe::new();
    let start_time = probe.process_start_time(pid).unwrap().unwrap();
    let boot_id = probe.boot_id().unwrap();
    fixture.write_service_status(pid, start_time, &boot_id, 8910);

    let report = success(fixture.run(&["doctor", "--json"]));
    let row = doctor_check(&report, "service");
    assert_eq!(row["status"], "ok");
    assert_eq!(row["detail"], "running on port 8910");
}

#[cfg(target_os = "linux")]
#[test]
fn doctor_reports_a_dead_service_pid_as_stale() {
    let fixture = Fixture::new();
    let pid = i32::MAX as u32;
    let probe = LinuxProbe::new();
    assert_eq!(probe.process_start_time(pid).unwrap(), None);
    fixture.write_service_status(pid, 1, &probe.boot_id().unwrap(), 8123);

    let report = success(fixture.run(&["doctor", "--json"]));
    let row = doctor_check(&report, "service");
    assert_eq!(row["status"], "ok");
    assert_eq!(row["detail"], "not running (stale status file)");
}

#[cfg(target_os = "linux")]
#[test]
fn doctor_reports_a_service_start_time_mismatch_as_stale() {
    let fixture = Fixture::new();
    let pid = process::id();
    let probe = LinuxProbe::new();
    let start_time = probe.process_start_time(pid).unwrap().unwrap();
    fixture.write_service_status(pid, start_time + 1, &probe.boot_id().unwrap(), 8123);

    let report = success(fixture.run(&["doctor", "--json"]));
    let row = doctor_check(&report, "service");
    assert_eq!(row["status"], "ok");
    assert_eq!(row["detail"], "not running (stale status file)");
}

#[cfg(target_os = "linux")]
#[test]
fn doctor_reports_a_service_boot_id_mismatch_as_stale() {
    let fixture = Fixture::new();
    let pid = process::id();
    let probe = LinuxProbe::new();
    let start_time = probe.process_start_time(pid).unwrap().unwrap();
    let other_boot = "00000000-0000-0000-0000-000000000000";
    assert_ne!(probe.boot_id().unwrap(), other_boot);
    fixture.write_service_status(pid, start_time, other_boot, 8123);

    let report = success(fixture.run(&["doctor", "--json"]));
    let row = doctor_check(&report, "service");
    assert_eq!(row["status"], "ok");
    assert_eq!(row["detail"], "not running (stale status file)");
}

#[cfg(target_os = "linux")]
#[test]
fn doctor_reports_absent_service_status_without_reading_the_lock() {
    let fixture = Fixture::new();
    fixture.config("service_port = 8123");
    let home = fixture.state_home();
    // The old lock probe would warn about this non-regular file.
    fs::create_dir_all(home.join("serve.lock")).unwrap();

    let report = success(fixture.run(&["doctor", "--json"]));
    let row = doctor_check(&report, "service");
    assert_eq!(row["status"], "ok");
    assert_eq!(row["detail"], "not running");
    assert!(!home.join("serve.status").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn doctor_warns_and_names_a_malformed_service_status_file() {
    let fixture = Fixture::new();
    let home = fixture.state_home();
    fs::create_dir_all(&home).unwrap();
    let path = home.join("serve.status");
    for contents in [
        "{",
        r#"{"schema":2,"pid":7,"start_time":1,"boot_id":"bc1e97f4-08a6-451a-b68f-2c428cdbfb80","port":8123}"#,
        r#"{"schema":1,"pid":7,"start_time":1,"port":8123}"#,
        r#"{"schema":1,"pid":7,"pid":8,"start_time":1,"boot_id":"bc1e97f4-08a6-451a-b68f-2c428cdbfb80","port":8123}"#,
    ] {
        fs::write(&path, contents).unwrap();

        let report = success(fixture.run(&["doctor", "--json"]));
        let row = doctor_check(&report, "service");
        assert_eq!(row["status"], "warning");
        let detail = row["detail"].as_str().unwrap();
        assert!(detail.contains(path.to_str().unwrap()), "{detail}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn doctor_rejects_a_service_status_array_when_process_identity_matches() {
    let fixture = Fixture::new();
    let pid = process::id();
    let probe = LinuxProbe::new();
    let start_time = probe.process_start_time(pid).unwrap().unwrap();
    let boot_id = probe.boot_id().unwrap();
    let home = fixture.state_home();
    fs::create_dir_all(&home).unwrap();
    let path = home.join("serve.status");
    fs::write(
        &path,
        json!([1, pid, start_time, boot_id, 8910]).to_string(),
    )
    .unwrap();

    let report = success(fixture.run(&["doctor", "--json"]));
    let row = doctor_check(&report, "service");
    assert_eq!(row["status"], "warning");
    let detail = row["detail"].as_str().unwrap();
    assert!(detail.contains(path.to_str().unwrap()), "{detail}");
    assert!(detail.contains("expected a JSON object"), "{detail}");
}

#[cfg(target_os = "linux")]
#[test]
fn doctor_warns_and_names_an_unreadable_service_status_file() {
    let fixture = Fixture::new();
    let path = fixture.state_home().join("serve.status");
    fs::create_dir_all(&path).unwrap();
    let report = success(fixture.run(&["doctor", "--json"]));
    let row = doctor_check(&report, "service");
    assert_eq!(row["status"], "warning");
    let detail = row["detail"].as_str().unwrap();
    assert!(detail.contains(path.to_str().unwrap()), "{detail}");
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn doctor_warns_when_service_process_identity_cannot_be_read() {
    let fixture = Fixture::with_tcp_rows("");
    let pid = 7;
    let stat = fixture.proc_root().join("7/stat");
    fs::create_dir_all(&stat).unwrap();
    let boot_id_path = fixture.proc_root().join(BOOT_ID_FILE);
    fs::create_dir_all(boot_id_path.parent().unwrap()).unwrap();
    fs::write(boot_id_path, FIXTURE_BOOT_ID).unwrap();
    fixture.write_service_status(pid, 1, FIXTURE_BOOT_ID, 8123);

    let report = success(fixture.run(&["doctor", "--json"]));
    let row = doctor_check(&report, "service");
    assert_eq!(row["status"], "warning");
    let detail = row["detail"].as_str().unwrap();
    let path = fixture.state_home().join("serve.status");
    assert!(detail.contains(path.to_str().unwrap()), "{detail}");
    assert!(detail.contains(stat.to_str().unwrap()), "{detail}");
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn doctor_warns_when_service_boot_id_cannot_be_read() {
    let fixture = Fixture::with_tcp_rows("");
    let root = fixture.proc_root();
    let stat = root.join("7/stat");
    fs::create_dir_all(stat.parent().unwrap()).unwrap();
    fs::write(
        &stat,
        "7 (troll) S 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 500 23\n",
    )
    .unwrap();
    assert_eq!(
        LinuxProbe::with_proc_root(&root)
            .process_start_time(7)
            .unwrap(),
        Some(500)
    );
    let boot_id_path = root.join(BOOT_ID_FILE);
    fs::create_dir_all(&boot_id_path).unwrap();
    fixture.write_service_status(7, 500, FIXTURE_BOOT_ID, 8123);

    let report = success(fixture.run(&["doctor", "--json"]));
    let row = doctor_check(&report, "service");
    assert_eq!(row["status"], "warning");
    let detail = row["detail"].as_str().unwrap();
    let path = fixture.state_home().join("serve.status");
    assert!(detail.contains(path.to_str().unwrap()), "{detail}");
    assert!(detail.contains(boot_id_path.to_str().unwrap()), "{detail}");
}

#[cfg(unix)]
#[test]
fn doctor_reports_a_dangling_registry_home_symlink_as_failed() {
    let fixture = Fixture::new();
    fixture.config("registry_home = 'registry-link'");
    let home = fixture.registry_home();
    std::os::unix::fs::symlink("missing-registry", home.join("registry-link")).unwrap();
    let reply = doctor_report(fixture.run(&["doctor", "--json"]), 1);
    let row = doctor_check(&reply, "registry readable");
    assert_eq!(row["status"], "failed");
    assert!(row["detail"].as_str().unwrap().contains("registry-link"));
    assert!(!home.join("missing-registry").exists());
    assert!(reply["counts"].is_null());
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn trailing_slash_on_dangling_registry_home_is_an_error() {
    let fixture = Fixture::with_tcp_rows("");
    fixture.config("registry_home = 'registry-link/'");
    let home = fixture.registry_home();
    std::os::unix::fs::symlink("missing-registry", home.join("registry-link")).unwrap();

    let reply = doctor_report(fixture.run(&["doctor", "--json"]), 1);
    let row = doctor_check(&reply, "registry readable");
    assert_eq!(row["status"], "failed");
    assert!(row["detail"].as_str().unwrap().contains("registry-link"));
    assert!(reply["counts"].is_null());

    let error = failure(fixture.run(&["check", "8123", "--json"]), 1, "RegistryIo");
    let message = error["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("inspect registry home") && message.contains("registry-link"),
        "{message}"
    );
    assert!(!home.join("missing-registry").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn doctor_invalid_config_fails_with_rows() {
    let fixture = Fixture::new();
    fixture.config("unexpected = true");
    let reply = doctor_report(fixture.run(&["doctor", "--json"]), 1);
    assert_eq!(reply["checks"][0]["status"], "failed");
    assert_eq!(reply["checks"].as_array().unwrap().len(), 9);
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
    fs::write(fixture.registry_home().join("registry.toml"), format!("schema = 2\n[[permanent]]\nport = {silent_port}\nbind = '127.0.0.1'\nproject = 'test'\nservice = 'web'\nclaimed = '2026-11-29'\nclaimed_by = 'test'\nrole = 'app'\n[[lease]]\nport = {lease_port}\nbind = '127.0.0.1'\nproject = 'test'\npurpose = 'preview'\nholder = 'test'\nleased_at = '{}'\nexpires_at = '{}'\n[[zone]]\nlabel = 'reserved'\nports = ['{silent_port}']\nenabled = true\n", ts(now), ts(now + Duration::hours(1)))).unwrap();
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
    assert_eq!(
        list["zone_conflicts"],
        serde_json::json!([
            {"label": "reserved", "port": silent_port, "tier": "permanent", "project": "test"}
        ])
    );
    assert_eq!(list["counts"]["zone_conflicts"], 1);
    let human = fixture.run(&["list", "--drift"]);
    assert!(human.status.success());
    assert!(String::from_utf8_lossy(&human.stdout).contains(&format!(
        "Zone conflicts\n  {silent_port} test (permanent) in zone \"reserved\""
    )));
    let doctor = success(fixture.run(&["doctor", "--json"]));
    assert_eq!(doctor["counts"]["zone_conflicts"], 1);
    let row = doctor_check(&doctor, "zone conflicts");
    assert_eq!(row["status"], "warning");
    assert!(
        row["detail"]
            .as_str()
            .unwrap()
            .contains("troll list --drift")
    );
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
    let range = ephemeral_range().unwrap().expect("Linux ephemeral range");
    fixture.config(&format!(
        "lease_range = [{}, {}]",
        range.start(),
        range.end()
    ));
    let reply = doctor_report(fixture.run(&["doctor", "--json"]), 1);
    assert_eq!(reply["checks"][0]["status"], "ok");
    assert_eq!(reply["checks"][1]["status"], "failed");
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn unreadable_or_invalid_ephemeral_range_refuses_allocation_but_allows_check() {
    for bad_range in [None, Some("not a valid range")] {
        let fixture = Fixture::with_tcp_rows("");
        let range_file = fixture.proc_root().join(EPHEMERAL_RANGE_FILE);
        match bad_range {
            None => fs::remove_file(&range_file).unwrap(),
            Some(text) => fs::write(&range_file, text).unwrap(),
        }

        let error = failure(fixture.lease(&["--json"]), 1, "EphemeralRange");
        let message = error["error"]["message"].as_str().unwrap();
        assert!(message.contains("ephemeral port range"));
        assert!(message.contains("ip_local_port_range"));

        // The refusal precedes supervisor startup and signal handler installation.
        let with = fixture.run(&["with", "--json", "--", "unused-command"]);
        assert_status(&with, 1);
        assert!(with.stdout.is_empty());
        assert_eq!(json_reply(&with.stderr), error);
        assert!(!fixture.registry_home().exists());

        let reply = success(fixture.run(&["check", "8123", "--json"]));
        assert_eq!(reply["verdict"], "free");
        let reply = doctor_report(fixture.run(&["doctor", "--json"]), 1);
        let row = doctor_check(&reply, "ranges sane");
        assert_eq!(row["status"], "failed");
        assert_eq!(row["detail"], message);
        assert!(!fixture.registry_home().exists());
    }
}

#[cfg(all(target_os = "linux", debug_assertions))]
fn refused_with_subject(output: Output, kind: &str, subject: &str) {
    let result = failure(output, 3, kind);
    assert!(
        result["error"]["message"]
            .as_str()
            .unwrap()
            .contains(subject),
        "{result}"
    );
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn edit_uses_entry_tags_and_preserves_the_claim_on_refusal() {
    let fixture = Fixture::with_tcp_rows("");
    let created = success(fixture.run(&[
        "claim",
        "8123",
        "--project",
        "demo",
        "--service",
        "old",
        "--role",
        "service",
        "--used-by",
        "consumer",
        "--container",
        "demo-old",
        "--component",
        "web",
        "--web",
        "/old",
        "--web-scheme",
        "https",
        "--json",
    ]));
    assert_eq!(created["component"], "web");
    assert_eq!(created["web"], json!({"scheme": "https", "path": "/old"}));
    let check = success(fixture.run(&["check", "8123", "--json"]));
    let tag = check["permanent"][0]["tag"].as_str().unwrap();
    assert_eq!(created["tag"], tag);
    let listed = success(fixture.run(&["list", "--json"]));
    assert_eq!(listed["services"][0]["tag"], tag);
    assert_eq!(listed["services"][0]["link"], "https://127.0.0.1:8123/old");

    let edited = success(fixture.run(&[
        "edit",
        "8123",
        "--tag",
        tag,
        "--service",
        "updated",
        "--bind",
        "::",
        "--container",
        "demo-new",
        "--web",
        "//new",
        "--json",
    ]));
    assert_eq!(edited["port"], 8123);
    assert_eq!(edited["service"], "updated");
    assert_eq!(edited["container"], "demo-new");
    assert_eq!(edited["used_by"], json!(["consumer"]));
    assert_eq!(edited["link"], "https://[::1]:8123//new");
    assert_ne!(edited["tag"], tag);

    let registry = fixture.registry_home().join("registry.toml");
    let backup = fixture.registry_home().join("registry.toml.bak");
    let before = (fs::read(&registry).unwrap(), fs::read(&backup).unwrap());
    refused_with_subject(
        fixture.run(&["edit", "8123", "--tag", tag, "--service", "stale", "--json"]),
        "Stale",
        "entry tag for port 8123",
    );
    refused_with_subject(
        fixture.run(&["edit", "8123", "--role", "app", "--json"]),
        "ServiceHasDependents",
        "8123",
    );
    refused_with_subject(fixture.run(&["edit", "8124", "--json"]), "NotFound", "8124");
    refused_with_subject(
        fixture.run(&["lease-edit", "8123", "--json"]),
        "NotFound",
        "8123",
    );
    assert_eq!(
        (fs::read(&registry).unwrap(), fs::read(&backup).unwrap()),
        before
    );

    let human_edit = human(fixture.run(&[
        "edit",
        "8123",
        "--clear-used-by",
        "--no-component",
        "--no-web",
    ]));
    assert!(human_edit.contains("Edited claim on port 8123"));
    let changed_role = success(fixture.run(&["edit", "8123", "--role", "app", "--json"]));
    assert_eq!(changed_role["role"], "app");
    for key in ["used_by", "component", "web", "link"] {
        assert!(changed_role.get(key).is_none(), "{changed_role}");
    }
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn check_and_list_show_only_local_web_links_and_the_same_tags() {
    let fixture = Fixture::with_tcp_rows("");
    for (port, bind, host) in [
        ("8123", "127.0.0.1", Some("127.0.0.1")),
        ("8124", "0.0.0.0", Some("127.0.0.1")),
        ("8125", "::1", Some("[::1]")),
        ("8126", "::", Some("[::1]")),
        ("8127", "127.0.0.2", None),
        ("8128", "192.0.2.5", None),
    ] {
        let claim = success(fixture.run(&[
            "claim",
            port,
            "--project",
            "demo",
            "--service",
            "web",
            "--bind",
            bind,
            "--web",
            "/~a-._/B",
            "--json",
        ]));
        assert_eq!(claim["web"]["scheme"], "http");
        let check = success(fixture.run(&["check", port, "--json"]));
        let claim = &check["permanent"][0];
        let tag = claim["tag"].as_str().unwrap();
        let listed = success(fixture.run(&["list", "--json"]));
        let row = array(&listed["apps"]).last().unwrap();
        assert_eq!(row["tag"], tag);

        let check_text = human(fixture.run(&["check", port]));
        let list_text = human(fixture.run(&["list"]));
        assert!(check_text.contains(tag));
        assert!(list_text.contains(tag));
        if let Some(host) = host {
            let link = format!("http://{host}:{port}/~a-._/B");
            assert_eq!(claim["link"], link);
            assert_eq!(row["link"], link);
            assert!(check_text.contains(&link));
            assert!(list_text.contains(&link));
        } else {
            assert!(claim.get("link").is_none());
            assert!(row.get("link").is_none());
            assert!(!check_text.contains("http://"));
        }
    }
    let report = success(fixture.run(&["list", "--drift", "--json"]));
    let row = &report["claimed_silent"][0];
    assert_eq!(row["tier"], "permanent");
    assert_eq!(row["link"], "http://127.0.0.1:8123/~a-._/B");
    assert!(row["tag"].is_string());
}

#[test]
fn claim_and_edit_return_usage_errors_for_invalid_web_and_component_fields() {
    let fixture = Fixture::new();
    for (args, field) in [
        (&["--web", "https://example.org/"][..], "web.path"),
        (&["--web", "/admin?key=bad"], "web.path"),
        (&["--component", "Bad"], "component"),
    ] {
        let mut command = vec![
            "claim",
            "8123",
            "--project",
            "demo",
            "--service",
            "web",
            "--json",
        ];
        command.extend_from_slice(args);
        let reply = failure(fixture.run(&command), 2, "InvalidRequest");
        assert!(
            reply["error"]["message"].as_str().unwrap().contains(field),
            "{reply}"
        );
    }
    assert!(!fixture.registry_home().join("registry.toml").exists());
    success(fixture.run(&[
        "claim",
        "8123",
        "--project",
        "demo",
        "--service",
        "web1",
        "--component",
        "web",
        "--json",
    ]));
    failure(
        fixture.run(&[
            "claim",
            "8124",
            "--project",
            "demo",
            "--service",
            "web2",
            "--component",
            "web",
            "--json",
        ]),
        2,
        "InvalidRequest",
    );
    failure(
        fixture.run(&["edit", "8123", "--web", "/invalid:char", "--json"]),
        2,
        "InvalidRequest",
    );
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn lease_edit_uses_tags_and_updates_optional_fields() {
    let fixture = Fixture::with_tcp_rows("");
    let original = success(fixture.lease(&["--json"]));
    let port = original["port"].as_u64().unwrap().to_string();
    let check = success(fixture.run(&["check", &port, "--json"]));
    let tag = check["lease"][0]["tag"].as_str().unwrap();
    assert_eq!(original["tag"], tag);
    let listed = success(fixture.run(&["list", "--json"]));
    assert_eq!(listed["leases"][0]["tag"], tag);
    assert!(human(fixture.run(&["check", &port])).contains(tag));
    assert!(human(fixture.run(&["list"])).contains(tag));

    let edited = success(fixture.run(&[
        "lease-edit",
        &port,
        "--tag",
        tag,
        "--purpose",
        "revised",
        "--json",
    ]));
    assert_eq!(edited["purpose"], "revised");
    assert_eq!(edited["expires_at"], original["expires_at"]);
    assert_eq!(edited["leased_at"], original["leased_at"]);
    assert_ne!(edited["tag"], tag);
    refused_with_subject(
        fixture.run(&[
            "lease-edit",
            &port,
            "--tag",
            tag,
            "--purpose",
            "stale",
            "--json",
        ]),
        "Stale",
        &format!("entry tag for port {port}"),
    );
    let shortened = success(fixture.run(&["lease-edit", &port, "--for", "1h", "--json"]));
    assert_eq!(shortened["purpose"], "revised");
    assert!(shortened["expires_at"].as_str().unwrap() < edited["expires_at"].as_str().unwrap());
    assert!(human(fixture.run(&["lease-edit", "--help"])).contains("read the current tag"));
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn zone_commands_report_conflicts_and_leave_allocations_intact() {
    let fixture = Fixture::with_tcp_rows("");
    human(fixture.claim(8123));
    let lease = success(fixture.lease(&["--json"]));
    let ports = format!("8123,{},8300-8301", lease["port"]);
    let added = success(fixture.run(&[
        "zone",
        "add",
        "reserved",
        "--ports",
        &ports,
        "--reason",
        "local policy",
        "--json",
    ]));
    assert_eq!(added["zone"]["enabled"], true);
    assert_eq!(array(&added["conflicts"]).len(), 2);
    assert_eq!(added["conflicts"][0]["tier"], "permanent");
    assert_eq!(added["conflicts"][1]["tier"], "lease");
    assert_eq!(added["conflicts"][1]["port"], lease["port"]);
    let listed = success(fixture.run(&["zone", "list", "--json"]));
    assert_eq!(listed["zones"][0], added["zone"]);
    assert_eq!(listed["conflicts"], added["conflicts"]);
    let text = human(fixture.run(&["zone", "list"]));
    assert!(
        text.contains("Conflicts (2)")
            && text.contains("8123 test (permanent) in zone \"reserved\"")
    );

    refused_with_subject(
        fixture.run(&[
            "claim",
            "8301",
            "--project",
            "demo",
            "--service",
            "web",
            "--json",
        ]),
        "InZone",
        "enabled zone \"reserved\"",
    );
    refused_with_subject(
        fixture.run(&[
            "app",
            "reserve",
            "demo",
            "--components",
            "web",
            "--port",
            "web=8301",
            "--json",
        ]),
        "InZone",
        "enabled zone \"reserved\"",
    );
    refused_with_subject(
        fixture.run(&["zone", "add", "reserved", "--ports", "8123", "--json"]),
        "ZoneExists",
        "reserved",
    );
    let disabled = success(fixture.run(&["zone", "disable", "reserved", "--json"]));
    assert_eq!(disabled["zone"]["enabled"], false);
    assert_eq!(disabled["conflicts"], json!([]));
    let enabled = human(fixture.run(&["zone", "enable", "reserved"]));
    assert!(enabled.contains("Conflicts (2)") && enabled.contains("8123"));

    let updated = success(fixture.run(&[
        "zone",
        "edit",
        "reserved",
        "--ports",
        "8123,8300-8301",
        "--no-reason",
        "--json",
    ]));
    assert!(updated["zone"].get("reason").is_none());
    assert_eq!(updated["zone"]["ports"], json!(["8123", "8300-8301"]));
    assert_eq!(array(&updated["conflicts"]).len(), 1);
    failure(
        fixture.run(&["zone", "edit", "reserved", "--ports", "9-3", "--json"]),
        2,
        "InvalidRequest",
    );
    assert_eq!(
        success(fixture.run(&["zone", "remove", "reserved", "--json"]))["conflicts"],
        json!([])
    );
    for action in ["enable", "disable", "edit", "remove"] {
        refused_with_subject(
            fixture.run(&["zone", action, "reserved", "--json"]),
            "ZoneNotFound",
            "reserved",
        );
    }
    assert_eq!(
        success(fixture.run(&["zone", "list", "--json"]))["zones"],
        json!([])
    );
    assert_eq!(
        success(fixture.run(&["check", "8123", "--json"]))["verdict"],
        "claimed"
    );
    human(fixture.claim(8301));

    let added_disabled = success(fixture.run(&[
        "zone",
        "add",
        "keeper",
        "--ports",
        "8301",
        "--disabled",
        "--json",
    ]));
    assert_eq!(added_disabled["zone"]["enabled"], false);
    assert_eq!(added_disabled["conflicts"], json!([]));
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn zone_list_reports_overlapping_conflicts() {
    let fixture = Fixture::with_tcp_rows("");
    human(fixture.claim(8123));
    for (label, ports) in [("development", "8120-8130"), ("restricted", "8123")] {
        human(fixture.run(&["zone", "add", label, "--ports", ports]));
    }

    let listed = success(fixture.run(&["zone", "list", "--json"]));
    assert_eq!(
        listed["conflicts"],
        json!([
            {"label": "development", "port": 8123, "tier": "permanent", "project": "test"},
            {"label": "restricted", "port": 8123, "tier": "permanent", "project": "test"}
        ])
    );
    assert_eq!(listed["conflict_count"], 1);

    let text = human(fixture.run(&["zone", "list"]));
    for (label, ports) in [("development", "8120-8130"), ("restricted", "8123")] {
        assert!(text.contains(&format!(
            "{label} (enabled)  {ports}\n  8123 test (permanent) in zone {label:?}\n"
        )));
    }
    assert!(text.contains("Conflicts (1)"));
}

#[test]
fn existing_dot_segment_zone_labels_are_editable_and_removable() {
    let fixture = Fixture::new();
    fs::create_dir_all(fixture.registry_home()).unwrap();
    let registry = fixture.registry_home().join("registry.toml");
    fs::write(
        registry,
        "schema = 2\n[[zone]]\nlabel = '.'\nports = ['8123']\nenabled = true\n\
         [[zone]]\nlabel = '..'\nports = ['8124']\nenabled = true\n",
    )
    .unwrap();

    let listed = success(fixture.run(&["zone", "list", "--json"]));
    assert_eq!(listed["zones"][0]["label"], ".");
    assert_eq!(listed["zones"][1]["label"], "..");
    for label in [".", ".."] {
        let edited = success(fixture.run(&["zone", "edit", label, "--reason", "legacy", "--json"]));
        assert_eq!(edited["zone"]["reason"], "legacy");
        let removed = success(fixture.run(&["zone", "remove", label, "--json"]));
        assert_eq!(removed["zone"]["label"], label);
        failure(
            fixture.run(&["zone", "add", label, "--ports", "8123", "--json"]),
            2,
            "InvalidRequest",
        );
    }
    assert_eq!(
        success(fixture.run(&["zone", "list", "--json"]))["zones"],
        json!([])
    );
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn app_commands_manage_components_and_environment_output() {
    let fixture = Fixture::with_tcp_rows("");
    let reserved = success(fixture.run(&[
        "app",
        "reserve",
        "demo",
        "--components",
        "front-end,db:service",
        "--port",
        "front-end=8100",
        "--bind",
        "0.0.0.0",
        "--json",
    ]));
    assert_eq!(reserved["app"], "demo");
    assert_eq!(reserved["contiguous"], true);
    assert_eq!(reserved["entries"][0]["port"], 8100);
    assert_eq!(reserved["entries"][0]["bind"], "0.0.0.0");
    assert_eq!(reserved["entries"][1]["role"], "service");
    assert_eq!(reserved["entries"][1]["component"], "db");
    let db_port = reserved["entries"][1]["port"].as_u64().unwrap();
    let added = human(fixture.run(&[
        "app",
        "add",
        "demo",
        "--components",
        "backend",
        "--port",
        "backend=8101",
    ]));
    assert!(added.contains("8101") && !added.contains("Automatically allocated"));

    refused_with_subject(
        fixture.run(&["app", "reserve", "demo", "--components", "api", "--json"]),
        "AppAlreadyExists",
        "demo",
    );
    refused_with_subject(
        fixture.run(&["app", "show", "missing", "--json"]),
        "AppNotFound",
        "missing",
    );
    refused_with_subject(
        fixture.run(&["app", "add", "missing", "--components", "api", "--json"]),
        "AppNotFound",
        "missing",
    );
    refused_with_subject(
        fixture.run(&["env", "missing", "--json"]),
        "AppNotFound",
        "missing",
    );
    for action in ["remove", "edit"] {
        refused_with_subject(
            fixture.run(&["app", action, "demo", "missing", "--json"]),
            "ComponentNotFound",
            "missing",
        );
    }
    refused_with_subject(
        fixture.run(&["app", "release", "demo", "--confirm", "other", "--json"]),
        "ConfirmationMismatch",
        "demo",
    );

    success(fixture.run(&[
        "claim",
        "8102",
        "--project",
        "demo",
        "--service",
        "legacy",
        "--json",
    ]));
    let tag = reserved["entries"][0]["tag"].as_str().unwrap();
    let edited = success(fixture.run(&[
        "app",
        "edit",
        "demo",
        "front-end",
        "--tag",
        tag,
        "--web",
        "/home",
        "--json",
    ]));
    assert_eq!(edited["port"], 8100);
    assert_eq!(edited["link"], "http://127.0.0.1:8100/home");
    refused_with_subject(
        fixture.run(&[
            "app",
            "edit",
            "demo",
            "front-end",
            "--tag",
            tag,
            "--service",
            "stale",
            "--json",
        ]),
        "Stale",
        "port 8100",
    );
    let listed = success(fixture.run(&["app", "list", "--json"]));
    let shown = success(fixture.run(&["app", "show", "demo", "--json"]));
    assert_eq!(listed["apps"][0]["entries"], shown["entries"]);
    assert_eq!(array(&shown["entries"]).len(), 4);

    let output = fixture.run(&["env", "demo"]);
    assert_status(&output, 0);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("PORT_FRONT_END=8100\nPORT_BACKEND=8101\nPORT_DB={db_port}\n")
    );
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("8102 has no component label")
    );
    let output = fixture.run(&["env", "demo", "--json"]);
    assert_status(&output, 0);
    assert_eq!(
        json_reply(&output.stdout)["variables"],
        json!([
            ["PORT_FRONT_END", 8100],
            ["PORT_BACKEND", 8101],
            ["PORT_DB", db_port]
        ])
    );
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("8102 has no component label")
    );

    human(fixture.run(&["app", "edit", "demo", "db", "--used-by", "consumer"]));
    refused_with_subject(
        fixture.run(&["app", "remove", "demo", "db", "--json"]),
        "SharedService",
        &db_port.to_string(),
    );
    refused_with_subject(
        fixture.run(&["app", "release", "demo", "--confirm", "demo", "--json"]),
        "AppHasDependents",
        "demo",
    );
    let removed =
        success(fixture.run(&["app", "remove", "demo", "db", "--force-shared", "--json"]));
    assert_eq!(removed["entries"][0]["port"], db_port);
    let released = success(fixture.run(&["app", "release", "demo", "--confirm", "demo", "--json"]));
    assert_eq!(array(&released["entries"]).len(), 3);
    assert_eq!(
        success(fixture.run(&["app", "list", "--json"]))["apps"],
        json!([])
    );
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn app_reserve_reports_disjoint_ports_and_refuses_partial_allocations() {
    let fixture = Fixture::with_tcp_rows("");
    fixture.config("app_range = [10000, 10002]");
    human(fixture.claim(10001));
    let registry = fixture.registry_home().join("registry.toml");
    let before = fs::read(&registry).unwrap();
    refused_with_subject(
        fixture.run(&[
            "app",
            "reserve",
            "demo",
            "--components",
            "api,db",
            "--port",
            "api=10000",
            "--port",
            "db=10001",
            "--json",
        ]),
        "PortTaken",
        "10001",
    );
    refused_with_subject(
        fixture.run(&[
            "app",
            "reserve",
            "demo",
            "--components",
            "api,db,cache",
            "--json",
        ]),
        "AllocationExhausted",
        "10000–10002",
    );
    failure(
        fixture.run(&[
            "app",
            "reserve",
            "demo",
            "--components",
            "api",
            "--port",
            "db=10000",
            "--json",
        ]),
        2,
        "InvalidRequest",
    );
    assert_eq!(fs::read(&registry).unwrap(), before);
    let result =
        success(fixture.run(&["app", "reserve", "demo", "--components", "api,db", "--json"]));
    assert_eq!(result["contiguous"], false);
    assert_eq!(result["entries"][0]["port"], 10000);
    assert_eq!(result["entries"][1]["port"], 10002);
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn allocations_use_socket_tables_when_process_enumeration_is_blocked() {
    use std::{
        io::ErrorKind,
        os::unix::fs::{MetadataExt, PermissionsExt},
    };

    let fixture = Fixture::with_tcp_rows(
        "0: 00000000:2710 0:0 0A 0:0 00:0 0 8 0 16\n\
         1: 00000000:2711 0:0 0A\n\
         2: 00000000:4E20 0:0 0A 0:0 00:0 0 8 0 17\n",
    );
    fixture.config("app_range = [10000, 10005]\nlease_range = [20000, 20003]");
    success(fixture.run(&[
        "app",
        "reserve",
        "existing",
        "--components",
        "web",
        "--port",
        "web=9000",
        "--json",
    ]));

    // Traversal still reaches the tables, but the directory cannot be listed.
    let root = fixture.proc_root();
    let original = fs::metadata(&root).unwrap().permissions();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o111)).unwrap();
    let enumeration = fs::read_dir(&root);
    let listening = LinuxProbe::with_proc_root(&root).is_listening(10000);
    let outputs = [
        fixture.run(&["app", "reserve", "demo", "--components", "api,db", "--json"]),
        fixture.run(&["app", "add", "existing", "--components", "db", "--json"]),
        fixture.lease(&["--group", "api,db", "--json"]),
    ];
    fs::set_permissions(&root, original).unwrap();

    if fs::metadata("/proc/self").unwrap().uid() != 0 {
        assert_eq!(enumeration.unwrap_err().kind(), ErrorKind::PermissionDenied);
    }
    assert!(listening.unwrap());
    assert!(
        outputs.iter().all(|output| output.status.success()),
        "{outputs:#?}"
    );
    let [reserved, added, leased] = outputs.map(success);
    assert_eq!(reserved["entries"][0]["port"], 10002);
    assert_eq!(reserved["entries"][1]["port"], 10003);
    assert_eq!(added["entries"][0]["port"], 10004);
    assert_eq!(leased["leases"][0]["port"], 20001);
    assert_eq!(leased["leases"][1]["port"], 20002);
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn lease_groups_print_shell_assignments_and_renew_and_release_under_the_original_holder() {
    let fixture = Fixture::with_tcp_rows("");
    fixture.config("lease_default = '1h'\nlease_max = '2h'");
    let text = fixture.lease(&["--group", "front-end,db"]);
    assert_status(&text, 0);
    assert_eq!(
        String::from_utf8(text.stdout).unwrap(),
        "PORT_FRONT_END=20000\nPORT_DB=20001\n"
    );
    let stderr = String::from_utf8(text.stderr).unwrap();
    let id = stderr
        .trim_end()
        .strip_prefix("Leased group ")
        .unwrap()
        .strip_suffix('.')
        .unwrap();

    let other = success(fixture.lease(&["--group", "api,cache", "--json"]));
    assert_ne!(other["group"], id);
    assert_eq!(other["leases"][0]["component"], "api");
    assert_eq!(other["leases"][1]["component"], "cache");
    let before = OffsetDateTime::now_utc();
    let renewed = success(fixture.run(&["renew", "--group", id, "--for", "9d", "--json"]));
    assert_eq!(renewed["group"], id);
    assert_eq!(array(&renewed["leases"]).len(), 2);
    assert_eq!(
        renewed["leases"][0]["expires_at"],
        renewed["leases"][1]["expires_at"]
    );
    let expiry = OffsetDateTime::parse(
        renewed["leases"][0]["expires_at"].as_str().unwrap(),
        &Rfc3339,
    )
    .unwrap();
    let maximum = time::SignedDuration::hours(2);
    assert!(expiry >= before + maximum && expiry <= OffsetDateTime::now_utc() + maximum);
    for command in ["renew", "release"] {
        refused_with_subject(
            fixture
                .command()
                .env("TROLL_HOLDER", "different-holder")
                .args([command, "--group", id, "--json"])
                .output()
                .unwrap(),
            "NotHolder",
            "different-holder",
        );
    }
    let released = success(fixture.run(&["release", "--group", id, "--json"]));
    let mut expected = renewed["leases"].clone();
    for lease in expected.as_array_mut().unwrap() {
        assert!(
            lease
                .as_object_mut()
                .unwrap()
                .remove("tag")
                .unwrap()
                .is_string()
        );
    }
    assert_eq!(released["leases"], expected);
    for command in ["renew", "release"] {
        refused_with_subject(
            fixture.run(&[command, "--group", id, "--json"]),
            "GroupNotFound",
            id,
        );
    }
    let still_leased = success(fixture.run(&["list", "--json"]));
    assert_eq!(array(&still_leased["leases"]).len(), 2);
    assert_eq!(still_leased["leases"][0]["group"], other["group"]);
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn group_renew_if_tag_checks_reviewed_membership_and_rejects_port_targets_without_writing() {
    let fixture = Fixture::with_tcp_rows("");
    let group = success(fixture.lease(&["--group", "web,db", "--json"]));
    let id = group["group"].as_str().unwrap();
    let reviewed_tag = group["group_tag"].as_str().unwrap();
    let first_port = group["leases"][0]["port"].to_string();
    success(fixture.run(&["release", &first_port, "--json"]));
    let files = || {
        ["registry.toml", "registry.toml.bak"]
            .map(|name| fs::read(fixture.registry_home().join(name)).unwrap())
    };
    let before = files();
    failure(
        fixture.run(&[
            "renew",
            "--group",
            id,
            "--if-tag",
            reviewed_tag,
            "--for",
            "30m",
            "--json",
        ]),
        3,
        "Stale",
    );
    assert_eq!(files(), before);
    for args in [
        vec!["renew", &first_port, "--if-tag", reviewed_tag, "--json"],
        vec!["renew", "--if-tag", reviewed_tag, "--json"],
    ] {
        assert_status(&fixture.run(&args), 2);
        assert_eq!(files(), before);
    }

    let current = success(fixture.run(&["renew", "--group", id, "--for", "1h", "--json"]));
    assert_eq!(array(&current["leases"]).len(), 1);
    let renewed = success(fixture.run(&[
        "renew",
        "--group",
        id,
        "--if-tag",
        current["group_tag"].as_str().unwrap(),
        "--for",
        "30m",
        "--json",
    ]));
    assert_eq!(renewed["group"], group["group"]);
    assert_eq!(array(&renewed["leases"]).len(), 1);
    assert_ne!(renewed["group_tag"], current["group_tag"]);
    success(fixture.run(&["release", "--group", id, "--json"]));
    let before = files();
    failure(
        fixture.run(&[
            "renew",
            "--group",
            id,
            "--if-tag",
            renewed["group_tag"].as_str().unwrap(),
            "--json",
        ]),
        3,
        "Stale",
    );
    assert_eq!(files(), before);
}

#[test]
fn edit_clear_container_removes_the_saved_name() {
    let fixture = Fixture::new();
    let claim = success(fixture.run(&[
        "claim",
        "8123",
        "--project",
        "demo",
        "--service",
        "web",
        "--container",
        "demo-web",
        "--json",
    ]));
    assert_eq!(claim["container"], "demo-web");
    failure(
        fixture.run(&[
            "edit",
            "8123",
            "--clear-container",
            "--container",
            "conflict",
            "--json",
        ]),
        2,
        "Usage",
    );
    let edited = success(fixture.run(&["edit", "8123", "--clear-container", "--json"]));
    assert!(edited.get("container").is_none());
    assert_ne!(edited["tag"], claim["tag"]);
    let registry = fs::read_to_string(fixture.registry_home().join("registry.toml")).unwrap();
    assert!(!registry.contains("container"));
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn confirmed_cli_releases_use_the_supplied_tag() {
    let fixture = Fixture::with_tcp_rows("");
    let app = success(fixture.run(&[
        "app",
        "reserve",
        "demo",
        "--components",
        "web,db:service",
        "--port",
        "db=8123",
        "--json",
    ]));
    let claim = &app["entries"][1];
    let app_before = success(fixture.run(&["app", "show", "demo", "--json"]));
    let before = success(fixture.run(&["zone", "add", "reserved", "--ports", "8200", "--json"]));
    let changed = success(fixture.run(&["edit", "8123", "--used-by", "new-consumer", "--json"]));
    let zone =
        success(fixture.run(&["zone", "edit", "reserved", "--ports", "8200-8299", "--json"]));
    let files = || {
        ["registry.toml", "registry.toml.bak"]
            .map(|name| fs::read(fixture.registry_home().join(name)).unwrap())
    };
    let unchanged = files();
    for args in [
        vec![
            "release",
            "8123",
            "--force-shared",
            "--if-tag",
            claim["tag"].as_str().unwrap(),
            "--json",
        ],
        vec![
            "app",
            "remove",
            "demo",
            "db",
            "--if-tag",
            claim["tag"].as_str().unwrap(),
            "--json",
        ],
        vec![
            "app",
            "release",
            "demo",
            "--confirm",
            "demo",
            "--if-tag",
            app_before["tag"].as_str().unwrap(),
            "--json",
        ],
        vec![
            "zone",
            "remove",
            "reserved",
            "--if-tag",
            before["zone"]["tag"].as_str().unwrap(),
            "--json",
        ],
    ] {
        failure(fixture.run(&args), 3, "Stale");
        assert_eq!(files(), unchanged);
    }
    let released = success(fixture.run(&[
        "release",
        "8123",
        "--force-shared",
        "--if-tag",
        changed["tag"].as_str().unwrap(),
        "--json",
    ]));
    assert_eq!(released["tier"], "permanent");
    let app = success(fixture.run(&["app", "show", "demo", "--json"]));
    let released = success(fixture.run(&[
        "app",
        "release",
        "demo",
        "--confirm",
        "demo",
        "--if-tag",
        app["tag"].as_str().unwrap(),
        "--json",
    ]));
    assert_eq!(released["entries"], app["entries"]);
    let removed = success(fixture.run(&[
        "zone",
        "remove",
        "reserved",
        "--if-tag",
        zone["zone"]["tag"].as_str().unwrap(),
        "--json",
    ]));
    assert_eq!(removed["zone"], zone["zone"]);
}

#[test]
fn history_records_releases_and_restores_claims_and_apps_while_enforcing_conflicts() {
    let fixture = Fixture::new();
    let _ = success(fixture.run(&[
        "claim",
        "8140",
        "--project",
        "studio",
        "--service",
        "Studio frontend",
        "--web",
        "/",
        "--json",
    ]));
    let _ = success(fixture.run(&[
        "app",
        "reserve",
        "portal",
        "--components",
        "frontend,api",
        "--port",
        "frontend=8141",
        "--port",
        "api=8142",
        "--json",
    ]));

    let _ = success(fixture.run(&["release", "8140", "--json"]));
    let _ = success(fixture.run(&["app", "release", "portal", "--confirm", "portal", "--json"]));

    let listed = success(fixture.run(&["history", "list", "--json"]));
    assert_eq!(listed["retention_days"], 30);
    let entries = listed["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2);

    let app_entry = entries.iter().find(|e| e["project"] == "portal").unwrap();
    let app_id = app_entry["id"].as_str().unwrap();
    let shown = success(fixture.run(&["history", "show", app_id, "--json"]));
    assert_eq!(shown["entry"]["kind"], "app");
    assert_eq!(shown["entry"]["permanent"].as_array().unwrap().len(), 2);

    let restored = success(fixture.run(&["history", "restore", app_id, "--json"]));
    assert_eq!(restored["project"], "portal");
    assert_eq!(restored["entries"].as_array().unwrap().len(), 2);
    let app = success(fixture.run(&["app", "show", "portal", "--json"]));
    assert_eq!(app["entries"].as_array().unwrap().len(), 2);

    // Re-claiming 8140 causes restoring the earlier 8140 history entry to refuse cleanly.
    let claim_entry = entries.iter().find(|e| e["project"] == "studio").unwrap();
    let claim_id = claim_entry["id"].as_str().unwrap();
    let _ = success(fixture.run(&[
        "claim",
        "8140",
        "--project",
        "other",
        "--service",
        "Other",
        "--json",
    ]));
    failure(
        fixture.run(&["history", "restore", claim_id, "--json"]),
        3,
        "PortTaken",
    );
}

#[test]
fn cli_list_and_doctor_emit_ansi_when_forced_and_raw_text_when_piped_or_disabled() {
    let fixture = Fixture::new();
    let _ = success(fixture.run(&[
        "claim",
        "8145",
        "--project",
        "alpha",
        "--service",
        "Alpha UI",
        "--web",
        "/",
        "--json",
    ]));
    let piped = fixture.run(&["list"]);
    assert!(piped.status.success());
    assert!(!String::from_utf8(piped.stdout).unwrap().contains('\x1b'));

    let no_color = fixture.run(&["--no-ansi-colors", "list"]);
    assert!(no_color.status.success());
    assert!(!String::from_utf8(no_color.stdout).unwrap().contains('\x1b'));

    let colored = fixture.run(&["--color", "always", "list"]);
    assert!(colored.status.success());
    let colored_text = String::from_utf8(colored.stdout).unwrap();
    assert!(colored_text.contains('\x1b'));
    assert!(colored_text.contains("8145"));

    let doctor_colored = fixture.run(&["--color", "always", "doctor"]);
    let doctor_text = String::from_utf8(doctor_colored.stdout).unwrap();
    assert!(doctor_text.contains('\x1b'));
    assert!(doctor_text.contains("✓ ok"));
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn explain_reports_verdict_zone_and_recent_history() {
    let fixture = Fixture::with_tcp_rows("");

    let free = success(fixture.run(&["explain", "8210", "--json"]));
    assert_eq!(free["port"], 8210);
    assert_eq!(free["verdict"], "free");
    assert!(free["next_step"].as_str().unwrap().contains("free"));

    let _ = success(fixture.run(&[
        "claim",
        "8210",
        "--project",
        "portal",
        "--service",
        "Portal Web",
        "--web",
        "/",
        "--json",
    ]));
    let claimed = success(fixture.run(&["explain", "8210", "--json"]));
    assert_eq!(claimed["verdict"], "claimed");
    assert_eq!(claimed["permanent"][0]["project"], "portal");
    assert_eq!(claimed["service_info"]["is_web"], true);

    let _ = success(fixture.run(&["release", "8210", "--json"]));
    let after_release = success(fixture.run(&["explain", "8210", "--json"]));
    assert_eq!(after_release["verdict"], "free");
    assert_eq!(after_release["recent_history"].as_array().unwrap().len(), 1);
    assert!(
        after_release["next_step"]
            .as_str()
            .unwrap()
            .contains("troll history restore")
    );

    let _ = success(fixture.run(&[
        "zone",
        "add",
        "reserved",
        "--ports",
        "8210-8220",
        "--reason",
        "Hold for gateway",
        "--json",
    ]));
    let zoned = success(fixture.run(&["explain", "8210", "--json"]));
    assert_eq!(zoned["zone"]["label"], "reserved");
    assert!(
        zoned["next_step"]
            .as_str()
            .unwrap()
            .contains("enabled red zone")
    );

    let human_out = human(fixture.run(&["explain", "8210"]));
    assert!(human_out.contains("Port 8210 is free."));
    assert!(human_out.contains("Red zone"));
    assert!(human_out.contains("Next:"));
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn lease_supports_named_pools_and_refuses_unknown_pool() {
    let fixture = Fixture::with_tcp_rows("");
    fixture.config("lease_range = [20000, 20999]\n[pools]\npreview = [20500, 20505]\n");

    let leased = success(fixture.lease(&["--pool", "preview", "--json"]));
    assert_eq!(leased["port"], 20500);

    let group = success(fixture.lease(&["--pool", "preview", "--group", "web,api", "--json"]));
    assert_eq!(group["leases"][0]["port"], 20501);
    assert_eq!(group["leases"][1]["port"], 20502);

    failure(
        fixture.lease(&["--pool", "nonexistent", "--json"]),
        3,
        "PoolNotFound",
    );
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn with_heartbeat_renews_lease_within_lease_max_and_releases_on_exit() {
    let fixture = Fixture::with_tcp_rows("");
    fixture.config("lease_default = '2s'\nlease_max = '4s'\n");

    let registry_path = fixture.registry_home().join("registry.toml");
    let capture_path = fixture.registry_home().join("midrun.toml");
    let script = format!(
        "sleep 1.4; cp '{}' '{}'",
        registry_path.display(),
        capture_path.display()
    );
    let output = fixture.run(&[
        "with",
        "--for",
        "2s",
        "--heartbeat",
        "--json",
        "--",
        "/bin/sh",
        "-c",
        &script,
    ]);
    assert_status(&output, 0);

    let stderr = String::from_utf8(output.stderr).unwrap();
    let events: Vec<Value> = stderr
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let started = events.iter().find(|e| e["event"] == "started").unwrap();
    let finished = events.iter().find(|e| e["event"] == "finished").unwrap();
    assert_eq!(finished["release"]["result"], "released");

    let initial_leased_at =
        OffsetDateTime::parse(started["lease"]["leased_at"].as_str().unwrap(), &Rfc3339).unwrap();
    let initial_expires_at =
        OffsetDateTime::parse(started["lease"]["expires_at"].as_str().unwrap(), &Rfc3339).unwrap();

    let midrun = fs::read_to_string(&capture_path).unwrap();
    let mid_expires_str = midrun
        .lines()
        .find_map(|line| line.strip_prefix("expires_at = "))
        .unwrap()
        .trim()
        .trim_matches('"');
    let mid_expires_at = OffsetDateTime::parse(mid_expires_str, &Rfc3339).unwrap();
    assert!(
        mid_expires_at > initial_expires_at,
        "expected heartbeat renewal to extend expires_at past {initial_expires_at}, got {mid_expires_at}"
    );
    assert!(
        mid_expires_at <= initial_leased_at + time::SignedDuration::seconds(4),
        "heartbeat renewal must not exceed lease_max from original leased_at"
    );
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn reviewed_release_distinguishes_retasked_leases_and_changed_stacks() {
    let fixture = Fixture::with_tcp_rows("");
    let group = success(fixture.lease(&["--group", "web,db", "--json"]));
    let id = group["group"].as_str().unwrap();
    let first = &group["leases"][0];
    let port = first["port"].to_string();
    let start = first["leased_at"].as_str().unwrap();
    let current = success(fixture.run(&["renew", "--group", id, "--for", "30m", "--json"]));
    let files = || {
        ["registry.toml", "registry.toml.bak"]
            .map(|name| fs::read(fixture.registry_home().join(name)).unwrap())
    };
    let before = files();
    failure(
        fixture.run(&[
            "release",
            &port,
            "--leased-at",
            start,
            "--if-tag",
            first["tag"].as_str().unwrap(),
            "--json",
        ]),
        3,
        "Stale",
    );
    assert_eq!(files(), before);
    let row = array(&current["leases"])
        .iter()
        .find(|row| row["port"] == first["port"])
        .unwrap();
    let released = success(fixture.run(&[
        "release",
        &port,
        "--leased-at",
        start,
        "--if-tag",
        row["tag"].as_str().unwrap(),
        "--json",
    ]));
    assert_eq!(released["tier"], "lease");
    let before = files();
    failure(
        fixture.run(&[
            "release",
            "--group",
            id,
            "--if-tag",
            current["group_tag"].as_str().unwrap(),
            "--json",
        ]),
        3,
        "Stale",
    );
    assert_eq!(files(), before);
    let remaining = success(fixture.run(&["list", "--json"]));
    let released = success(fixture.run(&[
        "release",
        "--group",
        id,
        "--if-tag",
        remaining["leases"][0]["group_tag"].as_str().unwrap(),
        "--json",
    ]));
    assert_eq!(array(&released["leases"]).len(), 1);
}
