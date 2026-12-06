mod common;

use std::{
    cell::Cell,
    collections::HashSet,
    env, fs,
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use time::{Date, OffsetDateTime, format_description::well_known::Rfc3339};
use troll_core::{
    AppRequest, AppReservation, ClaimRequest, Clock, ComponentSpec, LeaseRequest, ListenerCheck,
    OperationError, PermanentChanges, Policy, ProbeError, Refused, Registry, Role, UpdateError,
    Zone, add_components, claim, edit_permanent, lease, parse_component_spec, release_app,
    remove_component, reserve_app,
};

use common::TestHome;

struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::parse("2026-12-04T00:15:00+02:00", &Rfc3339).unwrap()
    }
}

#[derive(Default)]
struct Listeners<'a> {
    listening: &'a [u16],
    error: Option<&'a str>,
    scans: Cell<usize>,
}

impl Listeners<'_> {
    fn scan(&self) -> Result<HashSet<u16>, ProbeError> {
        self.scans.set(self.scans.get() + 1);
        match self.error {
            Some(message) => Err(ProbeError::new(message)),
            None => Ok(self.listening.iter().copied().collect()),
        }
    }
}

impl ListenerCheck for Listeners<'_> {
    fn is_listening(&self, port: u16) -> Result<bool, ProbeError> {
        Ok(self.listening.contains(&port))
    }
}

fn request(app: &str, components: &[&str]) -> AppRequest {
    AppRequest {
        app: app.into(),
        claimed_by: "test-agent".into(),
        bind: Some("::1".parse().unwrap()),
        components: components
            .iter()
            .map(|spec| parse_component_spec(spec).unwrap())
            .collect(),
    }
}

fn claim_request(app: &str, port: u16) -> ClaimRequest {
    ClaimRequest {
        port,
        protocol: troll_core::Protocol::Tcp,
        project: app.into(),
        service: "existing".into(),
        claimed_by: "test-agent".into(),
        bind: None,
        role: Role::App,
        container: None,
        used_by: None,
        web: None,
        component: None,
    }
}

fn assert_refusal<T: std::fmt::Debug>(
    result: Result<T, UpdateError<OperationError>>,
    expected: Refused,
) {
    match result {
        Err(UpdateError::Operation(OperationError::Refused(actual))) => {
            assert_eq!(actual, expected)
        }
        other => panic!("expected {expected:?}, got {other:?}"),
    }
}

fn snapshot(home: &Path) -> [Vec<u8>; 2] {
    ["registry.toml", "registry.toml.bak"].map(|file| fs::read(home.join(file)).unwrap())
}

fn ports(reservation: &AppReservation) -> Vec<u16> {
    reservation.entries.iter().map(|entry| entry.port).collect()
}

#[test]
fn reserves_four_components_in_request_order_and_takes_the_first_block() {
    let store = TestHome::new();
    let policy = Policy::default();
    let listeners = Listeners {
        listening: &[10001],
        ..Listeners::default()
    };
    let request = request("notes", &["web", "api", "pgdb:service", "cache:service"]);
    let reservation = reserve_app(
        &store.store(),
        &policy,
        &|| listeners.scan(),
        &FixedClock,
        request.clone(),
    )
    .unwrap();

    assert!(reservation.contiguous);
    assert_eq!(ports(&reservation), [10002, 10003, 10004, 10005]);
    assert_eq!(listeners.scans.get(), 1);
    for (entry, component) in reservation.entries.iter().zip(request.components) {
        assert_eq!(entry.component.as_deref(), Some(component.name.as_str()));
        assert_eq!(entry.service, component.name);
        assert_eq!(entry.role, component.role);
        assert_eq!(entry.claimed, Date::from_ordinal_date(2026, 337).unwrap());
        assert_eq!(entry.bind, request.bind.unwrap());
        assert_eq!(entry.project, request.app);
        assert_eq!(entry.claimed_by, request.claimed_by);
        assert!(entry.container.is_none() && entry.used_by.is_none() && entry.web.is_none());
    }
    assert_eq!(store.store().load().unwrap().permanent, reservation.entries);
}

