use std::{
    cell::Cell,
    collections::VecDeque,
    fs,
    os::unix::{
        fs::{PermissionsExt, symlink},
        process::ExitStatusExt,
    },
    process::ExitStatus,
    sync::mpsc,
    thread,
    time::Duration,
};

use troll_core::{
    Clock, DEFAULT_BIND, DEFAULT_LEASE_RANGE, Lease, OperationError, Refused, Store, add_zone,
    claim,
};

use crate::test_support::TempDir;

use super::*;

const TCP_HEADER: &str =
    "  sl  local_address rem_address st tx_queue rx_queue tr tm->when retrnsmt uid timeout inode\n";
const BOOT_ID: &str = "12345678-1234-4321-9876-123456789abc";

struct Fixture {
    dir: TempDir,
}

impl Fixture {
    fn new() -> Self {
        let fixture = Self {
            dir: TempDir::new(),
        };
        fs::create_dir_all(fixture.dir.path().join("proc/net")).unwrap();
        fixture.listeners(&[]);
        fixture
    }

    fn home(&self) -> PathBuf {
        self.dir.path().join("config/troll")
    }

    fn config(&self) -> PathBuf {
        self.home().join("config.toml")
    }

    fn unit(&self) -> PathBuf {
        self.dir.path().join("config/systemd/user/troll.service")
    }

    fn state(&self) -> PathBuf {
        self.dir.path().join("state/troll")
    }

    fn init(&self) -> Init<'static> {
        Init {
            config_home: self.home(),
            state_home: self.state(),
            probe: SystemProbe::with_proc_root(self.dir.path().join("proc")),
            read_range: &|| Ok(Some(32768..=60999)),
            yes: false,
            service: false,
            after_config_check: &|| {},
            fail_registry_sync: false,
        }
    }

    fn write_config(&self, text: &str) {
        fs::create_dir_all(self.home()).unwrap();
        fs::write(self.config(), text).unwrap();
    }

    fn claim(&self, port: u16, project: &str, service: &str, role: Role) -> Permanent {
        fs::create_dir_all(self.home()).unwrap();
        claim(
            &Store::new(self.home()),
            &SystemClock,
            ClaimRequest {
                port,
                protocol: troll_core::Protocol::Tcp,
                bind: None,
                project: project.into(),
                service: service.into(),
                claimed_by: "fixture".into(),
                role,
                container: None,
                used_by: None,
                web: None,
                component: None,
            },
        )
        .unwrap()
    }

    fn zone(&self, label: &str, ports: &str, enabled: bool) -> Zone {
        fs::create_dir_all(self.home()).unwrap();
        add_zone(
            &Store::new(self.home()),
            Zone {
                label: label.into(),
                reason: None,
                ports: vec![ports.into()],
                protocol: None,
                enabled,
            },
        )
        .unwrap()
        .zone
    }

    fn listeners(&self, ports: &[u16]) {
        let mut tcp = TCP_HEADER.to_owned();
        for (i, port) in ports.iter().enumerate() {
            let inode = 12345 + i;
            tcp.push_str(&format!(
                " {i}: 0100007F:{port:04X} 00000000:0000 0A 00000000:00000000 00:00000000 00000000 1000 0 {inode}\n"
            ));
        }
        fs::write(self.dir.path().join("proc/net/tcp"), tcp).unwrap();
    }

    fn process(&self, pid: u32, name: &str) -> PathBuf {
        let process = self.dir.path().join("proc").join(pid.to_string());
        fs::create_dir_all(&process).unwrap();
        // Include numeric fields 4 through 22, ending with the process start time.
        fs::write(
            process.join("stat"),
            format!("{pid} ({name}) S {}1\n", "0 ".repeat(18)),
        )
        .unwrap();
        process
    }

    fn listener_owner(&self, name: &str, exe: Option<&Path>) {
        let process = self.process(42, name);
        fs::create_dir_all(process.join("fd")).unwrap();
        fs::write(process.join("comm"), format!("{name}\n")).unwrap();
        symlink("socket:[12345]", process.join("fd/3")).unwrap();
        if let Some(exe) = exe {
            symlink(exe, process.join("exe")).unwrap();
        }
    }

    fn service_status(&self, port: u16, pid: u32, start_time: u64, boot_id: &str) {
        self.service_status_for(port, pid, start_time, boot_id, Some(&self.home()));
    }

    fn service_status_for(
        &self,
        port: u16,
        pid: u32,
        start_time: u64,
        boot_id: &str,
        registry_home: Option<&Path>,
    ) {
        let kernel_random = self.dir.path().join("proc/sys/kernel/random");
        fs::create_dir_all(&kernel_random).unwrap();
        fs::write(kernel_random.join("boot_id"), BOOT_ID).unwrap();
        fs::create_dir_all(self.state()).unwrap();
        let mut status = serde_json::json!({
            "schema": 1, "port": port, "pid": pid, "start_time": start_time, "boot_id": boot_id,
        });
        if let Some(home) = registry_home {
            status["registry_home"] = serde_json::json!(home);
        }
        fs::write(self.state().join("serve.status"), status.to_string()).unwrap();
    }
}

#[derive(Clone, Copy)]
enum Answer {
    Yes,
    No,
    Default,
    Text(&'static str),
}

use Answer::{Default, No, Text, Yes};

struct Script<'a> {
    answers: VecDeque<(&'static str, Answer)>,
    seen: Vec<(String, String)>,
    on_summary: Option<Box<dyn FnOnce() + 'a>>,
}

impl Script<'_> {
    fn new(answers: impl IntoIterator<Item = (&'static str, Answer)>) -> Self {
        Self {
            answers: answers.into_iter().collect(),
            seen: Vec::new(),
            on_summary: None,
        }
    }

    fn answer(&mut self, title: &str, detail: &str) -> Answer {
        let (expected, answer) = self.answers.pop_front().expect("unexpected prompt");
        assert_eq!(title, expected);
        self.seen.push((title.to_owned(), detail.to_owned()));
        if title == "Summary"
            && let Some(action) = self.on_summary.take()
        {
            action();
        }
        answer
    }

    fn detail(&self, title: &str) -> &str {
        self.seen
            .iter()
            .find(|(step, _)| step == title)
            .unwrap()
            .1
            .as_str()
    }
}

impl Prompter for Script<'_> {
    fn ask_text(&mut self, title: &str, detail: &str, default: &str) -> io::Result<Option<String>> {
        match self.answer(title, detail) {
            Default => Ok(Some(default.to_owned())),
            Text(text) => Ok(Some(text.into())),
            _ => panic!("expected a text prompt"),
        }
    }

    fn confirm_with_default(
        &mut self,
        title: &str,
        detail: &str,
        default: bool,
    ) -> io::Result<bool> {
        match self.answer(title, detail) {
            Yes => Ok(true),
            No => Ok(false),
            Default => Ok(default),
            _ => panic!("expected a confirmation"),
        }
    }
}

#[derive(Default)]
struct Runner {
    calls: Vec<Vec<String>>,
    statuses: VecDeque<io::Result<ExitStatus>>,
}

impl Systemctl for Runner {
    #[cfg(target_os = "linux")]
    fn verify_unit(&mut self, _: &str, _: &str) -> io::Result<()> {
        Ok(())
    }

