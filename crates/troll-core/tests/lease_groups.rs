mod common;

use std::{cell::Cell, collections::HashSet, convert::Infallible, fs};

use time::{OffsetDateTime, SignedDuration, format_description::well_known::Rfc3339};
use troll_core::{
    Clock, Lease, LeaseGroup, LeaseGroupRequest, LeaseRequest, ListenerCheck, OperationError,
    Policy, ProbeError, Refused, Registry, Store, UpdateError, Zone, lease, lease_group,
    release_group, release_group_with_tag, release_lease, renew, renew_group, renew_group_with_tag,
    validate,
};

use common::TestHome;

const HOLDER: &str = "stack-test";

struct FixedClock(OffsetDateTime);

impl Clock for FixedClock {
    fn now(&self) -> OffsetDateTime {
        self.0
    }
}

struct Silent;

impl ListenerCheck for Silent {
    fn is_listening(&self, _port: u16) -> Result<bool, ProbeError> {
        Ok(false)
    }
}

fn clock() -> FixedClock {
    FixedClock(OffsetDateTime::parse("2026-12-04T10:00:00Z", &Rfc3339).unwrap())
}

fn request() -> LeaseGroupRequest {
    LeaseGroupRequest {
        lease: LeaseRequest {
            protocol: troll_core::Protocol::Tcp,
            project: "notes".into(),
            purpose: "preview".into(),
            holder: HOLDER.into(),
            holder_pid: Some(42),
            duration: Some(SignedDuration::days(5)),
            bind: Some("::1".parse().unwrap()),
        },
        components: vec!["web".into(), "db".into()],
    }
}

fn silent_snapshot() -> Result<HashSet<u16>, ProbeError> {
    Ok(HashSet::new())
}

fn allocate(store: &Store, clock: &FixedClock) -> LeaseGroup {
    lease_group(
        store,
        &Policy::default(),
        &silent_snapshot,
        clock,
        request(),
    )
    .unwrap()
}

#[test]
fn allocates_groups_with_distinct_ids_and_skips_enabled_zones() {
    let home = TestHome::new();
    let store = home.store();
    store
        .update::<_, OperationError>(|registry| {
            registry.zone.push(Zone {
                label: "protected".into(),
                reason: None,
                ports: vec!["20001".into()],
                protocol: None,
                enabled: true,
            });
            Ok(())
        })
        .unwrap();
    let clock = clock();
    let first = allocate(&store, &clock);
    let second = allocate(&store, &clock);
    assert_ne!(first.group, second.group);
    for group in [&first, &second] {
        let id = group.group.strip_prefix("g-").unwrap();
        assert_eq!(id.len(), 12);
        assert!(
            id.bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        );
        assert!(group.contiguous);
        for (lease, component) in group.leases.iter().zip(["web", "db"]) {
            assert_eq!(lease.component.as_deref(), Some(component));
            assert_eq!(lease.group.as_deref(), Some(group.group.as_str()));
            assert_eq!(lease.project, "notes");
            assert_eq!(lease.purpose, "preview");
            assert_eq!(lease.holder, HOLDER);
            assert_eq!(lease.holder_pid, Some(42));
            assert_eq!(lease.bind, "::1".parse::<std::net::IpAddr>().unwrap());
            assert_eq!(lease.leased_at, clock.now());
            assert_eq!(lease.expires_at - lease.leased_at, SignedDuration::days(5));
        }
    }
    let leases = store.load().unwrap().lease;
    assert_eq!(leases, [first.leases, second.leases].concat());
    assert_eq!(
        leases
            .iter()
            .map(|lease| lease.port)
            .collect::<HashSet<_>>(),
        HashSet::from([20002, 20003, 20004, 20005])
    );
}

#[test]
fn stack_allocation_uses_one_snapshot_for_all_candidates() {
    let home = TestHome::new();
    let scans = Cell::new(0);
    let stack = lease_group(
        &home.store(),
        &Policy::default(),
        &|| {
            scans.set(scans.get() + 1);
            Ok(HashSet::from([20001]))
        },
        &clock(),
        request(),
    )
    .unwrap();
    assert_eq!(
        stack
            .leases
            .iter()
            .map(|lease| lease.port)
            .collect::<Vec<_>>(),
        [20002, 20003]
    );
    assert_eq!(scans.get(), 1);
}

