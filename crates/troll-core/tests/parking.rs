mod common;

use common::TestHome;
use std::{
    collections::{BTreeMap, HashSet},
    fs,
};
use time::{OffsetDateTime, SignedDuration};
use troll_core::{
    Clock, Lease, ParkingAction, ParkingPreview, ParkingScope, ParkingTarget, Permanent, Policy,
    ProbeError, Protocol, Registry, Role, SAVED_SCHEMA_VERSION, SavedReservation, Zone,
    park_components, parking_preview, reactivate_components, release_components, validate,
};

struct FixedClock(OffsetDateTime);
impl Clock for FixedClock {
    fn now(&self) -> OffsetDateTime {
        self.0
    }
}
fn now() -> OffsetDateTime {
    OffsetDateTime::UNIX_EPOCH + SignedDuration::days(20000)
}
fn claim(port: u16, name: &str, proto: Protocol) -> Permanent {
    Permanent {
        port,
        protocol: proto,
        bind: "127.0.0.1".parse().unwrap(),
        project: "garden".into(),
        service: name.into(),
        claimed: now().date(),
        claimed_by: "test".into(),
        role: Role::App,
        container: None,
        used_by: None,
        web: None,
        component: Some(name.into()),
    }
}
fn lease(port: u16, name: &str, proto: Protocol) -> Lease {
    Lease {
        port,
        protocol: proto,
        bind: "127.0.0.1".parse().unwrap(),
        project: "garden".into(),
        purpose: name.into(),
        holder: "test".into(),
        holder_pid: Some(42),
        leased_at: now(),
        expires_at: now() + SignedDuration::hours(2),
        component: Some(name.into()),
        group: Some("stack-one".into()),
    }
}
fn target(scope: ParkingScope) -> ParkingTarget {
    ParkingTarget {
        app: "garden".into(),
        scope,
        port: None,
        protocol: Protocol::Tcp,
        id: None,
    }
}
fn silent(_: Protocol) -> Result<HashSet<u16>, ProbeError> {
    Ok(HashSet::new())
}
fn seed(home: &TestHome, entries: Vec<Permanent>, leases: Vec<Lease>) {
    home.store()
        .update(|r| {
            r.permanent = entries;
            r.lease = leases;
            Ok::<_, ()>(())
        })
        .unwrap();
}
fn preview(
    home: &TestHome,
    policy: &Policy,
    target: &ParkingTarget,
    action: ParkingAction,
) -> ParkingPreview {
    parking_preview(
        &home.store(),
        policy,
        &BTreeMap::new(),
        &silent,
        target,
        action,
    )
    .unwrap()
}
fn bytes(home: &TestHome) -> Vec<u8> {
    fs::read(home.path().join("registry.toml")).unwrap()
}
fn park(home: &TestHome, target: &ParkingTarget) {
    let p = preview(home, &Policy::default(), target, ParkingAction::Park);
    park_components(&home.store(), &BTreeMap::new(), target, &p.expected_tag).unwrap();
}