    fn run(&mut self, args: &[&str]) -> io::Result<ExitStatus> {
        self.calls
            .push(args.iter().map(|arg| (*arg).to_owned()).collect());
        self.statuses
            .pop_front()
            .expect("unexpected systemctl invocation")
    }
}

#[test]
fn init_writes_private_config_and_first_service_claim() {
    let f = Fixture::new();
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Default),
        ("Well-known ports", Default),
        ("Background service", No),
        ("Summary", Yes),
    ]);
    let mut runner = Runner::default();
    let result = f.init().run(&mut script, &mut runner).unwrap();
    assert!(script.answers.is_empty());
    assert!(
        script
            .detail("Registry home")
            .contains(f.state().to_str().unwrap())
    );
    assert_eq!(result.config.status, "written");
    assert!(!result.cancelled);
    let text = fs::read_to_string(f.config()).unwrap();
    assert!(!text.contains("app_range"));
    let config = Config::parse(&f.home(), &text, None).unwrap();
    assert_eq!(config.policy.lease_range, DEFAULT_LEASE_RANGE);
    let port = config.service_port.unwrap();
    assert_eq!(port, 7201);
    let claim = result.claim.unwrap();
    assert_eq!(claim.status, "created");
    assert_eq!((claim.entry.port, claim.entry.bind), (port, DEFAULT_BIND));
    assert_eq!(
        (claim.entry.project.as_str(), claim.entry.service.as_str()),
        ("troll", "troll serve")
    );
    assert_eq!(claim.entry.role, Role::Service);
    let registry = Store::new(f.home()).load().unwrap();
    assert_eq!(registry.permanent, [claim.entry]);
    assert!(registry.lease.is_empty());
    let zone = result.zone.unwrap();
    assert!(zone.conflicts.is_empty());
    assert_eq!(zone.zone.label, "well-known");
    assert_eq!(zone.zone.reason.as_deref(), Some("system ports"));
    assert_eq!(zone.zone.ports, ["0-1023"]);
    assert!(zone.zone.enabled);
    assert_eq!(registry.zone, [zone.zone]);
    assert!(
        script
            .detail("Summary")
            .contains("add well-known (ports 0-1023)")
    );

    assert_eq!(
        fs::metadata(f.config()).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(!f.unit().exists());
    assert!(runner.calls.is_empty());
}

#[test]
fn cancelling_summary_leaves_a_missing_home_absent() {
    let f = Fixture::new();
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Default),
        ("Well-known ports", Default),
        ("Background service", Yes),
        ("Enable the service now", Yes),
        ("Summary", No),
    ]);
    let mut runner = Runner::default();
    let result = f.init().run(&mut script, &mut runner).unwrap();
    assert!(result.cancelled);
    assert!(script.answers.is_empty());
    assert!(!f.home().parent().unwrap().exists());
    assert!(!f.state().exists());
    assert!(!f.unit().exists());
    assert!(runner.calls.is_empty());
}

#[test]
fn init_refuses_invalid_or_ephemeral_lease_ranges_before_writing() {
    for (range, diagnostic) in [
        ("", "FIRST-LAST"),
        ("9000-", "FIRST-LAST"),
        ("9001-9000", "at least one port"),
        ("1023-9000", "1024"),
        ("32000-32768", "ephemeral range"),
        ("19999-20020", "app range"),
    ] {
        let f = Fixture::new();
        let mut script = Script::new([("Registry home", Yes), ("Lease range", Text(range))]);
        let error = f
            .init()
            .run(&mut script, &mut Runner::default())
            .err()
            .unwrap();
        assert_eq!(error.kind_and_code(), ("InvalidRequest", 2), "{range}");
        assert!(error.to_string().contains(diagnostic), "{error}");
        assert!(!f.home().exists());
    }
}

#[test]
fn init_refuses_unreadable_ephemeral_range_as_lease_does() {
    let f = Fixture::new();
    let mut init = f.init();
    init.read_range = &|| Err(ProbeError::new("fixture range unreadable"));
    let mut script = Script::new([("Registry home", Yes)]);
    let error = init.run(&mut script, &mut Runner::default()).err().unwrap();
    assert_eq!(error.kind_and_code(), ("EphemeralRange", 1));
    assert!(error.to_string().contains("fixture range unreadable"));
    assert!(!f.home().exists());
}

#[test]
fn init_refuses_an_incomplete_listener_report_before_proposing_a_service_port() {
    let f = Fixture::new();
    fs::write(
        f.dir.path().join("proc/net/tcp"),
        format!("{TCP_HEADER} 0: unreadable 00000000:0000 0A\n"),
    )
    .unwrap();
    let mut script = Script::new([("Registry home", Yes), ("Lease range", Default)]);
    let error = f
        .init()
        .run(&mut script, &mut Runner::default())
        .err()
        .unwrap();
    assert_eq!(error.kind_and_code(), ("Probe", 1));
    assert!(error.to_string().contains("listener scan was incomplete"));
    assert!(!f.config().exists());
    assert!(!f.home().join("registry.toml").exists());
}

#[test]
fn init_skips_a_claimed_default_service_port() {
    let f = Fixture::new();
    f.claim(7201, "other", "monitor", Role::App);
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Default),
        ("Well-known ports", Default),
        ("Background service", No),
        ("Summary", Yes),
    ]);
    let result = f.init().run(&mut script, &mut Runner::default()).unwrap();
    assert_eq!(result.claim.unwrap().entry.port, 7202);
}

#[test]
fn init_skips_a_listening_default_service_port() {
    let f = Fixture::new();
    f.listeners(&[7201]);
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Default),
        ("Well-known ports", Default),
        ("Background service", No),
        ("Summary", Yes),
    ]);
    let result = f.init().run(&mut script, &mut Runner::default()).unwrap();
    assert_eq!(result.claim.unwrap().entry.port, 7202);
}

#[test]
fn init_skips_claimed_and_listening_ports_in_its_proposal() {
    let f = Fixture::new();
    let existing = f.claim(7201, "other", "monitor", Role::App);
    f.listeners(&[7202]);
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Text("7203-7204")),
        ("Service port", Default),
        ("Well-known ports", Default),
        ("Background service", No),
        ("Summary", Yes),
    ]);
    let mut init = f.init();
    init.read_range = &|| Ok(Some(7205..=7206));
    let result = init.run(&mut script, &mut Runner::default()).unwrap();
    assert_eq!(result.claim.unwrap().entry.port, 7207);
    assert_eq!(Store::new(f.home()).load().unwrap().permanent[0], existing);
}

#[test]
fn init_refuses_an_explicit_taken_or_out_of_range_service_port() {
    let f = Fixture::new();
    let existing = f.claim(8124, "other", "monitor", Role::App);
    f.listeners(&[8125]);
    for (port, kind, code) in [
        ("8124", "PortTaken", 3),
        ("8125", "PortTaken", 3),
        ("20000", "InvalidRequest", 2),
        ("32768", "InvalidRequest", 2),
        ("0", "InvalidRequest", 2),
    ] {
        let mut script = Script::new([
            ("Registry home", Yes),
            ("Lease range", Default),
            ("Service port", Text(port)),
        ]);
        let error = f
            .init()
            .run(&mut script, &mut Runner::default())
            .err()
            .unwrap();
        assert_eq!(error.kind_and_code(), (kind, code), "{port}");
        assert!(!f.config().exists());
    }
    assert_eq!(Store::new(f.home()).load().unwrap().permanent, [existing]);
}