#[test]
fn renews_at_the_same_expiry_as_a_single_lease_and_releases_only_that_group() {
    let home = TestHome::new();
    let store = home.store();
    let started = clock();
    let group = allocate(&store, &started);
    let other = allocate(&store, &started);
    let single = lease(
        &store,
        &Policy::default(),
        &Silent,
        &started,
        request().lease,
    )
    .unwrap();
    let refreshed = FixedClock(started.now() + SignedDuration::hours(1));
    let policy = Policy {
        lease_default: SignedDuration::hours(2),
        lease_max: SignedDuration::hours(2),
        ..Policy::default()
    };
    let single = renew(
        &store,
        &policy,
        &refreshed,
        single.port,
        Some(HOLDER),
        None,
        None,
    )
    .unwrap();
    let renewed = renew_group(&store, &policy, &refreshed, &group.group, HOLDER, None).unwrap();
    assert_eq!(renewed.len(), 2);
    for (original, renewal) in group.leases.iter().zip(&renewed) {
        assert_eq!(
            renewal,
            &troll_core::Lease {
                expires_at: single.expires_at,
                ..original.clone()
            }
        );
        assert_eq!(renewal.expires_at - refreshed.now(), policy.lease_max);
    }

    let removed = release_group(&store, &group.group, HOLDER, None).unwrap();
    assert_eq!(removed, renewed);
    let leases = store.load().unwrap().lease;
    assert_eq!(leases, [other.leases, vec![single]].concat());
    for result in [
        release_group(&store, &group.group, HOLDER, None),
        renew_group(&store, &policy, &refreshed, &group.group, HOLDER, None),
    ] {
        assert!(matches!(
            result,
            Err(UpdateError::Operation(OperationError::Refused(Refused::GroupNotFound { group: id }))) if id == group.group
        ));
    }
}

#[test]
fn tagged_group_release_accepts_members_in_any_order() {
    let home = TestHome::new();
    let store = home.store();
    let group = allocate(&store, &clock());
    let other = allocate(&store, &clock());
    let member_tags = || group.leases.iter().rev().map(Lease::entry_tag);
    let tag = Registry::group_tag(member_tags());
    assert_ne!(tag, Registry::app_tag(member_tags()));

    assert_eq!(
        release_group_with_tag(&store, &group.group, HOLDER, &tag).unwrap(),
        group.leases
    );
    assert_eq!(store.load().unwrap().lease, other.leases);
}

#[test]
fn tagged_group_release_refuses_an_added_member() {
    let home = TestHome::new();
    let store = home.store();
    let group = allocate(&store, &clock());
    let tag = Registry::group_tag(group.leases.iter().map(Lease::entry_tag));
    let added = lease(
        &store,
        &Policy::default(),
        &Silent,
        &clock(),
        request().lease,
    )
    .unwrap();
    store
        .update(|registry| {
            let member = registry
                .lease
                .iter_mut()
                .find(|lease| lease.port == added.port)
                .unwrap();
            member.group = Some(group.group.clone());
            member.component = Some("cache".into());
            Ok::<_, Infallible>(())
        })
        .unwrap();

    let current = store.load().unwrap();
    assert_eq!(current.lease.len(), 3);
    assert!(matches!(
        release_group_with_tag(&store, &group.group, HOLDER, &tag),
        Err(UpdateError::Operation(OperationError::Refused(Refused::StaleGroup { group: id }))) if id == group.group
    ));
    assert_eq!(store.load().unwrap().lease, current.lease);
    assert_eq!(
        release_group(&store, &group.group, HOLDER, None).unwrap(),
        current.lease
    );
    assert!(store.load().unwrap().lease.is_empty());
}

#[test]
fn tagged_group_release_refuses_a_removed_member() {
    let home = TestHome::new();
    let store = home.store();
    let group = allocate(&store, &clock());
    let other = allocate(&store, &clock());
    let tag = Registry::group_tag(group.leases.iter().map(Lease::entry_tag));

    for member in &group.leases {
        release_lease(&store, member.port, None, None, None).unwrap();
        let current = store.load().unwrap();
        assert!(matches!(
            release_group_with_tag(&store, &group.group, HOLDER, &tag),
            Err(UpdateError::Operation(OperationError::Refused(Refused::StaleGroup { group: id }))) if id == group.group
        ));
        assert_eq!(store.load().unwrap().lease, current.lease);
    }
    assert_eq!(store.load().unwrap().lease, other.leases);
}

