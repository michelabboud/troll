#![cfg(target_os = "linux")]

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use time::SignedDuration;
use troll_core::{Lease, Store};

mod support;

const BIN: &str = env!("CARGO_BIN_EXE_troll");
const TIMEOUT: Duration = Duration::from_secs(10);
const POLL_INTERVAL: Duration = Duration::from_millis(10);
const QUIET_WINDOW: Duration = Duration::from_millis(500);
const MARK_READY: &str = "printf '%s\n' \"$$\" > \"$1/child-pid\"";
const WAIT_FOR_STOP: &str = r#"
remaining=1000
while [ ! -e "$1/stop" ] && [ "$remaining" -gt 0 ]; do
    sleep 0.02
    remaining=$((remaining - 1))
done
[ -e "$1/stop" ] || exit 99
exit "${2:-0}"
"#;

struct Fixture {
    directory: support::TempDir,
    cwd: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = support::TempDir::new();
        let cwd = directory.path().join("workspace");
        for subdir in [
            cwd.clone(),
            directory.path().join("home"),
            directory.path().join("xdg/troll"),
        ] {
            fs::create_dir_all(subdir).unwrap();
        }
        Self { directory, cwd }
    }

    fn root(&self) -> &Path {
        self.directory.path()
    }

    fn registry_home(&self) -> PathBuf {
        self.root().join("xdg/troll")
    }

    fn config(&self, text: &str) {
        fs::write(self.registry_home().join("config.toml"), text).unwrap();
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(&self.cwd)
            .env("XDG_CONFIG_HOME", self.root().join("xdg"))
            .env("HOME", self.root().join("home"))
            .env("GIT_CEILING_DIRECTORIES", self.root())
            .env("TROLL_HOLDER", "with-test")
            .env("USER", "fixture-user")
            .stdin(Stdio::null());
        command
    }

    fn with_shell(&self, options: &[&str], shell: &str, extra: &[&str]) -> Command {
        let mut command = self.command(BIN);
        command
            .arg("with")
            .args(options)
            .args(["--", "/bin/sh", "-c", shell, "with-child"])
            .arg(self.root())
            .args(extra);
        command
    }

    fn run_shell(&self, options: &[&str], shell: &str, extra: &[&str]) -> Output {
        self.start(self.with_shell(options, shell, extra)).finish()
    }

    fn start(&self, mut command: Command) -> Running {
        let process = command
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        Running {
            process: Some(process),
            stop: self.root().join("stop"),
        }
    }

    fn leases(&self) -> Vec<Lease> {
        Store::new(self.registry_home()).load().unwrap().lease
    }

    fn lease(&self) -> Lease {
        let mut leases = self.leases();
        assert_eq!(leases.len(), 1);
        leases.pop().unwrap()
    }

    fn child_pid(&self) -> u32 {
        poll(TIMEOUT, || {
            fs::read_to_string(self.root().join("child-pid"))
                .ok()?
                .trim()
                .parse()
                .ok()
        })
        .expect("child did not write its PID")
    }

    fn received(&self) -> Vec<String> {
        match fs::read_to_string(self.root().join("received")) {
            Ok(text) => text.lines().map(str::to_owned).collect(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => panic!("read signal marker: {error}"),
        }
    }

    fn stop(&self) {
        fs::write(self.root().join("stop"), "").unwrap();
    }
}

struct Running {
    process: Option<Child>,
    stop: PathBuf,
}

impl Running {
    fn child(&mut self) -> &mut Child {
        self.process.as_mut().unwrap()
    }

    fn id(&mut self) -> u32 {
        self.child().id()
    }

    fn assert_running(&mut self) {
        assert!(
            self.child().try_wait().unwrap().is_none(),
            "supervisor exited early"
        );
    }