#[test]
fn init_yes_keeps_existing_config_without_a_probe_or_claim() {
    let f = Fixture::new();
    let text = "# deliberately unreadable by this troll\nfuture_option = true\n";
    f.write_config(text);
    let mut init = f.init();
    init.yes = true;
    init.read_range = &|| panic!("existing config must not require a probe");
    let result = init
        .run(&mut Script::new([]), &mut Runner::default())
        .unwrap();
    assert_eq!(result.config.status, "kept");
    assert!(!result.cancelled);
    assert!(result.claim.is_none());
    assert_eq!(fs::read_to_string(f.config()).unwrap(), text);
    assert!(!f.home().join("registry.lock").exists());
}

#[test]
fn interactive_config_replacement_shows_changes_and_preserves_other_settings() {
    let f = Fixture::new();
    let text = "\
# Local settings
registry_home = 'separate'
lease_range = [22000, 22499]
lease_default = '15m'
lease_max = '1d'
sweep_interval = '10m'
project_roots = ['../my projects', '/opt/work']
third_party = [\"docker-\\\"x\\u007F\"]
service_port = 8123
";
    f.write_config(text);
    let mut runner = Runner::default();
    for confirmation in [No, Yes] {
        let mut script = Script::new([
            ("Registry home", Yes),
            ("Lease range", Text("23000-24000")),
            ("Service port", Text("8150")),
            ("Well-known ports", Default),
            ("Background service", No),
            ("Replace existing config.toml", confirmation),
        ]);
        if matches!(confirmation, Yes) {
            script.answers.push_back(("Summary", Yes));
        }
        let result = f.init().run(&mut script, &mut runner).unwrap();
        let diff = script.detail("Replace existing config.toml");
        assert!(diff.contains("- lease_range = [22000, 22499]"));
        assert!(diff.contains("+ lease_range = [23000, 24000]"));
        assert!(diff.contains("- service_port = 8123"));
        assert!(diff.contains("+ service_port = 8150"));
        if matches!(confirmation, No) {
            assert!(result.cancelled);
            assert_eq!(result.config.status, "kept");
            assert_eq!(fs::read_to_string(f.config()).unwrap(), text);
            assert!(!f.home().join("separate").exists());
        } else {
            let backup = result.config.backup.as_ref().unwrap();
            assert_eq!(fs::read_to_string(backup).unwrap(), text);
            let updated = fs::read_to_string(f.config()).unwrap();
            let before = Config::parse(&f.home(), text, None).unwrap();
            let after = Config::parse(&f.home(), &updated, None).unwrap();
            assert_eq!(after.service_port, Some(8150));
            assert_eq!(after.policy.lease_range, 23000..=24000);
            assert_eq!(after.policy.lease_default, before.policy.lease_default);
            assert_eq!(after.policy.lease_max, before.policy.lease_max);
            assert_eq!(after.sweep_interval, before.sweep_interval);
            assert_eq!(after.registry_home, before.registry_home);
            assert_eq!(after.third_party, before.third_party);
            assert_eq!(after.project_roots, before.project_roots);
            assert_eq!(
                Store::new(after.registry_home)
                    .load()
                    .unwrap()
                    .permanent
                    .len(),
                1
            );
        }
    }
    assert!(runner.calls.is_empty());
}

#[test]
fn init_reuses_its_own_service_claim_on_retry() {
    let f = Fixture::new();
    let claim = f.claim(9001, "troll", "troll serve", Role::Service);
    let registry_path = f.home().join("registry.toml");
    let before = fs::read(&registry_path).unwrap();
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Default),
        ("Well-known ports", No),
        ("Background service", No),
        ("Summary", Yes),
    ]);
    let result = f.init().run(&mut script, &mut Runner::default()).unwrap();
    assert!(result.zone.is_none());
    assert!(Store::new(f.home()).load().unwrap().zone.is_empty());
    let reused = result.claim.unwrap();
    assert_eq!(reused.entry, claim);
    assert_eq!(reused.status, "reused");
    assert_eq!(fs::read(registry_path).unwrap(), before);
    assert!(!f.home().join("registry.toml.bak").exists());
}

#[test]
fn init_keeps_the_port_of_its_running_service_with_matching_status() {
    for (configured, owner, owner_exe, aliased_home) in [
        (true, "troll", None, false),
        (
            true,
            "troll-dev",
            Some(Path::new("/opt/troll-dev (deleted)")),
            false,
        ),
        (false, "troll", None, false),
        (true, "troll", None, true),
    ] {
        let f = Fixture::new();
        let claim = f.claim(8234, "troll", "troll serve", Role::Service);
        if aliased_home {
            symlink(f.home(), f.home().with_file_name("alias")).unwrap();
            f.write_config("service_port = 8234\nregistry_home = '../alias'\n");
        } else if configured {
            f.write_config("service_port = 8234\n");
        }
        f.listeners(&[8234]);
        f.listener_owner(owner, owner_exe);
        f.service_status_for(
            8234,
            42,
            1,
            BOOT_ID,
            Some(&f.home().canonicalize().unwrap()),
        );
        let mut script = Script::new([
            ("Registry home", Yes),
            ("Lease range", Default),
            ("Service port", Default),
            ("Well-known ports", Default),
            ("Background service", No),
            ("Summary", Yes),
        ]);
        let result = f.init().run(&mut script, &mut Runner::default()).unwrap();
        assert_eq!(
            result.config.status,
            if configured { "kept" } else { "written" }
        );
        assert_eq!(result.claim.as_ref().unwrap().status, "reused");
        assert_eq!(Store::new(f.home()).load().unwrap().permanent, [claim]);
        assert_eq!(
            Config::parse(&f.home(), &fs::read_to_string(f.config()).unwrap(), None)
                .unwrap()
                .service_port,
            Some(8234)
        );
        assert!(
            script
                .detail("Summary")
                .contains("running service keeps serving")
        );
        let mut human = Vec::new();
        result.write_human(&mut human).unwrap();
        assert!(
            String::from_utf8(human)
                .unwrap()
                .contains("running service keeps serving")
        );
    }
}

#[test]
fn init_refuses_listeners_without_a_matching_status_owner_and_claim() {
    for (claimed, ports, status) in [
        (true, &[8234][..], None),
        (true, &[8234][..], Some((8235, 42, 1, BOOT_ID))),
        (true, &[8234][..], Some((8234, 43, 1, BOOT_ID))),
        (true, &[8234][..], Some((8234, 42, 2, BOOT_ID))),
        (true, &[8234][..], Some((8234, 42, 1, "other-boot"))),
        (false, &[8234][..], Some((8234, 42, 1, BOOT_ID))),
        (true, &[8234, 8234][..], Some((8234, 42, 1, BOOT_ID))),
    ] {
        let f = Fixture::new();
        f.write_config("service_port = 8234\n");
        if claimed {
            f.claim(8234, "troll", "troll serve", Role::Service);
        }
        f.listeners(ports);
        f.listener_owner("troll", None);
        if let Some((port, pid, start_time, boot_id)) = status {
            if pid != 42 {
                f.process(pid, "troll");
            }
            if port != 8234 {
                f.claim(port, "troll", "troll serve", Role::Service);
            }
            f.service_status(port, pid, start_time, boot_id);
        }
        let mut script = Script::new([
            ("Registry home", Yes),
            ("Lease range", Default),
            ("Service port", Text("8234")),
        ]);
        assert!(matches!(
            f.init().run(&mut script, &mut Runner::default()),
            Err(CliError::ServicePortListening(8234))
        ));
    }
}