#[test]
fn renew_group_uses_an_explicit_duration_and_caps_it_at_the_policy_maximum() {
    let home = TestHome::new();
    let store = home.store();
    let started = clock();
    let group = allocate(&store, &started);
    let refreshed = FixedClock(started.now() + SignedDuration::minutes(5));
    let policy = Policy {
        lease_default: SignedDuration::hours(1),
        lease_max: SignedDuration::hours(2),
        ..Policy::default()
    };
    for (duration, expected) in [
        (SignedDuration::minutes(30), SignedDuration::minutes(30)),
        (SignedDuration::hours(3), policy.lease_max),
    ] {
        let leases = renew_group(
            &store,
            &policy,
            &refreshed,
            &group.group,
            HOLDER,
            Some(duration),
        )
        .unwrap();
        assert_eq!(leases.len(), group.leases.len());
        for (renewed, original) in leases.iter().zip(&group.leases) {
            assert_eq!(renewed.port, original.port);
            assert_eq!(renewed.leased_at, original.leased_at);
            assert_eq!(renewed.expires_at, refreshed.now() + expected);
        }
        assert_eq!(store.load().unwrap().lease, leases);
    }
}

#[test]
fn tagged_group_renew_accepts_the_complete_tag_and_preserves_other_groups() {
    let home = TestHome::new();
    let store = home.store();
    let started = clock();
    let group = allocate(&store, &started);
    let other = allocate(&store, &started);
    let tag = Registry::group_tag(group.leases.iter().rev().map(Lease::entry_tag));
    let refreshed = FixedClock(started.now() + SignedDuration::minutes(5));
    let policy = Policy {
        lease_max: SignedDuration::hours(2),
        lease_default: SignedDuration::hours(1),
        ..Policy::default()
    };

    let renewed = renew_group_with_tag(
        &store,
        &policy,
        &refreshed,
        &group.group,
        HOLDER,
        Some(SignedDuration::hours(3)),
        &tag,
    )
    .unwrap();
    assert_eq!(renewed.len(), group.leases.len());
    for (original, renewal) in group.leases.iter().zip(&renewed) {
        assert_eq!(
            renewal,
            &Lease {
                expires_at: refreshed.now() + policy.lease_max,
                ..original.clone()
            }
        );
    }
    assert_ne!(
        tag,
        Registry::group_tag(renewed.iter().map(Lease::entry_tag))
    );
    assert_eq!(
        store.load().unwrap().lease,
        [renewed, other.leases].concat()
    );
}

#[test]
fn tagged_group_renew_refuses_changed_membership_edits_and_renewals_without_writing() {
    for change in ["added", "removed", "edited", "renewed", "disappeared"] {
        let home = TestHome::new();
        let store = home.store();
        let started = clock();
        let group = allocate(&store, &started);
        let other = allocate(&store, &started);
        let tag = Registry::group_tag(group.leases.iter().map(Lease::entry_tag));
        let refreshed = FixedClock(started.now() + SignedDuration::minutes(5));
        if change == "renewed" {
            renew_group(
                &store,
                &Policy::default(),
                &refreshed,
                &group.group,
                HOLDER,
                Some(SignedDuration::hours(1)),
            )
            .unwrap();
        } else {
            store
                .update(|registry| {
                    match change {
                        "added" => {
                            let added = registry
                                .lease
                                .iter_mut()
                                .find(|lease| lease.port == other.leases[0].port)
                                .unwrap();
                            added.group = Some(group.group.clone());
                            added.component = Some("cache".into());
                        }
                        "removed" => registry
                            .lease
                            .retain(|lease| lease.port != group.leases[0].port),
                        "edited" => registry.lease[0].purpose = "changed after review".into(),
                        "disappeared" => registry
                            .lease
                            .retain(|lease| lease.group.as_deref() != Some(&group.group)),
                        _ => unreachable!(),
                    }
                    Ok::<_, Infallible>(())
                })
                .unwrap();
        }

        let files = || {
            ["registry.toml", "registry.toml.bak"]
                .map(|name| fs::read(home.path().join(name)).unwrap())
        };
        let before = files();
        assert!(
            matches!(
                renew_group_with_tag(
                    &store,
                    &Policy::default(),
                    &refreshed,
                    &group.group,
                    HOLDER,
                    Some(SignedDuration::hours(2)),
                    &tag,
                ),
                Err(UpdateError::Operation(OperationError::Refused(Refused::StaleGroup { group: id }))) if id == group.group
            ),
            "change: {change}"
        );
        assert_eq!(files(), before, "change: {change}");
        if change == "disappeared" {
            let empty_tag = Registry::group_tag(std::iter::empty::<String>());
            assert!(matches!(
                renew_group_with_tag(
                    &store,
                    &Policy::default(),
                    &refreshed,
                    &group.group,
                    HOLDER,
                    None,
                    &empty_tag,
                ),
                Err(UpdateError::Operation(OperationError::Refused(
                    Refused::StaleGroup { .. }
                )))
            ));
            assert_eq!(files(), before);
        }
    }
}

