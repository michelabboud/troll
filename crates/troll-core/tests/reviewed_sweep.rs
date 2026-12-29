mod common;

use std::{cell::Cell, convert::Infallible, fs, fs::TryLockError};

use common::TestHome;
use time::{OffsetDateTime, SignedDuration};
use troll_core::{
    Clock, DEFAULT_BIND, HistoryReason, Lease, ListenerCheck, ProbeError, ProcessCheck, Protocol,
    Store, SweepReport, list_history, sweep, sweep_reviewed,
};

const FIRST: u16 = 26000;
const BACKLOG: u16 = 1024;

#[derive(Default)]
struct Probes<'a> {
    lock: Option<&'a fs::File>,
    listening: Option<u16>,
    calls: Cell<usize>,
}

impl Clock for Probes<'_> {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::UNIX_EPOCH + SignedDuration::DAY
    }
}

impl ListenerCheck for Probes<'_> {
    fn is_listening(&self, port: u16) -> Result<bool, ProbeError> {
        if let Some(lock) = self.lock {
            assert!(matches!(lock.try_lock(), Err(TryLockError::WouldBlock)));
        }
        self.calls.set(self.calls.get() + 1);
        Ok(Some(port) == self.listening)
    }
}

impl ProcessCheck for Probes<'_> {
    fn is_alive(&self, _: u32) -> Result<bool, ProbeError> {
        panic!("expired leases do not require a process check")
    }
}

fn expired(port: u16) -> Lease {
    Lease {
        port,
        protocol: Protocol::Tcp,
        bind: DEFAULT_BIND,
        project: "frontend".into(),
        purpose: "preview".into(),
        holder: "agent".into(),
        holder_pid: None,
        leased_at: OffsetDateTime::UNIX_EPOCH,
        expires_at: Probes::default().now(),
        component: None,
        group: None,
    }
}

fn seed(store: &Store, leases: Vec<Lease>) {
    store
        .update(|registry| {
            registry.lease = leases;
            Ok::<_, Infallible>(())
        })
        .unwrap();
}

fn preview(store: &Store) -> SweepReport {
    let probes = Probes::default();
    sweep(store, &probes, &probes, &probes, true, None).unwrap()
}

fn snapshot(home: &TestHome) -> [Option<Vec<u8>>; 3] {
    ["registry.toml", "registry.toml.bak", "history.toml"].map(|name| {
        match fs::read(home.path().join(name)) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => panic!("read {name}: {error}"),
        }
    })
}

#[test]
fn bounded_confirmation_covers_the_entire_backlog_in_any_order() {
    let home = TestHome::new();
    let store = home.store();
    seed(&store, (FIRST..FIRST + BACKLOG).map(expired).collect());
    let mut report = preview(&store);
    assert_eq!(report.removed.len(), usize::from(BACKLOG));
    let tag = report.review_tag();
    assert_eq!(tag.len(), SweepReport::default().review_tag().len());
    let mut changed = report.removed.clone();
    changed.last_mut().unwrap().purpose.push('x');
    seed(&store, changed);
    let before = snapshot(&home);
    let probes = Probes::default();
    assert_eq!(
        sweep_reviewed(&store, &probes, &probes, &probes, &tag).unwrap(),
        None
    );
    assert_eq!(snapshot(&home), before);

    report.removed.reverse();
    seed(&store, report.removed.clone());
    assert_eq!(
        sweep_reviewed(&store, &probes, &probes, &probes, &tag).unwrap(),
        Some(report)
    );
    assert!(store.load().unwrap().lease.is_empty());
    let history = list_history(&store, &probes).unwrap();
    assert_eq!(history.len(), usize::from(BACKLOG));
    assert!(
        history
            .iter()
            .all(|entry| entry.reason == HistoryReason::Swept)
    );
    let mut recorded: Vec<_> = history.into_iter().flat_map(|entry| entry.lease).collect();
    recorded.sort_unstable_by_key(|lease| lease.port);
    assert!(
        recorded
            .into_iter()
            .eq((FIRST..FIRST + BACKLOG).map(expired))
    );
    let committed = snapshot(&home);
    assert_eq!(
        sweep_reviewed(&store, &probes, &probes, &probes, &tag).unwrap(),
        None
    );
    assert_eq!(snapshot(&home), committed);
}

#[test]
fn changed_membership_refuses_even_the_unchanged_removals() {
    let home = TestHome::new();
    let store = home.store();
    let probes = Probes::default();
    seed(&store, vec![expired(FIRST), expired(FIRST + 1)]);
    let tag = preview(&store).review_tag();
    for leases in [
        vec![expired(FIRST)],
        vec![expired(FIRST), expired(FIRST + 2)],
        vec![expired(FIRST), expired(FIRST + 1), expired(FIRST + 2)],
        vec![],
    ] {
        seed(&store, leases);
        let before = snapshot(&home);
        assert_eq!(
            sweep_reviewed(&store, &probes, &probes, &probes, &tag).unwrap(),
            None
        );
        assert_eq!(snapshot(&home), before);
    }
    let before = snapshot(&home);
    let empty = preview(&store);
    assert_eq!(
        sweep_reviewed(&store, &probes, &probes, &probes, &empty.review_tag()).unwrap(),
        Some(empty)
    );
    assert_eq!(snapshot(&home), before);
}

#[test]
fn each_live_check_runs_once_under_lock_and_drift_cancels_the_whole_sweep() {
    let home = TestHome::new();
    let store = home.store();
    seed(&store, vec![expired(FIRST), expired(FIRST + 1)]);
    let tag = preview(&store).review_tag();
    let before = snapshot(&home);
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(home.path().join("registry.lock"))
        .unwrap();
    let probes = Probes {
        lock: Some(&lock),
        listening: Some(FIRST + 1),
        ..Probes::default()
    };
    assert_eq!(
        sweep_reviewed(&store, &probes, &probes, &probes, &tag).unwrap(),
        None
    );
    assert_eq!(probes.calls.get(), 2);
    assert_eq!(snapshot(&home), before);
}