#[test]
fn init_refuses_an_old_service_at_the_configured_port_or_service_claim() {
    for (config, has_service_claim) in [
        ("service_port = 8234\n", false),
        ("service_port = 8123\n", true),
    ] {
        for yes in [false, true] {
            let f = Fixture::new();
            f.write_config(config);
            if has_service_claim {
                f.claim(8234, "troll", "troll serve", Role::Service);
            } else {
                f.claim(8124, "demo", "web", Role::App);
            }
            f.listeners(&[8234]);
            f.listener_owner("troll", None);
            f.service_status_for(8234, 42, 1, BOOT_ID, None);
            let registry = f.home().join("registry.toml");
            let before = fs::read(&registry).unwrap();
            let unit = Unit::for_homes(&f.home(), &f.state()).unwrap();
            unit.install(false).unwrap();
            let unit_before = fs::read(f.unit()).unwrap();

            let mut init = f.init();
            init.yes = yes;
            init.service = yes;
            let mut script = Script::new([
                ("Registry home", Yes),
                ("Lease range", Text("21000-24999")),
                ("Service port", Default),
                ("Well-known ports", Default),
                ("Background service", Yes),
                ("Enable the service now", Yes),
                ("Replace existing config.toml", Yes),
                ("Summary", Yes),
            ]);
            let mut runner = Runner::default();
            let error = init.run(&mut script, &mut runner).err().unwrap();

            assert_unknown_service(error, 8234);
            assert_eq!(fs::read(f.config()).unwrap(), config.as_bytes());
            assert_eq!(fs::read(&registry).unwrap(), before);
            assert_eq!(fs::read(f.unit()).unwrap(), unit_before);
            assert!(runner.calls.is_empty());
        }
    }
}

#[test]
fn init_refuses_an_old_service_detected_at_port_selection_or_apply() {
    for (running_port, appears_at_summary) in [(8234, false), (8234, true), (8123, true)] {
        let f = Fixture::new();
        let config = "service_port = 8123\n";
        f.write_config(config);
        f.claim(8123, "troll", "troll serve", Role::Service);
        let registry = f.home().join("registry.toml");
        let before = fs::read(&registry).unwrap();
        let unit = Unit::for_homes(&f.home(), &f.state()).unwrap();
        unit.install(false).unwrap();
        let unit_before = fs::read(f.unit()).unwrap();
        let publish_status = || {
            f.listeners(&[running_port]);
            f.listener_owner("troll", None);
            f.service_status_for(running_port, 42, 1, BOOT_ID, None);
        };
        let mut script = Script::new([
            ("Registry home", Yes),
            ("Lease range", Default),
            ("Service port", Text("8234")),
            ("Well-known ports", Default),
            ("Background service", Yes),
            ("Enable the service now", Yes),
            ("Replace existing config.toml", Yes),
            ("Summary", Yes),
        ]);
        if appears_at_summary {
            script.on_summary = Some(Box::new(publish_status));
        } else {
            publish_status();
        }

        let mut runner = Runner::default();
        let error = f.init().run(&mut script, &mut runner).err().unwrap();

        assert_unknown_service(error, running_port);
        assert_eq!(script.seen.len(), if appears_at_summary { 8 } else { 3 });
        assert_eq!(fs::read(f.config()).unwrap(), config.as_bytes());
        assert_eq!(fs::read(&registry).unwrap(), before);
        assert_eq!(fs::read(f.unit()).unwrap(), unit_before);
        assert!(runner.calls.is_empty());
    }
}

#[test]
fn old_service_appearing_at_confirmation_leaves_fresh_home_absent() {
    let f = Fixture::new();
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Text("8234")),
        ("Well-known ports", Default),
        ("Background service", No),
        ("Summary", Yes),
    ]);
    script.on_summary = Some(Box::new(|| {
        f.listeners(&[8234]);
        f.listener_owner("troll", None);
        f.service_status_for(8234, 42, 1, BOOT_ID, None);
    }));
    let error = f
        .init()
        .run(&mut script, &mut Runner::default())
        .err()
        .unwrap();
    assert_unknown_service(error, 8234);
    assert!(!f.home().exists());
}

#[test]
fn init_refuses_an_old_service_when_no_port_or_claim_is_set() {
    for yes in [false, true] {
        let f = Fixture::new();
        let config = "lease_default = '2h'\n";
        f.write_config(config);
        f.listeners(&[8234]);
        f.listener_owner("troll", None);
        f.service_status_for(8234, 42, 1, BOOT_ID, None);
        let mut script = Script::new([
            ("Registry home", Yes),
            ("Lease range", Text("21000-24999")),
            ("Service port", Default),
            ("Well-known ports", Default),
            ("Background service", Yes),
            ("Enable the service now", Yes),
            ("Replace existing config.toml", Yes),
            ("Summary", Yes),
        ]);

        let mut init = f.init();
        init.yes = yes;
        init.service = yes;
        let mut runner = Runner::default();
        let error = init.run(&mut script, &mut runner).err().unwrap();

        assert_unknown_service(error, 8234);
        assert_eq!(fs::read(f.config()).unwrap(), config.as_bytes());
        assert!(!f.home().join("registry.toml").exists());
        assert!(!f.unit().exists());
        assert!(runner.calls.is_empty());
    }
}

fn assert_unknown_service(error: CliError, port: u16) {
    assert_eq!(
        error.kind_and_code(),
        ("ServiceIdentityUnknown", 3),
        "{error}"
    );
    assert_eq!(
        error.to_string(),
        format!(
            "a troll service started by an earlier version is running on port {port} (pid 42); in a terminal, stop that process (with `systemctl --user stop troll.service` if it runs as the installed unit), run `troll init` and enter port {port} at the service port prompt to keep it, then start the dashboard again with the upgraded troll; without a terminal, leave the process running and report this to the user"
        )
    );
}

