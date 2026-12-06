mod common;

use std::{
    cell::RefCell,
    fs::{self, File},
    ops::RangeInclusive,
    time::Duration,
};

use time::{OffsetDateTime, SignedDuration, UtcOffset, format_description::well_known::Rfc3339};
use troll_core::{
    ClaimRequest, Clock, DEFAULT_BIND, DEFAULT_LEASE_RANGE, LeaseRequest, ListenerCheck,
    OperationError, ParseDurationError, Policy, PolicyError, ProbeError, Refused, Released, Role,
    Store, StoreError, UpdateError, claim, duplicate_ports, edit_lease, lease, parse_duration,
    release, release_claim, release_lease, renew,
};

use common::TestHome;

const PORT: u16 = 25100;

struct FixedClock(OffsetDateTime);

impl Clock for FixedClock {
    fn now(&self) -> OffsetDateTime {
        self.0
    }
}

fn clock() -> FixedClock {
    FixedClock(OffsetDateTime::parse("2026-11-29T00:15:00+02:00", &Rfc3339).unwrap())
}

#[derive(Default)]
struct Listeners<'a> {
    listening: &'a [u16],
    errors: &'a [u16],
    checked: RefCell<Vec<u16>>,
}

impl ListenerCheck for Listeners<'_> {
    fn is_listening(&self, port: u16) -> Result<bool, ProbeError> {
        self.checked.borrow_mut().push(port);
        if self.errors.contains(&port) {
            return Err(ProbeError::new(format!(
                "listener check failed on port {port}"
            )));
        }
        Ok(self.listening.contains(&port))
    }
}

fn claim_request(port: u16) -> ClaimRequest {
    ClaimRequest {
        port,
        protocol: troll_core::Protocol::Tcp,
        bind: None,
        project: "backend".into(),
        service: "web".into(),
        claimed_by: "agent@backend".into(),
        role: Role::App,
        container: None,
        used_by: None,
        web: None,
        component: None,
    }
}

fn lease_request() -> LeaseRequest {
    LeaseRequest {
        protocol: troll_core::Protocol::Tcp,
        project: "frontend".into(),
        purpose: "preview".into(),
        holder: "agent@frontend".into(),
        holder_pid: Some(42),
        duration: None,
        bind: None,
    }
}

