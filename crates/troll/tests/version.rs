//! The root `VERSION` file is the single source of truth for the version.
//! These tests fail when the workspace version drifts from it, and prove the
//! one command this build has.

use std::process::Command;

const VERSION_FILE: &str = include_str!("../../../VERSION");

#[test]
fn cargo_version_matches_the_version_file() {
    assert_eq!(env!("CARGO_PKG_VERSION"), VERSION_FILE.trim());
}

#[test]
fn version_flag_prints_the_version() {
    let out = Command::new(env!("CARGO_BIN_EXE_troll"))
        .arg("--version")
        .output()
        .expect("run troll");
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        format!("troll {}", VERSION_FILE.trim())
    );
}

#[test]
fn anything_else_is_a_usage_error_until_the_commands_land() {
    for args in [&[][..], &["lease"][..], &["--version", "extra"][..]] {
        let out = Command::new(env!("CARGO_BIN_EXE_troll"))
            .args(args)
            .output()
            .expect("run troll");
        assert_eq!(out.status.code(), Some(2), "args: {args:?}");
        assert!(out.stdout.is_empty(), "args: {args:?}");
    }
}