#[test]
fn init_refuses_to_reuse_the_running_port_after_copying_and_switching_registries() {
    let f = Fixture::new();
    f.claim(8123, "troll", "troll serve", Role::Service);
    f.listeners(&[8123]);
    f.listener_owner("troll", None);
    f.service_status(8123, 42, 1, BOOT_ID);

    let copy = f.home().join("copy");
    fs::create_dir(&copy).unwrap();
    let source = f.home().join("registry.toml");
    let destination = copy.join("registry.toml");
    fs::copy(&source, &destination).unwrap();
    let before = fs::read(&source).unwrap();
    let config = "service_port = 8123\nregistry_home = 'copy'\n";
    f.write_config(config);

    let note = "a troll service for another registry is running on this port";
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Text("8123")),
    ]);
    let error = f
        .init()
        .run(&mut script, &mut Runner::default())
        .err()
        .unwrap();
    assert_eq!(error.kind_and_code(), ("PortTaken", 3));
    assert!(error.to_string().contains(note));
    assert!(script.detail("Service port").contains(note));
    assert_eq!(fs::read_to_string(f.config()).unwrap(), config);
    assert_eq!(fs::read(&source).unwrap(), before);
    assert_eq!(fs::read(&destination).unwrap(), before);

    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Default),
        ("Well-known ports", Default),
        ("Background service", No),
        ("Replace existing config.toml", Yes),
        ("Summary", Yes),
    ]);
    let result = f.init().run(&mut script, &mut Runner::default()).unwrap();
    let claim = result.claim.unwrap();
    assert_eq!(claim.status, "created");
    assert_eq!(claim.entry.port, 8124);
    assert_eq!(fs::read(&source).unwrap(), before);
    assert!(
        script
            .detail("Summary")
            .contains("keeps its startup settings")
    );
}

#[test]
fn init_checks_the_running_service_before_any_registry_claim_exists() {
    let f = Fixture::new();
    f.listeners(&[8123]);
    f.listener_owner("troll", None);
    let startup_home = f.dir.path().canonicalize().unwrap().join("config/troll");
    f.service_status_for(8123, 42, 1, BOOT_ID, Some(&startup_home));

    let answers = |range| {
        Script::new([
            ("Registry home", Yes),
            ("Lease range", range),
            ("Service port", Default),
            ("Well-known ports", Default),
            ("Background service", No),
            ("Summary", Yes),
        ])
    };
    let mut script = answers(Text("8100-8123"));
    let error = f
        .init()
        .run(&mut script, &mut Runner::default())
        .err()
        .unwrap();
    assert!(matches!(error, CliError::InvalidInit(ref message)
        if message.contains("running service port 8123") && message.contains("lease range")));
    assert_eq!(script.seen.len(), 2);
    assert!(!f.home().exists());

    let mut script = answers(Default);
    let result = f.init().run(&mut script, &mut Runner::default()).unwrap();
    let claim = result.claim.unwrap();
    assert_eq!(claim.status, "created");
    assert_eq!(claim.entry.port, 7201);
    assert!(script.detail("Summary").contains(
        "The running service on port 8123 keeps its startup settings until it is restarted."
    ));
}

#[test]
fn init_refuses_a_lease_range_containing_its_running_service_port() {
    let f = Fixture::new();
    let config = "service_port = 8234\n";
    f.write_config(config);
    let claim = f.claim(8234, "troll", "troll serve", Role::Service);
    f.listeners(&[8234]);
    f.listener_owner("troll", None);
    f.service_status(8234, 42, 1, BOOT_ID);
    let answers = || {
        Script::new([
            ("Registry home", Yes),
            ("Lease range", Text("8200-8250")),
            ("Service port", Text("8199")),
            ("Well-known ports", Default),
            ("Background service", No),
            ("Replace existing config.toml", Yes),
            ("Summary", Yes),
        ])
    };
    let mut script = answers();
    let error = f.init().run(&mut script, &mut Runner::default()).err();
    assert!(matches!(error, Some(CliError::InvalidInit(ref message))
        if message.contains("running service port 8234") && message.contains("lease range")));
    assert_eq!(script.seen.len(), 2);

    // The service can start while the user is reading the summary.
    fs::rename(f.state().join("serve.status"), f.state().join("pending")).unwrap();
    let mut script = answers();
    script.on_summary = Some(Box::new(|| {
        fs::rename(f.state().join("pending"), f.state().join("serve.status")).unwrap();
    }));
    let error = f.init().run(&mut script, &mut Runner::default()).err();
    assert!(matches!(error, Some(CliError::InvalidInit(ref message))
        if message.contains("running service port 8234") && message.contains("lease range")));
    assert_eq!(fs::read_to_string(f.config()).unwrap(), config);
    assert_eq!(Store::new(f.home()).load().unwrap().permanent, [claim]);
}

#[test]
fn init_summary_warns_that_a_running_service_keeps_its_startup_settings() {
    for (range, port) in [(Text("21000-24999"), Default), (Default, Text("8199"))] {
        let f = Fixture::new();
        f.write_config("service_port = 8234\n");
        f.claim(8234, "troll", "troll serve", Role::Service);
        f.listeners(&[8234]);
        f.listener_owner("troll", None);
        f.service_status(8234, 42, 1, BOOT_ID);
        let mut script = Script::new([
            ("Registry home", Yes),
            ("Lease range", range),
            ("Service port", port),
            ("Well-known ports", Default),
            ("Background service", No),
            ("Replace existing config.toml", Yes),
            ("Summary", No),
        ]);
        assert!(
            f.init()
                .run(&mut script, &mut Runner::default())
                .unwrap()
                .cancelled
        );
        assert!(script.detail("Summary").contains(
            "The running service on port 8234 keeps its startup settings until it is restarted."
        ));
    }
}

#[test]
fn init_wraps_from_unavailable_maximum_service_port_to_the_default_range() {
    let f = Fixture::new();
    f.write_config("service_port = 65535\nlease_range = [7201, 7202]\n");
    let existing = f.claim(7203, "other", "monitor", Role::App);
    f.listeners(&[65535, 7204]);
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Default),
        ("Well-known ports", Default),
        ("Background service", No),
        ("Replace existing config.toml", Yes),
        ("Summary", Yes),
    ]);
    let result = f.init().run(&mut script, &mut Runner::default()).unwrap();
    assert_eq!(result.claim.unwrap().entry.port, 7205);
    assert_eq!(Store::new(f.home()).load().unwrap().permanent[0], existing);
}

#[test]
fn exhausted_service_port_search_reports_the_default_lower_bound() {
    let f = Fixture::new();
    let config = Config::parse(
        &f.home(),
        "service_port = 65535\nlease_range = [7201, 32767]\napp_range = [7001, 7002]\n",
        None,
    )
    .unwrap();
    let registry = Registry::default();
    let ephemeral = 32768..=65535;
    let init = f.init();
    let ports = init
        .service_ports(&config, &registry, Some(&ephemeral))
        .unwrap();
    assert!(matches!(
        ports.suggest(config.service_port),
        Err(CliError::NoServicePort(7201))
    ));
}

#[test]
fn init_accepts_manual_port_when_the_automatic_search_is_exhausted() {
    let f = Fixture::new();
    f.write_config("service_port = 65535\nlease_range = [7201, 32767]\napp_range = [7001, 7002]\n");
    let mut init = f.init();
    init.read_range = &|| Ok(Some(32768..=65535));
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Text("7000")),
        ("Well-known ports", Default),
        ("Background service", No),
        ("Replace existing config.toml", Yes),
        ("Summary", Yes),
    ]);
    let result = init.run(&mut script, &mut Runner::default()).unwrap();
    assert_eq!(result.claim.unwrap().entry.port, 7000);
    let text = fs::read_to_string(f.config()).unwrap();
    let config = Config::parse(&f.home(), &text, Some(32768..=65535)).unwrap();
    assert_eq!(config.policy.app_range, 7001..=7002);
    assert!(
        script
            .detail("Service port")
            .contains("No automatic suggestion")
    );
}

