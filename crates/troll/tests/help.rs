use std::process::{Command, Output};

mod support;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_troll"))
        .env_remove("NO_COLOR")
        .args(args)
        .output()
        .expect("run troll")
}

fn text(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn piped_help_and_guides_follow_color_policy() {
    for args in [
        &[][..],
        &["--help"],
        &["-h"],
        &["--llm-guide"],
        &["--color", "never", "--help"],
        &["--color", "always", "--llm-guide"],
        &["--help", "--color=never"],
    ] {
        assert!(!text(run(args)).contains('\x1b'), "{args:?}");
    }
    let output = text(run(&["--color", "always", "--help"]));
    assert!(output.contains('\x1b'));
    assert!(text(run(&["--help", "--color", "always"])).contains('\x1b'));
}

#[test]
fn help_starts_with_agent_section_and_subcommand_help_is_clap() {
    let help = text(run(&["--help"]));
    let identity = help
        .lines()
        .position(|line| line.starts_with("troll "))
        .unwrap();
    let first = help
        .lines()
        .skip(identity + 1)
        .find(|line| !line.trim().is_empty())
        .unwrap();
    assert_eq!(first, "IF YOU ARE AN LLM:");
    let (_, commands) = help.split_once("COMMANDS:").unwrap();
    for name in [
        "with",
        "serve",
        "mcp",
        "import-legacy",
        "setup",
        "edit",
        "lease-edit",
        "zone",
        "app",
        "env",
    ] {
        assert!(
            commands
                .lines()
                .any(|line| line.split_whitespace().next() == Some(name)),
            "{name} missing under COMMANDS"
        );
    }
    assert!(!help.contains("COMING LATER:") && !help.contains("coming in task"));
    let bare = text(run(&[]));
    assert!(bare.contains("IF YOU ARE AN LLM:") && bare.contains("troll --help"));
    assert!(!bare.contains("COMMANDS:"));
    assert!(text(run(&["lease", "--help"])).contains("Usage:"));
}

#[test]
fn guides_are_embedded_and_work_in_an_empty_directory() {
    let directory = support::TempDir::new();
    for (args, guide) in [
        (
            &["--llm-guide"][..],
            include_str!("../../../docs/llm-guide.md"),
        ),
        (
            &["--llm-guide", "--full"],
            include_str!("../../../docs/llm-guide-full.md"),
        ),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_troll"))
            .current_dir(directory.path())
            .args(args)
            .output()
            .unwrap();
        assert_eq!(text(output), guide);
    }
}

#[cfg(unix)]
fn pty_help_command() -> Command {
    let binary = env!("CARGO_BIN_EXE_troll");
    let mut script = Command::new("script");
    #[cfg(target_os = "macos")]
    script.args(["-q", "/dev/null", binary, "--help"]);
    #[cfg(not(target_os = "macos"))]
    {
        let escaped = binary.replace('\'', "'\\''");
        script.args(["-qec", &format!("'{escaped}' --help"), "/dev/null"]);
    }
    script
}

#[cfg(unix)]
#[test]
fn pty_auto_color_respects_no_color_including_empty() {
    for (value, colored) in [(Some("1"), false), (None, true), (Some(""), true)] {
        let mut script = pty_help_command();
        script.env("TERM", "xterm-256color");
        for marker in [
            "CODEX_THREAD_ID",
            "CLAUDECODE",
            "GEMINI_CLI",
            "CURSOR_AGENT",
            "CI",
            "TROLL_OUTPUT",
        ] {
            script.env_remove(marker);
        }
        match value {
            Some(value) => {
                script.env("NO_COLOR", value);
            }
            None => {
                script.env_remove("NO_COLOR");
            }
        }
        let output = match script.output() {
            Ok(output) => output,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("PTY tests skipped: script not found: {error}");
                return;
            }
            Err(error) => panic!("could not start script: {error}"),
        };
        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            if error.contains("pty") || error.contains("terminal") {
                eprintln!("PTY tests skipped: {error}");
                return;
            }
            panic!("script failed: {error}");
        }
        assert_eq!(output.stdout.contains(&0x1b), colored, "NO_COLOR={value:?}");
    }

    // Recognized AI agent markers and TERM=dumb switch PTY output to raw text.
    for (env_key, env_val) in [
        ("CODEX_THREAD_ID", "test"),
        ("CLAUDECODE", "1"),
        ("TERM", "dumb"),
    ] {
        let mut agent = pty_help_command();
        agent
            .env("TERM", "xterm-256color")
            .env_remove("NO_COLOR")
            .env_remove("TROLL_OUTPUT")
            .env(env_key, env_val);
        let output = agent.output().unwrap();
        assert!(output.status.success());
        assert!(
            !output.stdout.contains(&0x1b),
            "{env_key}={env_val} should get raw text"
        );
    }
    eprintln!("PTY tests ran: unset, empty, nonempty NO_COLOR, and AI agent raw mode");
}