#[test]
fn parking_persists_metadata_without_reserving_ports_and_restores_originals() {
    let home = TestHome::new();
    let policy = Policy::default();
    let t = target(ParkingScope::All);
    let original = claim(10001, "web", Protocol::Tcp);
    let temporary = lease(20001, "preview", Protocol::Udp);
    seed(&home, vec![original.clone()], vec![temporary.clone()]);
    assert_eq!(home.store().load().unwrap().schema, 3);
    park(&home, &t);
    let loaded = home.store().load().unwrap();
    assert!(loaded.permanent.is_empty());
    assert!(loaded.lease.is_empty());
    assert_eq!(loaded.saved.len(), 2);
    assert_eq!(loaded.schema, SAVED_SCHEMA_VERSION);
    assert_eq!(validate(&loaded), Ok(()));
    assert!(
        loaded
            .saved
            .iter()
            .any(|e| e.reservation == SavedReservation::Claim(original.clone()))
    );
    let p = preview(&home, &policy, &t, ParkingAction::Reactivate);
    assert!(p.complete);
    assert!(!p.changed);
    let later = FixedClock(now() + SignedDuration::days(5));
    reactivate_components(
        &home.store(),
        &policy,
        &BTreeMap::new(),
        &silent,
        &later,
        &t,
        &p.expected_tag,
        &p.entries,
        false,
    )
    .unwrap();
    let result = home.store().load().unwrap();
    assert!(result.saved.is_empty());
    assert_eq!(result.permanent, vec![original]);
    assert_eq!(result.lease[0].port, temporary.port);
    assert_eq!(result.lease[0].leased_at, later.now());
    assert_eq!(
        result.lease[0].expires_at,
        later.now() + SignedDuration::hours(2)
    );
    assert_eq!(result.lease[0].holder_pid, None);
    // Schema 4 remains to prevent old writers from dropping saved-state semantics.
    assert_eq!(result.schema, SAVED_SCHEMA_VERSION);
}
#[test]
fn claims_scope_leaves_leases_and_individual_selection_leaves_other_claims() {
    let home = TestHome::new();
    seed(
        &home,
        vec![
            claim(10000, "web", Protocol::Tcp),
            claim(10001, "api", Protocol::Tcp),
        ],
        vec![lease(20000, "temporary", Protocol::Tcp)],
    );
    let mut one = target(ParkingScope::Claims);
    one.port = Some(10000);
    park(&home, &one);
    let r = home.store().load().unwrap();
    assert_eq!(r.permanent.len(), 1);
    assert_eq!(r.lease.len(), 1);
    assert_eq!(r.saved.len(), 1);
    park(&home, &target(ParkingScope::Claims));
    let r = home.store().load().unwrap();
    assert_eq!(r.permanent.len(), 0);
    assert_eq!(r.lease.len(), 1);
    assert_eq!(r.saved.len(), 2);
}
#[test]
fn replacements_respect_protocols_zones_os_exclusions_listeners_and_keep_all_originals_first() {
    let home = TestHome::new();
    let policy = Policy {
        app_range: 10000..=10008,
        ..Policy::default()
    };
    let t = target(ParkingScope::All);
    seed(
        &home,
        vec![
            claim(10000, "web", Protocol::Tcp),
            claim(10002, "api", Protocol::Tcp),
            claim(10000, "udp", Protocol::Udp),
        ],
        vec![],
    );
    park(&home, &t);
    home.store()
        .update(|r| {
            r.zone.push(Zone {
                label: "skip".into(),
                reason: None,
                ports: vec!["10001".into()],
                protocol: Some(Protocol::Tcp),
                enabled: true,
            });
            Ok::<_, ()>(())
        })
        .unwrap();
    let policy = Policy {
        excluded_ranges: std::iter::once(10003..=10003).collect(),
        ..policy
    };
    let listeners = |proto| {
        Ok(if proto == Protocol::Tcp {
            HashSet::from([10000, 10004])
        } else {
            HashSet::new()
        })
    };
    let p = parking_preview(
        &home.store(),
        &policy,
        &BTreeMap::new(),
        &listeners,
        &t,
        ParkingAction::Reactivate,
    )
    .unwrap();
    assert!(p.complete);
    assert!(p.changed);
    assert_eq!(
        p.entries
            .iter()
            .find(|e| e.component.as_deref() == Some("api"))
            .unwrap()
            .port,
        Some(10002)
    );
    assert_eq!(
        p.entries
            .iter()
            .find(|e| e.component.as_deref() == Some("web"))
            .unwrap()
            .port,
        Some(10005)
    );
    assert_eq!(
        p.entries
            .iter()
            .find(|e| e.component.as_deref() == Some("udp"))
            .unwrap()
            .port,
        Some(10000)
    );
    let before = bytes(&home);
    assert!(
        reactivate_components(
            &home.store(),
            &policy,
            &BTreeMap::new(),
            &listeners,
            &FixedClock(now()),
            &t,
            &p.expected_tag,
            &p.entries,
            false
        )
        .is_err()
    );
    assert_eq!(bytes(&home), before);
    reactivate_components(
        &home.store(),
        &policy,
        &BTreeMap::new(),
        &listeners,
        &FixedClock(now()),
        &t,
        &p.expected_tag,
        &p.entries,
        true,
    )
    .unwrap();
}
#[test]
fn stale_selection_or_availability_aborts_whole_reactivation() {
    let home = TestHome::new();
    let policy = Policy {
        app_range: 10000..=10002,
        ..Policy::default()
    };
    let t = target(ParkingScope::All);
    seed(
        &home,
        vec![
            claim(10000, "web", Protocol::Tcp),
            claim(10001, "api", Protocol::Tcp),
        ],
        vec![],
    );
    park(&home, &t);
    let p = preview(&home, &policy, &t, ParkingAction::Reactivate);
    let before = bytes(&home);
    let listener = |_| Ok(HashSet::from([10000]));
    assert!(
        reactivate_components(
            &home.store(),
            &policy,
            &BTreeMap::new(),
            &listener,
            &FixedClock(now()),
            &t,
            &p.expected_tag,
            &p.entries,
            true
        )
        .is_err()
    );
    assert_eq!(bytes(&home), before);
    home.store()
        .update(|r| {
            if let SavedReservation::Claim(e) = &mut r.saved[0].reservation {
                e.service = "new service".into();
            }
            Ok::<_, ()>(())
        })
        .unwrap();
    let before = bytes(&home);
    assert!(
        reactivate_components(
            &home.store(),
            &policy,
            &BTreeMap::new(),
            &silent,
            &FixedClock(now()),
            &t,
            &p.expected_tag,
            &p.entries,
            true
        )
        .is_err()
    );
    assert_eq!(bytes(&home), before);
}
#[test]
fn exhaustion_and_probe_failure_never_change_registry_bytes() {
    let home = TestHome::new();
    let policy = Policy {
        app_range: 10000..=10001,
        ..Policy::default()
    };
    let t = target(ParkingScope::All);
    seed(
        &home,
        vec![
            claim(10000, "web", Protocol::Tcp),
            claim(10001, "api", Protocol::Tcp),
        ],
        vec![],
    );
    park(&home, &t);
    let before = bytes(&home);
    let busy = |_| Ok(HashSet::from([10000]));
    let p = parking_preview(
        &home.store(),
        &policy,
        &BTreeMap::new(),
        &busy,
        &t,
        ParkingAction::Reactivate,
    )
    .unwrap();
    assert!(!p.complete);
    assert!(
        reactivate_components(
            &home.store(),
            &policy,
            &BTreeMap::new(),
            &busy,
            &FixedClock(now()),
            &t,
            &p.expected_tag,
            &p.entries,
            true
        )
        .is_err()
    );
    assert_eq!(bytes(&home), before);
    let failed = |_| Err(ProbeError::new("scan incomplete"));
    assert!(
        parking_preview(
            &home.store(),
            &policy,
            &BTreeMap::new(),
            &failed,
            &t,
            ParkingAction::Reactivate
        )
        .is_err()
    );
    assert_eq!(bytes(&home), before);
}
#[test]
fn shared_dependencies_and_stale_park_previews_abort_entire_scope() {
    let home = TestHome::new();
    let t = target(ParkingScope::All);
    let mut shared = claim(10001, "db", Protocol::Tcp);
    shared.role = Role::Service;
    shared.used_by = Some(vec!["consumer".into()]);
    seed(
        &home,
        vec![claim(10000, "web", Protocol::Tcp), shared],
        vec![],
    );
    let p = preview(&home, &Policy::default(), &t, ParkingAction::Park);
    let before = bytes(&home);
    assert!(park_components(&home.store(), &BTreeMap::new(), &t, &p.expected_tag).is_err());
    assert_eq!(bytes(&home), before);
    home.store()
        .update(|r| {
            r.permanent[1].used_by = None;
            Ok::<_, ()>(())
        })
        .unwrap();
    let before = bytes(&home);
    assert!(park_components(&home.store(), &BTreeMap::new(), &t, &p.expected_tag).is_err());
    assert_eq!(bytes(&home), before);
}
#[test]
fn named_pool_is_preserved_and_missing_or_exhausted_pool_aborts() {
    let home = TestHome::new();
    let t = target(ParkingScope::All);
    let policy = Policy::default();
    let pools = BTreeMap::from([("db".into(), 20010..=20011)]);
    seed(&home, vec![], vec![lease(20010, "db", Protocol::Tcp)]);
    let p = parking_preview(
        &home.store(),
        &policy,
        &pools,
        &silent,
        &t,
        ParkingAction::Park,
    )
    .unwrap();
    park_components(&home.store(), &pools, &t, &p.expected_tag).unwrap();
    assert_eq!(
        home.store().load().unwrap().saved[0].pool.as_deref(),
        Some("db")
    );
    let before = bytes(&home);
    assert!(
        parking_preview(
            &home.store(),
            &policy,
            &BTreeMap::new(),
            &silent,
            &t,
            ParkingAction::Reactivate
        )
        .is_err()
    );
    assert_eq!(bytes(&home), before);
    let busy = |_| Ok(HashSet::from([20010]));
    let p = parking_preview(
        &home.store(),
        &policy,
        &pools,
        &busy,
        &t,
        ParkingAction::Reactivate,
    )
    .unwrap();
    assert_eq!(p.entries[0].port, Some(20011));
    reactivate_components(
        &home.store(),
        &policy,
        &pools,
        &busy,
        &FixedClock(now()),
        &t,
        &p.expected_tag,
        &p.entries,
        true,
    )
    .unwrap();
    assert_eq!(home.store().load().unwrap().lease[0].port, 20011);
}
#[test]
fn release_handles_saved_and_active_components_claim_scope_and_confirmation() {
    let home = TestHome::new();
    let all = target(ParkingScope::All);
    let claims = target(ParkingScope::Claims);
    let policy = Policy::default();
    seed(
        &home,
        vec![claim(10000, "web", Protocol::Tcp)],
        vec![lease(20000, "preview", Protocol::Tcp)],
    );
    park(&home, &claims);
    let p = preview(&home, &policy, &all, ParkingAction::Release);
    assert_eq!(p.entries.len(), 2);
    let before = bytes(&home);
    assert!(
        release_components(
            &home.store(),
            &FixedClock(now()),
            &all,
            &p.expected_tag,
            "wrong"
        )
        .is_err()
    );
    assert_eq!(bytes(&home), before);
    let p = preview(&home, &policy, &claims, ParkingAction::Release);
    release_components(
        &home.store(),
        &FixedClock(now()),
        &claims,
        &p.expected_tag,
        "garden",
    )
    .unwrap();
    let r = home.store().load().unwrap();
    assert!(r.saved.is_empty());
    assert_eq!(r.lease.len(), 1);
    let p = preview(&home, &policy, &all, ParkingAction::Release);
    release_components(
        &home.store(),
        &FixedClock(now()),
        &all,
        &p.expected_tag,
        "garden",
    )
    .unwrap();
    let r = home.store().load().unwrap();
    assert!(r.lease.is_empty());
    assert_eq!(
        troll_core::list_history(&home.store(), &FixedClock(now()))
            .unwrap()
            .len(),
        2
    );
}
#[test]
fn saved_ids_disambiguate_same_preferred_ports_and_saved_components_remain_validated() {
    let home = TestHome::new();
    let all = target(ParkingScope::All);
    seed(&home, vec![claim(10000, "web", Protocol::Tcp)], vec![]);
    park(&home, &all);
    home.store()
        .update(|r| {
            r.permanent.push(claim(10000, "api", Protocol::Tcp));
            Ok::<_, ()>(())
        })
        .unwrap();
    park(&home, &all);
    let r = home.store().load().unwrap();
    assert_ne!(r.saved[0].id, r.saved[1].id);
    let mut one = all.clone();
    one.id = Some(r.saved[0].id.clone());
    let p = preview(&home, &Policy::default(), &one, ParkingAction::Release);
    assert_eq!(p.entries.len(), 1);
    release_components(
        &home.store(),
        &FixedClock(now()),
        &one,
        &p.expected_tag,
        "garden",
    )
    .unwrap();
    assert_eq!(home.store().load().unwrap().saved.len(), 1);
    let mut bad = home.store().load().unwrap();
    bad.saved.push(bad.saved[0].clone());
    assert!(validate(&bad).is_err());
    let bad = Registry {
        saved: r.saved,
        ..Registry::default()
    };
    assert!(validate(&bad).is_err());
}
#[test]
fn failed_registry_commit_keeps_active_entries_and_saved_state_consistent() {
    let home = TestHome::new();
    let t = target(ParkingScope::All);
    seed(&home, vec![claim(10000, "web", Protocol::Tcp)], vec![]);
    // A non-file backup is a real store refusal and cannot publish a half-park.
    fs::create_dir(home.path().join("registry.toml.bak")).unwrap();
    let before = bytes(&home);
    assert!(
        parking_preview(
            &home.store(),
            &Policy::default(),
            &BTreeMap::new(),
            &silent,
            &t,
            ParkingAction::Park
        )
        .is_err()
    );
    assert_eq!(bytes(&home), before);
}