#[test]
fn init_rechecks_registry_and_listeners_after_confirmation() {
    for competing_claim in [true, false] {
        let f = Fixture::new();
        let mut script = Script::new([
            ("Registry home", Yes),
            ("Lease range", Default),
            ("Service port", Text("8199")),
            ("Well-known ports", Default),
            ("Background service", No),
            ("Summary", Yes),
        ]);
        script.on_summary = Some(Box::new(|| {
            assert!(!f.home().exists());
            if competing_claim {
                f.claim(8199, "other", "monitor", Role::App);
            } else {
                f.listeners(&[8199]);
            }
        }));
        let error = f
            .init()
            .run(&mut script, &mut Runner::default())
            .err()
            .unwrap();
        assert_eq!(error.kind_and_code(), ("PortTaken", 3));
        assert!(!f.config().exists());
        let registry = Store::new(f.home()).load().unwrap();
        assert_eq!(registry.permanent.len(), usize::from(competing_claim));
        assert!(
            registry
                .permanent
                .iter()
                .all(|entry| entry.project == "other")
        );
    }
}

#[test]
fn init_preserves_config_changed_after_preview() {
    let f = Fixture::new();
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Default),
        ("Well-known ports", Default),
        ("Background service", No),
        ("Summary", Yes),
    ]);
    let edited = "service_port = 8899\n";
    script.on_summary = Some(Box::new(|| f.write_config(edited)));
    let error = f
        .init()
        .run(&mut script, &mut Runner::default())
        .err()
        .unwrap();
    assert_eq!(error.kind_and_code(), ("ConfigChanged", 3));
    assert_eq!(fs::read_to_string(f.config()).unwrap(), edited);
    assert!(!f.home().join("registry.toml").exists());
}

#[test]
fn init_preserves_config_changed_while_waiting_for_the_registry_lock() {
    let f = Fixture::new();
    let before = f.claim(8200, "existing", "monitor", Role::App);
    let lock = fs::File::open(f.home().join("registry.lock")).unwrap();
    let (ready, waiting) = mpsc::channel();
    let (finished, done) = mpsc::channel();
    let edited = "service_port = 8899\n";
    thread::scope(|scope| {
        let worker = scope.spawn(|| {
            let calls = Cell::new(0);
            let read_range = || {
                calls.set(calls.get() + 1);
                // The second read is after the preview comparison in commit,
                // immediately before trying the held registry lock.
                if calls.get() == 2 {
                    ready.send(()).unwrap();
                }
                Ok(Some(32768..=60999))
            };
            let mut init = f.init();
            init.read_range = &read_range;
            let mut script = Script::new([
                ("Registry home", Yes),
                ("Lease range", Default),
                ("Service port", Default),
                ("Well-known ports", Default),
                ("Background service", No),
                ("Summary", Yes),
            ]);
            script.on_summary = Some(Box::new(|| lock.lock().unwrap()));
            finished
                .send(init.run(&mut script, &mut Runner::default()))
                .unwrap();
        });
        let ready = waiting.recv_timeout(Duration::from_secs(2));
        let blocked = done.recv_timeout(Duration::from_millis(50));
        f.write_config(edited);
        lock.unlock().unwrap();
        ready.unwrap();
        assert!(matches!(blocked, Err(mpsc::RecvTimeoutError::Timeout)));
        worker.join().unwrap();
    });
    let error = done.recv().unwrap().err().unwrap();
    assert_eq!(error.kind_and_code(), ("ConfigChanged", 3));
    assert_eq!(fs::read_to_string(f.config()).unwrap(), edited);
    let registry = Store::new(f.home()).load().unwrap();
    assert_eq!(registry.permanent, [before]);
    assert!(registry.zone.is_empty());
    assert!(!f.home().join("registry.toml.bak").exists());
}

#[test]
fn init_preserves_editor_saves_after_the_final_config_check() {
    for existing in [true, false] {
        let f = Fixture::new();
        if existing {
            f.write_config("service_port = 8201\n");
        }
        let mut script = Script::new([
            ("Registry home", Yes),
            ("Lease range", Default),
            ("Service port", Text("8202")),
            ("Well-known ports", Default),
            ("Background service", No),
        ]);
        if existing {
            script
                .answers
                .push_back(("Replace existing config.toml", Yes));
        }
        script.answers.push_back(("Summary", Yes));
        let edited = "service_port = 8899\n";
        let save = || {
            let temp = f.home().join("editor-save");
            fs::write(&temp, edited).unwrap();
            fs::rename(temp, f.config()).unwrap();
        };
        let mut init = f.init();
        init.after_config_check = &save;
        let error = init.run(&mut script, &mut Runner::default()).err().unwrap();
        assert_eq!(error.kind_and_code(), ("SetupIo", 1));
        let message = error.to_string();
        assert!(
            message.contains("created the claim for port 8202"),
            "{message}"
        );
        assert!(message.contains("added zone \"well-known\""), "{message}");
        if existing {
            let backup = fs::read_dir(f.home())
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .find(|path| {
                    path.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with(".config.toml.previous-")
                })
                .unwrap();
            assert_eq!(fs::read_to_string(&backup).unwrap(), edited);
            assert!(message.contains(&format!("{backup:?}")), "{message}");
            assert!(
                fs::read_to_string(f.config())
                    .unwrap()
                    .contains("service_port = 8202")
            );
        } else {
            assert_eq!(fs::read_to_string(f.config()).unwrap(), edited);
            assert!(message.contains("appeared during init"), "{message}");
        }
    }
}

#[test]
fn init_refuses_to_displace_a_hand_managed_config_link_before_committing() {
    let f = Fixture::new();
    fs::create_dir_all(f.home()).unwrap();
    let target = f.home().join("managed.toml");
    let text = "service_port = 8201\n";
    fs::write(&target, text).unwrap();
    symlink("managed.toml", f.config()).unwrap();
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Text("8202")),
        ("Well-known ports", Default),
        ("Background service", No),
        ("Replace existing config.toml", Yes),
        ("Summary", Yes),
    ]);
    let error = f
        .init()
        .run(&mut script, &mut Runner::default())
        .err()
        .unwrap();
    assert!(matches!(error, CliError::InvalidInit(_)));
    assert!(f.config().is_symlink());
    assert_eq!(fs::read_to_string(target).unwrap(), text);
    assert!(!f.home().join("registry.toml").exists());
}

#[test]
fn init_reports_committed_claim_and_zone_when_registry_sync_fails() {
    let f = Fixture::new();
    let mut init = f.init();
    init.yes = true;
    init.service = true;
    init.fail_registry_sync = true;
    let error = init
        .run(&mut Defaults, &mut Runner::default())
        .err()
        .unwrap();
    assert_eq!(error.kind_and_code(), ("CommittedNotDurable", 1));
    let message = error.to_string();
    let registry = Store::new(f.home()).load().unwrap();
    let claim = &registry.permanent[0];
    let zone = &registry.zone[0];
    assert!(message.contains("durability is uncertain"), "{message}");
    assert!(
        message.contains("injected directory sync failure"),
        "{message}"
    );
    assert!(
        message.contains(&format!("created the claim for port {}", claim.port)),
        "{message}"
    );
    assert!(message.contains("added zone \"well-known\""), "{message}");
    assert!(message.contains(&claim.entry_tag()), "{message}");
    assert!(message.contains(&zone.entry_tag()), "{message}");
    assert!(!f.config().exists() && !f.unit().exists());
}

