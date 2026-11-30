use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::{Value, json};
use troll_core::{Store, SystemClock, claim};

mod support;

const LEGACY_FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../troll-core/tests/fixtures/legacy"
);

struct Fixture {
    root: support::TempDir,
    legacy: PathBuf,
    registry: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = support::TempDir::new();
        let legacy = root.path().join("legacy");
        let registry = root.path().join("xdg/troll");
        fs::create_dir(&legacy).unwrap();
        Self {
            root,
            legacy,
            registry,
        }
    }

    fn catalogue(&self) {
        for file in [
            "README.md",
            "broken.toml",
            "documented.toml",
            "duplicate.toml",
            "example-gateway-c2-queue-3797839.toml",
            "example-preview-20261013.toml",
            "flat-host.toml",
            "flat.toml",
            "named.toml",
            "ports.md",
        ] {
            self.copy(file);
        }
    }

    fn copy(&self, file: &str) {
        fs::copy(
            Path::new(LEGACY_FIXTURES).join(file),
            self.legacy.join(file),
        )
        .unwrap();
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_troll"));
        command
            .args(["import-legacy"])
            .arg(&self.legacy)
            .env("XDG_CONFIG_HOME", self.root.path().join("xdg"))
            .env("XDG_STATE_HOME", self.root.path().join("state"))
            .env("HOME", self.root.path().join("home"))
            .env("TROLL_HOLDER", "test-holder")
            .env_remove("TROLL_TEST_PROC_ROOT");
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command()
            .args(args)
            .output()
            .expect("run import-legacy")
    }

    fn seed_registry(&self) {
        let store = Store::new(&self.registry);
        fs::create_dir_all(&self.registry).unwrap();
        for (port, project, service) in [
            (8134, "named", "Daemon"),
            (8136, "elsewhere", "Existing admin UI"),
        ] {
            claim(
                &store,
                &SystemClock,
                troll_core::ClaimRequest {
                    port,
                    bind: Some("::1".parse().unwrap()),
                    project: project.into(),
                    service: service.into(),
                    claimed_by: "test-holder".into(),
                    role: troll_core::Role::App,
                    container: None,
                    used_by: None,
                },
            )
            .unwrap();
        }
    }
}

fn assert_status(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn json_reply(bytes: &[u8]) -> Value {
    let result: Value = serde_json::from_slice(bytes).expect("single JSON reply");
    assert_eq!(result["schema"], 1);
    result
}

fn bytes_in(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (entry.file_name().into(), fs::read(entry.path()).unwrap())
        })
        .collect()
}

fn ports(rows: &Value) -> Vec<u64> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|row| row["port"].as_u64().unwrap())
        .collect()
}