#[test]
fn a_taken_pin_refuses_the_entire_reserve_without_a_write_or_probe() {
    let home = TestHome::new();
    let store = home.store();
    for port in [10004, 10005] {
        claim(&store, &FixedClock, claim_request("other", port)).unwrap();
    }
    let before = snapshot(home.path());
    let listeners = Listeners::default();
    let mut request = request("notes", &["web", "api", "pgdb:service", "cache:service"]);
    request.components[2].pinned_port = Some(10005);

    assert_refusal(
        reserve_app(
            &store,
            &Policy::default(),
            &|| listeners.scan(),
            &FixedClock,
            request,
        ),
        Refused::PortTaken {
            port: 10005,
            by: "other".into(),
        },
    );
    assert_eq!(snapshot(home.path()), before);
    assert_eq!(listeners.scans.get(), 0);
}

#[test]
fn allocation_skips_claims_leases_listeners_and_enabled_zones_and_falls_back() {
    let home = TestHome::new();
    let store = home.store();
    let policy = Policy {
        app_range: 10000..=10009,
        ..Policy::default()
    };
    claim(&store, &FixedClock, claim_request("other", 10001)).unwrap();
    // Seed a lease from a former policy to cover a held port in today's app range.
    let old_policy = Policy {
        lease_range: 10005..=10005,
        app_range: 11000..=11999,
        ..Policy::default()
    };
    lease(
        &store,
        &old_policy,
        &Listeners::default(),
        &FixedClock,
        LeaseRequest {
            protocol: troll_core::Protocol::Tcp,
            project: "other".into(),
            purpose: "fixture".into(),
            holder: "test-agent".into(),
            holder_pid: None,
            duration: None,
            bind: None,
        },
    )
    .unwrap();
    store
        .update::<_, OperationError>(|registry| {
            registry.zone = vec![
                Zone {
                    label: "enabled".into(),
                    reason: None,
                    ports: vec!["10006-10007".into()],
                    protocol: None,
                    enabled: true,
                },
                Zone {
                    label: "disabled".into(),
                    reason: None,
                    ports: vec!["10002".into()],
                    protocol: None,
                    enabled: false,
                },
            ];
            Ok(())
        })
        .unwrap();
    let listeners = Listeners {
        listening: &[10003, 10009],
        ..Listeners::default()
    };
    let reservation = reserve_app(
        &store,
        &policy,
        &|| listeners.scan(),
        &FixedClock,
        request("notes", &["web", "api", "db:service"]),
    )
    .unwrap();
    assert!(!reservation.contiguous);
    assert_eq!(ports(&reservation), [10000, 10002, 10004]);
    assert_eq!(listeners.scans.get(), 1);
    let before = snapshot(home.path());
    let error = reserve_app(
        &store,
        &policy,
        &|| listeners.scan(),
        &FixedClock,
        request("second", &["a", "b"]),
    );
    assert_refusal(
        error,
        Refused::AllocationExhausted {
            range: 10000..=10009,
            wanted: 2,
        },
    );
    assert_eq!(snapshot(home.path()), before);
}

#[test]
fn allocator_refuses_an_incomplete_listener_snapshot_without_writing() {
    let home = TestHome::new();
    let store = home.store();
    let listeners = Listeners {
        error: Some("incomplete listener scan"),
        ..Listeners::default()
    };
    let policy = Policy {
        app_range: 10000..=10003,
        ..Policy::default()
    };
    let failed = reserve_app(
        &store,
        &policy,
        &|| listeners.scan(),
        &FixedClock,
        request("notes", &["a", "b", "c"]),
    );
    assert!(matches!(
        failed,
        Err(UpdateError::Operation(OperationError::Probe(message))) if message == "incomplete listener scan"
    ));
    assert!(!home.path().join("registry.toml").exists());

    assert_eq!(listeners.scans.get(), 1);
}

