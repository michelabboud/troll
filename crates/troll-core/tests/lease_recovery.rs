mod common;

use std::{
    collections::HashSet,
    convert::Infallible,
    fs,
    sync::{
        Barrier,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

use common::TestHome;
use time::{OffsetDateTime, SignedDuration};
use troll_core::{
    Clock, DEFAULT_BIND, Lease, LeaseGroupRequest, LeaseRequest, ListenerCheck, OperationError,
    Policy, ProbeError, Protocol, Store, UpdateError, lease_group_with_request_id,
    lease_with_request_id,
};

const ID: &str = "0123456789abcdef0123456789abcdef";
const OTHER: &str = "abcdef0123456789abcdef0123456789";

struct Now(OffsetDateTime);

impl Clock for Now {
    fn now(&self) -> OffsetDateTime {
        self.0
    }
}

#[derive(Default)]
struct Silent(AtomicUsize);

impl ListenerCheck for Silent {
    fn is_listening(&self, _: u16) -> Result<bool, ProbeError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(false)
    }
}

fn request() -> LeaseRequest {
    LeaseRequest {
        protocol: Protocol::Tcp,
        project: "notes".into(),
        purpose: "preview".into(),
        holder: "holder-for-recovery".into(),
        holder_pid: Some(1234),
        duration: None,
        bind: None,
    }
}

fn single(
    store: &Store,
    probe: &Silent,
    request: LeaseRequest,
    id: &str,
    pool: Option<&str>,
) -> Result<Lease, UpdateError<OperationError>> {
    lease_with_request_id(
        store,
        &Policy::default(),
        probe,
        &Now(OffsetDateTime::UNIX_EPOCH),
        request,
        Some(id),
        pool,
    )
}

#[test]
fn concurrent_retries_probe_once_and_recover_the_same_lease() {
    let home = TestHome::new();
    let probe = Silent::default();
    let ready = Barrier::new(4);
    let results = thread::scope(|scope| {
        let handles: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    ready.wait();
                    single(&home.store(), &probe, request(), ID, None).unwrap()
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert!(results.iter().all(|result| result == &results[0]));
    assert_eq!(home.store().load().unwrap().lease, results[..1]);
    assert_eq!(probe.0.load(Ordering::SeqCst), 1);
    assert!(!home.path().join("registry.toml.bak").exists());
}

#[test]
fn exact_intent_and_expiry_are_checked_without_allocating() {
    let home = TestHome::new();
    let store = home.store();
    let probe = Silent::default();
    let original = single(&store, &probe, request(), ID, Some("web")).unwrap();
    for changed in [
        LeaseRequest {
            holder: "another".into(),
            ..request()
        },
        LeaseRequest {
            holder_pid: None,
            ..request()
        },
        LeaseRequest {
            bind: Some(DEFAULT_BIND),
            ..request()
        },
        LeaseRequest {
            purpose: "different".into(),
            ..request()
        },
        LeaseRequest {
            duration: Some(Policy::default().lease_default),
            ..request()
        },
        LeaseRequest {
            protocol: Protocol::Udp,
            ..request()
        },
    ] {
        assert!(single(&store, &probe, changed, ID, Some("web")).is_err());
    }
    assert!(single(&store, &probe, request(), ID, None).is_err());
    let changed_policy = Policy {
        lease_default: SignedDuration::HOUR,
        ..Policy::default()
    };
    for (policy, now) in [
        (changed_policy, original.leased_at),
        (Policy::default(), original.expires_at),
    ] {
        assert!(
            lease_with_request_id(
                &store,
                &policy,
                &probe,
                &Now(now),
                request(),
                Some(ID),
                Some("web")
            )
            .is_err()
        );
    }
    assert_eq!(store.load().unwrap().lease, [original]);
    assert_eq!(probe.0.load(Ordering::SeqCst), 1);
}

#[test]
fn fragmented_stack_replays_in_order_and_rejects_changed_membership() {
    let home = TestHome::new();
    let store = home.store();
    let policy = Policy {
        lease_range: 20000..=20002,
        ..Policy::default()
    };
    let calls = AtomicUsize::new(0);
    let stack = |names: [&str; 2]| {
        lease_group_with_request_id(
            &store,
            &policy,
            &|| {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok(HashSet::from([20001]))
            },
            &Now(OffsetDateTime::UNIX_EPOCH),
            LeaseGroupRequest {
                lease: request(),
                components: names.map(String::from).to_vec(),
            },
            Some(ID),
            None,
        )
    };
    let original = stack(["api", "web"]).unwrap();
    assert!(!original.contiguous);
    store
        .update(|registry| {
            registry.lease.reverse();
            Ok::<_, Infallible>(())
        })
        .unwrap();
    assert_eq!(stack(["api", "web"]).unwrap(), original);
    assert!(stack(["web", "api"]).is_err());
    assert!(single(&store, &Silent::default(), request(), ID, None).is_err());
    store
        .update(|registry| {
            registry.lease[0].purpose.push('x');
            Ok::<_, Infallible>(())
        })
        .unwrap();
    assert!(stack(["api", "web"]).is_err());
    store
        .update(|registry| {
            registry.lease.remove(0);
            Ok::<_, Infallible>(())
        })
        .unwrap();
    assert!(stack(["api", "web"]).is_err());
    assert_eq!(store.load().unwrap().lease, original.leases[..1]);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn invalid_ids_or_receipts_never_fall_back_to_fresh_allocation() {
    let home = TestHome::new();
    let store = home.store();
    let probe = Silent::default();
    for invalid in ["", "../bad", &ID.to_uppercase(), &ID[..31]] {
        assert!(single(&store, &probe, request(), invalid, None).is_err());
    }
    let original = single(&store, &probe, request(), ID, None).unwrap();
    let path = |id: &str| home.path().join(format!(".troll-lease-{id}.receipt"));
    let bytes = fs::read_to_string(path(ID)).unwrap();
    assert!(!bytes.contains(&original.holder));
    fs::write(path(OTHER), bytes).unwrap();
    assert!(single(&store, &probe, request(), OTHER, None).is_err());
    fs::write(path(ID), "truncated").unwrap();
    assert!(single(&store, &probe, request(), ID, None).is_err());
    assert_eq!(store.load().unwrap().lease, [original]);
    assert_eq!(probe.0.load(Ordering::SeqCst), 1);
}

#[test]
fn interrupted_first_install_leaves_a_receipt_that_refuses_reallocation() {
    let home = TestHome::new();
    let store = home.store();
    let registry = home.path().join("registry.toml");
    let result = lease_group_with_request_id(
        &store,
        &Policy::default(),
        &|| {
            // Simulate another writer arriving between the locked read and install.
            fs::write(&registry, "schema = 3\n").unwrap();
            Ok(HashSet::new())
        },
        &Now(OffsetDateTime::UNIX_EPOCH),
        LeaseGroupRequest {
            lease: request(),
            components: vec!["api".into()],
        },
        Some(ID),
        None,
    );
    assert!(matches!(result, Err(UpdateError::Store(_))));
    let retry = lease_group_with_request_id(
        &store,
        &Policy::default(),
        &|| panic!("must not allocate on an uncertain outcome"),
        &Now(OffsetDateTime::UNIX_EPOCH),
        LeaseGroupRequest {
            lease: request(),
            components: vec!["api".into()],
        },
        Some(ID),
        None,
    );
    assert!(matches!(
        retry,
        Err(UpdateError::Operation(OperationError::InvalidRequest(_)))
    ));
    assert!(store.load().unwrap().lease.is_empty());
}

#[test]
fn a_reused_port_cannot_satisfy_a_stale_request() {
    let home = TestHome::new();
    let store = home.store();
    let probe = Silent::default();
    let original = single(&store, &probe, request(), ID, None).unwrap();
    store
        .update(|registry| {
            registry.lease.clear();
            Ok::<_, Infallible>(())
        })
        .unwrap();
    assert!(single(&store, &probe, request(), ID, None).is_err());
    let replacement = troll_core::lease(
        &store,
        &Policy::default(),
        &probe,
        &Now(original.leased_at + SignedDuration::SECOND),
        request(),
    )
    .unwrap();
    assert_eq!(replacement.port, original.port);
    assert!(single(&store, &probe, request(), ID, None).is_err());
    assert_eq!(store.load().unwrap().lease, [replacement]);
    assert_eq!(probe.0.load(Ordering::SeqCst), 2);
}

#[test]
fn a_racing_receipt_is_never_replaced() {
    let home = TestHome::new();
    let store = home.store();
    let receipt = home.path().join(format!(".troll-lease-{ID}.receipt"));
    let result = lease_group_with_request_id(
        &store,
        &Policy::default(),
        &|| {
            fs::write(&receipt, "unexpected writer").unwrap();
            Ok(HashSet::new())
        },
        &Now(OffsetDateTime::UNIX_EPOCH),
        LeaseGroupRequest {
            lease: request(),
            components: vec!["api".into()],
        },
        Some(ID),
        None,
    );
    assert!(matches!(result, Err(UpdateError::Store(_))));
    assert_eq!(fs::read_to_string(receipt).unwrap(), "unexpected writer");
    assert!(store.load().unwrap().lease.is_empty());
}