fn policy_for(range: RangeInclusive<u16>) -> Policy {
    Policy {
        app_range: troll_core::DEFAULT_APP_RANGE,
        lease_range: range,
        ..Policy::default()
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

fn registry_and_backup_bytes(home: &TestHome) -> [Vec<u8>; 2] {
    ["registry.toml", "registry.toml.bak"].map(|name| fs::read(home.path().join(name)).unwrap())
}

#[test]
fn claim_saves_fields_and_uses_the_utc_date() {
    let home = TestHome::new();
    let store = home.store();
    let request = ClaimRequest {
        role: Role::Service,
        container: Some("cache-1".into()),
        used_by: Some(vec!["frontend".into()]),
        ..claim_request(PORT)
    };
    let entry = claim(&store, &clock(), request.clone()).unwrap();
    assert_eq!(entry.port, PORT);
    assert_eq!(entry.bind, DEFAULT_BIND);
    assert_eq!(entry.claimed.to_string(), "2026-11-28");
    assert_eq!(entry.project, request.project);
    assert_eq!(entry.service, request.service);
    assert_eq!(entry.claimed_by, request.claimed_by);
    assert_eq!(entry.role, request.role);
    assert_eq!(entry.container, request.container);
    assert_eq!(entry.used_by, request.used_by);
    assert_eq!(store.load().unwrap().permanent, [entry]);
}

#[test]
fn claim_refuses_numbers_already_held_on_distinct_binds() {
    let home = TestHome::new();
    let store = home.store();
    let other_bind = Some("::1".parse().unwrap());

    let entry = claim(
        &store,
        &clock(),
        ClaimRequest {
            bind: other_bind,
            ..claim_request(PORT)
        },
    )
    .unwrap();
    assert_refusal(
        claim(&store, &clock(), claim_request(PORT)),
        Refused::PortTaken {
            port: PORT,
            by: entry.project,
        },
    );

    let port = PORT + 1;
    let existing = lease(
        &store,
        &policy_for(port..=port),
        &Listeners::default(),
        &clock(),
        lease_request(),
    )
    .unwrap();
    assert_refusal(
        claim(
            &store,
            &clock(),
            ClaimRequest {
                bind: other_bind,
                ..claim_request(port)
            },
        ),
        Refused::PortTaken {
            port,
            by: existing.project,
        },
    );
    assert_eq!(store.load().unwrap().permanent.len(), 1);
}

#[test]
fn invalid_claim_project_is_rejected_before_locking_and_preserves_registry_bytes() {
    let home = TestHome::new();
    let store = home.store().with_lock_timeout(Duration::ZERO);
    let clock = clock();
    claim(&store, &clock, claim_request(PORT)).unwrap();
    claim(&store, &clock, claim_request(PORT + 1)).unwrap();
    let paths = ["registry.toml", "registry.toml.bak"].map(|name| home.path().join(name));
    let read_bytes = || paths.each_ref().map(|path| fs::read(path).unwrap());
    let before = read_bytes();
    let lock = File::options()
        .read(true)
        .write(true)
        .open(home.path().join("registry.lock"))
        .unwrap();
    lock.try_lock().unwrap();

    let request = ClaimRequest {
        project: "Demo".into(),
        ..claim_request(PORT + 2)
    };
    let error = claim(&store, &clock, request).unwrap_err();
    assert!(
        matches!(error, UpdateError::Operation(OperationError::InvalidRequest(message))
        if message.starts_with("project must match"))
    );
    assert_eq!(read_bytes(), before);
}

#[test]
fn invalid_lease_fields_are_rejected_before_store_access() {
    let parent = TestHome::new();
    let path = parent.path().join("missing");
    let store = Store::new(&path);
    let listeners = Listeners::default();
    let policy = Policy::default();
    let clock = clock();
    for (request, field) in [
        (
            LeaseRequest {
                project: "Demo".into(),
                ..lease_request()
            },
            "project",
        ),
        (
            LeaseRequest {
                purpose: String::new(),
                ..lease_request()
            },
            "purpose",
        ),
        (
            LeaseRequest {
                holder: "agent\n".into(),
                ..lease_request()
            },
            "holder",
        ),
        (
            LeaseRequest {
                holder_pid: Some(0),
                ..lease_request()
            },
            "holder_pid",
        ),
    ] {
        let error = lease(&store, &policy, &listeners, &clock, request).unwrap_err();
        assert!(
            matches!(error, UpdateError::Operation(OperationError::InvalidRequest(ref message))
            if message.starts_with(&format!("{field} must"))),
            "{error:?}"
        );
    }
    assert!(listeners.checked.borrow().is_empty());
    assert!(!path.exists());
}

#[test]
fn policy_validates_ranges_durations_and_ephemeral_overlap() {
    let default = Policy::default();
    assert_eq!(default.lease_default, SignedDuration::hours(24));
    assert_eq!(default.lease_max, SignedDuration::days(7));
    assert_eq!(default.lease_range, 20000..=24999);

    assert_eq!(default.validate(None), Ok(()));
    assert_eq!(default.validate(Some(25000..=32000)), Ok(()));
    assert_eq!(
        default.validate(Some(24999..=32000)),
        Err(PolicyError::EphemeralOverlap)
    );
    assert_eq!(
        default.validate(Some(19999..=20000)),
        Err(PolicyError::EphemeralOverlap)
    );
    assert_eq!(
        policy_for(0..=PORT).validate(None),
        Err(PolicyError::ZeroPort)
    );
    assert_eq!(
        policy_for(RangeInclusive::new(PORT + 1, PORT)).validate(None),
        Err(PolicyError::EmptyRange)
    );
    assert_eq!(policy_for(PORT..=PORT).validate(None), Ok(()));

    let mut consumed = PORT..=PORT;
    assert_eq!(consumed.next(), Some(PORT));
    assert_eq!(
        policy_for(consumed).validate(None),
        Err(PolicyError::EmptyRange)
    );
    assert_eq!(
        Policy {
            app_range: troll_core::DEFAULT_APP_RANGE,
            lease_default: SignedDuration::days(8),
            ..default.clone()
        }
        .validate(None),
        Err(PolicyError::DefaultExceedsMax),
    );
    assert_eq!(
        Policy {
            app_range: troll_core::DEFAULT_APP_RANGE,
            lease_max: SignedDuration::ZERO,
            ..default
        }
        .validate(None),
        Err(PolicyError::NonPositiveDuration),
    );
}

#[test]
fn lease_skips_held_numbers_and_stops_at_the_first_verified_free_port() {
    let home = TestHome::new();
    let store = home.store();
    let clock = clock();
    claim(
        &store,
        &clock,
        ClaimRequest {
            bind: Some("::1".parse().unwrap()),
            ..claim_request(PORT)
        },
    )
    .unwrap();
    let taken = PORT + 1;
    lease(
        &store,
        &policy_for(taken..=taken),
        &Listeners::default(),
        &clock,
        LeaseRequest {
            bind: Some("::1".parse().unwrap()),
            ..lease_request()
        },
    )
    .unwrap();

    let policy = policy_for(PORT..=PORT + 5);
    let probes = Listeners {
        listening: &[PORT + 2],
        errors: &[PORT + 3],
        ..Listeners::default()
    };
    let request = lease_request();
    let first = lease(&store, &policy, &probes, &clock, request.clone()).unwrap();
    assert_eq!(*probes.checked.borrow(), [PORT + 2, PORT + 3, PORT + 4]);
    let second = lease(&store, &policy, &probes, &clock, request.clone()).unwrap();
    assert_eq!(first.port, PORT + 4);
    assert_eq!(second.port, PORT + 5);
    assert_eq!(first.bind, DEFAULT_BIND);
    assert_eq!(first.project, request.project);
    assert_eq!(first.holder, request.holder);
    assert_eq!(first.holder_pid, request.holder_pid);
    assert_eq!(first.purpose, request.purpose);
    assert_eq!(first.leased_at.offset(), UtcOffset::UTC);
    assert_eq!(first.leased_at, clock.now());
    assert_eq!(first.expires_at - first.leased_at, policy.lease_default);
    assert_eq!(store.load().unwrap().lease[1..], [first, second]);
}

#[test]
fn lease_all_candidates_listening_returns_range_exhausted() {
    let home = TestHome::new();
    let store = home.store();
    let range = PORT..=PORT + 2;
    claim(&store, &clock(), claim_request(PORT)).unwrap();

    assert_refusal(
        lease(
            &store,
            &policy_for(range.clone()),
            &Listeners {
                listening: &[PORT + 1, PORT + 2],
                ..Listeners::default()
            },
            &clock(),
            lease_request(),
        ),
        Refused::RangeExhausted { range },
    );
    assert!(store.load().unwrap().lease.is_empty());
}

#[test]
fn lease_without_a_verified_free_port_returns_the_first_probe_error() {
    let home = TestHome::new();
    let store = home.store();
    let range = PORT..=PORT + 2;
    for (listening, errors) in [
        (&[][..], &[PORT, PORT + 1, PORT + 2][..]),
        (&[PORT + 1][..], &[PORT, PORT + 2][..]),
    ] {
        let probes = Listeners {
            listening,
            errors,
            ..Listeners::default()
        };
        let error = lease(
            &store,
            &policy_for(range.clone()),
            &probes,
            &clock(),
            lease_request(),
        )
        .unwrap_err();
        assert!(
            matches!(error, UpdateError::Operation(OperationError::Probe(ref message))
            if message == &format!("listener check failed on port {PORT}")),
            "{error:?}"
        );
        assert_eq!(*probes.checked.borrow(), [PORT, PORT + 1, PORT + 2]);
    }
    assert!(!home.path().join("registry.toml").exists());
}

#[test]
fn lease_respects_custom_duration_bind_and_policy_default() {
    let home = TestHome::new();
    let store = home.store();
    let policy = Policy {
        app_range: troll_core::DEFAULT_APP_RANGE,
        lease_default: SignedDuration::hours(2),
        ..Policy::default()
    };
    let listeners = Listeners::default();
    let clock = clock();
    let default = lease(&store, &policy, &listeners, &clock, lease_request()).unwrap();
    assert_eq!(default.port, *DEFAULT_LEASE_RANGE.start());
    assert_eq!(
        default.expires_at - default.leased_at,
        SignedDuration::hours(2)
    );

    let bind = "::1".parse().unwrap();
    let duration = SignedDuration::minutes(90);
    let request = LeaseRequest {
        duration: Some(duration),
        bind: Some(bind),
        ..lease_request()
    };
    let custom = lease(&store, &policy, &listeners, &clock, request).unwrap();
    assert_eq!(custom.port, default.port + 1);
    assert_eq!(custom.expires_at - custom.leased_at, duration);
    assert_eq!(custom.bind, bind);
}

#[test]
fn lease_refuses_duration_over_max_and_rejects_nonpositive_input() {
    let home = TestHome::new();
    let store = home.store();
    let policy = Policy::default();
    let listeners = Listeners::default();
    let clock = clock();
    let request = |duration| LeaseRequest {
        duration: Some(duration),
        ..lease_request()
    };
    assert_refusal(
        lease(
            &store,
            &policy,
            &listeners,
            &clock,
            request(policy.lease_max + SignedDuration::SECOND),
        ),
        Refused::DurationTooLong {
            max: policy.lease_max,
        },
    );
    assert!(matches!(
        lease(
            &store,
            &policy,
            &listeners,
            &clock,
            request(SignedDuration::ZERO)
        ),
        Err(UpdateError::Operation(OperationError::NonPositiveDuration))
    ));
    assert!(store.load().unwrap().lease.is_empty());

    let max = lease(
        &store,
        &policy,
        &listeners,
        &clock,
        request(policy.lease_max),
    )
    .unwrap();
    assert_eq!(max.expires_at - max.leased_at, policy.lease_max);
}

#[test]
fn lease_errors_if_expiry_cannot_be_stored() {
    let home = TestHome::new();
    let store = home.store();
    let clock = FixedClock(OffsetDateTime::parse("9999-12-31T23:59:59Z", &Rfc3339).unwrap());
    assert!(matches!(
        lease(
            &store,
            &Policy::default(),
            &Listeners::default(),
            &clock,
            lease_request()
        ),
        Err(UpdateError::Operation(OperationError::TimestampOutOfRange))
    ));
    assert!(!home.path().join("registry.toml").exists());
}

#[test]
fn lease_keeps_lock_timeout_separate_from_refusals() {
    let home = TestHome::new();
    let store = home.store().with_lock_timeout(Duration::ZERO);
    store.load().unwrap();
    let lock = File::options()
        .read(true)
        .write(true)
        .open(home.path().join("registry.lock"))
        .unwrap();
    lock.try_lock().unwrap();
    assert!(matches!(
        lease(
            &store,
            &Policy::default(),
            &Listeners::default(),
            &clock(),
            lease_request()
        ),
        Err(UpdateError::Store(StoreError::Locked { .. }))
    ));
}

#[test]
fn renew_checks_holder_and_resets_from_now_with_a_cap() {
    let home = TestHome::new();
    let store = home.store();
    let policy = Policy::default();
    let original = lease(
        &store,
        &policy,
        &Listeners::default(),
        &clock(),
        lease_request(),
    )
    .unwrap();
    let port = original.port;
    let now = FixedClock(clock().now() + SignedDuration::hours(2));

    assert_refusal(
        renew(
            &store,
            &policy,
            &now,
            port,
            Some("someone-else"),
            None,
            None,
        ),
        Refused::NotHolder {
            port,
            holder: "someone-else".into(),
        },
    );
    assert_eq!(
        store.load().unwrap().lease.as_slice(),
        std::slice::from_ref(&original)
    );

    let default = renew(
        &store,
        &policy,
        &now,
        port,
        Some(&original.holder),
        None,
        None,
    )
    .unwrap();
    assert_eq!(default.expires_at, now.now() + policy.lease_default);
    let custom = renew(
        &store,
        &policy,
        &now,
        port,
        None,
        Some(SignedDuration::hours(3)),
        None,
    )
    .unwrap();
    assert_eq!(custom.expires_at, now.now() + SignedDuration::hours(3));
    let capped = renew(
        &store,
        &policy,
        &now,
        port,
        None,
        Some(SignedDuration::days(30)),
        None,
    )
    .unwrap();
    assert_eq!(capped.expires_at, now.now() + policy.lease_max);
    assert_eq!(capped.leased_at, original.leased_at);
    assert_eq!(store.load().unwrap().lease, [capped]);
}

#[test]
fn renew_and_release_refuse_missing_ports() {
    let home = TestHome::new();
    let store = home.store();
    assert_refusal(
        release(&store, PORT, None, true),
        Refused::NotFound { port: PORT },
    );
    claim(&store, &clock(), claim_request(PORT)).unwrap();
    assert_refusal(
        renew(&store, &Policy::default(), &clock(), PORT, None, None, None),
        Refused::NotFound { port: PORT },
    );
}

#[test]
fn release_checks_lease_holder_when_provided() {
    let home = TestHome::new();
    let store = home.store();
    let policy = Policy::default();
    let listeners = Listeners::default();
    let first = lease(&store, &policy, &listeners, &clock(), lease_request()).unwrap();
    assert_refusal(
        release(&store, first.port, Some("other-holder"), true),
        Refused::NotHolder {
            port: first.port,
            holder: "other-holder".into(),
        },
    );
    assert_eq!(
        release(&store, first.port, Some(&first.holder), false).unwrap(),
        Released::Lease(first)
    );
    let second = lease(&store, &policy, &listeners, &clock(), lease_request()).unwrap();
    assert_eq!(
        release(&store, second.port, None, false).unwrap(),
        Released::Lease(second)
    );
    assert!(store.load().unwrap().lease.is_empty());
}

#[test]
fn release_shared_service_requires_force_and_reports_dependents() {
    let home = TestHome::new();
    let store = home.store();
    let used_by = vec!["frontend".into(), "jobs".into()];
    let shared = claim(
        &store,
        &clock(),
        ClaimRequest {
            role: Role::Service,
            used_by: Some(used_by.clone()),
            ..claim_request(PORT)
        },
    )
    .unwrap();
    assert_refusal(
        release(&store, PORT, None, false),
        Refused::SharedService {
            port: PORT,
            used_by,
        },
    );
    assert_eq!(
        store.load().unwrap().permanent.as_slice(),
        std::slice::from_ref(&shared)
    );
    assert_eq!(
        release(&store, PORT, None, true).unwrap(),
        Released::Permanent(shared)
    );

    let unshared = claim(
        &store,
        &clock(),
        ClaimRequest {
            role: Role::Service,
            ..claim_request(PORT)
        },
    )
    .unwrap();
    assert_eq!(
        release(&store, PORT, None, false).unwrap(),
        Released::Permanent(unshared)
    );
    assert!(store.load().unwrap().permanent.is_empty());
}

#[test]
fn release_claim_removes_only_the_selected_claim() {
    let home = TestHome::new();
    let store = home.store();
    let selected = claim(&store, &clock(), claim_request(PORT)).unwrap();
    let other = claim(&store, &clock(), claim_request(PORT + 1)).unwrap();

    assert_eq!(release_claim(&store, PORT, false, None).unwrap(), selected);
    assert_eq!(store.load().unwrap().permanent, [other]);
}

#[test]
fn release_claim_refuses_a_lease_only_port_without_writing() {
    let home = TestHome::new();
    let store = home.store();
    claim(&store, &clock(), claim_request(PORT + 1)).unwrap();
    let entry = lease(
        &store,
        &policy_for(PORT..=PORT),
        &Listeners::default(),
        &clock(),
        lease_request(),
    )
    .unwrap();
    let before = registry_and_backup_bytes(&home);

    assert_refusal(
        release_claim(&store, PORT, true, None),
        Refused::NotFound { port: PORT },
    );
    assert_eq!(registry_and_backup_bytes(&home), before);
    assert_eq!(store.load().unwrap().lease, [entry]);
}

#[test]
fn release_claim_requires_force_for_a_shared_service_without_writing_on_refusal() {
    let home = TestHome::new();
    let store = home.store();
    let other = claim(&store, &clock(), claim_request(PORT + 1)).unwrap();
    let used_by = vec!["frontend".into(), "jobs".into()];
    let shared = claim(
        &store,
        &clock(),
        ClaimRequest {
            role: Role::Service,
            used_by: Some(used_by.clone()),
            ..claim_request(PORT)
        },
    )
    .unwrap();
    let before = registry_and_backup_bytes(&home);

    assert_refusal(
        release_claim(&store, PORT, false, None),
        Refused::SharedService {
            port: PORT,
            used_by,
        },
    );
    assert_eq!(registry_and_backup_bytes(&home), before);

    assert_eq!(release_claim(&store, PORT, true, None).unwrap(), shared);
    assert_eq!(store.load().unwrap().permanent, [other]);
}

#[test]
fn release_claim_checks_the_tag_before_force_and_shared_service_guards() {
    let home = TestHome::new();
    let store = home.store();
    let original = claim(
        &store,
        &clock(),
        ClaimRequest {
            role: Role::Service,
            ..claim_request(PORT)
        },
    )
    .unwrap();
    let tag = original.entry_tag();
    let updated = troll_core::edit_permanent(
        &store,
        PORT,
        &tag,
        troll_core::PermanentChanges {
            used_by: Some(vec!["new-dependent".into()]),
            ..Default::default()
        },
    )
    .unwrap();
    let before = registry_and_backup_bytes(&home);
    for force_shared in [false, true] {
        assert_refusal(
            release_claim(&store, PORT, force_shared, Some(&tag)),
            Refused::Stale { port: PORT },
        );
        assert_eq!(registry_and_backup_bytes(&home), before);
    }
    assert_eq!(
        release_claim(&store, PORT, true, Some(&updated.entry_tag())).unwrap(),
        updated
    );
}

#[test]
fn release_lease_checks_holder_and_removes_the_lease() {
    let home = TestHome::new();
    let store = home.store();
    let entry = lease(
        &store,
        &policy_for(PORT..=PORT),
        &Listeners::default(),
        &clock(),
        lease_request(),
    )
    .unwrap();
    assert_refusal(
        release_lease(&store, PORT, Some("other-holder"), None, None),
        Refused::NotHolder {
            port: PORT,
            holder: "other-holder".into(),
        },
    );
    assert_eq!(
        store.load().unwrap().lease.as_slice(),
        std::slice::from_ref(&entry)
    );
    assert_eq!(
        release_lease(&store, PORT, Some(&entry.holder), None, None).unwrap(),
        entry
    );
    assert!(store.load().unwrap().lease.is_empty());
}

#[test]
fn release_lease_checks_the_reviewed_tag_and_start_time() {
    let home = TestHome::new();
    let store = home.store();
    let policy = policy_for(PORT..=PORT);
    let clock = clock();
    let reviewed = lease(
        &store,
        &policy,
        &Listeners::default(),
        &clock,
        lease_request(),
    )
    .unwrap();
    let edited = edit_lease(
        &store,
        &policy,
        &clock,
        PORT,
        &reviewed.entry_tag(),
        Some("new purpose".into()),
        None,
    )
    .unwrap();
    assert_eq!(reviewed.leased_at, edited.leased_at);

    let current = edited.entry_tag();
    let registry = store.load().unwrap();
    assert_refusal(
        release_lease(
            &store,
            PORT,
            None,
            Some(reviewed.leased_at),
            Some(&reviewed.entry_tag()),
        ),
        Refused::Stale { port: PORT },
    );
    assert_eq!(store.load().unwrap().lease, registry.lease);
    assert_refusal(
        release_lease(
            &store,
            PORT,
            None,
            Some(reviewed.leased_at - SignedDuration::seconds(1)),
            Some(&current),
        ),
        Refused::Changed { port: PORT },
    );
    assert_eq!(store.load().unwrap().lease, registry.lease);

    assert_eq!(
        release_lease(&store, PORT, None, Some(edited.leased_at), Some(&current)).unwrap(),
        edited
    );
    assert!(store.load().unwrap().lease.is_empty());
}

#[test]
fn release_lease_refuses_a_port_held_only_by_a_permanent_claim() {
    let home = TestHome::new();
    let store = home.store();
    let entry = claim(&store, &clock(), claim_request(PORT)).unwrap();
    assert_refusal(
        release_lease(&store, PORT, None, None, None),
        Refused::NotFound { port: PORT },
    );
    assert_eq!(store.load().unwrap().permanent, [entry]);
}

#[test]
fn guarded_lease_mutations_refuse_a_replacement_until_given_its_start_time() {
    let home = TestHome::new();
    let store = home.store();
    let policy = policy_for(PORT..=PORT);
    let listeners = Listeners::default();
    let original = lease(&store, &policy, &listeners, &clock(), lease_request()).unwrap();
    assert_eq!(
        release_lease(&store, PORT, None, None, None).unwrap(),
        original
    );
    let later = FixedClock(original.leased_at + SignedDuration::hours(1));
    let replacement = lease(&store, &policy, &listeners, &later, lease_request()).unwrap();

    assert_refusal(
        renew(
            &store,
            &policy,
            &later,
            PORT,
            None,
            Some(SignedDuration::hours(2)),
            Some(original.leased_at),
        ),
        Refused::Changed { port: PORT },
    );
    assert_refusal(
        release_lease(&store, PORT, None, Some(original.leased_at), None),
        Refused::Changed { port: PORT },
    );
    assert_eq!(
        store.load().unwrap().lease.as_slice(),
        std::slice::from_ref(&replacement)
    );

    let renewed = renew(
        &store,
        &policy,
        &later,
        PORT,
        None,
        Some(SignedDuration::hours(2)),
        Some(replacement.leased_at),
    )
    .unwrap();
    assert_eq!(renewed.leased_at, replacement.leased_at);
    assert_eq!(renewed.expires_at, later.now() + SignedDuration::hours(2));
    assert_eq!(
        release_lease(&store, PORT, None, Some(replacement.leased_at), None).unwrap(),
        renewed
    );
    assert!(store.load().unwrap().lease.is_empty());
}

#[test]
fn legacy_duplicate_ports_load_and_port_only_mutations_refuse_ambiguity() {
    let home = TestHome::new();
    let store = home.store();
    let mixed_port = PORT + 2;
    let claim_port = PORT + 1;
    let path = home.path().join("registry.toml");
    let fixture = format!(
        r#"schema = 1

[[permanent]]
port = {mixed_port}
project = "backend"
service = "web"
claimed = "2026-11-28"
claimed_by = "agent@backend"

[[permanent]]
port = {mixed_port}
bind = "127.0.0.2"
project = "jobs"
service = "queue"
claimed = "2026-11-28"
claimed_by = "agent@jobs"

[[permanent]]
port = {claim_port}
project = "reports"
service = "stats"
claimed = "2026-11-28"
claimed_by = "agent@reports"

[[permanent]]
port = {claim_port}
bind = "127.0.0.2"
project = "blog"
service = "web"
claimed = "2026-11-28"
claimed_by = "agent@blog"

[[lease]]
port = {mixed_port}
bind = "::1"
project = "frontend"
purpose = "preview"
holder = "agent@frontend"
leased_at = "2026-11-28T22:15:00Z"
expires_at = "2026-11-29T22:15:00Z"

[[lease]]
port = {PORT}
project = "frontend"
purpose = "preview"
holder = "agent@frontend"
leased_at = "2026-11-28T22:15:00Z"
expires_at = "2026-11-29T22:15:00Z"

[[lease]]
port = {PORT}
bind = "::1"
project = "docs"
purpose = "preview"
holder = "agent@docs"
leased_at = "2026-11-28T22:15:00Z"
expires_at = "2026-11-29T22:15:00Z"
"#
    );
    fs::write(&path, &fixture).unwrap();
    let initial = store.load().unwrap();
    assert_eq!(duplicate_ports(&initial), [PORT, claim_port, mixed_port]);

    let holder = Some("agent@frontend");
    for port in [PORT, claim_port, mixed_port] {
        assert_refusal(
            release(&store, port, holder, true),
            Refused::Ambiguous { port },
        );
    }
    assert_refusal(
        renew(
            &store,
            &Policy::default(),
            &clock(),
            PORT,
            holder,
            None,
            None,
        ),
        Refused::Ambiguous { port: PORT },
    );
    assert_refusal(
        release_lease(&store, PORT, holder, None, None),
        Refused::Ambiguous { port: PORT },
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), fixture);

    fs::write(home.path().join("registry.toml.bak"), "schema = 1\n").unwrap();
    let before = registry_and_backup_bytes(&home);
    assert_refusal(
        release_claim(&store, claim_port, true, None),
        Refused::Ambiguous { port: claim_port },
    );
    assert_eq!(registry_and_backup_bytes(&home), before);

    let renewed = renew(
        &store,
        &Policy::default(),
        &clock(),
        mixed_port,
        holder,
        None,
        None,
    )
    .unwrap();
    assert_eq!(
        release_lease(&store, mixed_port, holder, None, None).unwrap(),
        renewed
    );
    let remaining = store.load().unwrap();
    assert_eq!(remaining.permanent, initial.permanent);
    assert_eq!(remaining.lease, initial.lease[1..]);
}

#[test]
fn duration_parser_accepts_each_single_unit() {
    for (text, expected) in [
        ("90s", SignedDuration::seconds(90)),
        ("30m", SignedDuration::minutes(30)),
        ("24h", SignedDuration::hours(24)),
        ("7d", SignedDuration::days(7)),
    ] {
        assert_eq!(parse_duration(text), Ok(expected));
    }
    assert_eq!(
        parse_duration("9223372036854775807s"),
        Ok(SignedDuration::seconds(i64::MAX))
    );
}

#[test]
fn duration_parser_rejects_zero_overflow_and_invalid_syntax() {
    assert_eq!(parse_duration("0h"), Err(ParseDurationError::Zero));
    assert_eq!(
        parse_duration("9223372036854775808s"),
        Err(ParseDurationError::Overflow)
    );
    assert_eq!(
        parse_duration("9223372036854775807m"),
        Err(ParseDurationError::Overflow)
    );
    for invalid in [
        "", "24", "1w", "+1s", "-1s", "1h30m", " 1s", "1 h", "1hs", "1µs",
    ] {
        assert_eq!(
            parse_duration(invalid),
            Err(ParseDurationError::InvalidFormat),
            "{invalid}"
        );
    }
}

#[test]
fn lease_and_store_respect_os_excluded_ranges_and_without_dir_sync() {
    let home = TestHome::new();
    let store = Store::new(home.path()).without_dir_sync();
    let policy = Policy {
        lease_range: 20100..=20104,
        excluded_ranges: vec![20100..=20101, 20104..=20104],
        ..Policy::default()
    };
    let listeners = Listeners::default();
    let leased = lease(&store, &policy, &listeners, &clock(), lease_request()).unwrap();
    assert_eq!(leased.port, 20102);

    let reloaded = store.load().unwrap();
    assert_eq!(reloaded.lease.len(), 1);
    assert_eq!(reloaded.lease[0].port, 20102);
}
