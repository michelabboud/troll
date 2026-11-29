mod common;

use std::{fs::File, net::IpAddr, ops::RangeInclusive, time::Duration};

use time::{OffsetDateTime, SignedDuration, UtcOffset, format_description::well_known::Rfc3339};
use troll_core::{
    ClaimRequest, Clock, DEFAULT_BIND, DEFAULT_LEASE_RANGE, LeaseRequest, ListenerCheck,
    OperationError, ParseDurationError, Policy, PolicyError, ProbeError, Refused, Released, Role,
    StoreError, UpdateError, claim, lease, parse_duration, release, renew,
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
}

impl ListenerCheck for Listeners<'_> {
    fn is_listening(&self, port: u16) -> Result<bool, ProbeError> {
        if self.errors.contains(&port) {
            return Err(ProbeError::new("listener check failed"));
        }
        Ok(self.listening.contains(&port))
    }
}

fn claim_request(port: u16) -> ClaimRequest {
    ClaimRequest {
        port,
        bind: None,
        project: "backend".into(),
        service: "web".into(),
        claimed_by: "agent@backend".into(),
        role: Role::App,
        container: None,
        used_by: None,
    }
}

fn lease_request() -> LeaseRequest {
    LeaseRequest {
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
fn claim_refuses_existing_overlaps_in_both_tiers() {
    let home = TestHome::new();
    let store = home.store();
    let wildcard: IpAddr = "::".parse().unwrap();

    let entry = claim(
        &store,
        &clock(),
        ClaimRequest {
            bind: Some(wildcard),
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
                bind: Some(wildcard),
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
            lease_default: SignedDuration::days(8),
            ..default.clone()
        }
        .validate(None),
        Err(PolicyError::DefaultExceedsMax),
    );
    assert_eq!(
        Policy {
            lease_max: SignedDuration::ZERO,
            ..default
        }
        .validate(None),
        Err(PolicyError::NonPositiveDuration),
    );
}

#[test]
fn lease_picks_the_lowest_port_after_registry_and_probe_exclusions() {
    let home = TestHome::new();
    let store = home.store();
    let clock = clock();
    claim(
        &store,
        &clock,
        ClaimRequest {
            bind: Some("::".parse().unwrap()),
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
        lease_request(),
    )
    .unwrap();

    let policy = policy_for(PORT..=PORT + 5);
    let probes = Listeners {
        listening: &[PORT + 2],
        errors: &[PORT + 3],
    };
    let request = lease_request();
    let first = lease(&store, &policy, &probes, &clock, request.clone()).unwrap();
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
fn lease_exhausted_range_returns_a_typed_refusal() {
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
fn lease_respects_custom_duration_bind_and_policy_default() {
    let home = TestHome::new();
    let store = home.store();
    let policy = Policy {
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
    assert_eq!(custom.port, default.port);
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
        renew(&store, &policy, &now, port, Some("someone-else"), None),
        Refused::NotHolder {
            port,
            holder: "someone-else".into(),
        },
    );
    assert_eq!(
        store.load().unwrap().lease.as_slice(),
        std::slice::from_ref(&original)
    );

    let default = renew(&store, &policy, &now, port, Some(&original.holder), None).unwrap();
    assert_eq!(default.expires_at, now.now() + policy.lease_default);
    let custom = renew(
        &store,
        &policy,
        &now,
        port,
        None,
        Some(SignedDuration::hours(3)),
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
        renew(&store, &Policy::default(), &clock(), PORT, None, None),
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
fn port_only_mutations_refuse_ambiguous_entries() {
    let home = TestHome::new();
    let store = home.store();
    let policy = policy_for(PORT..=PORT);
    let clock = clock();
    let listeners = Listeners::default();

    claim(&store, &clock, claim_request(PORT)).unwrap();
    let v6_bind = Some("::1".parse().unwrap());
    let request = LeaseRequest {
        bind: v6_bind,
        holder: "other-holder".into(),
        ..lease_request()
    };
    lease(&store, &policy, &listeners, &clock, request.clone()).unwrap();
    assert_refusal(
        release(&store, PORT, None, true),
        Refused::Ambiguous { port: PORT },
    );
    assert!(renew(&store, &policy, &clock, PORT, None, None).is_ok());

    let claims_home = TestHome::new();
    let claims = claims_home.store();
    claim(&claims, &clock, claim_request(PORT)).unwrap();
    let second_claim = ClaimRequest {
        bind: Some("127.0.0.2".parse().unwrap()),
        ..claim_request(PORT)
    };
    claim(&claims, &clock, second_claim).unwrap();
    assert_refusal(
        release(&claims, PORT, None, true),
        Refused::Ambiguous { port: PORT },
    );

    let leases_home = TestHome::new();
    let leases = leases_home.store();
    let v6_lease = lease(&leases, &policy, &listeners, &clock, request).unwrap();
    let v4_lease = lease(&leases, &policy, &listeners, &clock, lease_request()).unwrap();
    assert_refusal(
        release(&leases, PORT, Some(&v4_lease.holder), false),
        Refused::Ambiguous { port: PORT },
    );
    assert_refusal(
        renew(&leases, &policy, &clock, PORT, Some(&v4_lease.holder), None),
        Refused::Ambiguous { port: PORT },
    );
    assert_eq!(leases.load().unwrap().lease, [v6_lease, v4_lease]);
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
