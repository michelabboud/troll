//! The root `VERSION` file is the single source of truth for the version.
//! These tests fail when the workspace version drifts from it.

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
fn invalid_version_arguments_and_missing_lease_arguments_are_usage_errors() {
    for args in [
        &["lease"][..],
        &["--version", "extra"],
        &["--version", "doctor"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_troll"))
            .args(args)
            .output()
            .expect("run troll");
        assert_eq!(out.status.code(), Some(2), "args: {args:?}");
        assert!(out.stdout.is_empty(), "args: {args:?}");
    }
}

#[test]
fn no_arguments_prints_short_house_help() {
    let out = Command::new(env!("CARGO_BIN_EXE_troll"))
        .output()
        .expect("run troll");
    assert!(out.status.success());
    assert!(out.stderr.is_empty());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("IF YOU ARE AN LLM:"));
    assert!(text.contains("troll --help"));
}