    fn finish(mut self) -> Output {
        assert!(
            poll(TIMEOUT, || self.child().try_wait().unwrap()).is_some(),
            "supervisor did not exit within {TIMEOUT:?}"
        );
        self.process.take().unwrap().wait_with_output().unwrap()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(process) = &mut self.process {
            let _ = fs::write(&self.stop, "");
            if poll(QUIET_WINDOW, || process.try_wait().ok().flatten()).is_none() {
                // This fixture owns the direct child. Its shell has a bounded
                // loop and the stop marker also lets a PTY grandchild exit.
                let _ = Command::new("kill")
                    .args(["-KILL", "--", &process.id().to_string()])
                    .status();
                let _ = poll(QUIET_WINDOW, || process.try_wait().ok().flatten());
            }
        }
    }
}

fn poll<T>(timeout: Duration, mut check: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(value) = check() {
            return Some(value);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return None;
        }
        thread::park_timeout(remaining.min(POLL_INTERVAL));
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

fn events(output: &Output) -> Vec<Value> {
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .map(|line| {
            let event: Value = serde_json::from_str(line)
                .unwrap_or_else(|error| panic!("invalid diagnostic JSON {line:?}: {error}"));
            assert_eq!(event["schema"], 1);
            event
        })
        .collect()
}

fn send(signal: &str, process_or_group: i64) {
    assert_ne!(process_or_group, 0);
    assert_ne!(process_or_group, -1);
    let status = Command::new("kill")
        .args([&format!("-{signal}"), "--", &process_or_group.to_string()])
        .status()
        .unwrap();
    assert!(
        status.success(),
        "send {signal} to {process_or_group}: {status}"
    );
}

#[test]
fn normal_exit_releases_and_preserves_child_stdio_and_port() {
    let fixture = Fixture::new();
    let input = fixture.root().join("input");
    fs::write(&input, "from stdin\n").unwrap();
    let mut command = fixture.with_shell(
        &[],
        r#"read -r text; test "$PORT" = "$TROLL_PORT" || exit 8
           printf '%s\n%s\n' "$text" "$PORT"
           printf 'child stderr\n' >&2"#,
        &[],
    );
    command
        .stdin(File::open(input).unwrap())
        .env("PORT", "overridden")
        .env("TROLL_PORT", "overridden");
    let output = fixture.start(command).finish();

    assert_status(&output, 0);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<_> = stdout.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0], "from stdin");
    let port: u16 = lines[1].parse().unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains(&format!("Leased port {port} ")));
    assert!(stderr.contains("child stderr\n"));
    assert!(stderr.contains(&format!("Released port {port}.")));
    assert!(fixture.leases().is_empty());
}

#[test]
fn failing_child_releases_and_returns_its_exit_code() {
    let fixture = Fixture::new();
    let output = fixture.run_shell(&[], "exit 37", &[]);
    assert_status(&output, 37);
    assert!(fixture.leases().is_empty());
}