#[test]
fn pins_name_the_enabled_zone_and_can_register_listening_ports_outside_the_range() {
    let home = TestHome::new();
    let store = home.store();
    let held = claim(&store, &FixedClock, claim_request("other", 8100)).unwrap();
    store
        .update::<_, OperationError>(|registry| {
            registry.zone.push(Zone {
                label: "protected".into(),
                reason: None,
                ports: vec!["8100".into()],
                protocol: None,
                enabled: true,
            });
            Ok(())
        })
        .unwrap();
    let listeners = Listeners {
        listening: &[8200],
        ..Listeners::default()
    };
    let policy = Policy::default();
    let mut pinned = request("notes", &["web", "db:service", "api", "cache"]);
    pinned.components[1].pinned_port = Some(8100);
    pinned.components[3].pinned_port = Some(10000);
    assert_refusal(
        reserve_app(
            &store,
            &policy,
            &|| listeners.scan(),
            &FixedClock,
            pinned.clone(),
        ),
        Refused::InZone {
            port: 8100,
            label: "protected".into(),
        },
    );
    assert_eq!(listeners.scans.get(), 0);
    assert_eq!(store.load().unwrap().permanent, [held]);

    pinned.components[1].pinned_port = Some(8200);
    let reserved = reserve_app(&store, &policy, &|| listeners.scan(), &FixedClock, pinned).unwrap();
    assert_eq!(ports(&reserved), [10001, 8200, 10002, 10000]);
    assert!(reserved.contiguous);
    assert_eq!(listeners.scans.get(), 1);
}

#[test]
fn reserve_add_and_remove_respect_membership_and_shared_services() {
    let home = TestHome::new();
    let store = home.store();
    let listeners = Listeners {
        listening: &[10000, 10001],
        ..Listeners::default()
    };
    let policy = Policy::default();
    let new_component = request("notes", &["db:service"]);
    assert_refusal(
        add_components(
            &store,
            &policy,
            &|| listeners.scan(),
            &FixedClock,
            new_component.clone(),
        ),
        Refused::AppNotFound {
            app: "notes".into(),
        },
    );

    // Even an unlabeled claim makes this an existing app.
    let legacy = claim(&store, &FixedClock, claim_request("notes", 8000)).unwrap();
    assert_refusal(
        reserve_app(
            &store,
            &policy,
            &|| listeners.scan(),
            &FixedClock,
            new_component.clone(),
        ),
        Refused::AppAlreadyExists {
            app: "notes".into(),
        },
    );
    let added = add_components(
        &store,
        &policy,
        &|| listeners.scan(),
        &FixedClock,
        new_component.clone(),
    )
    .unwrap();
    assert!(matches!(
        add_components(
            &store,
            &policy,
            &|| listeners.scan(),
            &FixedClock,
            new_component
        ),
        Err(UpdateError::Operation(OperationError::InvalidRequest(_)))
    ));
    assert_eq!(listeners.scans.get(), 1);
    let entry = &added.entries[0];
    let shared = edit_permanent(
        &store,
        entry.port,
        &entry.entry_tag(),
        PermanentChanges {
            used_by: Some(vec!["other".into()]),
            ..PermanentChanges::default()
        },
    )
    .unwrap();

    let before = snapshot(home.path());
    for force_shared in [false, true] {
        assert_refusal(
            remove_component(
                &store,
                "notes",
                "db",
                force_shared,
                Some(&entry.entry_tag()),
            ),
            Refused::Stale { port: entry.port },
        );
        assert_eq!(snapshot(home.path()), before);
    }
    assert_refusal(
        remove_component(&store, "notes", "db", false, None),
        Refused::SharedService {
            port: shared.port,
            used_by: vec!["other".into()],
        },
    );
    assert_eq!(snapshot(home.path()), before);
    assert_eq!(
        remove_component(&store, "notes", "db", true, None).unwrap(),
        shared
    );
    assert_eq!(store.load().unwrap().permanent, [legacy]);
    assert_refusal(
        remove_component(&store, "notes", "db", false, None),
        Refused::ComponentNotFound {
            app: "notes".into(),
            component: "db".into(),
        },
    );
    assert_refusal(
        remove_component(&store, "no-app", "db", false, None),
        Refused::AppNotFound {
            app: "no-app".into(),
        },
    );
}