#[test]
fn init_reports_committed_entries_when_config_publication_fails() {
    let f = Fixture::new();
    let original = "registry_home = '../registry'\nservice_port = 8201\n";
    f.write_config(original);
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Text("8202")),
        ("Well-known ports", Default),
        ("Background service", No),
        ("Replace existing config.toml", Yes),
        ("Summary", Yes),
    ]);
    let permissions = fs::metadata(f.home()).unwrap().permissions();
    fs::set_permissions(f.home(), fs::Permissions::from_mode(0o500)).unwrap();
    let can_write = fs::File::create_new(f.home().join("permission-check"));
    fs::set_permissions(f.home(), permissions.clone()).unwrap();
    // A privileged test runner can bypass directory mode bits.
    if can_write.is_ok() {
        return;
    }
    assert_eq!(
        can_write.unwrap_err().kind(),
        io::ErrorKind::PermissionDenied
    );
    script.on_summary = Some(Box::new(|| {
        fs::set_permissions(f.home(), fs::Permissions::from_mode(0o500)).unwrap();
    }));
    let result = f.init().run(&mut script, &mut Runner::default());
    fs::set_permissions(f.home(), permissions).unwrap();

    let error = result.err().unwrap();
    assert_eq!(error.kind_and_code(), ("SetupIo", 1));
    let message = error.to_string();
    assert!(
        message.contains("created the claim for port 8202 (project \"troll\")"),
        "{message}"
    );
    assert!(message.contains("added zone \"well-known\""), "{message}");
    assert_eq!(fs::read_to_string(f.config()).unwrap(), original);
    let registry = Store::new(f.home().join("../registry")).load().unwrap();
    assert_eq!(registry.permanent[0].port, 8202);
    assert_eq!(registry.zone[0].label, "well-known");
    let claim_tag = registry.permanent[0].entry_tag();
    let zone_tag = registry.zone[0].entry_tag();
    assert!(
        message.contains(&format!("`troll release 8202 --if-tag {claim_tag}`")),
        "{message}"
    );
    assert!(
        message.contains(&format!(
            "`troll zone remove well-known --if-tag {zone_tag}`"
        )),
        "{message}"
    );
}

#[test]
fn init_installs_and_only_activates_on_its_separate_yes() {
    for enable in [No, Yes] {
        let f = Fixture::new();
        let mut script = Script::new([
            ("Registry home", Yes),
            ("Lease range", Default),
            ("Service port", Default),
            ("Well-known ports", Default),
            ("Background service", Yes),
            ("Enable the service now", enable),
            ("Summary", Yes),
        ]);
        script.on_summary = Some(Box::new(|| {
            assert!(!f.unit().exists() && !f.config().exists())
        }));
        let mut runner = Runner::default();
        if matches!(enable, Yes) {
            runner.statuses = [Ok(ExitStatus::from_raw(0)), Ok(ExitStatus::from_raw(0))].into();
        }
        let result = f.init().run(&mut script, &mut runner).unwrap();
        assert!(f.unit().exists() && f.config().exists());
        assert_eq!(result.service.unwrap().status, "written");
        if matches!(enable, Yes) {
            assert_eq!(
                runner.calls,
                [
                    vec!["--user", "daemon-reload"],
                    vec!["--user", "enable", "--now", "troll.service"],
                ]
            );
        } else {
            assert!(runner.calls.is_empty());
        }
    }
}

#[test]
fn init_reports_activation_failure_without_failing_written_config() {
    let f = Fixture::new();
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Default),
        ("Well-known ports", Default),
        ("Background service", Yes),
        ("Enable the service now", Yes),
        ("Summary", Yes),
    ]);
    let mut runner = Runner {
        statuses: [Ok(ExitStatus::from_raw(5 << 8))].into(),
        ..Runner::default()
    };
    let result = f.init().run(&mut script, &mut runner).unwrap();
    assert_eq!(runner.calls, [vec!["--user", "daemon-reload"]]);
    let service = serde_json::to_value(result.service).unwrap();
    assert_eq!(service["activation"][0]["exit_code"], 5);
    assert_eq!(service["activation"][0]["success"], false);
    assert_eq!(service["next_commands"].as_array().unwrap().len(), 2);
    assert!(f.config().exists() && f.unit().exists());
}

#[test]
fn init_skips_zoned_suggestions_and_refuses_an_explicit_zoned_port() {
    let f = Fixture::new();
    f.zone("reserved", "7201-7202", true);
    let before = Store::new(f.home()).load().unwrap();
    let mut explicit = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Text("7202")),
    ]);
    let error = f
        .init()
        .run(&mut explicit, &mut Runner::default())
        .err()
        .unwrap();
    assert!(matches!(
        error,
        CliError::Operation(OperationError::Refused(Refused::InZone { port: 7202, ref label }))
            if label == "reserved"
    ));
    assert_eq!(error.kind_and_code(), ("InZone", 3));
    assert_eq!(Store::new(f.home()).load().unwrap(), before);
    assert!(!f.config().exists());

    let mut automatic = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Default),
        ("Well-known ports", Default),
        ("Background service", No),
        ("Summary", Yes),
    ]);
    let result = f
        .init()
        .run(&mut automatic, &mut Runner::default())
        .unwrap();
    assert_eq!(result.claim.unwrap().entry.port, 7203);
}

#[test]
fn init_refuses_a_zoned_port_in_the_existing_config() {
    let f = Fixture::new();
    f.zone("reserved", "8123", true);
    let config = "service_port = 8123\n";
    f.write_config(config);
    let before = fs::read(f.home().join("registry.toml")).unwrap();

    for yes in [false, true] {
        let mut init = f.init();
        init.yes = yes;
        let mut script = Script::new([
            ("Registry home", Yes),
            ("Lease range", Default),
            ("Service port", Text("8123")),
        ]);
        let error = init.run(&mut script, &mut Runner::default()).err().unwrap();
        assert_eq!(error.kind_and_code(), ("InZone", 3));
        assert!(error.to_string().contains("enabled zone \"reserved\""));
        assert_eq!(fs::read_to_string(f.config()).unwrap(), config);
        assert_eq!(fs::read(f.home().join("registry.toml")).unwrap(), before);
    }
}