#[test]
fn json_reports_started_and_finished_with_worktree_defaults() {
    let fixture = Fixture::new();
    fixture.config("lease_default = '2h'\n");
    let project = fixture.cwd.join("demo-worktree");
    let inner = project.join("nested");
    fs::create_dir_all(&inner).unwrap();
    fs::create_dir_all(fixture.cwd.join(".git/objects")).unwrap();
    fs::create_dir_all(fixture.cwd.join(".git/refs")).unwrap();
    fs::create_dir_all(project.join("elsewhere/objects")).unwrap();
    fs::create_dir_all(project.join("elsewhere/refs")).unwrap();
    fs::write(project.join("elsewhere/HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(project.join(".git"), "gitdir: elsewhere\n").unwrap();
    let mut command =
        fixture.with_shell(&["--json"], &format!("{MARK_READY}\n{WAIT_FOR_STOP}"), &[]);
    command.current_dir(inner);
    let mut running = fixture.start(command);
    fixture.child_pid();
    let lease = fixture.lease();
    assert_eq!(lease.holder_pid, Some(running.id()));
    assert_eq!(lease.project, "demo-worktree");
    assert_eq!(lease.purpose, "sh");
    assert_eq!(lease.holder, "with-test");
    assert_eq!(lease.expires_at - lease.leased_at, SignedDuration::hours(2));

    fixture.stop();
    let output = running.finish();
    assert_status(&output, 0);
    assert!(output.stdout.is_empty());
    assert_eq!(
        events(&output),
        [
            json!({"schema": 1, "event": "started", "lease": lease}),
            json!({
                "schema": 1,
                "event": "finished",
                "port": lease.port,
                "status": {"exit_code": 0, "signal": null},
                "exit_code": 0,
                "release": {"result": "released"}
            }),
        ]
    );
    assert!(fixture.leases().is_empty());
}

#[test]
fn project_and_holder_defaults_handle_plain_directories_and_git_folders() {
    for (git_folder, user, expected_project, expected_holder) in [
        (false, Some("local-user"), "child-folder", "local-user"),
        (true, None, "workspace", "unknown"),
    ] {
        let fixture = Fixture::new();
        let cwd = fixture.cwd.join("Child Folder");
        fs::create_dir(&cwd).unwrap();
        if git_folder {
            fs::create_dir_all(fixture.cwd.join(".git/objects")).unwrap();
            fs::create_dir_all(fixture.cwd.join(".git/refs")).unwrap();
            fs::write(fixture.cwd.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        }
        let mut command = fixture.with_shell(&["--json"], ":", &[]);
        command.current_dir(cwd).env_remove("TROLL_HOLDER");
        if let Some(user) = user {
            command.env("USER", user);
        } else {
            command.env_remove("USER");
        }
        let output = fixture.start(command).finish();
        assert_status(&output, 0);
        let events = events(&output);
        assert_eq!(events[0]["lease"]["project"], expected_project);
        assert_eq!(events[0]["lease"]["holder"], expected_holder);
    }
}

#[test]
fn project_default_stops_before_git_ceiling() {
    let fixture = Fixture::new();
    fs::create_dir_all(fixture.root().join(".git/objects")).unwrap();
    fs::create_dir_all(fixture.root().join(".git/refs")).unwrap();
    fs::write(fixture.root().join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let cwd = fixture.cwd.join("child");
    fs::create_dir(&cwd).unwrap();
    let mut command = fixture.with_shell(&["--json"], ":", &[]);
    command
        .current_dir(&cwd)
        .env("GIT_CEILING_DIRECTORIES", &fixture.cwd);
    let output = fixture.start(command).finish();
    assert_status(&output, 0);
    assert_eq!(events(&output)[0]["lease"]["project"], "child");
}

#[test]
fn explicit_labels_and_child_options_are_preserved() {
    let fixture = Fixture::new();
    let output = fixture.run_shell(
        &[
            "--project",
            "explicit-project",
            "--purpose",
            "explicit purpose",
        ],
        r#"printf '%s\n' "$2" "$3""#,
        &["--json", "--help"],
    );
    assert_status(&output, 0);
    assert_eq!(output.stdout, b"--json\n--help\n");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("for explicit-project."));
    assert!(!stderr.starts_with('{'));

    let output = fixture.run_shell(
        &[
            "--project",
            "explicit-project",
            "--purpose",
            "explicit purpose",
            "--json",
        ],
        ":",
        &[],
    );
    assert_status(&output, 0);
    let events = events(&output);
    assert_eq!(events[0]["lease"]["project"], "explicit-project");
    assert_eq!(events[0]["lease"]["purpose"], "explicit purpose");
}

#[test]
fn spawn_failure_releases_and_returns_127() {
    for exists in [false, true] {
        let fixture = Fixture::new();
        let program = fixture.root().join("unstartable");
        if exists {
            fs::write(&program, "This file has no execute permission.\n").unwrap();
        }
        let mut command = fixture.command(BIN);
        command.args(["with", "--json", "--"]).arg(program);
        let output = fixture.start(command).finish();
        assert_status(&output, 127);
        assert!(output.stdout.is_empty() && fixture.leases().is_empty());
        let events = events(&output);
        assert_eq!(events.len(), 1);
        let finished = &events[0];
        assert_eq!(finished["event"], "finished");
        assert!(finished["status"].is_null());
        assert_eq!(finished["exit_code"], 127);
        assert_eq!(finished["release"]["result"], "released");
        assert!(finished["error"].as_str().unwrap().contains("unstartable"));
    }
}

#[test]
fn lease_refusal_exits_three_before_spawning() {
    let fixture = Fixture::new();
    fixture.config("lease_range = [20000, 20000]\n");
    let claim = fixture
        .command(BIN)
        .args([
            "claim",
            "20000",
            "--project",
            "occupied",
            "--service",
            "fixture",
        ])
        .output()
        .unwrap();
    assert_status(&claim, 0);

    let output = fixture.run_shell(&["--json"], MARK_READY, &[]);
    assert_status(&output, 3);
    assert!(output.stdout.is_empty());
    assert!(!fixture.root().join("child-pid").exists());
    assert!(fixture.leases().is_empty());
    let events = events(&output);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["error"]["kind"], "RangeExhausted");
    assert_eq!(events[0]["error"]["exit_code"], 3);
}

#[test]
fn with_json_usage_errors_stay_on_stderr() {
    let fixture = Fixture::new();
    for args in [
        &["with", "--json"][..],
        &["--color", "never", "--json", "with", "--bad-flag"],
    ] {
        let output = fixture.command(BIN).args(args).output().unwrap();
        assert_status(&output, 2);
        assert!(output.stdout.is_empty());
        let events = events(&output);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["error"]["kind"], "Usage");
    }
}

#[test]
fn release_failure_reports_the_lease_identity_and_keeps_a_nonzero_child_status() {
    for (child_code, expected_code, json) in [("0", 1, true), ("29", 29, false)] {
        let fixture = Fixture::new();
        let script = format!("{MARK_READY}\n{WAIT_FOR_STOP}");
        let options: &[&str] = if json { &["--json"] } else { &[] };
        let running = fixture.start(fixture.with_shell(options, &script, &[child_code]));
        fixture.child_pid();
        let lease = fixture.lease();
        fs::create_dir(fixture.registry_home().join("registry.toml.bak")).unwrap();

        fixture.stop();
        let output = running.finish();
        assert_status(&output, expected_code);
        if json {
            assert!(!String::from_utf8_lossy(&output.stderr).contains("troll release "));
            let events = events(&output);
            let finished = &events[1];
            assert_eq!(finished["port"], lease.port);
            assert_eq!(finished["status"]["exit_code"], 0);
            assert_eq!(finished["exit_code"], expected_code);
            assert_eq!(finished["release"]["result"], "failed");
            assert_eq!(finished["release"]["lease"], json!(lease));
            assert!(finished["release"].get("hint").is_none());
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(stderr.contains(&format!("Could not release port {}", lease.port)));
            assert!(stderr.contains(&format!("bind {}", lease.bind)));
            assert!(stderr.contains(&format!("holder {:?}", lease.holder)));
            assert!(stderr.contains(&format!("holder PID {}", lease.holder_pid.unwrap())));
            let identity = json!(lease);
            let leased_at = identity["leased_at"].as_str().unwrap();
            assert!(stderr.contains(&format!("leased at {leased_at}")));
            let guarded = format!("troll release {} --leased-at {leased_at}", lease.port);
            assert!(stderr.contains(&format!("`{guarded}` or let it expire")));
            assert_eq!(stderr.matches("troll release ").count(), 1);
            assert!(!stderr.contains("before releasing it"));
        }
    }
}

#[test]
fn cleanup_preserves_a_replacement_lease_on_the_same_port() {
    let fixture = Fixture::new();
    let script = format!("{MARK_READY}\n{WAIT_FOR_STOP}");
    let running = fixture.start(fixture.with_shell(&["--json"], &script, &[]));
    fixture.child_pid();
    let lease = fixture.lease();
    let output = fixture
        .command(BIN)
        .args(["release", &lease.port.to_string()])
        .output()
        .unwrap();
    assert_status(&output, 0);
    fixture.config(&format!("lease_range = [{0}, {0}]\n", lease.port));
    let output = fixture
        .command(BIN)
        .args(["lease", "--project", "replacement", "--purpose", "fixture"])
        .output()
        .unwrap();
    assert_status(&output, 0);
    let replacement = fixture.lease();

    fixture.stop();
    let output = running.finish();
    assert_status(&output, 0);
    assert_eq!(events(&output)[1]["release"]["result"], "already_absent");
    assert_eq!(fixture.leases(), [replacement]);
}

#[test]
fn stop_signals_while_waiting_for_the_registry_lock_cancel_startup() {
    for (signal, code) in [("INT", 130), ("TERM", 143), ("HUP", 129)] {
        let fixture = Fixture::new();
        let lock_path = fixture.registry_home().join("registry.lock");
        let lock = File::create_new(&lock_path).unwrap();
        lock.lock().unwrap();
        let mut running = fixture.start(fixture.with_shell(&["--json"], MARK_READY, &[]));
        let pid = running.id();
        let proc_fds = PathBuf::from(format!("/proc/{pid}/fd"));
        // Opening this lock file proves troll has installed the handlers and
        // reached allocation. Keep the lock until after sending the signal.
        poll(TIMEOUT, || {
            fs::read_dir(&proc_fds)
                .ok()?
                .filter_map(Result::ok)
                .any(|entry| fs::read_link(entry.path()).is_ok_and(|path| path == lock_path))
                .then_some(())
        })
        .expect("supervisor did not open the held registry lock");
        send(signal, i64::from(pid));
        drop(lock);

        let output = running.finish();
        assert_status(&output, code);
        assert!(!fixture.root().join("child-pid").exists());
        assert!(fixture.leases().is_empty());
        let diagnostics = events(&output);
        assert_eq!(diagnostics.len(), 1);
        let finished = &diagnostics[0];
        assert_eq!(finished["event"], "finished");
        assert!(finished["status"].is_null());
        assert_eq!(finished["exit_code"], code);
        assert_eq!(
            finished["error"],
            format!("Startup cancelled by SIG{signal}.")
        );
        assert_eq!(finished["release"]["result"], "released");
    }
}

#[test]
fn sigterm_reaches_only_the_child_and_releases_after_it_exits() {
    let fixture = Fixture::new();
    let script = format!(
        "trap 'printf \"TERM\\n\" >> \"$1/received\"; exit 42' TERM\n{MARK_READY}\n{WAIT_FOR_STOP}"
    );
    let mut running = fixture.start(fixture.with_shell(&[], &script, &[]));
    fixture.child_pid();

    send("TERM", i64::from(running.id()));
    let output = running.finish();
    assert_status(&output, 42);
    assert_eq!(fixture.received(), ["TERM"]);
    assert!(fixture.leases().is_empty());
}

#[test]
fn ignored_sigterm_never_escalates_and_sigkill_status_is_preserved() {
    let fixture = Fixture::new();
    let script = format!("trap '' TERM\n{MARK_READY}\n{WAIT_FOR_STOP}");
    let mut running = fixture.start(fixture.with_shell(&["--json"], &script, &[]));
    let child = fixture.child_pid();
    let lease = fixture.lease();

    send("TERM", i64::from(running.id()));
    let _: Option<()> = poll(QUIET_WINDOW, || {
        running.assert_running();
        assert!(Path::new("/proc").join(child.to_string()).exists());
        None
    });
    assert_eq!(fixture.lease(), lease);

    send("KILL", i64::from(child));
    let output = running.finish();
    assert_status(&output, 137);
    let events = events(&output);
    assert_eq!(events[1]["status"], json!({"exit_code": null, "signal": 9}));
    assert!(fixture.leases().is_empty());
}

const RECORD_INT_AND_HUP: &str = r#"
trap 'printf "INT\n" >> "$1/received"' INT
trap 'printf "HUP\n" >> "$1/received"' HUP
"#;

#[test]
fn sigint_and_sighup_are_forwarded_without_a_terminal() {
    let fixture = Fixture::new();
    let script = format!("{RECORD_INT_AND_HUP}\n{MARK_READY}\n{WAIT_FOR_STOP}");
    let mut running = fixture.start(fixture.with_shell(&[], &script, &[]));
    fixture.child_pid();

    for (signal, count) in [("INT", 1), ("HUP", 2), ("INT", 3)] {
        send(signal, i64::from(running.id()));
        poll(TIMEOUT, || {
            (fixture.received().len() >= count).then_some(())
        })
        .expect("child did not record the forwarded signal");
    }
    fixture.stop();
    let output = running.finish();
    assert_status(&output, 0);
    assert_eq!(fixture.received(), ["INT", "HUP", "INT"]);
    assert!(fixture.leases().is_empty());
}

fn pty_available() -> bool {
    match Command::new("script")
        .args(["-qec", "true", "/dev/null"])
        .output()
    {
        Ok(output) if output.status.success() => true,
        Ok(output) => {
            eprintln!(
                "PTY test skipped: script exited {}: {}{}",
                output.status,
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr),
            );
            false
        }
        Err(error) => {
            eprintln!("PTY test skipped: could not run script: {error}");
            false
        }
    }
}

fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn pty_launch(fixture: &Fixture, shell: &str) -> Running {
    let command = format!(
        "exec {} with -- /bin/sh -c {} with-child {}",
        shell_quote(BIN),
        shell_quote(shell),
        shell_quote(fixture.root().to_str().unwrap())
    );
    let mut script = fixture.command("script");
    script
        .env("SHELL", "/bin/sh")
        .args(["-qec", &command, "/dev/null"]);
    fixture.start(script)
}

fn process_groups(pid: u32) -> (u32, u32) {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let (_, fields) = stat.rsplit_once(") ").unwrap();
    let fields: Vec<_> = fields.split_whitespace().collect();
    // After comm: state, ppid, pgrp, session, tty_nr, tpgid.
    (fields[2].parse().unwrap(), fields[5].parse().unwrap())
}

#[test]
fn pty_directed_sigint_is_suppressed_and_group_sigint_arrives_once() {
    if !pty_available() {
        return;
    }
    let fixture = Fixture::new();
    let shell = format!("{RECORD_INT_AND_HUP}\n{MARK_READY}\n{WAIT_FOR_STOP}");
    let mut running = pty_launch(&fixture, &shell);
    let child = fixture.child_pid();
    let troll = fixture.lease().holder_pid.unwrap();
    let (group, foreground) = process_groups(troll);
    assert_eq!((group, foreground), (troll, troll));
    assert_eq!(process_groups(child), (group, foreground));

    send("INT", i64::from(troll));
    let _: Option<()> = poll(QUIET_WINDOW, || {
        assert!(
            fixture.received().is_empty(),
            "directed SIGINT was forwarded"
        );
        running.assert_running();
        None
    });
    send("INT", -i64::from(group));
    poll(TIMEOUT, || (!fixture.received().is_empty()).then_some(()))
        .expect("foreground group SIGINT did not reach the child");
    let _: Option<()> = poll(QUIET_WINDOW, || {
        assert_eq!(fixture.received(), ["INT"]);
        running.assert_running();
        None
    });

    fixture.stop();
    let output = running.finish();
    assert_status(&output, 0);
    assert!(fixture.leases().is_empty());
    eprintln!("PTY test ran: directed SIGINT suppressed and group SIGINT delivered once");
}

