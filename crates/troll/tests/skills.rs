mod support;

use serde_json::Value;
use std::{fs, path::Path, process::Command};
use support::TempDir;

fn run(home: &Path, args: &[&str], success: bool) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_troll"))
        .args(["skills", "--json"])
        .args(args)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("PATH", home.join("bin"))
        .env_remove("CLAUDE_CONFIG_DIR")
        .current_dir(home)
        .output()
        .unwrap();
    assert_eq!(output.status.success(), success, "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn status_and_auto_without_hosts_leave_the_home_empty() {
    let temp = TempDir::new();
    let home = temp.path().canonicalize().unwrap();
    let report = run(&home, &["status"], true);
    assert_eq!(report["hosts"][0]["status"], "missing");
    assert_eq!(report["hosts"][1]["detected"], false);
    let report = run(&home, &["install"], false);
    assert_eq!(report["hosts"][0]["status"], "not_detected");
    run(&home, &["upgrade", "--host", "codex"], false);
    assert_eq!(fs::read_dir(home).unwrap().count(), 0);
}

#[test]
fn auto_detects_only_executables_and_never_launches_them() {
    let temp = TempDir::new();
    let home = temp.path().canonicalize().unwrap();
    let bin = home.join("bin");
    fs::create_dir(&bin).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let codex = bin.join("codex");
        fs::write(&codex, "#!/bin/sh\n: > launched\n").unwrap();
        fs::set_permissions(&codex, fs::Permissions::from_mode(0o700)).unwrap();
        fs::write(bin.join("claude"), "not executable").unwrap();
    }
    #[cfg(windows)]
    fs::write(bin.join("codex.cmd"), "@echo launched>launched\r\n").unwrap();
    let report = run(&home, &["install"], true);
    assert_eq!(report["hosts"][0]["status"], "installed");
    assert_eq!(report["hosts"][1]["status"], "not_detected");
    assert!(!home.join(".claude").exists());
    assert!(!home.join("launched").exists());
    let skill = home.join(".agents/skills/troll/SKILL.md");
    let installed = fs::read_to_string(&skill).unwrap();
    assert!(installed.starts_with(include_str!(
        "../embedded/integrations/codex/skills/troll/SKILL.md"
    )));
    for action in ["install", "upgrade", "status"] {
        let report = run(&home, &[action], true);
        assert_eq!(report["hosts"][0]["status"], "current");
        assert_eq!(fs::read_to_string(&skill).unwrap(), installed);
    }
    let personal = format!("{installed}Personal guidance\n");
    fs::write(&skill, &personal).unwrap();
    for action in ["install", "upgrade"] {
        run(&home, &[action], false);
        assert_eq!(fs::read_to_string(&skill).unwrap(), personal);
    }
}

#[test]
fn explicit_targets_work_offline_and_report_conflicts_independently() {
    let temp = TempDir::new();
    let home = temp.path().canonicalize().unwrap();
    let dir = home.join(".agents/skills/troll");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("SKILL.md"), "mine").unwrap();
    let report = run(&home, &["install", "--host", "all"], false);
    assert_eq!(report["hosts"][0]["status"], "error");
    assert_eq!(report["hosts"][1]["status"], "installed");
    assert_eq!(fs::read_to_string(dir.join("SKILL.md")).unwrap(), "mine");
    assert!(home.join(".claude/skills/troll/SKILL.md").is_file());
    assert!(!home.join(".claude/settings.json").exists());
}

#[test]
fn explicit_claude_config_dir_must_be_absolute() {
    let temp = TempDir::new();
    let home = temp.path().canonicalize().unwrap();
    let custom = home.join("custom");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_troll"));
    cmd.args(["skills", "install", "--host", "claude"])
        .current_dir(&home)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("PATH", home.join("bin"))
        .env("CLAUDE_CONFIG_DIR", "relative");
    assert!(!cmd.output().unwrap().status.success());
    assert!(!home.join("relative").exists());
    let result = cmd.env("CLAUDE_CONFIG_DIR", &custom).output().unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(custom.join("skills/troll/SKILL.md").is_file());
    assert!(!home.join(".claude").exists());
}

#[cfg(unix)]
#[test]
fn rejects_links_at_every_skill_component_and_preserves_targets() {
    use std::os::unix::fs::symlink;
    for component in [
        ".agents",
        ".agents/skills",
        ".agents/skills/troll",
        ".agents/skills/troll/SKILL.md",
    ] {
        let temp = TempDir::new();
        let home = temp.path().canonicalize().unwrap();
        let link = home.join(component);
        let outside = home.join("elsewhere");
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        if component.ends_with(".md") {
            fs::write(&outside, "mine").unwrap();
        } else {
            fs::create_dir(&outside).unwrap();
        }
        symlink(&outside, &link).unwrap();
        for action in ["status", "install", "upgrade"] {
            run(&home, &[action, "--host", "codex"], false);
        }
        assert!(link.is_symlink());
        if outside.is_file() {
            assert_eq!(fs::read_to_string(outside).unwrap(), "mine");
        } else {
            assert_eq!(fs::read_dir(outside).unwrap().count(), 0);
        }
    }
}
