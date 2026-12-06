mod common;

use std::{cell::RefCell, fs, ops::RangeInclusive};

use common::TestHome;
use troll_core::{
    ClaimRequest, Clock, DEFAULT_BIND, Lease, LeaseRequest, ListenerCheck, OperationError, Policy,
    ProbeError, Refused, Role, Store, StoreError, SystemClock, Tier, UpdateError, Zone,
    ZoneChanges, ZoneConflict, add_zone, claim, claim_batch, drift, edit_zone, lease, remove_zone,
    set_zone_enabled,
};

#[derive(Default)]
struct Listeners {
    listening: Vec<u16>,
    checked: RefCell<Vec<u16>>,
}

impl ListenerCheck for Listeners {
    fn is_listening(&self, port: u16) -> Result<bool, ProbeError> {
        self.checked.borrow_mut().push(port);
        Ok(self.listening.contains(&port))
    }
}

fn zone(label: &str, ports: &[&str], enabled: bool) -> Zone {
    Zone {
        label: label.into(),
        reason: None,
        ports: ports.iter().map(|&range| range.into()).collect(),
        protocol: None,
        enabled,
    }
}

fn claim_request(port: u16) -> ClaimRequest {
    ClaimRequest {
        port,
        protocol: troll_core::Protocol::Tcp,
        bind: None,
        project: "backend".into(),
        service: "web".into(),
        claimed_by: "test".into(),
        role: Role::App,
        container: None,
        used_by: None,
        web: None,
        component: None,
    }
}

fn lease_in(
    store: &Store,
    range: RangeInclusive<u16>,
    listeners: &Listeners,
) -> Result<Lease, UpdateError<OperationError>> {
    lease(
        store,
        &Policy {
            lease_range: range,
            ..Policy::default()
        },
        listeners,
        &SystemClock,
        LeaseRequest {
            protocol: troll_core::Protocol::Tcp,
            project: "frontend".into(),
            purpose: "preview".into(),
            holder: "test".into(),
            holder_pid: None,
            duration: None,
            bind: None,
        },
    )
}