#[test]
fn pty_directed_sigterm_is_forwarded_in_the_foreground() {
    if !pty_available() {
        return;
    }
    let fixture = Fixture::new();
    let shell = format!(
        "trap 'printf \"TERM\\n\" >> \"$1/received\"; exit 43' TERM\n{MARK_READY}\n{WAIT_FOR_STOP}"
    );
    let running = pty_launch(&fixture, &shell);
    let child = fixture.child_pid();
    let troll = fixture.lease().holder_pid.unwrap();
    assert_eq!(process_groups(troll), (troll, troll));
    assert_eq!(process_groups(child), (troll, troll));

    send("TERM", i64::from(troll));
    let output = running.finish();
    assert_status(&output, 43);
    assert_eq!(fixture.received(), ["TERM"]);
    assert!(fixture.leases().is_empty());
    eprintln!("PTY test ran: directed SIGTERM forwarded from the foreground");
}

#[test]
fn group_exports_component_ports_and_reports_them_through_normal_exit() {
    let fixture = Fixture::new();
    let script = r#"
        test -z "${PORT+x}" && test -z "${TROLL_PORT+x}" || exit 8
        printf '%s\n' "$TROLL_GROUP" "$PORT_A" "$PORT_B"
    "#;
    let mut command = fixture.with_shell(
        &[
            "--json",
            "--group",
            "a,b",
            "--project",
            "stack",
            "--purpose",
            "preview",
        ],
        script,
        &[],
    );
    command
        .env("PORT", "inherited")
        .env("TROLL_PORT", "inherited");
    let output = fixture.start(command).finish();
    assert_status(&output, 0);

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines = stdout.lines();
    let group = lines.next().unwrap();
    let a: u16 = lines.next().unwrap().parse().unwrap();
    let b: u16 = lines.next().unwrap().parse().unwrap();
    assert!(group.starts_with("g-") && group.len() == 14);
    assert_ne!(a, b);
    assert!(lines.next().is_none());
    let diagnostics = events(&output);
    assert_eq!(diagnostics.len(), 2);
    for (event, expected) in diagnostics.iter().zip(["started", "finished"]) {
        assert_eq!(event["event"], expected);
        assert_eq!(event["group"], group);
        assert_eq!(
            event["components"],
            json!([
                {"component": "a", "port": a},
                {"component": "b", "port": b},
            ])
        );
        assert!(event.get("port").is_none());
    }
    assert_eq!(diagnostics[1]["release"]["result"], "released");
    assert!(fixture.leases().is_empty());
}

