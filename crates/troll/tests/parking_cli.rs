#![cfg(target_os = "linux")]
mod support;

use serde_json::{Value, json};
use std::{
    fs,
    net::TcpListener,
    path::PathBuf,
    process::{Command, Output},
};
use time::{OffsetDateTime, SignedDuration};
use troll_core::{Lease, Permanent, Protocol, Role, Store};

struct Fixture(support::TempDir);
impl Fixture {
    fn new(port: u16) -> Self {
        let fixture = Self(support::TempDir::new());
        let config = fixture.0.path().join("config/troll");
        fs::create_dir_all(&config).unwrap();
        fs::write(
            config.join("config.toml"),
            "registry_home = '../../registry'\n",
        )
        .unwrap();
        fs::create_dir(fixture.0.path().join("registry")).unwrap();
        fixture
            .store()
            .update(|r| {
                let now = OffsetDateTime::now_utc();
                r.permanent.push(Permanent {
                    port,
                    protocol: Protocol::Tcp,
                    bind: "127.0.0.1".parse().unwrap(),
                    project: "orchard".into(),
                    service: "web".into(),
                    claimed: now.date(),
                    claimed_by: "fixture".into(),
                    role: Role::App,
                    container: None,
                    used_by: None,
                    web: None,
                    component: Some("web".into()),
                });
                r.lease.push(Lease {
                    port: 20000,
                    protocol: Protocol::Udp,
                    bind: "127.0.0.1".parse().unwrap(),
                    project: "orchard".into(),
                    purpose: "temporary".into(),
                    holder: "fixture".into(),
                    holder_pid: None,
                    leased_at: now,
                    expires_at: now + SignedDuration::hours(1),
                    component: Some("preview".into()),
                    group: None,
                });
                Ok::<_, ()>(())
            })
            .unwrap();
        fixture
    }
    fn store(&self) -> Store {
        Store::new(self.0.path().join("registry"))
    }
    fn bytes(&self) -> Vec<u8> {
        fs::read(self.0.path().join("registry/registry.toml")).unwrap()
    }
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_troll"))
            .args(args)
            // Host runtime CLIs can initialize container storage under the fixture HOME.
            .env("PATH", self.0.path().join("no-runtimes"))
            .env("HOME", self.0.path().join("home"))
            .env("XDG_CONFIG_HOME", self.0.path().join("config"))
            .env("XDG_STATE_HOME", self.0.path().join("state"))
            .env("USER", "parking-fixture")
            .env("TROLL_HOLDER", "parking-fixture")
            .env("NO_COLOR", "1")
            .env_remove("TROLL_TEST_PROC_ROOT")
            .output()
            .unwrap()
    }
    fn json(&self, args: &[&str], code: i32) -> Value {
        let mut arguments = args.to_vec();
        arguments.push("--json");
        let output = self.run(&arguments);
        assert_eq!(
            output.status.code(),
            Some(code),
            "stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let reply: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(reply["schema"], 1);
        reply
    }
    fn preview(&self, action: &str, scope: &str) -> Value {
        self.json(
            &[
                "parking", "preview", "orchard", "--action", action, "--scope", scope,
            ],
            0,
        )
    }
    fn receipt(&self, preview: &Value, name: &str) -> PathBuf {
        let path = self.0.path().join(name);
        fs::write(&path, preview.to_string()).unwrap();
        path
    }
    fn park(&self, scope: &str) {
        let p = self.preview("park", scope);
        self.json(
            &[
                "parking",
                "park",
                "orchard",
                "--scope",
                scope,
                "--expected-tag",
                p["expected_tag"].as_str().unwrap(),
            ],
            0,
        );
    }
}

