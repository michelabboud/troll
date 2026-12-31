mod support;

use serde_json::Value;
use std::{fs, path::Path, process::Command};
use support::TempDir;

fn skills(home: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_troll"));
    command
        .arg("skills")
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("PATH", home.join("bin"))
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("HERMES_HOME")
        .env_remove("KIRO_HOME")
        .env_remove("OPENCLAW_HOME")
        .env_remove("OPENCLAW_STATE_DIR")
        .current_dir(home);
    command
}

fn run(home: &Path, args: &[&str], success: bool) -> Value {
    let output = skills(home).arg("--json").args(args).output().unwrap();
    assert_eq!(output.status.success(), success, "{output:?}");
    assert!(!output.stdout.contains(&0x1b));
    serde_json::from_slice(&output.stdout).unwrap()
}

fn launcher(file: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::write(file, "#!/bin/sh\n: > launched\n").unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(0o700)).unwrap();
    }
    #[cfg(windows)]
    fs::write(file.with_extension("cmd"), "@echo launched>launched\r\n").unwrap();
}

#[test]
fn status_and_auto_without_hosts_leave_the_home_empty() {
    let temp = TempDir::new();
    let home = temp.path().canonicalize().unwrap();
    for action in ["status", "list", "install", "upgrade"] {
        let report = run(&home, &[action], matches!(action, "status" | "list"));
        assert!(report["hosts"].as_array().unwrap().is_empty());
    }
    let report = run(&home, &["status", "--all"], true);
    assert_eq!(report["hosts"][0]["status"], "missing");
    assert_eq!(report["hosts"][1]["detected"], false);
    let report = run(&home, &["install", "--all"], false);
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
    launcher(&bin.join("codex"));
    fs::write(bin.join("claude"), "not executable").unwrap();
    for action in ["status", "list"] {
        let report = run(&home, &[action], true);
        assert_eq!(report["hosts"].as_array().unwrap().len(), 1);
        assert_eq!(report["hosts"][0]["host"], "codex");
        assert_eq!(report["hosts"][0]["detected"], true);
    }
    let report = run(&home, &["install"], true);
    assert_eq!(report["hosts"][0]["status"], "installed");
    assert_eq!(report["hosts"].as_array().unwrap().len(), 1);
    assert!(!home.join(".claude").exists());
    assert!(!home.join("launched").exists());
    let skill = home.join(".agents/skills/troll/SKILL.md");
    let installed = fs::read_to_string(&skill).unwrap();
    assert!(installed.starts_with(include_str!(
        "../embedded/integrations/codex/skills/troll/SKILL.md"
    )));
    for action in ["install", "upgrade", "status"] {
        let report = run(&home, &[action], true);
        assert_eq!(report["hosts"].as_array().unwrap().len(), 1);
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
fn all_expands_the_report_without_expanding_the_write_targets() {
    let temp = TempDir::new();
    let home = temp.path().canonicalize().unwrap();
    let bin = home.join("bin");
    fs::create_dir(&bin).unwrap();
    launcher(&bin.join("claude"));

    for action in ["install", "upgrade"] {
        let report = run(&home, &[action, "--all"], true);
        let rows = report["hosts"].as_array().unwrap();
        assert!(
            rows.iter()
                .any(|r| r["host"] == "claude" && r["detected"] == true)
        );
        assert!(
            rows.iter()
                .any(|r| r["host"] == "codex" && r["detected"] == false)
        );
        assert!(
            rows.iter()
                .all(|r| r["host"] == "claude" || r["status"] == "not_detected")
        );
        assert!(home.join(".claude/skills/troll/SKILL.md").is_file());
        assert!(!home.join(".agents").exists());
        assert!(!home.join(".kiro").exists());
    }
    let report = run(&home, &["status", "--host", "codex"], true);
    assert_eq!(report["hosts"][0]["detected"], false);
    assert_eq!(report["hosts"][0]["status"], "missing");
    assert!(!home.join("launched").exists());
}

#[test]
fn hidden_invalid_destination_does_not_break_default_status() {
    let temp = TempDir::new();
    let home = temp.path().canonicalize().unwrap();
    let bin = home.join("bin");
    fs::create_dir(&bin).unwrap();
    launcher(&bin.join("codex"));
    for all in [false, true] {
        let mut cmd = skills(&home);
        cmd.env("CLAUDE_CONFIG_DIR", "relative")
            .args(["status", "--json"]);
        if all {
            cmd.arg("--all");
        }
        let result = cmd.output().unwrap();
        assert_eq!(result.status.success(), !all, "{result:?}");
        let report: Value = serde_json::from_slice(&result.stdout).unwrap();
        let rows = report["hosts"].as_array().unwrap();
        assert_eq!(
            rows.iter()
                .any(|r| r["host"] == "claude" && r["status"] == "error"),
            all
        );
    }
    assert!(!home.join("relative").exists());
}

#[test]
fn human_sections_group_by_detection_and_pipes_stay_plain() {
    let temp = TempDir::new();
    let home = temp.path().canonicalize().unwrap();
    let bin = home.join("bin");
    fs::create_dir(&bin).unwrap();
    // Claude is second in the catalog. The first section must follow detection.
    launcher(&bin.join("claude"));
    for action in ["list", "status", "install", "upgrade"] {
        let render = |args: &[&str]| {
            let output = skills(&home).arg(action).args(args).output().unwrap();
            assert!(output.status.success(), "{output:?}");
            String::from_utf8(output.stdout).unwrap()
        };
        let plain = render(&[]);
        assert!(plain.starts_with("claude"));
        assert_eq!(plain.lines().count(), 1);
        assert!(!plain.contains('\x1b'));
        assert!(!plain.contains("Installed"));
        let human = render(&["--all", "--color", "always"]);
        assert!(human.contains("\x1b["));
        let (installed, supported) = human
            .split_once("Supported")
            .unwrap_or_else(|| panic!("{human}"));
        assert!(
            installed.contains("Installed") && installed.contains("claude"),
            "{human}"
        );
        let has_codex = |section: &str| {
            section.lines().any(|line| {
                line.split_whitespace()
                    .next()
                    .is_some_and(|key| key.contains("codex"))
            })
        };
        assert!(!has_codex(installed) && has_codex(supported), "{human}");
        let report = run(&home, &[action, "--color", "always"], true);
        assert_eq!(report["hosts"].as_array().unwrap().len(), 1);
    }
    assert!(!home.join(".agents").exists());
    assert!(!home.join("launched").exists());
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

#[test]
fn catalog_selects_each_launcher_and_alias_without_executing_it() {
    let temp = TempDir::new();
    let home = temp.path().canonicalize().unwrap();
    let catalog = run(&home, &["list", "--all"], true);
    assert!(
        catalog["hosts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["host"] == "crewclaw" && row["detected"] == false)
    );
    assert_eq!(fs::read_dir(&home).unwrap().count(), 0);
    let bin = home.join("bin");
    fs::create_dir(&bin).unwrap();
    let mut names = std::collections::HashSet::new();
    for client in catalog["hosts"].as_array().unwrap() {
        let host = client["host"].as_str().unwrap();
        assert!(names.insert(host));
        for alias in client["aliases"].as_array().unwrap() {
            let alias = alias.as_str().unwrap();
            assert!(names.insert(alias));
            assert_eq!(
                run(&home, &["list", "--host", alias], true)["hosts"],
                serde_json::json!([client])
            );
        }
        for executable in client["launchers"].as_array().unwrap() {
            launcher(&bin.join(executable.as_str().unwrap()));
        }
    }
    let installed = run(&home, &["install"], true);
    for (host, root) in [
        ("codex", ".agents"),
        ("claude", ".claude"),
        ("agy", ".agents"),
        ("muse", ".agents"),
        ("grok", ".agents"),
        ("grok-build", ".agents"),
        ("pi", ".agents"),
        ("opencode", ".agents"),
        ("openhands", ".agents"),
        ("kiro", ".kiro"),
        ("hermes", ".hermes"),
        ("openclaw", ".openclaw"),
        ("picoclaw", ".picoclaw"),
        ("zeroclaw", ".zeroclaw/workspace"),
        ("cursor", ".cursor"),
    ] {
        let row = installed["hosts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["host"] == host)
            .unwrap();
        assert_eq!(row["status"], "installed");
        let path = home.join(root).join("skills/troll/SKILL.md");
        assert_eq!(Path::new(row["path"].as_str().unwrap()), path);
        assert!(path.is_file());
    }
    for row in run(&home, &["upgrade"], true)["hosts"].as_array().unwrap() {
        assert_eq!(row["status"], "current");
        assert_eq!(row["detected"], true);
    }
    assert!(!home.join("launched").exists());
}

fn parent_path(home: &Path) -> String {
    let sep = std::path::MAIN_SEPARATOR;
    format!("{}{sep}untrusted{sep}..{sep}skills", home.display())
}

#[test]
fn explicit_exports_require_one_absolute_destination_and_preserve_edits() {
    for host in ["crewclaw", "nanoclaw", "ironclaw", "custom"] {
        let temp = TempDir::new();
        let home = temp.path().canonicalize().unwrap();
        run(&home, &["install", "--host", host], false);
        run(
            &home,
            &["install", "--host", host, "--skills-dir", "relative"],
            false,
        );
        // Preserve the literal parent component even for Windows verbatim paths.
        let bad = parent_path(&home);
        run(
            &home,
            &["install", "--host", host, "--skills-dir", &bad],
            false,
        );
        assert_eq!(fs::read_dir(&home).unwrap().count(), 0);
        let dir = home.join("agent skills");
        let apply = |action, ok| {
            run(
                &home,
                &[
                    action,
                    "--host",
                    host,
                    "--skills-dir",
                    dir.to_str().unwrap(),
                ],
                ok,
            )
        };
        assert_eq!(apply("status", true)["hosts"][0]["status"], "missing");
        assert!(!dir.exists());
        apply("install", true);
        let skill = dir.join("troll/SKILL.md");
        assert!(
            fs::read_to_string(&skill)
                .unwrap()
                .starts_with("---\nname: troll")
        );
        fs::write(&skill, "private").unwrap();
        apply("upgrade", false);
        assert_eq!(fs::read_to_string(&skill).unwrap(), "private");
    }
}

#[test]
fn private_roots_and_explicit_folders_are_scoped_to_a_single_target() {
    let temp = TempDir::new();
    let home = temp.path().canonicalize().unwrap();
    for (host, variable, suffix) in [
        ("hermes-agent", "HERMES_HOME", "skills"),
        ("kiro-cli", "KIRO_HOME", "skills"),
        ("openclaw", "OPENCLAW_HOME", ".openclaw/skills"),
        ("openclaw", "OPENCLAW_STATE_DIR", "skills"),
    ] {
        let base = home.join(variable);
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_troll"));
        cmd.args(["skills", "install", "--host", host])
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .env_remove("OPENCLAW_STATE_DIR")
            .env_remove("OPENCLAW_HOME")
            .env(variable, "relative")
            .current_dir(&home);
        assert!(!cmd.output().unwrap().status.success());
        assert!(!home.join("relative").exists());
        assert!(
            !cmd.env(variable, parent_path(&home))
                .output()
                .unwrap()
                .status
                .success()
        );
        assert!(!home.join("skills").exists());
        assert!(cmd.env(variable, &base).output().unwrap().status.success());
        assert!(base.join(suffix).join("troll/SKILL.md").is_file());
    }
    for host in ["auto", "all"] {
        let dest = home.join("unexpected");
        let result = Command::new(env!("CARGO_BIN_EXE_troll"))
            .args(["skills", "install", "--host", host, "--skills-dir"])
            .arg(&dest)
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .env("PATH", home.join("bin"))
            .env_remove("OPENCLAW_STATE_DIR")
            .env_remove("OPENCLAW_HOME")
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("HERMES_HOME")
            .env_remove("KIRO_HOME")
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(!dest.exists());
    }
}

#[test]
fn shared_clients_upgrade_one_legacy_codex_file_once() {
    let temp = TempDir::new();
    let home = temp.path().canonicalize().unwrap();
    let dir = home.join(".agents/skills/troll");
    fs::create_dir_all(&dir).unwrap();
    let prefix = "old\n<!-- troll-skill-v1 codex 0.9.1 ";
    let checksum = prefix.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    fs::write(
        dir.join("SKILL.md"),
        format!("{prefix}{checksum:016x} -->\n"),
    )
    .unwrap();
    assert_eq!(
        run(&home, &["upgrade", "--host", "grok-build"], true)["hosts"][0]["status"],
        "upgraded"
    );
    for host in ["codex", "agy", "grok", "pi", "muse"] {
        assert_eq!(
            run(&home, &["upgrade", "--host", host], true)["hosts"][0]["status"],
            "current"
        );
    }
    assert_eq!(fs::read_dir(dir).unwrap().count(), 2);
}