#[test]
fn interactive_init_replaces_a_zoned_saved_service_port() {
    let f = Fixture::new();
    let existing = f.claim(8123, ports::PROJECT, ports::SERVICE, Role::Service);
    let zone = f.zone("reserved", "8123-8124", true);
    f.write_config("service_port = 8123\n");
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Default),
        ("Well-known ports", No),
        ("Background service", No),
        ("Replace existing config.toml", Yes),
        ("Summary", Yes),
    ]);
    let result = f.init().run(&mut script, &mut Runner::default()).unwrap();
    let detail = script.detail("Service port");
    assert!(detail.contains("8123"));
    assert!(detail.contains("enabled zone \"reserved\""));
    let replacement = result.claim.unwrap().entry;
    assert_eq!(replacement.port, 8125);
    let registry = Store::new(f.home()).load().unwrap();
    assert_eq!(registry.permanent, [existing, replacement]);
    assert_eq!(registry.zone, [zone]);
    let config = fs::read_to_string(f.config()).unwrap();
    assert!(config.contains("service_port = 8125"));
}

#[test]
fn interactive_init_can_write_an_explicit_app_range_when_no_large_span_exists() {
    let f = Fixture::new();
    f.write_config("lease_range = [1024, 65000]\nservice_port = 65001\n");
    let mut init = f.init();
    init.read_range = &|| Ok(Some(1..=1023));
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("App range", Text("65002-65535")),
        ("Service port", Default),
        ("Well-known ports", No),
        ("Background service", No),
        ("Replace existing config.toml", Yes),
        ("Summary", Yes),
    ]);
    let result = init.run(&mut script, &mut Runner::default()).unwrap();
    assert_eq!(result.config.status, "written");
    assert!(
        script
            .detail("App range")
            .contains("app_range = [65001, 65535]")
    );
    assert_eq!(result.claim.unwrap().entry.port, 65001);
    let text = fs::read_to_string(f.config()).unwrap();
    let config = Config::parse(&f.home(), &text, Some(1..=1023)).unwrap();
    assert_eq!(config.policy.lease_range, 1024..=65000);
    assert_eq!(config.policy.app_range, 65002..=65535);
}

#[test]
fn well_known_offer_lists_existing_allocations_and_defaults_to_no() {
    for answer in [Default, Yes] {
        let f = Fixture::new();
        let claim = f.claim(443, "existing-web", "https", Role::Service);
        let store = Store::new(f.home());
        let now = SystemClock.now();
        let lease = Lease {
            port: 1023,
            protocol: troll_core::Protocol::Tcp,
            bind: DEFAULT_BIND,
            project: "existing-preview".into(),
            purpose: "preview".into(),
            holder: "fixture".into(),
            holder_pid: None,
            leased_at: now,
            expires_at: now + time::SignedDuration::hours(1),
            component: None,
            group: None,
        };
        store
            .update::<_, OperationError>(|registry| {
                registry.lease.push(lease.clone());
                Ok(())
            })
            .unwrap();

        let mut script = Script::new([
            ("Registry home", Yes),
            ("Lease range", Default),
            ("Service port", Default),
            ("Well-known ports", answer),
            ("Background service", No),
            ("Summary", Yes),
        ]);
        let result = f.init().run(&mut script, &mut Runner::default()).unwrap();
        let detail = script.detail("Well-known ports");
        assert!(detail.contains("443 existing-web (permanent)"));
        assert!(detail.contains("1023 existing-preview (lease)"));
        let registry = store.load().unwrap();
        assert_eq!(registry.permanent[0], claim);
        assert_eq!(registry.lease, [lease]);
        if matches!(answer, Yes) {
            let zone = result.zone.unwrap();
            assert_eq!(zone.conflicts.len(), 2);
            assert_eq!(registry.zone, [zone.zone]);
        } else {
            assert!(result.zone.is_none());
            assert!(registry.zone.is_empty());
        }
    }
}

#[test]
fn init_does_not_offer_the_zone_again_when_the_label_exists() {
    for enabled in [false, true] {
        let f = Fixture::new();
        let existing = f.zone("well-known", "80", enabled);
        let mut script = Script::new([
            ("Registry home", Yes),
            ("Lease range", Default),
            ("Service port", Default),
            ("Background service", No),
            ("Summary", Yes),
        ]);
        let result = f.init().run(&mut script, &mut Runner::default()).unwrap();
        assert!(script.answers.is_empty());
        assert!(result.zone.is_none());
        assert_eq!(Store::new(f.home()).load().unwrap().zone, [existing]);
    }
}

#[test]
fn init_rechecks_well_known_conflicts_after_confirmation() {
    for yes in [false, true] {
        let f = Fixture::new();
        let mut init = f.init();
        init.yes = yes;
        let mut answers = vec![
            ("Registry home", Yes),
            ("Lease range", Default),
            ("Service port", Default),
            ("Well-known ports", Default),
        ];
        if !yes {
            answers.push(("Background service", No));
        }
        answers.push(("Summary", Yes));
        let mut script = Script::new(answers);
        script.on_summary = Some(Box::new(|| {
            f.claim(443, "new-web", "https", Role::Service);
        }));
        let result = init.run(&mut script, &mut Runner::default());
        let registry = Store::new(f.home()).load().unwrap();
        assert!(registry.zone.is_empty());
        assert_eq!(registry.permanent[0].project, "new-web");
        if yes {
            let result = result.unwrap();
            assert!(result.zone.is_none());
            assert_eq!(registry.permanent.len(), 2);
        } else {
            assert!(matches!(result, Err(CliError::InitZoneConflictsChanged)));
            assert_eq!(registry.permanent.len(), 1);
            assert!(!f.config().exists());
        }
    }
}

#[test]
fn init_rechecks_the_service_port_against_concurrently_added_zones() {
    let f = Fixture::new();
    let mut script = Script::new([
        ("Registry home", Yes),
        ("Lease range", Default),
        ("Service port", Default),
        ("Well-known ports", Default),
        ("Background service", No),
        ("Summary", Yes),
    ]);
    script.on_summary = Some(Box::new(|| {
        f.zone("new-zone", "7201", true);
    }));
    let error = f
        .init()
        .run(&mut script, &mut Runner::default())
        .err()
        .unwrap();
    assert_eq!(error.kind_and_code(), ("InZone", 3));
    assert!(error.to_string().contains("new-zone"));
    let registry = Store::new(f.home()).load().unwrap();
    assert!(registry.permanent.is_empty());
    assert_eq!(registry.zone.len(), 1);
    assert_eq!(registry.zone[0].label, "new-zone");
    assert!(!f.config().exists());
}

#[test]
fn init_cannot_add_the_zone_and_claim_a_service_port_inside_it() {
    for answer in [Yes, No] {
        let f = Fixture::new();
        let mut script = Script::new([
            ("Registry home", Yes),
            ("Lease range", Default),
            ("Service port", Text("443")),
            ("Well-known ports", answer),
            ("Background service", No),
            ("Summary", Yes),
        ]);
        let result = f.init().run(&mut script, &mut Runner::default());
        assert!(
            script
                .detail("Well-known ports")
                .contains("selected service port 443")
        );
        let registry = Store::new(f.home()).load().unwrap();
        assert!(registry.zone.is_empty());
        if matches!(answer, Yes) {
            let error = result.err().unwrap();
            assert_eq!(error.kind_and_code(), ("InZone", 3));
            assert!(error.to_string().contains("well-known"));
            assert!(registry.permanent.is_empty());
            assert!(!f.config().exists());
        } else {
            assert_eq!(result.unwrap().claim.unwrap().entry.port, 443);
            assert_eq!(registry.permanent[0].port, 443);
        }
    }
}