#[test]
fn group_releases_after_a_failing_child() {
    let fixture = Fixture::new();
    let output = fixture.run_shell(&["--json", "--group", "a,b"], "exit 37", &[]);
    assert_status(&output, 37);
    assert_eq!(events(&output)[1]["release"]["result"], "released");
    assert!(fixture.leases().is_empty());
}

#[test]
fn group_releases_after_a_spawn_failure() {
    let fixture = Fixture::new();
    let mut command = fixture.command(BIN);
    command
        .args(["with", "--json", "--group", "a,b", "--"])
        .arg(fixture.root().join("unstartable"));
    let output = fixture.start(command).finish();
    assert_status(&output, 127);
    let diagnostics = events(&output);
    assert_eq!(diagnostics.len(), 1);
    let finished = &diagnostics[0];
    assert_eq!(finished["event"], "finished");
    assert!(finished["group"].as_str().unwrap().starts_with("g-"));
    assert_eq!(finished["components"].as_array().unwrap().len(), 2);
    assert!(finished["status"].is_null());
    assert_eq!(finished["release"]["result"], "released");
    assert!(fixture.leases().is_empty());
}

#[test]
fn refused_group_exits_three_before_spawning() {
    let fixture = Fixture::new();
    fixture.config("lease_range = [20000, 20000]\n");
    let output = fixture.run_shell(&["--json", "--group", "a,b"], MARK_READY, &[]);
    assert_status(&output, 3);
    let diagnostics = events(&output);
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["error"]["kind"], "AllocationExhausted");
    assert!(!fixture.root().join("child-pid").exists());
    assert!(fixture.leases().is_empty());
}

