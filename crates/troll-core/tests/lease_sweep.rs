mod common;

use std::{cell::Cell, convert::Infallible, fs};

use time::{OffsetDateTime, SignedDuration, format_description::well_known::Rfc3339};
use troll_core::{
    Clock, DEFAULT_BIND, Lease, LeaseState, ListenerCheck, ProbeError, ProcessCheck, Store,
    SweepReport, lease_state, list_leases, sweep,
};

use common::TestHome;

const PORT: u16 = 26100;
const DEAD_PID: u32 = 10;
const UNKNOWN_PID: u32 = 11;

struct FixedClock(OffsetDateTime);

impl Clock for FixedClock {
    fn now(&self) -> OffsetDateTime {
        self.0
    }
}

fn clock() -> FixedClock {
    FixedClock(OffsetDateTime::parse("2026-11-29T10:00:00Z", &Rfc3339).unwrap())
}

fn lease_at(port: u16, expires_at: OffsetDateTime, holder_pid: Option<u32>) -> Lease {
    Lease {
        port,
        protocol: troll_core::Protocol::Tcp,
        bind: DEFAULT_BIND,
        project: "frontend".into(),
        purpose: "preview".into(),
        holder: "agent@frontend".into(),
        holder_pid,
        leased_at: clock().now() - SignedDuration::days(1),
        expires_at,
        component: None,
        group: None,
    }
}

#[derive(Default)]
struct Probes<'a> {
    listening: &'a [u16],
    listener_errors: &'a [u16],
    dead: &'a [u32],
    process_errors: &'a [u32],
}

impl ListenerCheck for Probes<'_> {
    fn is_listening(&self, port: u16) -> Result<bool, ProbeError> {
        if self.listener_errors.contains(&port) {
            return Err(ProbeError::new("listener check failed"));
        }
        Ok(self.listening.contains(&port))
    }
}

impl ProcessCheck for Probes<'_> {
    fn is_alive(&self, pid: u32) -> Result<bool, ProbeError> {
        if self.process_errors.contains(&pid) {
            return Err(ProbeError::new("process check failed"));
        }
        Ok(!self.dead.contains(&pid))
    }
}

fn seed(home: &TestHome, leases: Vec<Lease>) {
    let store = home.store();
    store
        .update(|registry| {
            registry.lease = leases;
            Ok::<_, Infallible>(())
        })
        .unwrap();
    let registry = home.path().join("registry.toml");
    // A no-op must preserve valid bytes that differ from the store's serialization.
    let text = fs::read_to_string(&registry).unwrap();
    fs::write(registry, format!("# a fixture comment\n{text}")).unwrap();
    fs::write(
        home.path().join("registry.toml.bak"),
        "# previous fixture\nschema = 1\n",
    )
    .unwrap();
}

fn registry_bytes(home: &TestHome) -> (Vec<u8>, Vec<u8>) {
    (
        fs::read(home.path().join("registry.toml")).unwrap(),
        fs::read(home.path().join("registry.toml.bak")).unwrap(),
    )
}

#[test]
fn state_distinguishes_active_overdue_and_expired_silent() {
    let now = clock().now();
    let probes = Probes {
        listening: &[PORT],
        process_errors: &[UNKNOWN_PID],
        ..Probes::default()
    };
    let cases = [
        (
            lease_at(PORT, now + SignedDuration::HOUR, None),
            LeaseState::Active,
        ),
        (lease_at(PORT, now, Some(UNKNOWN_PID)), LeaseState::Overdue),
        (
            lease_at(PORT + 1, now, Some(UNKNOWN_PID)),
            LeaseState::Reclaimable,
        ),
    ];
    for (lease, expected) in cases {
        assert_eq!(lease_state(&lease, &probes, &probes, now), expected);
    }
}

#[test]
fn state_reclaims_dead_holders_early_only_when_silent() {
    let now = clock().now();
    let future = now + SignedDuration::HOUR;
    let probes = Probes {
        listening: &[PORT + 1],
        dead: &[DEAD_PID],
        ..Probes::default()
    };
    let cases = [
        (
            lease_at(PORT, future, Some(DEAD_PID)),
            LeaseState::Reclaimable,
        ),
        (
            lease_at(PORT + 1, future, Some(DEAD_PID)),
            LeaseState::Active,
        ),
        (
            lease_at(PORT, future, Some(DEAD_PID + 2)),
            LeaseState::Active,
        ),
    ];
    for (lease, expected) in cases {
        assert_eq!(lease_state(&lease, &probes, &probes, now), expected);
    }
}