#[test]
fn a_different_holder_refuses_entire_group_renew_and_release_without_writing() {
    let home = TestHome::new();
    let store = home.store();
    let clock = clock();
    let group = allocate(&store, &clock);
    allocate(&store, &clock); // Create a backup before measuring writes.
    let mismatch = group.leases[0].port;
    let caller = "other";
    let registry = home.path().join("registry.toml");
    let backup = home.path().join("registry.toml.bak");
    let before = (fs::read(&registry).unwrap(), fs::read(&backup).unwrap());
    let expected = [(group.leases[0].port, group.leases[0].leased_at)];
    let tag = Registry::group_tag(group.leases.iter().map(Lease::entry_tag));
    for result in [
        renew_group(
            &store,
            &Policy::default(),
            &clock,
            &group.group,
            caller,
            None,
        ),
        renew_group_with_tag(
            &store,
            &Policy::default(),
            &clock,
            &group.group,
            caller,
            None,
            &tag,
        ),
        release_group(&store, &group.group, caller, None),
        release_group(&store, &group.group, caller, Some(&expected)),
    ] {
        assert!(matches!(
            result,
            Err(UpdateError::Operation(OperationError::Refused(Refused::NotHolder { port, holder })))
                if port == mismatch && holder == caller
        ));
        assert_eq!(
            (fs::read(&registry).unwrap(), fs::read(&backup).unwrap()),
            before
        );
    }
}

#[test]
fn validation_refuses_groups_with_mixed_membership_or_missing_component() {
    let home = TestHome::new();
    let store = home.store();
    allocate(&store, &clock());
    let valid = store.load().unwrap();
    validate(&valid).unwrap();
    for (project, holder, component, expected) in [
        ("other", HOLDER, Some("db"), "same project and holder"),
        ("notes", "other", Some("db"), "same project and holder"),
        ("notes", HOLDER, None, "component is required"),
    ] {
        let mut registry = valid.clone();
        registry.lease[1].project = project.into();
        registry.lease[1].holder = holder.into();
        registry.lease[1].component = component.map(str::to_owned);
        let error = validate(&registry).unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
    }
}

#[test]
fn targeted_group_cleanup_preserves_a_replacement_with_a_different_start_time() {
    let home = TestHome::new();
    let store = home.store();
    let group = allocate(&store, &clock());
    // The group label and holder still match. Only the start time distinguishes
    // the replacement from the lease the supervisor was given.
    let replacement = store
        .update::<_, OperationError>(|registry| {
            let mut replacement = registry.lease.remove(0);
            replacement.leased_at += SignedDuration::seconds(1);
            registry.lease.push(replacement.clone());
            Ok(replacement)
        })
        .unwrap();
    let expected: Vec<_> = group
        .leases
        .iter()
        .map(|lease| (lease.port, lease.leased_at))
        .collect();
    assert_eq!(
        release_group(&store, &group.group, HOLDER, Some(&expected)).unwrap(),
        [group.leases[1].clone()]
    );
    assert!(
        release_group(&store, &group.group, HOLDER, Some(&expected))
            .unwrap()
            .is_empty()
    );
    assert_eq!(store.load().unwrap().lease, [replacement]);
}

#[test]
fn invalid_group_requests_leave_no_leases() {
    let home = TestHome::new();
    let store = home.store();
    let policy = Policy::default();
    let clock = clock();
    for components in [vec![], vec!["a", "a"], vec!["bad:name"], vec!["UPPER"]] {
        let request = LeaseGroupRequest {
            components: components.into_iter().map(str::to_owned).collect(),
            ..request()
        };
        assert!(matches!(
            lease_group(&store, &policy, &silent_snapshot, &clock, request),
            Err(UpdateError::Operation(OperationError::InvalidRequest(_)))
        ));
    }
    let mut bad_fields = request();
    bad_fields.lease.holder_pid = Some(0);
    assert!(matches!(
        lease_group(&store, &policy, &silent_snapshot, &clock, bad_fields),
        Err(UpdateError::Operation(OperationError::InvalidRequest(_)))
    ));
    let mut bad_duration = request();
    bad_duration.lease.duration = Some(SignedDuration::ZERO);
    assert!(matches!(
        lease_group(
            &store,
            &policy,
            &silent_snapshot,
            &clock,
            bad_duration.clone()
        ),
        Err(UpdateError::Operation(OperationError::NonPositiveDuration))
    ));
    bad_duration.lease.duration = Some(policy.lease_max + SignedDuration::seconds(1));
    assert!(matches!(
        lease_group(&store, &policy, &silent_snapshot, &clock, bad_duration),
        Err(UpdateError::Operation(OperationError::Refused(Refused::DurationTooLong { max }))) if max == policy.lease_max
    ));
    assert!(!home.path().join("registry.toml").exists());
}