#[test]
fn release_app_requires_confirmation_and_refuses_external_dependents_without_a_write() {
    let home = TestHome::new();
    let store = home.store();
    let other = claim(&store, &FixedClock, claim_request("other", 8000)).unwrap();
    let reserved = reserve_app(
        &store,
        &Policy::default(),
        &|| Listeners::default().scan(),
        &FixedClock,
        request("notes", &["web", "db:service"]),
    )
    .unwrap();
    let db = &reserved.entries[1];
    let db = edit_permanent(
        &store,
        db.port,
        &db.entry_tag(),
        PermanentChanges {
            used_by: Some(vec!["notes".into(), "other".into()]),
            ..PermanentChanges::default()
        },
    )
    .unwrap();
    let before = snapshot(home.path());
    assert_refusal(
        release_app(&store, "notes", "Notes", None),
        Refused::ConfirmationMismatch {
            app: "notes".into(),
        },
    );
    assert_eq!(snapshot(home.path()), before);
    assert_refusal(
        release_app(&store, "notes", "notes", None),
        Refused::AppHasDependents {
            app: "notes".into(),
            port: db.port,
            used_by: vec!["other".into()],
        },
    );
    assert_eq!(snapshot(home.path()), before);

    let db = edit_permanent(
        &store,
        db.port,
        &db.entry_tag(),
        PermanentChanges {
            used_by: Some(vec!["notes".into()]),
            ..PermanentChanges::default()
        },
    )
    .unwrap();
    assert_eq!(
        release_app(&store, "notes", "notes", None).unwrap(),
        [reserved.entries[0].clone(), db]
    );
    assert_eq!(store.load().unwrap().permanent, [other]);
}