#[test]
fn default_and_explicit_dry_run_report_without_writes() {
    let fixture = Fixture::new();
    fixture.catalogue();
    fixture.seed_registry();
    let legacy = bytes_in(&fixture.legacy);
    let registry = bytes_in(&fixture.registry);

    let default = fixture.run(&[]);
    let explicit = fixture.run(&["--dry-run"]);
    assert_status(&default, 0);
    assert_status(&explicit, 0);
    assert!(default.stderr.is_empty());
    assert!(explicit.stderr.is_empty());
    assert_eq!(default.stdout, explicit.stdout);
    let human = String::from_utf8(default.stdout).unwrap();
    assert!(human.contains("Permanent candidates (9)"));
    assert!(human.contains("\"ports.md\" line 3"));
    assert!(human.contains("Docker container. Loopback-only."));
    assert!(human.contains("Conflicts (2)"));
    assert!(human.contains("Already registered (1)"));
    assert!(human.contains("Skipped (1)"));

    let out = fixture.run(&["--json"]);
    assert_status(&out, 0);
    assert!(out.stderr.is_empty());
    let report = json_reply(&out.stdout);
    assert_eq!(
        report["summary"],
        json!({
            "permanent_candidates": 9, "dead_claims": 3, "unparseable": 3, "conflicts": 2,
            "already_registered": 1, "skipped": 1,
        }),
    );
    assert_eq!(
        ports(&report["permanent_candidates"]),
        [6390, 6391, 6392, 8123, 8124, 8125, 8133, 8137, 32767]
    );
    assert_eq!(
        report["permanent_candidates"][0]["source"],
        json!({"file":"ports.md", "line":3})
    );
    assert_eq!(report["permanent_candidates"][0]["claimed"], "2026-06-13");
    assert_eq!(report["permanent_candidates"][1]["role"], "service");
    assert_eq!(
        report["dead_claims"][2]["reason"],
        "port is at or above 32768"
    );
    assert_eq!(report["unparseable"][0]["source"]["file"], "broken.toml");
    assert_eq!(ports(&report["conflicts"]), [8135, 8136]);
    assert_eq!(
        report["conflicts"][0]["candidates"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        report["conflicts"][1]["registry"][0]["project"],
        "elsewhere"
    );
    assert_eq!(ports(&report["already_registered"]), [8134]);
    assert_eq!(report["skipped"][0]["source"]["file"], "README.md");
    assert_eq!(bytes_in(&fixture.legacy), legacy);
    assert_eq!(bytes_in(&fixture.registry), registry);
}

#[test]
fn dry_run_in_a_missing_home_creates_nothing() {
    let fixture = Fixture::new();
    fixture.copy("flat.toml");
    let before = bytes_in(&fixture.legacy);

    for args in [&[][..], &["--dry-run", "--json"]] {
        assert_status(&fixture.run(args), 0);
        assert_eq!(fs::read_dir(fixture.root.path()).unwrap().count(), 1);
        assert_eq!(bytes_in(&fixture.legacy), before);
    }
}

#[test]
fn unreadable_and_shapeless_files_are_reported() {
    let fixture = Fixture::new();
    fs::write(fixture.legacy.join("binary.toml"), [0xff]).unwrap();
    fs::write(fixture.legacy.join("unknown.txt"), "no legacy shape").unwrap();
    fs::write(fixture.legacy.join("wrong.json"), "[8123]").unwrap();
    fs::write(fixture.legacy.join("broken.json"), "{").unwrap();

    let before = bytes_in(&fixture.legacy);
    let out = fixture.run(&["--apply", "--json"]);
    assert_status(&out, 0);
    let report = json_reply(&out.stdout);
    let failures = report["unparseable"].as_array().unwrap();
    assert_eq!(failures.len(), 4);
    assert_eq!(failures[0]["source"]["file"], "binary.toml");
    assert!(failures[0]["reason"].as_str().unwrap().contains("UTF-8"));
    assert_eq!(failures[1]["source"]["file"], "broken.json");
    assert!(
        failures[1]["reason"]
            .as_str()
            .unwrap()
            .contains("invalid JSON claim")
    );
    assert_eq!(failures[2]["reason"], "unsupported legacy file extension");
    assert_eq!(failures[3]["reason"], "expected a JSON claim object");
    assert_eq!(json_reply(&out.stderr)["written"], json!([]));
    assert!(!fixture.registry.exists());
    assert_eq!(bytes_in(&fixture.legacy), before);
}

#[test]
fn apply_writes_only_candidates_and_repeat_apply_is_a_noop() {
    let fixture = Fixture::new();
    fixture.catalogue();
    fixture.seed_registry();
    let legacy = bytes_in(&fixture.legacy);
    let old_registry = fs::read(fixture.registry.join("registry.toml")).unwrap();
    let preview = fixture.run(&["--json", "--dry-run"]);
    assert_status(&preview, 0);

    let before_today = time::OffsetDateTime::now_utc().date().to_string();
    let applied = fixture.run(&["--json", "--apply"]);
    let after_today = time::OffsetDateTime::now_utc().date().to_string();
    assert_status(&applied, 0);
    assert_eq!(applied.stdout, preview.stdout);
    let written = json_reply(&applied.stderr);
    let expected = ports(&json_reply(&preview.stdout)["permanent_candidates"]);
    assert_eq!(ports(&written["written"]), expected);
    assert_eq!(written["written"][0]["claimed"], "2026-06-13");
    assert!(
        [before_today, after_today]
            .iter()
            .any(|day| written["written"][2]["claimed"] == *day)
    );
    assert_eq!(written["written"][4]["bind"], "::1");
    assert_eq!(written["written"][4]["role"], "service");
    assert_eq!(written["written"][4]["claimed_by"], "test-holder");
    assert_eq!(
        fs::read(fixture.registry.join("registry.toml.bak")).unwrap(),
        old_registry
    );
    let actual = Store::new(&fixture.registry).load().unwrap();
    let expected_ports = [vec![8134, 8136], expected].concat();
    assert_eq!(
        actual
            .permanent
            .iter()
            .map(|row| u64::from(row.port))
            .collect::<Vec<_>>(),
        expected_ports
    );
    assert_eq!(bytes_in(&fixture.legacy), legacy);

    let post_apply = bytes_in(&fixture.registry);
    let second = fixture.run(&["--apply", "--json"]);
    assert_status(&second, 0);
    let report = json_reply(&second.stdout);
    assert_eq!(report["summary"]["permanent_candidates"], 0);
    assert_eq!(report["summary"]["already_registered"], 10);
    assert_eq!(json_reply(&second.stderr)["written"], json!([]));
    assert_eq!(bytes_in(&fixture.registry), post_apply);
    assert_eq!(bytes_in(&fixture.legacy), legacy);
}

#[test]
fn human_apply_creates_the_first_registry_and_reports_the_write() {
    let fixture = Fixture::new();
    fixture.copy("flat.toml");
    let before = bytes_in(&fixture.legacy);
    let out = fixture.run(&["--apply"]);
    assert_status(&out, 0);
    assert!(out.stderr.is_empty());
    let report = String::from_utf8(out.stdout).unwrap();
    let preview = report.find("Permanent candidates (1)").unwrap();
    let confirmation = report.find("Imported 1 permanent claim(s).").unwrap();
    assert!(preview < confirmation);
    let registry = Store::new(&fixture.registry).load().unwrap();
    assert_eq!(registry.permanent.len(), 1);
    assert_eq!(registry.permanent[0].port, 8133);
    assert!(!fixture.registry.join("registry.toml.bak").exists());
    assert_eq!(bytes_in(&fixture.legacy), before);
}

#[test]
fn apply_and_dry_run_together_exit_two() {
    let fixture = Fixture::new();
    let out = fixture.run(&["--apply", "--dry-run", "--json"]);
    assert_status(&out, 2);
    assert_eq!(json_reply(&out.stdout)["error"]["kind"], "Usage");
    assert!(!fixture.registry.exists());
}

#[test]
fn rejected_apply_preserves_the_report_and_all_registry_bytes() {
    let fixture = Fixture::new();
    fixture.catalogue();
    fixture.seed_registry();
    let registry = bytes_in(&fixture.registry);
    let legacy = bytes_in(&fixture.legacy);
    let out = fixture
        .command()
        .args(["--apply", "--json"])
        .env("TROLL_HOLDER", "invalid\nholder")
        .output()
        .unwrap();
    assert_status(&out, 2);
    assert_eq!(
        json_reply(&out.stdout)["summary"]["permanent_candidates"],
        9
    );
    assert_eq!(json_reply(&out.stderr)["error"]["kind"], "InvalidRequest");
    assert_eq!(bytes_in(&fixture.registry), registry);
    assert_eq!(bytes_in(&fixture.legacy), legacy);
}

#[test]
fn apply_with_registry_inside_legacy_folder_refuses_without_creating_a_lock() {
    let fixture = Fixture::new();
    fixture.copy("flat.toml");
    fs::create_dir_all(&fixture.registry).unwrap();
    for destination in [&fixture.legacy, &fixture.legacy.join("missing/registry")] {
        fs::write(
            fixture.registry.join("config.toml"),
            format!("registry_home = '{}'\n", destination.display()),
        )
        .unwrap();
        let before = bytes_in(&fixture.legacy);
        for args in [&["--apply"][..], &["--dry-run"]] {
            let out = fixture.run(args);
            assert_status(&out, 2);
            assert!(
                String::from_utf8(out.stderr)
                    .unwrap()
                    .contains("registry home must be outside")
            );
            assert_eq!(bytes_in(&fixture.legacy), before);
        }
    }
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn harness_json_uses_the_recorded_start_ticks() {
    let fixture = Fixture::new();
    fixture.copy("legacy-harness.json");
    let root = fixture.root.path().join("proc");
    let pid = root.join("123");
    fs::create_dir_all(&pid).unwrap();
    let run = |ticks| {
        // Fields 4 through 21 are irrelevant to the fixture's start-time probe.
        fs::write(
            pid.join("stat"),
            format!("123 (example harness) S {}{ticks}\n", "0 ".repeat(18)),
        )
        .unwrap();
        let out = fixture
            .command()
            .arg("--json")
            .env("TROLL_TEST_PROC_ROOT", &root)
            .output()
            .unwrap();
        assert_status(&out, 0);
        json_reply(&out.stdout)
    };

    let live = run(501);
    let candidate = &live["permanent_candidates"][0];
    assert_eq!(
        candidate["source"],
        json!({"file":"legacy-harness.json", "entry":1})
    );
    assert_eq!(candidate["port"], 8140);
    assert_eq!(candidate["bind"], "127.0.0.2");
    assert_eq!(candidate["claimed"], "2026-06-13");
    assert_eq!(candidate["process"], json!({"pid":123, "start_ticks":501}));
    assert!(candidate.get("process_check_error").is_none());

    let reused = run(502);
    assert_eq!(reused["permanent_candidates"], json!([]));
    assert_eq!(reused["dead_claims"][0]["port"], 8140);
    assert!(
        reused["dead_claims"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("PID 123 was reused")
    );
}
