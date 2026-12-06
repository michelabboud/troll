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
const FENCE_REVIEW_REASON: &str =
    "Markdown file contains a code fence; claims are not imported automatically, review the file";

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

    fn copy(&self, path: &str) {
        let path = Path::new(path);
        fs::copy(
            Path::new(LEGACY_FIXTURES).join(path),
            self.legacy.join(path.file_name().unwrap()),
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
        #[cfg(windows)]
        let store = store.without_dir_sync();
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
                    protocol: troll_core::Protocol::Tcp,
                    bind: Some("::1".parse().unwrap()),
                    project: project.into(),
                    service: service.into(),
                    claimed_by: "test-holder".into(),
                    role: troll_core::Role::App,
                    container: None,
                    used_by: None,
                    web: None,
                    component: None,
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
            "permanent_candidates": 9, "dead_claims": 3,
            "live_lease_range_claims": 0, "unknown_lease_range_claims": 0,
            "unparseable": 3, "conflicts": 2,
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

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn reports_listeners_and_unknowns_in_the_configured_lease_range() {
    let fixture = Fixture::new();
    fs::create_dir_all(&fixture.registry).unwrap();
    fs::write(
        fixture.registry.join("config.toml"),
        "lease_range = [21001, 21002]\n",
    )
    .unwrap();
    for (file, port) in [
        ("listening.toml", 21001),
        ("silent.toml", 21002),
        ("outside.toml", 21003),
    ] {
        fs::write(
            fixture.legacy.join(file),
            format!("port = {port}\nproject = 'preview'\nservice = 'Preview'\n"),
        )
        .unwrap();
    }

    let root = fixture.root.path().join("proc");
    let range = root.join("sys/net/ipv4/ip_local_port_range");
    fs::create_dir_all(range.parent().unwrap()).unwrap();
    fs::write(range, "32768\t60999\n").unwrap();
    fs::create_dir(root.join("net")).unwrap();
    let table = root.join("net/tcp");
    let sockets = concat!(
        "  sl  local_address rem_address st tx_queue rx_queue tr tm->when retrnsmt uid timeout inode\n",
        "   0: 00000000:5209 00000000:0000 0A 0:0 0:0 0 1000 0 1\n",
        "   1: 00000000:520B 00000000:0000 0A 0:0 0:0 0 1000 0 2\n",
    );
    fs::write(&table, sockets).unwrap();
    let run = |args: &[&str]| {
        let out = fixture
            .command()
            .args(args)
            .env("TROLL_TEST_PROC_ROOT", &root)
            .output()
            .unwrap();
        assert_status(&out, 0);
        out
    };

    let out = run(&["--json"]);
    assert!(out.stderr.is_empty());
    let report = json_reply(&out.stdout);
    let live = json!([{
        "source": {"file": "listening.toml", "entry": 1},
        "port": 21001,
        "project": "preview",
    }]);
    assert_eq!(report["live_lease_range_claims"], live);
    assert_eq!(report["unknown_lease_range_claims"], json!([]));
    assert_eq!(report["summary"]["live_lease_range_claims"], 1);
    assert_eq!(report["summary"]["unknown_lease_range_claims"], 0);

    fs::write(&table, format!("{sockets}unreadable row\n")).unwrap();
    let out = run(&["--apply", "--json"]);
    let report = json_reply(&out.stdout);
    assert_eq!(report["live_lease_range_claims"], live);
    assert_eq!(
        report["unknown_lease_range_claims"],
        json!([{
            "source": {"file": "silent.toml", "entry": 1},
            "port": 21002,
            "project": "preview",
            "listener_check_error": "listener scan was incomplete (1 unreadable rows)",
        }]),
    );
    assert_eq!(report["summary"]["unknown_lease_range_claims"], 1);
    assert_eq!(
        ports(&json_reply(&out.stderr)["written"]),
        [21001, 21002, 21003]
    );

    let out = run(&[]);
    let human = String::from_utf8(out.stdout).unwrap();
    assert!(human.contains(
        "Live listeners in the lease range (1)\n  \"listening.toml\" entry 1 · port 21001 for \"preview\""
    ));
    assert!(human.contains(
        "Unknown listener state in the lease range (1)\n  \"silent.toml\" entry 1 · port 21002 for \"preview\" · \"listener scan was incomplete (1 unreadable rows)\""
    ));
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
fn invalid_project_disputes_a_port_under_apply() {
    let fixture = Fixture::new();
    fs::write(
        fixture.legacy.join("valid.toml"),
        "port = 8123\nproject = 'example-ui'\nservice = 'Example UI'",
    )
    .unwrap();
    fs::write(
        fixture.legacy.join("invalid.toml"),
        "port = 8123\nproject = 'Example-admin'\nservice = 'Admin UI'",
    )
    .unwrap();

    let out = fixture.run(&["--apply", "--json"]);
    assert_status(&out, 0);
    let report = json_reply(&out.stdout);
    assert!(ports(&report["permanent_candidates"]).is_empty());
    assert_eq!(ports(&report["conflicts"]), [8123]);
    let conflict = &report["conflicts"][0];
    assert_eq!(conflict["candidates"][0]["project"], "example-ui");
    let invalid = &report["unparseable"][0];
    assert_eq!(invalid["source"]["file"], "invalid.toml");
    assert!(invalid["reason"].as_str().unwrap().contains("project"));
    assert_eq!(conflict["invalid_claimants"], json!([invalid]));
    assert_eq!(json_reply(&out.stderr)["written"], json!([]));
    assert!(!fixture.registry.exists());

    let human = fixture.run(&[]);
    assert_status(&human, 0);
    let human = String::from_utf8(human.stdout).unwrap();
    let (_, conflicts) = human.split_once("Conflicts (1)").unwrap();
    assert!(conflicts.contains("invalid.toml") && conflicts.contains("project"));
}

#[test]
fn malformed_structured_rows_dispute_only_ports_they_might_hold() {
    let fixture = Fixture::new();
    fs::write(
        fixture.legacy.join("valid.toml"),
        r#"
        [[port]]
        port = 8123
        service = "Build UI"
        [[port]]
        port = 8124
        service = "Admin UI"
        [[port]]
        port = 8125
        service = "Preview UI"
        "#,
    )
    .unwrap();
    fs::write(
        fixture.legacy.join("broken.toml"),
        "port = 8123\nproject = 17\nservice = 'Old UI'",
    )
    .unwrap();
    fs::write(
        fixture.legacy.join("broken.json"),
        r#"{"port":8124,"service":false}"#,
    )
    .unwrap();
    fs::write(
        fixture.legacy.join("released.json"),
        r#"{"port":8125,"service":false,"status":false,"state":"released","pid":"unknown"}"#,
    )
    .unwrap();

    let out = fixture.run(&["--apply", "--json"]);
    assert_status(&out, 0);
    let report = json_reply(&out.stdout);
    assert_eq!(ports(&report["permanent_candidates"]), [8125]);
    assert_eq!(ports(&report["conflicts"]), [8123, 8124]);
    for (index, file) in ["broken.toml", "broken.json"].into_iter().enumerate() {
        let diagnostic = &report["conflicts"][index]["invalid_claimants"][0];
        assert_eq!(diagnostic["source"]["file"], file);
        assert!(
            report["unparseable"]
                .as_array()
                .unwrap()
                .contains(diagnostic)
        );
    }
    assert_eq!(ports(&json_reply(&out.stderr)["written"]), [8125]);
}

#[test]
fn apply_reports_every_claim_bullet_in_fenced_review_fixtures() {
    for (file, lines) in [
        ("mixed-example.md", [1, 4]),
        ("deep-fence-marker.md", [3, 6]),
        ("unclosed-list-fence.md", [4, 5]),
        ("list-fence-shallower-example.md", [4, 6]),
        ("list-marker-fence.md", [2, 4]),
        ("indented-example.md", [4, 7]),
        ("two-space-fence.md", [2, 4]),
        ("two-space-fence-unindented-closer.md", [2, 4]),
        ("heading-after-list.md", [4, 6]),
        ("one-space-list-fence.md", [3, 4]),
        ("list-fence-before-top-level-fence.md", [5, 7]),
    ] {
        let fixture = Fixture::new();
        fixture.copy(&format!("markdown-review/{file}"));

        let out = fixture.run(&["--apply", "--json"]);
        assert_status(&out, 0);
        let report = json_reply(&out.stdout);
        assert_eq!(
            report["permanent_candidates"],
            json!([]),
            "{file}: {report}"
        );
        assert_eq!(
            report["unparseable"],
            json!(lines.map(|line| {
                json!({"source": {"file": file, "line": line}, "reason": FENCE_REVIEW_REASON})
            })),
            "{file}: {report}"
        );
        assert_eq!(json_reply(&out.stderr)["written"], json!([]), "{file}");
        assert!(!fixture.registry.exists(), "{file}");
    }
}

#[test]
fn fenced_markdown_disputes_a_valid_claim_from_another_file_under_apply() {
    let fixture = Fixture::new();
    fixture.copy("markdown-review/one-space-list-fence.md");
    fs::write(
        fixture.legacy.join("valid.toml"),
        "port = 8123\nservice = 'Example UI'",
    )
    .unwrap();

    let out = fixture.run(&["--apply", "--json"]);
    assert_status(&out, 0);
    let report = json_reply(&out.stdout);
    assert_eq!(report["permanent_candidates"], json!([]));
    assert_eq!(ports(&report["conflicts"]), [8123]);
    let conflict = &report["conflicts"][0];
    assert_eq!(ports(&conflict["candidates"]), [8123]);
    assert_eq!(conflict["candidates"][0]["source"]["file"], "valid.toml");
    assert_eq!(
        conflict["invalid_claimants"],
        json!([{
            "source": {"file": "one-space-list-fence.md", "line": 3},
            "reason": FENCE_REVIEW_REASON
        }])
    );
    assert_eq!(conflict["invalid_claimants"][0], report["unparseable"][0]);
    assert_eq!(json_reply(&out.stderr)["written"], json!([]));
    assert!(!fixture.registry.exists());
}

#[test]
fn fenced_markdown_with_a_release_prefixed_description_disputes_under_apply() {
    let fixture = Fixture::new();
    fs::write(
        fixture.legacy.join("ports.md"),
        r#"- **8123** — ReleasedBuilds dashboard (`build-ui`) owns this port.

```sh
printf '%s\n' sample
```
"#,
    )
    .unwrap();
    fs::write(
        fixture.legacy.join("other.toml"),
        "port = 8123\nservice = 'Admin UI'\n",
    )
    .unwrap();

    let out = fixture.run(&["--apply", "--json"]);
    assert_status(&out, 0);
    let report = json_reply(&out.stdout);
    assert_eq!(ports(&report["conflicts"]), [8123]);
    let conflict = &report["conflicts"][0];
    assert_eq!(ports(&conflict["candidates"]), [8123]);
    assert_eq!(conflict["candidates"][0]["source"]["file"], "other.toml");
    let invalid = json!({
        "source": {"file": "ports.md", "line": 1},
        "reason": FENCE_REVIEW_REASON,
    });
    assert_eq!(conflict["invalid_claimants"], json!([invalid]));
    assert_eq!(report["unparseable"], json!([invalid]));
    assert_eq!(report["permanent_candidates"], json!([]));
    assert_eq!(json_reply(&out.stderr)["written"], json!([]));
    assert!(!fixture.registry.exists());
}

#[test]
fn apply_imports_a_complete_toml_table_named_like_a_flat_field() {
    let fixture = Fixture::new();
    fs::write(
        fixture.legacy.join("mixed.toml"),
        concat!(
            "port = 8123\n",
            "project = \"example-ui\"\n",
            "note = \"Example UI\"\n\n",
            "[service]\n",
            "port = 8124\n",
            "purpose = \"Shared cache\"\n",
        ),
    )
    .unwrap();

    let out = fixture.run(&["--apply", "--json"]);
    assert_status(&out, 0);
    let report = json_reply(&out.stdout);
    let candidates = &report["permanent_candidates"];
    assert_eq!(ports(candidates), [8123, 8124], "{report}");
    assert_eq!(candidates[0]["service"], "Example UI");
    assert_eq!(
        candidates[0]["source"],
        json!({"file": "mixed.toml", "entry": 1})
    );
    assert_eq!(candidates[1]["service"], "Shared cache");
    assert_eq!(
        candidates[1]["source"],
        json!({"file": "mixed.toml", "section": "service", "entry": 1})
    );
    assert_eq!(report["unparseable"], json!([]));
    assert_eq!(report["skipped"], json!([]));
    assert_eq!(ports(&json_reply(&out.stderr)["written"]), [8123, 8124]);
    let registry = Store::new(&fixture.registry).load().unwrap();
    let written: Vec<_> = registry.permanent.iter().map(|claim| claim.port).collect();
    assert_eq!(written, [8123, 8124]);
}

#[test]
fn markdown_without_a_closing_bold_marker_disputes_the_port_under_apply() {
    assert_malformed_claim_disputes_port(
        "admin.md",
        "- **8123 — `admin-ui` Admin UI.",
        "missing closing bold marker",
    );
}

#[test]
fn markdown_without_a_closing_bold_marker_and_a_release_description_disputes_under_apply() {
    assert_malformed_claim_disputes_port(
        "ports.md",
        "- **8123 — Released artifacts mirror",
        "missing closing bold marker",
    );
}

#[test]
fn json_with_a_duplicate_pid_disputes_its_unique_port_under_apply() {
    assert_malformed_claim_disputes_port(
        "admin.json",
        r#"{"port":8123,"pid":"unknown","pid":"unknown","service":"Admin UI"}"#,
        "duplicate field `pid`",
    );
}

#[test]
fn malformed_json_with_a_release_prefixed_status_disputes_under_apply() {
    assert_malformed_claim_disputes_port(
        "admin.json",
        r#"{"port":8123,"status":"releasedBuilds","pid":"unknown","pid":"unknown","service":"Admin UI"}"#,
        "duplicate field `pid`",
    );
}

#[test]
fn released_or_ambiguous_malformed_json_does_not_dispute_a_port_under_apply() {
    let fixture = Fixture::new();
    for (file, contents) in [
        (
            "released.json",
            r#"{"port":8123,"status":"ReLeAsEd","status":"active","pid":"unknown"}"#,
        ),
        (
            "ambiguous.json",
            r#"{"pid":"unknown","pid":"unknown","port":8124,"port":8123}"#,
        ),
        ("missing.json", r#"{"pid":"unknown","pid":"unknown"}"#),
    ] {
        fs::write(fixture.legacy.join(file), contents).unwrap();
    }
    fs::write(
        fixture.legacy.join("valid.toml"),
        "port = 8123\nservice = 'Example UI'",
    )
    .unwrap();

    let out = fixture.run(&["--apply", "--json"]);
    assert_status(&out, 0);
    let report = json_reply(&out.stdout);
    assert_eq!(ports(&report["permanent_candidates"]), [8123]);
    assert_eq!(report["conflicts"], json!([]));
    assert_eq!(report["summary"]["unparseable"], 3);
    assert_eq!(ports(&json_reply(&out.stderr)["written"]), [8123]);
}

#[test]
fn table_valued_bind_invalidates_the_flat_toml_claim_under_apply() {
    assert_malformed_claim_disputes_port(
        "admin.toml",
        "port = 8123\nservice = 'Admin UI'\nbind = { host = '0.0.0.0', port = 8123 }",
        "invalid type",
    );
}

fn assert_malformed_claim_disputes_port(file: &str, contents: &str, reason: &str) {
    let fixture = Fixture::new();
    fs::write(fixture.legacy.join(file), contents).unwrap();
    fs::write(
        fixture.legacy.join("valid.toml"),
        "port = 8123\nservice = 'Example UI'",
    )
    .unwrap();

    let out = fixture.run(&["--apply", "--json"]);
    assert_status(&out, 0);
    let report = json_reply(&out.stdout);
    assert!(ports(&report["permanent_candidates"]).is_empty());
    assert_eq!(ports(&report["conflicts"]), [8123]);
    assert_eq!(
        report["conflicts"][0]["candidates"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(report["skipped"], json!([]));
    let [invalid] = report["unparseable"].as_array().unwrap().as_slice() else {
        panic!("expected one invalid claim, got {report}");
    };
    assert_eq!(invalid["source"]["file"], file);
    assert!(
        invalid["reason"].as_str().unwrap().contains(reason),
        "{invalid}"
    );
    assert_eq!(
        report["conflicts"][0]["invalid_claimants"],
        json!([invalid])
    );
    assert_eq!(json_reply(&out.stderr)["written"], json!([]));
    assert!(!fixture.registry.exists());
}

#[test]
fn reports_conflicts_between_invalid_claimants_without_candidates() {
    let fixture = Fixture::new();
    for (file, port) in [
        ("admin.toml", 8123),
        ("preview.toml", 8123),
        ("worker.toml", 8124),
    ] {
        fs::write(
            fixture.legacy.join(file),
            format!("port = {port}\nproject = 'Invalid Project'\nservice = 'Example UI'"),
        )
        .unwrap();
    }

    let out = fixture.run(&["--apply", "--json"]);
    assert_status(&out, 0);
    let report = json_reply(&out.stdout);
    assert!(ports(&report["permanent_candidates"]).is_empty());
    assert_eq!(ports(&report["conflicts"]), [8123]);
    assert_eq!(report["summary"]["conflicts"], 1);
    let conflict = &report["conflicts"][0];
    assert_eq!(conflict["candidates"], json!([]));
    let [admin, preview, worker] = report["unparseable"].as_array().unwrap().as_slice() else {
        panic!("expected three invalid claims, got {report}");
    };
    assert_eq!(admin["source"]["file"], "admin.toml");
    assert_eq!(preview["source"]["file"], "preview.toml");
    assert_eq!(worker["source"]["file"], "worker.toml");
    assert_eq!(conflict["invalid_claimants"], json!([admin, preview]));
    assert_eq!(json_reply(&out.stderr)["written"], json!([]));
    assert!(!fixture.registry.exists());
}

#[test]
fn oversized_file_is_reported_and_other_files_are_read() {
    const CAP: usize = 1024 * 1024;
    let fixture = Fixture::new();
    let large_file = |name: &str, port, size| {
        let mut bytes = format!("port = {port}\nservice = 'Example UI'\n# ").into_bytes();
        bytes.resize(size, b'x');
        fs::write(fixture.legacy.join(name), bytes).unwrap();
    };
    large_file("oversized.toml", 8123, CAP + 1);
    large_file("at-limit.toml", 8124, CAP);
    fixture.copy("flat.toml");

    let out = fixture.run(&["--apply", "--json"]);
    assert_status(&out, 0);
    let report = json_reply(&out.stdout);
    assert_eq!(ports(&report["permanent_candidates"]), [8124, 8133]);
    let [diagnostic] = report["unparseable"].as_array().unwrap().as_slice() else {
        panic!("expected one file diagnostic, got {report}");
    };
    assert_eq!(diagnostic["source"]["file"], "oversized.toml");
    assert!(
        diagnostic["reason"]
            .as_str()
            .unwrap()
            .starts_with("file larger than")
    );
    assert_eq!(ports(&json_reply(&out.stderr)["written"]), [8124, 8133]);
}

#[test]
fn out_of_range_claim_years_are_row_diagnostics_under_apply() {
    let fixture = Fixture::new();
    fs::write(
        fixture.legacy.join("dates.toml"),
        r#"
        [[port]]
        port = 8123
        service = "Old UI"
        claimed = "-000001-01-01T00:00:00"
        [[port]]
        port = 8124
        service = "Future UI"
        claimed = "10000-01-01T00:00:00"
        [[port]]
        port = 8125
        service = "Current UI"
        claimed = "2026-06-13"
        "#,
    )
    .unwrap();

    let out = fixture.run(&["--apply", "--json"]);
    assert_status(&out, 0);
    let report = json_reply(&out.stdout);
    assert_eq!(ports(&report["permanent_candidates"]), [8125]);
    let [negative, five_digit] = report["unparseable"].as_array().unwrap().as_slice() else {
        panic!("expected two row diagnostics, got {report}");
    };
    assert_eq!(negative["source"]["entry"], 1);
    assert!(negative["reason"].as_str().unwrap().contains("-000001"));
    assert_eq!(five_digit["source"]["entry"], 2);
    assert!(five_digit["reason"].as_str().unwrap().contains("10000"));
    assert_eq!(ports(&json_reply(&out.stderr)["written"]), [8125]);
}

#[test]
fn apply_persists_service_containers_and_reports_app_containers() {
    let fixture = Fixture::new();
    fs::write(
        fixture.legacy.join("containers.toml"),
        r#"
        [[port]]
        port = 8123
        service = "Shared cache"
        role = "service"
        container = "example-cache"
        [[port]]
        port = 8124
        service = "Example UI"
        role = "app"
        container = "example-web"
        [[port]]
        port = 8125
        service = "Shared broker"
        role = "service"
        container = "invalid/name"
        "#,
    )
    .unwrap();

    let out = fixture.run(&["--apply", "--json"]);
    assert_status(&out, 0);
    let report = json_reply(&out.stdout);
    let rows = &report["permanent_candidates"];
    assert_eq!(ports(rows), [8123, 8124]);
    assert_eq!(rows[0]["container"], "example-cache");
    assert_eq!(rows[1]["container"], "example-web");
    assert_eq!(report["unparseable"][0]["source"]["entry"], 3);
    assert!(
        report["unparseable"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("container")
    );
    let registry = Store::new(&fixture.registry).load().unwrap();
    let [service, app] = registry.permanent.as_slice() else {
        panic!("expected two applied rows, got {registry:?}");
    };
    assert_eq!(service.container.as_deref(), Some("example-cache"));
    assert!(app.container.is_none());
}

#[test]
fn apply_maps_project_paths_with_trailing_dots_and_rejects_missing_basenames() {
    let fixture = Fixture::new();
    fs::write(
        fixture.legacy.join("paths.toml"),
        r#"
        [[port]]
        port = 8123
        service = "Example UI"
        project = "/srv/work/example-app/."
        [[port]]
        port = 8124
        service = "Example tool"
        project = "/srv/work/example-tool//"
        [[port]]
        port = 8125
        service = "Missing project"
        project = "/"
        [[port]]
        port = 8126
        service = "Example editor"
        project = "/srv/work/example-editor/././/"
        [[port]]
        port = 8127
        service = "Parent path"
        project = "/srv/work/example-app/../."
        "#,
    )
    .unwrap();

    let out = fixture.run(&["--apply", "--json"]);
    assert_status(&out, 0);
    let report = json_reply(&out.stdout);
    let rows = &report["permanent_candidates"];
    assert_eq!(ports(rows), [8123, 8124, 8126]);
    assert_eq!(rows[0]["project"], "example-app");
    assert!(
        rows[0]["source_text"]
            .as_str()
            .unwrap()
            .contains("/srv/work/example-app/.")
    );
    assert_eq!(rows[1]["project"], "example-tool");
    assert_eq!(rows[2]["project"], "example-editor");
    assert!(
        rows[2]["source_text"]
            .as_str()
            .unwrap()
            .contains("/srv/work/example-editor/././/")
    );
    let [missing, parent] = report["unparseable"].as_array().unwrap().as_slice() else {
        panic!("expected diagnostics for a missing basename and a parent path, got {report}");
    };
    assert_eq!(missing["source"]["entry"], 3);
    assert_eq!(parent["source"]["entry"], 5);
    for row in [missing, parent] {
        assert!(row["reason"].as_str().unwrap().contains("project"));
    }
    let applied = json_reply(&out.stderr);
    assert_eq!(applied["written"][0]["project"], "example-app");
    assert_eq!(applied["written"][1]["project"], "example-tool");
    assert_eq!(applied["written"][2]["project"], "example-editor");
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
