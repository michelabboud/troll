//! A pre-upgrade registry must remain usable even when lsof is unreliable.

use std::{fs, process::Command};

use serde_json::Value;
use troll_core::Store;

mod support;

// Permanent service from v0.4.1's schema 3 registry example. TCP is implicit.
const LEGACY_REGISTRY: &str = r#"
schema = 3

[[permanent]]
port = 6379
bind = "127.0.0.1"
project = "shared-cache"
service = "Redis"
role = "service"
container = "shared-redis"
used_by = ["notes-app", "blog"]
claimed = "2026-06-13"
claimed_by = "admin"
"#;

struct Fixture(support::TempDir);

impl Fixture {
    fn new() -> Self {
        let dir = support::TempDir::new();
        let home = dir.path().join("troll");
        fs::create_dir(&home).unwrap();
        fs::write(home.join("registry.toml"), LEGACY_REGISTRY).unwrap();
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::fs::PermissionsExt;
            let lsof = dir.path().join("lsof");
            // Keep the path enrichment query (-a) separate from socket scans.
            fs::write(
                &lsof,
                r#"#!/bin/sh
case "$2" in
  -iTCP)
    if [ ! -f "$HOME/fail-all" ]; then
      printf 'p1234567\ncpreview\nu501\nf7\ntIPv4\nn127.0.0.1:8123\n'
      echo 'WARNING: incomplete filesystem metadata' >&2
      exit 0
    fi ;;
  -a) exit 1 ;;
esac
echo 'listener scan unavailable' >&2
exit 1
"#,
            )
            .unwrap();
            fs::set_permissions(lsof, fs::Permissions::from_mode(0o700)).unwrap();
        }
        Self(dir)
    }

    fn run(&self, args: &[&str], code: i32) -> Value {
        let root = self.0.path();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_troll"));
        cmd.env("HOME", root)
            .env("XDG_CONFIG_HOME", root)
            .env("XDG_STATE_HOME", root.join("state"))
            .env("TROLL_HOLDER", "fixture");
        #[cfg(target_os = "macos")]
        cmd.env(
            "PATH",
            format!("{}:/usr/bin:/bin:/usr/sbin:/sbin", root.display()),
        );
        let out = cmd.args(args).arg("--json").output().unwrap();
        assert_eq!(out.status.code(), Some(code), "{args:?}: {out:?}");
        serde_json::from_slice(&out.stdout).unwrap()
    }

    fn claim_and_name(&self) {
        let claimed = self.run(
            &[
                "claim",
                "8123",
                "--project",
                "notes-app",
                "--service",
                "web",
            ],
            0,
        );
        let edited = self.run(
            &[
                "edit",
                "8123",
                "--tag",
                claimed["tag"].as_str().unwrap(),
                "--service",
                "Notes preview",
            ],
            0,
        );
        assert_eq!(edited["service"], "Notes preview");
        assert_ne!(claimed["tag"], edited["tag"]);
        let store = Store::new(self.0.path().join("troll")).without_dir_sync();
        let saved = store.load().unwrap().permanent;
        assert_eq!(saved.len(), 2);
        let legacy = saved.iter().find(|p| p.port == 6379).unwrap();
        assert_eq!(legacy.service, "Redis");
        assert_eq!(legacy.used_by.as_deref().unwrap(), ["notes-app", "blog"]);
        assert_eq!(
            saved.iter().find(|p| p.port == 8123).unwrap().service,
            "Notes preview"
        );
    }
}

#[test]
fn schema_three_registry_keeps_existing_names_and_accepts_guarded_edits() {
    Fixture::new().claim_and_name();
}

#[cfg(target_os = "macos")]
#[test]
fn tcp_warning_and_udp_failure_preserve_positive_evidence_and_manual_naming() {
    let fixture = Fixture::new();
    let list = fixture.run(&["list"], 0);
    assert_eq!(list["complete"], false);
    assert_eq!(list["services"][0]["status"], "unknown");
    assert_eq!(
        list["incomplete_protocols"],
        serde_json::json!(["tcp", "udp"])
    );
    let drift = fixture.run(&["list", "--drift"], 0);
    assert_eq!(drift["claimed_silent"], serde_json::json!([]));
    assert_eq!(drift["counts"]["claimed_silent"], 0);
    assert_eq!(list["unregistered"][0]["port"], 8123);
    assert_eq!(list["unregistered"][0]["owners"][0]["name"], "preview");
    assert_eq!(fixture.run(&["check", "8123"], 0)["verdict"], "in use");
    assert_eq!(fixture.run(&["check", "8124"], 1)["error"]["kind"], "Probe");
    fixture.claim_and_name();
    let updated = fixture.run(&["list"], 0);
    assert_eq!(updated["apps"][0]["service"], "Notes preview");
    assert_eq!(updated["apps"][0]["status"], "listening");
    assert_eq!(updated["unregistered"], serde_json::json!([]));
}

#[cfg(target_os = "macos")]
#[test]
fn unavailable_scans_still_allow_claiming_and_naming_without_asserting_silence() {
    let fixture = Fixture::new();
    fs::write(fixture.0.path().join("fail-all"), "").unwrap();
    fixture.claim_and_name();
    let list = fixture.run(&["list"], 0);
    assert_eq!(list["complete"], false);
    assert_eq!(list["services"][0]["status"], "unknown");
    assert_eq!(
        list["incomplete_protocols"],
        serde_json::json!(["tcp", "udp"])
    );
    let drift = fixture.run(&["list", "--drift"], 0);
    assert_eq!(drift["claimed_silent"], serde_json::json!([]));
    assert_eq!(drift["counts"]["claimed_silent"], 0);
    assert_eq!(list["apps"][0]["status"], "unknown");
    assert_eq!(fixture.run(&["check", "8124"], 1)["error"]["kind"], "Probe");
}