#[test]
fn group_releases_after_sigterm_reaches_its_child() {
    let fixture = Fixture::new();
    let script = format!(
        "trap 'printf \"TERM\\n\" >> \"$1/received\"; exit 42' TERM\n{MARK_READY}\n{WAIT_FOR_STOP}"
    );
    let mut running =
        fixture.start(fixture.with_shell(&["--json", "--group", "a,b"], &script, &[]));
    fixture.child_pid();
    let leases = fixture.leases();
    assert_eq!(leases.len(), 2);
    let group = leases[0].group.as_deref().unwrap();
    let expected = json!([
        {"component": "a", "port": leases[0].port},
        {"component": "b", "port": leases[1].port},
    ]);
    assert_eq!(leases[1].group.as_deref(), Some(group));
    assert_eq!(leases[0].holder_pid, Some(running.id()));

    send("TERM", i64::from(running.id()));
    let output = running.finish();
    assert_status(&output, 42);
    assert_eq!(fixture.received(), ["TERM"]);
    assert!(fixture.leases().is_empty());

    let diagnostics = events(&output);
    assert_eq!(diagnostics.len(), 2);
    assert_eq!(diagnostics[1]["group"], group);
    assert_eq!(diagnostics[1]["components"], expected);
    assert_eq!(diagnostics[1]["release"]["result"], "released");
}