#[test]
fn state_is_unknown_when_a_required_probe_fails() {
    let now = clock().now();
    let future = now + SignedDuration::HOUR;
    let probes = Probes {
        listener_errors: &[PORT],
        dead: &[DEAD_PID],
        process_errors: &[UNKNOWN_PID],
        ..Probes::default()
    };
    for lease in [
        lease_at(PORT, now, None),
        lease_at(PORT, future, Some(DEAD_PID)),
        lease_at(PORT + 1, future, Some(UNKNOWN_PID)),
    ] {
        assert_eq!(
            lease_state(&lease, &probes, &probes, now),
            LeaseState::Unknown
        );
    }
    for lease in [
        lease_at(PORT, future, None),
        lease_at(PORT, future, Some(12)),
    ] {
        assert_eq!(
            lease_state(&lease, &probes, &probes, now),
            LeaseState::Active
        );
    }
}

#[test]
fn listing_and_sweep_report_each_state_and_remove_only_reclaimable_leases() {
    let home = TestHome::new();
    let store = home.store();
    let clock = clock();
    let now = clock.now();
    let future = now + SignedDuration::HOUR;
    let active = lease_at(PORT, future, None);
    let expired_silent = lease_at(PORT + 1, now, None);
    let overdue = lease_at(PORT + 2, now, None);
    let dead_silent = lease_at(PORT + 3, future, Some(DEAD_PID));
    let dead_listening = lease_at(PORT + 4, future, Some(DEAD_PID));
    let unknown_listener = lease_at(PORT + 5, now, None);
    let unknown_holder = lease_at(PORT + 6, future, Some(UNKNOWN_PID));
    let states = [
        (active.clone(), LeaseState::Active),
        (expired_silent.clone(), LeaseState::Reclaimable),
        (overdue.clone(), LeaseState::Overdue),
        (dead_silent.clone(), LeaseState::Reclaimable),
        (dead_listening.clone(), LeaseState::Active),
        (unknown_listener.clone(), LeaseState::Unknown),
        (unknown_holder.clone(), LeaseState::Unknown),
    ];
    seed(
        &home,
        states.iter().map(|(lease, _)| lease.clone()).collect(),
    );

    let probes = Probes {
        listening: &[overdue.port, dead_listening.port],
        listener_errors: &[unknown_listener.port],
        dead: &[DEAD_PID],
        process_errors: &[UNKNOWN_PID],
    };
    let before = registry_bytes(&home);
    assert_eq!(
        list_leases(&store, &probes, &probes, &clock).unwrap(),
        states
    );
    assert_eq!(registry_bytes(&home), before);

    let report = SweepReport {
        removed: vec![expired_silent, dead_silent],
        kept_overdue: vec![overdue.clone()],
        kept_unknown: vec![unknown_listener.clone(), unknown_holder.clone()],
        kept: Vec::new(),
    };
    assert_eq!(
        sweep(&store, &probes, &probes, &clock, true, None).unwrap(),
        report
    );
    assert_eq!(registry_bytes(&home), before);

    assert_eq!(
        sweep(&store, &probes, &probes, &clock, false, None).unwrap(),
        report
    );
    assert_eq!(registry_bytes(&home).1, before.0);
    assert_eq!(
        store.load().unwrap().lease,
        [
            active,
            overdue,
            dead_listening,
            unknown_listener,
            unknown_holder
        ]
    );
}

#[test]
fn no_op_sweep_leaves_registry_and_backup_bytes_unchanged() {
    let home = TestHome::new();
    let clock = clock();
    let overdue = lease_at(PORT, clock.now(), None);
    seed(&home, vec![overdue.clone()]);
    let probes = Probes {
        listening: &[PORT],
        ..Probes::default()
    };
    let before = registry_bytes(&home);
    assert_eq!(
        sweep(&home.store(), &probes, &probes, &clock, false, None).unwrap(),
        SweepReport {
            kept_overdue: vec![overdue],
            ..SweepReport::default()
        }
    );
    assert_eq!(registry_bytes(&home), before);
}

#[test]
fn fresh_home_sweep_leaves_the_home_missing() {
    let parent = TestHome::new();
    let home = parent.path().join("missing");
    let probes = Probes::default();
    let store = Store::new(&home);
    for dry_run in [true, false] {
        assert_eq!(
            sweep(&store, &probes, &probes, &clock(), dry_run, None).unwrap(),
            SweepReport::default()
        );
        assert!(!home.exists());
    }
}

