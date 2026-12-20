use std::{
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

use serde_json::Value;

#[cfg(target_os = "linux")]
use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
};
#[cfg(target_os = "linux")]
use troll_core::{Config, DEFAULT_LEASE_RANGE, Role, Store};

mod support;

#[cfg(all(target_os = "linux", debug_assertions))]
const TCP_HEADER: &str =
    "  sl  local_address rem_address st tx_queue rx_queue tr tm->when retrnsmt uid timeout inode\n";

struct Fixture {
    dir: support::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let fixture = Self {
            dir: support::TempDir::new(),
        };
        #[cfg(all(target_os = "linux", debug_assertions))]
        {
            let proc = fixture.root().join("proc");
            let range = proc.join("sys/net/ipv4/ip_local_port_range");
            fs::create_dir_all(range.parent().unwrap()).unwrap();
            fs::write(range, "32768 60999\n").unwrap();
            fs::create_dir_all(proc.join("net")).unwrap();
            fs::write(proc.join("net/tcp"), TCP_HEADER).unwrap();
        }
        fixture
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn home(&self) -> PathBuf {
        self.root().join("home")
    }

    fn xdg_config(&self) -> PathBuf {
        self.root().join("xdg-config")
    }

    #[cfg(target_os = "linux")]
    fn unit(&self) -> PathBuf {
        self.xdg_config().join("systemd/user/troll.service")
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_troll"));
        cmd.args(args)
            .stdin(Stdio::null())
            .env("HOME", self.home())
            .env("XDG_CONFIG_HOME", self.xdg_config())
            .env("XDG_STATE_HOME", self.root().join("xdg-state"))
            .env("XDG_DATA_HOME", self.root().join("xdg-data"))
            .env("TROLL_HOLDER", "setup-test")
            // The binary integration tests must never find a real systemctl.
            .env("PATH", self.root().join("empty-path"));
        #[cfg(all(target_os = "linux", debug_assertions))]
        cmd.env("TROLL_TEST_PROC_ROOT", self.root().join("proc"));
        cmd
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }
}

fn json(output: Output, exit_code: i32) -> Value {
    assert_eq!(
        output.status.code(),
        Some(exit_code),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let reply: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(reply["schema"], 1);
    reply
}

#[test]
fn init_off_a_terminal_requires_yes_with_or_without_json() {
    let f = Fixture::new();
    for args in [&["init"][..], &["init", "--json"]] {
        let output = f.run(args);
        assert_eq!(output.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&output.stderr).contains("--yes"));
        if args.contains(&"--json") {
            assert_eq!(json(output, 2)["error"]["kind"], "Usage");
        } else {
            assert!(output.stdout.is_empty());
        }
    }
    assert!(!f.xdg_config().exists());
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn custom_lease_range_keeps_app_allocation_and_doctor_available() {
    let f = Fixture::new();
    let home = f.xdg_config().join("troll");
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("config.toml"), "lease_range = [15000, 15999]\n").unwrap();
    let notice = "app_range not set; using 16000–32767 because lease_range overlaps the default";

    let output = f.run(&[
        "app",
        "reserve",
        "example",
        "--components",
        "ui,api",
        "--json",
    ]);
    let stderr = String::from_utf8(output.stderr.clone()).unwrap();
    json(output, 0);
    assert_eq!(stderr.lines().collect::<Vec<_>>(), [notice]);
    let registry = Store::new(&home).load().unwrap();
    let ports: Vec<_> = registry.permanent.iter().map(|entry| entry.port).collect();
    assert_eq!(ports, [16000, 16001]);

    let output = f.run(&["doctor", "--json"]);
    let stderr = String::from_utf8(output.stderr.clone()).unwrap();
    let result = json(output, 0);
    assert_eq!(stderr.lines().collect::<Vec<_>>(), [notice]);
    assert!(result["checks"].as_array().unwrap().iter().any(|row| {
        row["name"] == "config" && row["status"] == "warning" && row["detail"] == notice
    }));
}