#[test]
fn cli_preview_park_list_and_reactivate_share_core_state_and_leave_out_of_scope_leases() {
    let f = Fixture::new(10000);
    let before = f.bytes();
    let p = f.preview("park", "claims");
    assert_eq!(p["entries"].as_array().unwrap().len(), 1);
    assert_eq!(f.bytes(), before);
    f.park("claims");
    let list = f.json(&["parking", "list", "orchard"], 0);
    assert_eq!(list["saved"].as_array().unwrap().len(), 1);
    assert_eq!(list["saved"][0]["kind"], "claim");
    assert_eq!(f.store().load().unwrap().lease.len(), 1);
    let text = f.run(&["parking", "list"]);
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.contains("orchard / web"));
    assert!(!text.contains('\u{1b}'));
    let p = f.preview("reactivate", "claims");
    let path = f.receipt(&p, "reactivation.json");
    f.json(
        &[
            "parking",
            "reactivate",
            "orchard",
            "--scope",
            "claims",
            "--preview",
            path.to_str().unwrap(),
            "--confirm-replacements",
        ],
        0,
    );
    let r = f.store().load().unwrap();
    assert!(r.saved.is_empty());
    assert_eq!(r.permanent.len(), 1);
    assert_eq!(r.lease.len(), 1);
}
#[test]
fn cli_replacement_requires_confirmation_and_leaves_original_socket_running() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let original = listener.local_addr().unwrap().port();
    let f = Fixture::new(original);
    f.park("claims");
    let p = f.preview("reactivate", "claims");
    assert_eq!(p["changed"], true);
    let receipt = f.receipt(&p, "replacement.json");
    let before = f.bytes();
    f.json(
        &[
            "parking",
            "reactivate",
            "orchard",
            "--scope",
            "claims",
            "--preview",
            receipt.to_str().unwrap(),
        ],
        2,
    );
    assert_eq!(f.bytes(), before);
    f.json(
        &[
            "parking",
            "reactivate",
            "orchard",
            "--scope",
            "claims",
            "--preview",
            receipt.to_str().unwrap(),
            "--confirm-replacements",
        ],
        0,
    );
    assert_ne!(f.store().load().unwrap().permanent[0].port, original);
    assert_eq!(listener.local_addr().unwrap().port(), original);
}
#[test]
fn cli_stale_tags_and_release_confirmation_preserve_the_reviewed_scope() {
    let f = Fixture::new(10000);
    let p = f.preview("park", "all");
    f.store()
        .update(|r| {
            r.permanent[0].service = "changed".into();
            Ok::<_, ()>(())
        })
        .unwrap();
    let before = f.bytes();
    f.json(
        &[
            "parking",
            "park",
            "orchard",
            "--expected-tag",
            p["expected_tag"].as_str().unwrap(),
        ],
        3,
    );
    assert_eq!(f.bytes(), before);
    f.park("claims");
    let p = f.preview("release", "all");
    let before = f.bytes();
    f.json(
        &[
            "parking",
            "release",
            "orchard",
            "--expected-tag",
            p["expected_tag"].as_str().unwrap(),
            "--confirm",
            "wrong",
        ],
        3,
    );
    assert_eq!(f.bytes(), before);
    let reply = f.json(
        &[
            "parking",
            "release",
            "orchard",
            "--expected-tag",
            p["expected_tag"].as_str().unwrap(),
            "--confirm",
            "orchard",
        ],
        0,
    );
    assert_eq!(reply["released"].as_array().unwrap().len(), 2);
    let r = f.store().load().unwrap();
    assert!(r.saved.is_empty());
    assert!(r.permanent.is_empty());
    assert!(r.lease.is_empty());
}
#[test]
fn cli_saved_id_selection_and_invalid_receipts_never_expand_mutation_scope() {
    let f = Fixture::new(10000);
    f.park("all");
    let saved = f.json(&["parking", "list"], 0);
    let id = saved["saved"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "claim")
        .unwrap()["id"]
        .as_str()
        .unwrap();
    let p = f.json(&["parking", "preview", "orchard", "--id", id], 0);
    assert_eq!(p["entries"].as_array().unwrap().len(), 1);
    let before = f.bytes();
    for (name,content) in [
        ("bad.json","{".to_owned()),
        ("future.json",json!({"schema":2,"app":"orchard","expected_tag":"x","changed":false,"complete":true,"entries":[]}).to_string()),
        ("duplicate.json",r#"{"schema":1,"schema":1,"app":"orchard","expected_tag":"x","changed":false,"complete":true,"entries":[]}"#.to_owned()),
        ("large.json"," ".repeat(64*1024+1)),
    ]{let path=f.0.path().join(name);fs::write(&path,content).unwrap();f.json(&["parking","reactivate","orchard","--id",id,"--preview",path.to_str().unwrap(),"--confirm-replacements"],2);assert_eq!(f.bytes(),before);}
    let receipt = f.receipt(&p, "one.json");
    f.json(
        &[
            "parking",
            "reactivate",
            "orchard",
            "--id",
            id,
            "--preview",
            receipt.to_str().unwrap(),
            "--confirm-replacements",
        ],
        0,
    );
    assert_eq!(f.store().load().unwrap().saved.len(), 1);
}
#[test]
fn cli_requires_explicit_selection_receipts_and_exact_action_values() {
    let f = Fixture::new(10000);
    let before = f.bytes();
    for arguments in [
        vec!["parking", "park", "orchard"],
        vec!["parking", "release", "orchard"],
        vec!["parking", "reactivate", "orchard"],
        vec!["parking", "preview", "orchard", "--action", "unknown"],
        vec!["parking", "preview", "orchard", "--port", "0"],
    ] {
        let output = f.run(&arguments);
        assert_eq!(output.status.code(), Some(2));
        assert_eq!(f.bytes(), before);
    }
}