#[test]
fn automatic_sweep_rechecks_holder_and_listener_under_the_registry_lock() {
    struct LockObserver {
        lock: fs::File,
        process_checks: Cell<usize>,
        listener_checks: Cell<usize>,
    }

    impl LockObserver {
        fn observe(&self, checks: &Cell<usize>) {
            match checks.get() {
                0 => {
                    self.lock.try_lock().expect("preview should be unlocked");
                    self.lock.unlock().unwrap();
                }
                1 => assert!(matches!(
                    self.lock.try_lock(),
                    Err(fs::TryLockError::WouldBlock)
                )),
                _ => panic!("unexpected extra evaluation"),
            }
            checks.set(checks.get() + 1);
        }
    }
    impl ProcessCheck for LockObserver {
        fn is_alive(&self, pid: u32) -> Result<bool, ProbeError> {
            assert_eq!(pid, DEAD_PID);
            self.observe(&self.process_checks);
            Ok(false)
        }
    }
    impl ListenerCheck for LockObserver {
        fn is_listening(&self, port: u16) -> Result<bool, ProbeError> {
            assert_eq!(port, PORT);
            self.observe(&self.listener_checks);
            Ok(false)
        }
    }
    let home = TestHome::new();
    let clock = clock();
    let candidate = lease_at(PORT, clock.now() + SignedDuration::HOUR, Some(DEAD_PID));
    seed(&home, vec![candidate.clone()]);
    let probes = LockObserver {
        lock: fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(home.path().join("registry.lock"))
            .unwrap(),
        process_checks: Cell::new(0),
        listener_checks: Cell::new(0),
    };
    let report = sweep(&home.store(), &probes, &probes, &clock, false, None).unwrap();
    assert_eq!(report.removed, [candidate]);
    assert_eq!(probes.process_checks.get(), 2);
    assert_eq!(probes.listener_checks.get(), 2);
}

#[test]
fn sweep_rechecks_a_candidate_and_skips_writes_if_it_becomes_overdue() {
    struct StartingListener(Cell<usize>);

    impl ListenerCheck for StartingListener {
        fn is_listening(&self, port: u16) -> Result<bool, ProbeError> {
            assert_eq!(port, PORT);
            let calls = self.0.get();
            self.0.set(calls + 1);
            Ok(calls > 0)
        }
    }

    let home = TestHome::new();
    let clock = clock();
    let expired = lease_at(PORT, clock.now(), None);
    seed(&home, vec![expired.clone()]);
    let before = registry_bytes(&home);
    let listener = StartingListener(Cell::new(0));

    let report = sweep(
        &home.store(),
        &listener,
        &Probes::default(),
        &clock,
        false,
        None,
    )
    .unwrap();
    assert_eq!(listener.0.get(), 2);
    assert_eq!(
        report,
        SweepReport {
            kept_overdue: vec![expired],
            ..SweepReport::default()
        }
    );
    assert_eq!(registry_bytes(&home), before);
}

#[test]
fn confirmed_sweep_removes_only_approved_unchanged_and_still_reclaimable_leases() {
    let home = TestHome::new();
    let store = home.store();
    let clock = clock();
    let probes = Probes::default();
    let remove = lease_at(PORT, clock.now(), None);
    let mut renewed = lease_at(PORT + 1, clock.now(), None);
    let mut replacement = lease_at(PORT + 2, clock.now(), None);
    let overdue = lease_at(PORT + 3, clock.now(), None);
    let later = lease_at(PORT + 4, clock.now() + SignedDuration::HOUR, None);
    seed(
        &home,
        vec![
            remove.clone(),
            renewed.clone(),
            replacement.clone(),
            overdue.clone(),
            later.clone(),
        ],
    );

    let preview = sweep(&store, &probes, &probes, &clock, true, None).unwrap();
    let approved: Vec<_> = preview
        .removed
        .iter()
        .map(|lease| (lease.port, lease.protocol, lease.bind, lease.leased_at))
        .collect();
    assert_eq!(approved.len(), 4);
    let after = FixedClock(clock.now() + SignedDuration::HOUR);
    renewed.expires_at = after.now() + SignedDuration::HOUR;
    replacement.leased_at += SignedDuration::SECOND;
    store
        .update(|registry| {
            registry.lease[1] = renewed.clone();
            registry.lease[2] = replacement.clone();
            Ok::<_, Infallible>(())
        })
        .unwrap();
    let probes = Probes {
        listening: &[overdue.port],
        ..Probes::default()
    };
    let result = sweep(&store, &probes, &probes, &after, false, Some(&approved)).unwrap();
    assert_eq!(result.removed, [remove]);
    assert_eq!(result.kept_overdue, std::slice::from_ref(&overdue));
    assert_eq!(result.kept, approved[1..]);
    assert_eq!(
        store.load().unwrap().lease,
        [renewed, replacement.clone(), overdue, later.clone()]
    );

    let before = registry_bytes(&home);
    let kept = sweep(
        &store,
        &probes,
        &probes,
        &after,
        false,
        Some(&approved[1..]),
    )
    .unwrap();
    assert!(kept.removed.is_empty());
    assert_eq!(kept.kept, approved[1..]);
    assert_eq!(registry_bytes(&home), before);

    let automatic = sweep(&store, &probes, &probes, &after, false, None).unwrap();
    assert_eq!(automatic.removed, [replacement, later]);
}

