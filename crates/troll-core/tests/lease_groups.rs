mod common;

use std::{collections::HashSet, fs};

use time::{OffsetDateTime, SignedDuration, format_description::well_known::Rfc3339};
use troll_core::{
    Clock, LeaseGroup, LeaseGroupRequest, LeaseRequest, ListenerCheck, OperationError, Policy,
    ProbeError, Refused, Store, UpdateError, Zone, lease, lease_group, release_group, renew,
    renew_group,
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

fn allocate(store: &Store, clock: &FixedClock) -> LeaseGroup {
    lease_group(store, &Policy::default(), &Silent, clock, request()).unwrap()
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
fn a_single_holder_mismatch_refuses_renew_and_release_without_writing() {
    let home = TestHome::new();
    let store = home.store();
    let clock = clock();
    let group = allocate(&store, &clock);
    let mismatch = group.leases[1].port;
    store
        .update::<_, OperationError>(|registry| {
            registry.lease[1].holder = "other".into();
            Ok(())
        })
        .unwrap();

    let registry = home.path().join("registry.toml");
    let backup = home.path().join("registry.toml.bak");
    let before = (fs::read(&registry).unwrap(), fs::read(&backup).unwrap());
    let expected = [(group.leases[0].port, group.leases[0].leased_at)];
    for result in [
        renew_group(
            &store,
            &Policy::default(),
            &clock,
            &group.group,
            HOLDER,
            None,
        ),
        release_group(&store, &group.group, HOLDER, None),
        release_group(&store, &group.group, HOLDER, Some(&expected)),
    ] {
        assert!(matches!(
            result,
            Err(UpdateError::Operation(OperationError::Refused(Refused::NotHolder { port, holder })))
                if port == mismatch && holder == HOLDER
        ));
        assert_eq!(
            (fs::read(&registry).unwrap(), fs::read(&backup).unwrap()),
            before
        );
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
            lease_group(&store, &policy, &Silent, &clock, request),
            Err(UpdateError::Operation(OperationError::InvalidRequest(_)))
        ));
    }
    let mut bad_fields = request();
    bad_fields.lease.holder_pid = Some(0);
    assert!(matches!(
        lease_group(&store, &policy, &Silent, &clock, bad_fields),
        Err(UpdateError::Operation(OperationError::InvalidRequest(_)))
    ));
    let mut bad_duration = request();
    bad_duration.lease.duration = Some(SignedDuration::ZERO);
    assert!(matches!(
        lease_group(&store, &policy, &Silent, &clock, bad_duration.clone()),
        Err(UpdateError::Operation(OperationError::NonPositiveDuration))
    ));
    bad_duration.lease.duration = Some(policy.lease_max + SignedDuration::seconds(1));
    assert!(matches!(
        lease_group(&store, &policy, &Silent, &clock, bad_duration),
        Err(UpdateError::Operation(OperationError::Refused(Refused::DurationTooLong { max }))) if max == policy.lease_max
    ));
    assert!(!home.path().join("registry.toml").exists());
}