#[cfg(target_os = "linux")]
#[test]
fn init_yes_json_creates_config_and_claim_then_keeps_config() {
    let f = Fixture::new();
    let home = f.xdg_config().join("troll");
    let path = home.join("config.toml");
    let output = f.run(&["init", "--yes", "--json"]);
    assert!(output.stderr.is_empty());
    let result = json(output, 0);
    assert_eq!(result["cancelled"], false);
    assert_eq!(result["config"]["path"], path.to_str().unwrap());
    assert_eq!(result["config"]["status"], "written");
    assert_eq!(result["claim"]["status"], "created");
    assert_eq!(result["claim"]["entry"]["project"], "troll");
    assert_eq!(result["claim"]["entry"]["service"], "troll serve");
    assert_eq!(result["claim"]["entry"]["role"], "service");
    assert_eq!(
        result["zone"],
        serde_json::json!({
            "zone": {
                "label": "well-known",
                "reason": "system ports",
                "ports": ["0-1023"],
                "enabled": true
            },
            "conflicts": []
        })
    );
    assert!(result["service"].is_null());
    assert!(!f.unit().exists());

    let original = fs::read_to_string(&path).unwrap();
    let config = Config::parse(&home, &original, None).unwrap();
    let registry = Store::new(&home).load().unwrap();
    assert_eq!(config.policy.lease_range, DEFAULT_LEASE_RANGE);
    assert_eq!(registry.permanent.len(), 1);
    assert_eq!(Some(registry.permanent[0].port), config.service_port);
    assert_eq!(registry.permanent[0].role, Role::Service);
    assert_eq!(registry.permanent[0].claimed_by, "setup-test");
    assert_eq!(registry.zone.len(), 1);
    assert_eq!(registry.zone_for(1023), Some("well-known"));
    assert_eq!(registry.zone_for(1024), None);
    assert!(!home.join("registry.toml.bak").exists());
    assert_eq!(result["claim"]["entry"]["port"], registry.permanent[0].port);
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );

    let output = f.run(&["init", "--yes"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("kept"));
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    assert_eq!(Store::new(home).load().unwrap(), registry);
}