fn refusal<T: std::fmt::Debug>(result: Result<T, UpdateError<OperationError>>) -> Refused {
    match result {
        Err(UpdateError::Operation(OperationError::Refused(reason))) => reason,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn snapshot(home: &TestHome) -> [Vec<u8>; 2] {
    ["registry.toml", "registry.toml.bak"].map(|file| fs::read(home.path().join(file)).unwrap())
}

#[test]
fn zone_add_rejects_dot_segment_labels() {
    let home = TestHome::new();
    let store = home.store();
    for label in [".", ".."] {
        let error = add_zone(&store, zone(label, &["8123"], true)).unwrap_err();
        let UpdateError::Operation(OperationError::InvalidRequest(message)) = error else {
            panic!("expected an invalid request, got {error:?}");
        };
        assert!(message.contains(&format!("zone label {label:?}")));
        assert!(message.contains("reserved URL path segment"));
    }
    assert!(store.load().unwrap().zone.is_empty());
}

#[test]
fn leases_skip_zones_and_count_their_ports_as_taken() {
    let home = TestHome::new();
    let store = home.store();
    add_zone(&store, zone("reserved", &["20000-20001", "20003"], true)).unwrap();

    let listeners = Listeners::default();
    assert_eq!(
        lease_in(&store, 20000..=20003, &listeners).unwrap().port,
        20002
    );
    let before = snapshot(&home);
    assert_eq!(
        refusal(lease_in(&store, 20000..=20003, &listeners)),
        Refused::RangeExhausted {
            range: 20000..=20003
        }
    );
    assert_eq!(*listeners.checked.borrow(), [20002]);
    assert_eq!(snapshot(&home), before);
}

#[test]
fn enabling_reports_a_live_claim_and_only_changes_the_enabled_flag() {
    let home = TestHome::new();
    let store = home.store();
    let entry = claim(&store, &SystemClock, claim_request(8100)).unwrap();
    let added = add_zone(&store, zone("system", &["8099-8101"], false)).unwrap();
    assert!(added.conflicts.is_empty());
    let mut before = store.load().unwrap();
    let path = home.path().join("registry.toml");
    let before_bytes = fs::read_to_string(&path).unwrap();

    let enabled = set_zone_enabled(&store, "system", true).unwrap();
    assert!(enabled.zone.enabled);
    assert_eq!(
        enabled.conflicts,
        [ZoneConflict {
            label: "system".into(),
            port: entry.port,
            protocol: troll_core::Protocol::Tcp,
            tier: Tier::Permanent,
            project: entry.project,
        }]
    );
    before.zone[0].enabled = true;
    assert_eq!(store.load().unwrap(), before);
    assert_eq!(
        fs::read_to_string(path).unwrap(),
        before_bytes.replacen("enabled = false", "enabled = true", 1)
    );
    let report = drift(&before, &[(8100, DEFAULT_BIND)], SystemClock.now());
    assert!(report.claimed_silent.is_empty());
    assert_eq!(report.zone_conflicts, enabled.conflicts);
    assert_eq!(report.counts().zone_conflicts, 1);
}

#[test]
fn disabling_still_requires_the_port_to_be_silent_and_unheld() {
    let home = TestHome::new();
    let store = home.store();
    add_zone(&store, zone("reserved", &["20000"], true)).unwrap();
    let disabled = set_zone_enabled(&store, "reserved", false).unwrap();
    assert!(!disabled.zone.enabled);
    assert!(disabled.conflicts.is_empty());

    let mut listeners = Listeners {
        listening: vec![20000],
        ..Listeners::default()
    };
    let exhausted = Refused::RangeExhausted {
        range: 20000..=20000,
    };
    assert_eq!(
        refusal(lease_in(&store, 20000..=20000, &listeners)),
        exhausted
    );
    assert_eq!(*listeners.checked.borrow(), [20000]);
    listeners.listening.clear();
    let leased = lease_in(&store, 20000..=20000, &listeners).unwrap();
    assert_eq!(leased.port, 20000);
    remove_zone(&store, "reserved", None).unwrap();
    assert_eq!(
        refusal(lease_in(&store, 20000..=20000, &listeners)),
        exhausted
    );
    assert_eq!(store.load().unwrap().lease, [leased]);
}

#[test]
fn claim_and_batch_refuse_an_enabled_zone_without_writing() {
    let home = TestHome::new();
    let store = home.store();
    claim(&store, &SystemClock, claim_request(8102)).unwrap();
    add_zone(&store, zone("disabled", &["8101"], false)).unwrap();
    add_zone(&store, zone("first", &["8101-8102"], true)).unwrap();
    add_zone(&store, zone("second", &["8101"], true)).unwrap();
    let before = snapshot(&home);
    let expected = Refused::InZone {
        port: 8101,
        label: "first".into(),
    };
    assert_eq!(
        refusal(claim(&store, &SystemClock, claim_request(8101))),
        expected
    );
    assert_eq!(snapshot(&home), before);

    let date = SystemClock.now().date();
    let batch = vec![(claim_request(8100), date), (claim_request(8101), date)];
    assert_eq!(refusal(claim_batch(&store, batch)), expected);
    assert_eq!(snapshot(&home), before);
}

#[test]
fn zone_operations_report_conflicts_and_refusals_leave_both_files_intact() {
    let home = TestHome::new();
    let store = home.store();
    claim(&store, &SystemClock, claim_request(20005)).unwrap();
    let held = lease_in(&store, 20001..=20001, &Listeners::default()).unwrap();

    let active = add_zone(&store, zone("reserved", &["20005", "20001"], true)).unwrap();
    assert_eq!(active.conflicts[0].tier, Tier::Lease);
    assert_eq!(active.conflicts[0].port, held.port);
    assert_eq!(active.conflicts[1].tier, Tier::Permanent);
    assert_eq!(active.conflicts[1].port, 20005);

    let disabled = add_zone(&store, zone("disabled", &["20001", "20005"], false)).unwrap();
    assert!(disabled.conflicts.is_empty());
    assert_eq!(store.load().unwrap().zone_conflicts(), active.conflicts);

    let overlapping = add_zone(&store, zone("overlapping", &["20005"], true)).unwrap();
    assert_eq!(overlapping.conflicts[0].label, "overlapping");
    assert_eq!(store.load().unwrap().zone_conflicts(), active.conflicts);

    let before = snapshot(&home);
    assert_eq!(
        refusal(add_zone(&store, zone("reserved", &["80"], false))),
        Refused::ZoneExists {
            label: "reserved".into(),
        }
    );
    assert_eq!(snapshot(&home), before);
    let missing = Refused::ZoneNotFound {
        label: "missing".into(),
    };
    assert_eq!(refusal(set_zone_enabled(&store, "missing", true)), missing);
    assert_eq!(snapshot(&home), before);
    assert_eq!(
        refusal(edit_zone(&store, "missing", ZoneChanges::default())),
        missing
    );
    assert_eq!(snapshot(&home), before);
    assert_eq!(refusal(remove_zone(&store, "missing", None)), missing);
    assert_eq!(snapshot(&home), before);
    assert!(matches!(
        add_zone(&store, zone("invalid", &["not-a-port"], true)),
        Err(UpdateError::Store(StoreError::InvalidChange { .. }))
    ));
    assert_eq!(snapshot(&home), before);
    assert!(matches!(
        edit_zone(
            &store,
            "reserved",
            ZoneChanges {
                ports: Some(Vec::new()),
                ..ZoneChanges::default()
            }
        ),
        Err(UpdateError::Store(StoreError::InvalidChange { .. }))
    ));
    assert_eq!(snapshot(&home), before);

    let edited = edit_zone(
        &store,
        "reserved",
        ZoneChanges {
            reason: Some(Some("system use".into())),
            ports: Some(vec!["20001".into()]),
            protocol: None,
        },
    )
    .unwrap();
    assert_eq!(edited.zone.reason.as_deref(), Some("system use"));
    assert_eq!(edited.conflicts, [active.conflicts[0].clone()]);
    let cleared = edit_zone(
        &store,
        "reserved",
        ZoneChanges {
            reason: Some(None),
            ports: None,
            protocol: None,
        },
    )
    .unwrap();
    assert!(cleared.zone.reason.is_none());
    assert_eq!(cleared.zone.ports, ["20001"]);
    assert_eq!(remove_zone(&store, "reserved", None).unwrap(), cleared.zone);
    let registry = store.load().unwrap();
    assert_eq!(registry.zone, [disabled.zone, overlapping.zone]);
    assert_eq!(registry.zone_conflicts(), overlapping.conflicts);
    assert_eq!(registry.permanent.len(), 1);
    assert_eq!(registry.lease, [held]);
}

#[test]
fn zone_removal_refuses_a_range_widened_after_reading_its_tag_without_writing() {
    let home = TestHome::new();
    let store = home.store();
    let original = add_zone(&store, zone("reserved", &["8123"], true)).unwrap();
    let edited = edit_zone(
        &store,
        "reserved",
        ZoneChanges {
            ports: Some(vec!["8123-8130".into()]),
            reason: None,
            protocol: None,
        },
    )
    .unwrap();
    let before = snapshot(&home);
    assert_eq!(
        refusal(remove_zone(
            &store,
            "reserved",
            Some(&original.zone.entry_tag())
        )),
        Refused::StaleZone {
            label: "reserved".into()
        },
    );
    assert_eq!(snapshot(&home), before);
    assert_eq!(
        remove_zone(&store, "reserved", Some(&edited.zone.entry_tag())).unwrap(),
        edited.zone
    );
}

#[test]
fn zone_labels_preserve_case_and_match_case_insensitively() {
    let home = TestHome::new();
    let store = home.store();

    let added = add_zone(&store, zone("Docker-Reserved", &["8120-8130"], true)).unwrap();
    assert_eq!(added.zone.label, "Docker-Reserved");

    // Duplicate check uses the canonical lowercase key.
    assert_eq!(
        refusal(add_zone(&store, zone("docker-reserved", &["8200"], true))),
        Refused::ZoneExists {
            label: "docker-reserved".into(),
        }
    );

    // Edit, toggle, and remove match case-insensitively while preserving display case.
    let edited = edit_zone(
        &store,
        "docker-reserved",
        ZoneChanges {
            reason: Some(Some("Docker ports".into())),
            ports: None,
            protocol: None,
        },
    )
    .unwrap();
    assert_eq!(edited.zone.label, "Docker-Reserved");
    assert_eq!(edited.zone.reason.as_deref(), Some("Docker ports"));

    let disabled = set_zone_enabled(&store, "DOCKER-RESERVED", false).unwrap();
    assert_eq!(disabled.zone.label, "Docker-Reserved");
    assert!(!disabled.zone.enabled);

    let removed = remove_zone(&store, "docker-reserved", Some(&disabled.zone.entry_tag())).unwrap();
    assert_eq!(removed.label, "Docker-Reserved");
    assert!(store.load().unwrap().zone.is_empty());
}