#[test]
fn app_release_refuses_a_tag_read_before_membership_changed_without_writing() {
    let home = TestHome::new();
    let store = home.store();
    let policy = Policy::default();
    let listeners = Listeners::default();
    let app = reserve_app(
        &store,
        &policy,
        &|| listeners.scan(),
        &FixedClock,
        request("notes", &["web", "api"]),
    )
    .unwrap();
    let tag = Registry::app_tag(app.entries.iter().map(|entry| entry.entry_tag()));
    assert_eq!(
        tag,
        Registry::app_tag(app.entries.iter().rev().map(|entry| entry.entry_tag()))
    );

    add_components(
        &store,
        &policy,
        &|| listeners.scan(),
        &FixedClock,
        request("notes", &["db"]),
    )
    .unwrap();
    let before = snapshot(home.path());
    assert_refusal(
        release_app(&store, "notes", "notes", Some(&tag)),
        Refused::StaleApp {
            app: "notes".into(),
        },
    );
    assert_eq!(snapshot(home.path()), before);

    let registry = store.load().unwrap();
    let tag = Registry::app_tag(
        registry
            .app("notes")
            .unwrap()
            .into_iter()
            .map(|entry| entry.entry_tag()),
    );
    assert_eq!(
        release_app(&store, "notes", "notes", Some(&tag))
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn reads_apps_by_project_and_environment_by_port() {
    let home = TestHome::new();
    let store = home.store();
    let mut notes = request("notes", &["front-end", "db:service"]);
    notes.components[0].pinned_port = Some(14000);
    notes.components[1].pinned_port = Some(12000);
    reserve_app(
        &store,
        &Policy::default(),
        &|| Listeners::default().scan(),
        &FixedClock,
        notes,
    )
    .unwrap();
    let unlabeled = claim(&store, &FixedClock, claim_request("notes", 13000)).unwrap();
    claim(&store, &FixedClock, claim_request("alpha", 11000)).unwrap();
    let registry = store.load().unwrap();
    assert_eq!(
        registry.apps().keys().copied().collect::<Vec<_>>(),
        ["alpha", "notes"]
    );
    assert_eq!(
        registry
            .app("notes")
            .unwrap()
            .iter()
            .map(|entry| entry.port)
            .collect::<Vec<_>>(),
        [12000, 13000, 14000]
    );
    let env = registry.app_env("notes").unwrap();
    assert_eq!(
        env.variables,
        [("PORT_DB".into(), 12000), ("PORT_FRONT_END".into(), 14000)]
    );
    assert_eq!(env.unlabeled, [&unlabeled]);
    assert!(registry.app_env("missing").is_none());
}

#[test]
fn parses_component_specs_and_rejects_invalid_or_duplicate_components() {
    for (spec, name, role) in [
        ("a", "a", Role::App),
        ("pgdb:service", "pgdb", Role::Service),
    ] {
        assert_eq!(
            parse_component_spec(spec).unwrap(),
            ComponentSpec {
                name: name.into(),
                role,
                protocol: troll_core::Protocol::Tcp,
                pinned_port: None,
            }
        );
    }
    for spec in [
        "",
        "A",
        "a_b",
        "a:app",
        "a:",
        ":service",
        "a:service:extra",
        " a",
    ] {
        assert!(parse_component_spec(spec).is_err(), "{spec:?}");
    }
    assert!(parse_component_spec(&"a".repeat(32)).is_ok());
    assert!(parse_component_spec(&"a".repeat(33)).is_err());

    let home = TestHome::new();
    let store = home.store();
    let listeners = Listeners::default();
    let policy = Policy::default();
    for request in [
        request("notes", &["dup", "dup:service"]),
        request("notes", &[]),
        request("Bad", &["web"]),
    ] {
        assert!(matches!(
            reserve_app(&store, &policy, &|| listeners.scan(), &FixedClock, request),
            Err(UpdateError::Operation(OperationError::InvalidRequest(_)))
        ));
    }
    assert_eq!(listeners.scans.get(), 0);
    assert!(!home.path().join("registry.toml").exists());
}

#[test]
fn reserves_apps_concurrently_across_processes() {
    const CHILD_HOME: &str = "TROLL_APP_TEST_HOME";
    const CHILD_INDEX: &str = "TROLL_APP_TEST_INDEX";
    const PROCESS_COUNT: usize = 8;
    const COMPONENTS: [&str; 4] = ["web", "api", "db:service", "cache"];
    const TIMEOUT: Duration = Duration::from_secs(15);

    if let Some(home) = env::var_os(CHILD_HOME) {
        let home = Path::new(&home);
        let index = env::var(CHILD_INDEX).unwrap();
        fs::write(home.join(format!("ready-{index}")), []).unwrap();
        std::io::stdin().read_exact(&mut [0]).unwrap();
        let reserved = reserve_app(
            &common::open_store(home).with_lock_timeout(TIMEOUT),
            &Policy::default(),
            &|| Listeners::default().scan(),
            &FixedClock,
            request(&format!("app-{index}"), &COMPONENTS),
        )
        .unwrap();
        assert_eq!(reserved.entries.len(), COMPONENTS.len());
        return;
    }

    let home = TestHome::new();
    let executable = env::current_exe().unwrap();
    let mut children: Vec<_> = (0..PROCESS_COUNT)
        .map(|index| {
            Command::new(&executable)
                .args(["--exact", "reserves_apps_concurrently_across_processes"])
                .env(CHILD_HOME, home.path())
                .env(CHILD_INDEX, index.to_string())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let deadline = Instant::now() + TIMEOUT;
    while !(0..PROCESS_COUNT).all(|index| home.path().join(format!("ready-{index}")).is_file()) {
        assert!(
            Instant::now() < deadline,
            "children did not reach the start barrier"
        );
        thread::sleep(Duration::from_millis(5));
    }
    for child in &mut children {
        child.stdin.take().unwrap().write_all(b"\n").unwrap();
    }
    let outputs: Vec<_> = children
        .into_iter()
        .map(|child| child.wait_with_output().unwrap())
        .collect();
    for (index, output) in outputs.iter().enumerate() {
        assert!(
            output.status.success(),
            "child {index} failed: {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let registry = home.store().load().unwrap();
    let apps = registry.apps();
    assert_eq!(apps.len(), PROCESS_COUNT);
    let ports: HashSet<_> = registry.permanent.iter().map(|entry| entry.port).collect();
    assert_eq!(ports.len(), PROCESS_COUNT * COMPONENTS.len());
    for index in 0..PROCESS_COUNT {
        assert_eq!(
            apps[format!("app-{index}").as_str()].len(),
            COMPONENTS.len()
        );
    }
}