#[test]
fn confirmed_sweep_reports_unapproved_overdue_and_unknown_leases() {
    let home = TestHome::new();
    let store = home.store();
    let clock = clock();
    let reclaimable = lease_at(PORT, clock.now(), None);
    let overdue = lease_at(PORT + 1, clock.now(), None);
    let unknown = lease_at(PORT + 2, clock.now(), None);
    seed(
        &home,
        vec![reclaimable.clone(), overdue.clone(), unknown.clone()],
    );
    let probes = Probes {
        listening: &[overdue.port],
        listener_errors: &[unknown.port],
        ..Probes::default()
    };

    let approved = [(
        reclaimable.port,
        reclaimable.protocol,
        reclaimable.bind,
        reclaimable.leased_at,
    )];
    let result = sweep(&store, &probes, &probes, &clock, false, Some(&approved)).unwrap();

    assert_eq!(result.removed, [reclaimable]);
    assert_eq!(result.kept_overdue, std::slice::from_ref(&overdue));
    assert_eq!(result.kept_unknown, std::slice::from_ref(&unknown));
    assert!(result.kept.is_empty());
    assert_eq!(store.load().unwrap().lease, [overdue, unknown]);
}

#[test]
fn sweep_approval_does_not_cross_protocols_with_identical_port_bind_and_start() {
    let home = TestHome::new();
    let store = home.store();
    let clock = clock();
    let tcp = lease_at(PORT, clock.now(), None);
    let udp = Lease {
        protocol: troll_core::Protocol::Udp,
        ..tcp.clone()
    };
    seed(&home, vec![tcp.clone(), udp.clone()]);
    let quiet = Probes::default();
    let listening = Probes {
        listening: &[PORT],
        ..Probes::default()
    };
    let approved = [(tcp.port, tcp.protocol, tcp.bind, tcp.leased_at)];
    let result = sweep(&store, &listening, &quiet, &clock, false, Some(&approved)).unwrap();
    assert!(result.removed.is_empty());
    assert_eq!(result.kept, approved);
    assert_eq!(store.load().unwrap().lease, [tcp.clone(), udp.clone()]);

    let both = [
        approved[0],
        (udp.port, udp.protocol, udp.bind, udp.leased_at),
    ];
    let result = sweep(&store, &quiet, &quiet, &clock, false, Some(&both)).unwrap();
    assert_eq!(result.removed, [tcp, udp]);
    assert!(result.kept.is_empty());
}

#[test]
fn confirmed_sweep_removes_only_the_approved_bind_of_two_legacy_leases() {
    let home = TestHome::new();
    let clock = clock();
    let first = lease_at(PORT, clock.now(), None);
    let second = Lease {
        bind: "::1".parse().unwrap(),
        ..first.clone()
    };
    seed(&home, vec![first.clone(), second.clone()]);
    let approved = [(second.port, second.protocol, second.bind, second.leased_at)];
    let probes = Probes::default();
    let result = sweep(
        &home.store(),
        &probes,
        &probes,
        &clock,
        false,
        Some(&approved),
    )
    .unwrap();
    assert_eq!(result.removed, [second]);
    assert!(result.kept.is_empty());
    assert_eq!(home.store().load().unwrap().lease, [first]);
}

#[test]
fn confirmed_sweep_reports_a_legacy_bind_that_disappeared_after_preview() {
    let home = TestHome::new();
    let store = home.store();
    let clock = clock();
    let probes = Probes::default();
    let first = lease_at(PORT, clock.now(), None);
    let second = Lease {
        bind: "::1".parse().unwrap(),
        ..first.clone()
    };
    seed(&home, vec![first.clone(), second.clone()]);

    let preview = sweep(&store, &probes, &probes, &clock, true, None).unwrap();
    assert_eq!(preview.removed, [first.clone(), second.clone()]);
    let approved = [(second.port, second.protocol, second.bind, second.leased_at)];
    store
        .update(|registry| {
            assert_eq!(registry.lease.pop(), Some(second));
            Ok::<_, Infallible>(())
        })
        .unwrap();

    let before = registry_bytes(&home);
    let result = sweep(&store, &probes, &probes, &clock, false, Some(&approved)).unwrap();
    assert_eq!(
        result,
        SweepReport {
            kept: approved.to_vec(),
            ..SweepReport::default()
        }
    );
    assert_eq!(store.load().unwrap().lease, [first]);
    assert_eq!(registry_bytes(&home), before);
}

#[test]
fn existing_store_clients_can_catch_unwinds_and_match_config_errors() {
    fn assert_safe<T: std::panic::RefUnwindSafe + std::panic::UnwindSafe>() {}
    assert_safe::<Store>();
    let error = troll_core::ConfigError::NoImplicitAppRange {
        lease: 1024..=65535,
        ephemeral: None,
        suggestion: None,
    };
    assert!(error.to_string().contains("app range"));
}
