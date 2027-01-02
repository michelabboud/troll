#![cfg(all(target_os = "linux", debug_assertions))]

mod support;

use std::{fs, os::unix::fs::symlink, process::Command};
use support::TempDir;

#[test]
fn isolated_namespace_diagnostic_reports_owners_without_creating_a_registry() {
    let fixture = TempDir::new();
    let root = fixture.path();
    let proc = root.join("proc");
    for directory in ["self/ns", "7/ns", "7/net", "7/fd"] {
        fs::create_dir_all(proc.join(directory)).unwrap();
    }
    fs::write(proc.join("self/ns/net"), "").unwrap();
    fs::write(proc.join("7/ns/net"), "").unwrap();
    fs::write(
        proc.join("7/stat"),
        "7 (worker) S 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 500 23\n",
    )
    .unwrap();
    fs::write(proc.join("7/comm"), "server\x1b[2J\n").unwrap();
    symlink("socket:[13]", proc.join("7/fd/2")).unwrap();
    fs::write(proc.join("7/net/tcp"), "sl local_address rem_address st tx_queue rx_queue tr tm->when retrnsmt uid timeout inode\n0: 00000000:1F91 00000000:0000 0A 00000000:00000000 00:00000000 00000000 1002 0 13 1 0\n").unwrap();

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_troll"));
    cmd.env("XDG_CONFIG_HOME", root.join("config"))
        .env("TROLL_TEST_PROC_ROOT", &proc)
        .env("TROLL_OUTPUT", "plain")
        .arg("namespaces");
    let plain = cmd.output().unwrap();
    assert!(plain.status.success(), "{plain:?}");
    let text = String::from_utf8(plain.stdout).unwrap();
    assert!(
        text.contains("8081") && text.contains("7 server") && !text.contains('\x1b'),
        "{text}"
    );
    let json = cmd.arg("--json").output().unwrap();
    assert!(json.status.success(), "{json:?}");
    let value: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(value["schema"], 1);
    assert_eq!(value["unreadable_processes"], 0);
    let listener = &value["namespaces"][0]["listeners"][0];
    assert_eq!(listener["port"], 8081);
    assert_eq!(listener["protocol"], "tcp");
    assert_eq!(listener["owners"][0]["pid"], 7);
    assert_eq!(listener["owners"][0]["name"], "server\x1b[2J");
    assert!(!root.join("config").exists());
}