#[cfg(target_os = "linux")]
#[test]
fn concurrent_init_yes_publishes_one_config_and_claim() {
    let f = Fixture::new();
    let child = || {
        f.command(&["init", "--yes", "--json"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let (a, b) = (child(), child());
    let results = [a, b].map(|child| json(child.wait_with_output().unwrap(), 0));
    let mut statuses = results
        .each_ref()
        .map(|reply| reply["config"]["status"].as_str().unwrap());
    statuses.sort();
    assert_eq!(statuses, ["kept", "written"]);
    assert_eq!(
        results
            .iter()
            .filter(|reply| !reply["zone"].is_null())
            .count(),
        1
    );

    let registry = Store::new(f.xdg_config().join("troll")).load().unwrap();
    assert_eq!(registry.permanent.len(), 1);
    assert_eq!(registry.zone.len(), 1);
}

#[cfg(target_os = "linux")]
#[test]
fn init_yes_skips_well_known_zone_with_an_existing_low_port_claim() {
    let f = Fixture::new();
    let home = f.xdg_config().join("troll");
    fs::create_dir_all(&home).unwrap();
    fs::write(
        home.join("registry.toml"),
        "\
schema = 1
[[permanent]]
port = 443
project = 'existing-web'
service = 'https'
claimed = '2026-11-29'
claimed_by = 'test'
",
    )
    .unwrap();
    let store = Store::new(home);
    let existing = store.load().unwrap().permanent.remove(0);
    let result = json(f.run(&["init", "--yes", "--json"]), 0);
    assert!(result["zone"].is_null());
    assert_eq!(result["claim"]["status"], "created");
    let registry = store.load().unwrap();
    assert!(registry.zone.is_empty());
    assert_eq!(registry.permanent.len(), 2);
    assert_eq!(registry.permanent[0], existing);
}

#[cfg(target_os = "linux")]
#[test]
fn init_yes_service_writes_the_unit_without_activation() {
    let f = Fixture::new();
    let created = json(f.run(&["init", "--yes", "--service", "--json"]), 0);
    assert_eq!(created["service"]["status"], "written");
    assert_eq!(created["service"]["activation"], serde_json::json!([]));
    let kept = json(f.run(&["init", "--yes", "--service", "--json"]), 0);
    assert_eq!(kept["config"]["status"], "kept");
    assert_eq!(kept["service"]["status"], "unchanged");
    assert_eq!(kept["service"]["activation"], serde_json::json!([]));
    let unit = fs::read_to_string(f.unit()).unwrap();
    for (name, home) in [
        ("XDG_CONFIG_HOME", f.xdg_config()),
        ("XDG_STATE_HOME", f.root().join("xdg-state")),
    ] {
        assert!(unit.contains(&format!("Environment=\"{name}={}\"\n", home.display())));
    }
    assert!(
        created["service"]["note"]
            .as_str()
            .unwrap()
            .contains("~/.config/systemd/user")
    );
}

#[cfg(all(target_os = "linux", debug_assertions))]
#[test]
fn init_yes_refuses_an_old_service_before_upgrading_the_unit() {
    const PID: u32 = 42;
    const BOOT_ID: &str = "12345678-1234-4321-9876-123456789abc";

    let f = Fixture::new();
    let reply = json(f.run(&["init", "--yes", "--json"]), 0);
    let port = u16::try_from(reply["claim"]["entry"]["port"].as_u64().unwrap()).unwrap();
    let config_home = f.xdg_config().join("troll");
    let config = config_home.join("config.toml");
    let registry = config_home.join("registry.toml");
    let config_before = fs::read(&config).unwrap();
    let registry_before = fs::read(&registry).unwrap();
    let unit = f.unit();
    let unit_before = unit_0_0_33([
        ("XDG_CONFIG_HOME", Some(&f.xdg_config())),
        ("XDG_STATE_HOME", None),
    ]);
    fs::create_dir_all(unit.parent().unwrap()).unwrap();
    fs::write(&unit, &unit_before).unwrap();

    let state_home = f.root().join("xdg-state/troll");
    fs::create_dir_all(&state_home).unwrap();
    fs::write(
        state_home.join("serve.status"),
        serde_json::json!({
            "schema": 1, "port": port, "pid": PID, "start_time": 1, "boot_id": BOOT_ID,
        })
        .to_string(),
    )
    .unwrap();
    let proc = f.root().join("proc");
    let boot_id = proc.join("sys/kernel/random/boot_id");
    fs::create_dir_all(boot_id.parent().unwrap()).unwrap();
    fs::write(boot_id, BOOT_ID).unwrap();
    let process = proc.join(PID.to_string());
    fs::create_dir_all(process.join("fd")).unwrap();
    fs::write(
        process.join("stat"),
        format!("{PID} (troll) S {}1\n", "0 ".repeat(18)),
    )
    .unwrap();
    fs::write(process.join("comm"), "troll\n").unwrap();
    std::os::unix::fs::symlink("socket:[12345]", process.join("fd/3")).unwrap();
    fs::write(
        proc.join("net/tcp"),
        format!(
            "{TCP_HEADER} 0: 0100007F:{port:04X} 00000000:0000 0A 00000000:00000000 00:00000000 00000000 1000 0 12345\n"
        ),
    ).unwrap();

    let reply = json(f.run(&["init", "--yes", "--service", "--json"]), 3);
    assert_eq!(reply["error"]["kind"], "ServiceIdentityUnknown");
    assert_eq!(reply["error"]["exit_code"], 3);
    let message = reply["error"]["message"].as_str().unwrap();
    assert!(message.contains(&format!("port {port} (pid {PID})")));
    assert!(message.contains("in a terminal, stop that process"));
    assert!(message.contains(&format!(
        "run `troll init` and enter port {port} at the service port prompt to keep it"
    )));
    assert!(
        message
            .contains("without a terminal, leave the process running and report this to the user")
    );
    assert_eq!(fs::read(&config).unwrap(), config_before);
    assert_eq!(fs::read(&registry).unwrap(), registry_before);
    assert_eq!(fs::read_to_string(unit).unwrap(), unit_before);
}

#[cfg(target_os = "linux")]
#[test]
fn init_and_setup_upgrade_an_untouched_unit_from_0_0_33() {
    for (args, init) in [
        (&["init", "--yes", "--service", "--json"][..], true),
        (&["setup", "service", "--json"][..], false),
    ] {
        for (installed, exported, default_homes, trailing_slash, status) in [
            ([false, false], [false, false], false, false, "updated"),
            ([false, true], [false, true], false, false, "updated"),
            ([true, false], [true, false], false, false, "updated"),
            ([true, true], [true, true], false, true, "updated"),
            ([true, true], [true, true], false, false, "unchanged"),
            // Exporting or unsetting a default does not change the resolved homes.
            ([false, false], [false, true], true, false, "updated"),
            ([false, false], [true, false], true, false, "updated"),
            ([true, false], [false, false], true, false, "updated"),
            ([false, true], [false, false], true, false, "updated"),
        ] {
            let f = Fixture::new();
            let config = if !default_homes && exported[0] {
                f.root().join(r#"xdg"config\%"#)
            } else {
                f.home().join(".config")
            };
            let state = if !default_homes && exported[1] {
                f.root().join(r#"xdg"state\%"#)
            } else {
                f.home().join(".local/state")
            };
            let raw_state = if trailing_slash {
                format!("{}/", state.display()).into()
            } else {
                state.clone()
            };
            let overrides = |[config_set, state_set]: [bool; 2]| {
                [
                    ("XDG_CONFIG_HOME", config_set.then_some(config.as_path())),
                    ("XDG_STATE_HOME", state_set.then_some(raw_state.as_path())),
                ]
            };
            let run = |args: &[&str]| {
                let mut command = f.command(args);
                for (name, value) in overrides(exported) {
                    match value {
                        Some(path) => command.env(name, path),
                        None => command.env_remove(name),
                    };
                }
                command.output().unwrap()
            };
            let unit = config.join("systemd/user/troll.service");
            let legacy = unit_0_0_33(overrides(installed));
            if init {
                json(run(&["init", "--yes", "--json"]), 0);
            }
            fs::create_dir_all(unit.parent().unwrap()).unwrap();
            fs::write(&unit, &legacy).unwrap();

            let reply = json(run(args), 0);
            let service = if init {
                assert_eq!(reply["config"]["status"], "kept");
                &reply["service"]
            } else {
                &reply
            };
            assert_eq!(service["status"], status);
            assert_eq!(service["activation"], serde_json::json!([]));
            assert_eq!(
                fs::read_to_string(&unit).unwrap(),
                unit_0_0_33([
                    ("XDG_CONFIG_HOME", Some(&config)),
                    ("XDG_STATE_HOME", Some(&state)),
                ])
            );

            let edited = legacy.replace("Restart=on-failure", "Restart=always");
            fs::write(&unit, &edited).unwrap();
            assert_eq!(json(run(args), 3)["error"]["kind"], "UnitExists");
            assert_eq!(fs::read_to_string(&unit).unwrap(), edited);
        }
    }
}

#[cfg(target_os = "linux")]
fn unit_0_0_33(overrides: [(&str, Option<&Path>); 2]) -> String {
    let executable = Path::new(env!("CARGO_BIN_EXE_troll"))
        .canonicalize()
        .unwrap();
    let mut command = executable.to_str().unwrap().replace('%', "%%");
    if command.contains('$') {
        command.insert(0, ':');
    }
    if command.contains(char::is_whitespace) {
        command = format!("\"{command}\"");
    }
    let mut unit = format!(
        "[Unit]\nDescription=Troll port manager\n\n[Service]\nExecStart={command} serve\nRestart=on-failure\n"
    );
    for (name, path) in overrides {
        if let Some(path) = path {
            let value = path
                .to_str()
                .unwrap()
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('%', "%%");
            unit.push_str(&format!("Environment=\"{name}={value}\"\n"));
        }
    }
    unit.push_str("\n[Install]\nWantedBy=default.target\n");
    unit
}

#[cfg(target_os = "linux")]
#[test]
fn setup_service_writes_the_running_binary_path_and_requires_force_to_replace() {
    let f = Fixture::new();
    let unit = f.unit();
    // A normal configuration directory may already have public read/traverse modes.
    fs::create_dir_all(unit.parent().unwrap()).unwrap();
    fs::set_permissions(unit.parent().unwrap(), fs::Permissions::from_mode(0o755)).unwrap();
    let output = f.run(&["setup", "service"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let out = String::from_utf8(output.stdout).unwrap();
    assert!(
        out.lines()
            .any(|line| line.trim() == "systemctl --user daemon-reload")
    );
    assert!(
        out.lines()
            .any(|line| line.trim() == "systemctl --user enable --now troll.service")
    );

    let content = fs::read_to_string(&unit).unwrap();
    let exe = fs::canonicalize(env!("CARGO_BIN_EXE_troll")).unwrap();
    let exe = exe.to_str().unwrap();
    let mut command = exe.replace('%', "%%");
    if exe.contains('$') {
        command.insert(0, ':');
    }
    if exe.chars().any(char::is_whitespace) {
        command = format!("\"{command}\"");
    }
    assert!(
        content
            .lines()
            .any(|line| line == format!("ExecStart={command} serve"))
    );
    assert!(content.contains("[Unit]\nDescription="));
    assert!(content.contains("Restart=on-failure"));
    assert!(content.contains("[Install]\nWantedBy=default.target"));
    assert_eq!(
        fs::metadata(&unit).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        fs::metadata(unit.parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o755
    );

    let inode = fs::metadata(&unit).unwrap().ino();
    let unchanged = json(f.run(&["setup", "service", "--json"]), 0);
    assert_eq!(unchanged["status"], "unchanged");
    assert_eq!(unchanged["path"], unit.to_str().unwrap());
    assert_eq!(
        unchanged["next_commands"],
        serde_json::json!([
            "systemctl --user daemon-reload",
            "systemctl --user enable --now troll.service"
        ])
    );
    assert_eq!(unchanged["activation"], serde_json::json!([]));
    assert_eq!(fs::metadata(&unit).unwrap().ino(), inode);

    fs::write(&unit, "locally edited\n").unwrap();
    let refusal = json(f.run(&["setup", "service", "--json"]), 3);
    assert_eq!(refusal["error"]["kind"], "UnitExists");
    assert!(
        refusal["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--force")
    );
    assert_eq!(fs::read_to_string(&unit).unwrap(), "locally edited\n");

    let forced = json(f.run(&["setup", "service", "--force", "--json"]), 0);
    assert_eq!(forced["status"], "written");
    assert_eq!(fs::read_to_string(unit).unwrap(), content);
    assert!(!f.xdg_config().join("troll/config.toml").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn setup_service_pins_absolute_xdg_homes_and_explains_unit_discovery() {
    let f = Fixture::new();
    let config = f.root().join("config with spaces % and $");
    let state = f
        .root()
        .join(r#"state with "quotes", 'apostrophe' and a \slash %"#);
    let run = |args: &[&str]| {
        f.command(args)
            .env("XDG_CONFIG_HOME", &config)
            .env("XDG_STATE_HOME", &state)
            .output()
            .unwrap()
    };
    let human = run(&["setup", "service"]);
    assert!(human.status.success());
    let human = String::from_utf8(human.stdout).unwrap();
    let result = json(run(&["setup", "service", "--json"]), 0);
    let note = result["note"].as_str().unwrap();
    assert!(human.contains(note));
    assert!(note.contains("~/.config/systemd/user"));

    let unit = fs::read_to_string(config.join("systemd/user/troll.service")).unwrap();
    let lines: Vec<_> = unit
        .lines()
        .filter(|line| line.starts_with("Environment="))
        .collect();
    let root = f.root().display();
    assert_eq!(
        lines,
        [
            format!(r#"Environment="XDG_CONFIG_HOME={root}/config with spaces %% and $""#),
            format!(
                r#"Environment="XDG_STATE_HOME={root}/state with \"quotes\", 'apostrophe' and a \\slash %%""#
            ),
        ]
    );
}

#[cfg(target_os = "linux")]
#[test]
fn setup_service_pins_fallback_environment_assignments_for_unset_xdg_homes() {
    let f = Fixture::new();
    let output = f
        .command(&["setup", "service", "--json"])
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("XDG_STATE_HOME")
        .output()
        .unwrap();
    let result = json(output, 0);
    let unit = fs::read_to_string(f.home().join(".config/systemd/user/troll.service")).unwrap();
    let home = f.home();
    let home = home.display();
    assert!(unit.contains(&format!("Environment=\"XDG_CONFIG_HOME={home}/.config\"\n")));
    assert!(unit.contains(&format!(
        "Environment=\"XDG_STATE_HOME={home}/.local/state\"\n"
    )));
    assert!(result.get("note").is_none());
}

#[cfg(target_os = "linux")]
#[test]
fn setup_service_escapes_controls_in_environment_assignments() {
    let f = Fixture::new();
    let state = f.root().join("state\twith\ncontrols\x1b\u{85}");
    let output = f
        .command(&["setup", "service", "--json"])
        .env("XDG_STATE_HOME", &state)
        .output()
        .unwrap();
    assert_eq!(json(output, 0)["status"], "written");
    let unit = fs::read_to_string(f.unit()).unwrap();
    assert_eq!(
        unit.lines()
            .find(|line| line.starts_with("Environment=\"XDG_STATE_HOME=")),
        Some(
            format!(
                r#"Environment="XDG_STATE_HOME={}/state\twith\ncontrols\x1b\xc2\x85""#,
                f.root().display()
            )
            .as_str()
        ),
    );
}

#[cfg(target_os = "linux")]
#[test]
fn setup_service_refuses_unrepresentable_xdg_homes_before_writing() {
    use std::os::unix::ffi::OsStrExt;

    let f = Fixture::new();
    for state in [
        "state-\u{fdd0}".as_ref(),
        std::ffi::OsStr::from_bytes(b"state-\xff"),
    ] {
        let output = f
            .command(&["setup", "service", "--json"])
            .env("XDG_STATE_HOME", f.root().join(state))
            .output()
            .unwrap();
        let result = json(output, 1);
        assert_eq!(result["error"]["kind"], "SetupIo");
        assert!(
            result["error"]["message"]
                .as_str()
                .unwrap()
                .contains("XDG_STATE_HOME")
        );
        assert!(!f.unit().exists());
    }
}

#[cfg(target_os = "linux")]
#[test]
fn setup_service_refuses_an_unloadable_executable_path_before_writing() {
    let f = Fixture::new();
    for name in ["troll's bin", "troll*bin"] {
        let binary = f.root().join(name);
        fs::copy(env!("CARGO_BIN_EXE_troll"), &binary).unwrap();
        let mut command = Command::new(binary);
        command
            .args(["setup", "service", "--json"])
            .env("HOME", f.home())
            .env("XDG_CONFIG_HOME", f.xdg_config())
            .env_remove("XDG_STATE_HOME");
        // A concurrent fork may briefly inherit the writable copy descriptor.
        let mut retries = 10;
        let output = loop {
            match command.output() {
                Err(error)
                    if error.kind() == std::io::ErrorKind::ExecutableFileBusy && retries > 0 =>
                {
                    retries -= 1;
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                result => break result.unwrap(),
            }
        };
        let result = json(output, 3);
        assert_eq!(result["error"]["kind"], "InvalidExecutablePath");
        let hint = result["error"]["message"]
            .as_str()
            .unwrap()
            .split_once("install troll under a plain path")
            .unwrap()
            .1;
        for rejected in ["quotes", "backslash", "control characters", "*", "?", "["] {
            assert!(hint.contains(rejected), "{hint}");
        }
        assert!(!f.unit().exists());
    }
}

#[cfg(target_os = "linux")]
#[test]
fn setup_service_keeps_an_identical_link_and_force_replaces_only_the_link() {
    use std::os::unix::fs::symlink;

    let f = Fixture::new();
    let unit = f.unit();
    assert_eq!(
        json(f.run(&["setup", "service", "--json"]), 0)["status"],
        "written"
    );
    let contents = fs::read(&unit).unwrap();
    let target = f.root().join("linked.service");
    fs::rename(&unit, &target).unwrap();
    symlink(&target, &unit).unwrap();

    let unchanged = json(f.run(&["setup", "service", "--force", "--json"]), 0);
    assert_eq!(unchanged["status"], "unchanged");
    assert!(unit.is_symlink());

    fs::write(&target, "locally edited\n").unwrap();
    let forced = json(f.run(&["setup", "service", "--force", "--json"]), 0);
    assert_eq!(forced["status"], "written");
    assert!(!unit.is_symlink());
    assert_eq!(fs::read(&unit).unwrap(), contents);
    assert_eq!(fs::read_to_string(target).unwrap(), "locally edited\n");
}

#[cfg(target_os = "linux")]
#[test]
fn setup_service_pins_fallback_environment_assignments_for_relative_xdg_homes() {
    let f = Fixture::new();
    let output = f
        .command(&["setup", "service", "--json"])
        .env("XDG_CONFIG_HOME", "relative")
        .env("XDG_STATE_HOME", "relative")
        .output()
        .unwrap();
    let result = json(output, 0);
    let unit = f.home().join(".config/systemd/user/troll.service");
    assert_eq!(result["path"], unit.to_str().unwrap());
    let contents = fs::read_to_string(unit).unwrap();
    let home = f.home();
    let home = home.display();
    assert!(contents.contains(&format!("Environment=\"XDG_CONFIG_HOME={home}/.config\"\n")));
    assert!(contents.contains(&format!(
        "Environment=\"XDG_STATE_HOME={home}/.local/state\"\n"
    )));
    assert!(
        result["note"]
            .as_str()
            .unwrap()
            .contains("~/.config/systemd/user")
    );
    assert!(!f.xdg_config().exists());
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
#[test]
fn setup_service_reports_unsupported() {
    let f = Fixture::new();
    let result = json(f.run(&["setup", "service", "--json"]), 1);
    assert_eq!(result["error"]["kind"], "Unsupported");
    assert!(!f.xdg_config().exists());
}

#[test]
fn wizard_vendoring_is_pinned_and_has_no_cargo_dependency() {
    let manifest = include_str!("../Cargo.toml");
    assert!(!manifest.contains("setup-wizard") && !manifest.contains("setup_wizard"));
    let workspace = include_str!("../../../Cargo.toml");
    assert!(!workspace.contains("setup-wizard") && !workspace.contains("setup_wizard"));

    let provenance = include_str!("../vendor/setup-wizard/PROVENANCE.md");
    assert!(provenance.contains("v0.1.4"));
    assert!(provenance.contains("34f929fcb2994c237601dda0218f04819a7a0619"));
}

#[cfg(unix)]
#[test]
fn plugin_setup_installs_is_idempotent_and_requires_force() {
    for host in ["claude", "codex"] {
        let f = Fixture::new();
        let dir = f.root().join("xdg-data/troll/plugins").join(host);
        let first = json(f.run(&["setup", host, "--json"]), 0);
        assert_eq!(first["directory"], dir.to_str().unwrap());
        let files = first["files"].as_array().unwrap();
        assert_eq!(files.len(), 5);
        assert!(
            files
                .iter()
                .all(|f| f["status"] == "written"
                    && Path::new(f["path"].as_str().unwrap()).is_file())
        );
        assert_eq!(
            first["next_commands"][0],
            format!("{host} plugin marketplace add '{}'", dir.display())
        );
        let expected = if host == "claude" {
            "claude plugin install troll@troll-local --scope user"
        } else {
            "codex plugin add troll@troll-local"
        };
        assert_eq!(first["next_commands"][1], expected);
        let again = json(f.run(&["setup", host, "--json"]), 0);
        assert!(
            again["files"]
                .as_array()
                .unwrap()
                .iter()
                .all(|f| f["status"] == "unchanged")
        );
        let path = PathBuf::from(files[0]["path"].as_str().unwrap());
        let original = std::fs::read(&path).unwrap();
        std::fs::write(&path, "edited").unwrap();
        assert_eq!(
            json(f.run(&["setup", host, "--json"]), 3)["error"]["kind"],
            "PluginExists"
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"edited");
        let forced = json(f.run(&["setup", host, "--force", "--json"]), 0);
        assert_eq!(forced["files"][0]["status"], "written");
        assert_eq!(std::fs::read(path).unwrap(), original);
    }
}

#[cfg(unix)]
#[test]
fn plugin_setup_uses_home_when_data_home_is_relative() {
    let f = Fixture::new();
    let result = json(
        f.command(&["setup", "claude", "--json"])
            .env("XDG_DATA_HOME", "relative")
            .output()
            .unwrap(),
        0,
    );
    #[cfg(target_os = "macos")]
    let expected = f
        .home()
        .join("Library/Application Support/troll/plugins/claude");
    #[cfg(not(target_os = "macos"))]
    let expected = f.home().join(".local/share/troll/plugins/claude");
    assert_eq!(result["directory"], expected.to_str().unwrap());
}
