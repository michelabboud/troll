mod common;

use std::{convert::Infallible, fs};

use common::TestHome;
use time::{OffsetDateTime, SignedDuration};
use troll_core::{
    Clock, OperationError, PermanentChanges, Policy, Protocol, Refused, Registry, Store,
    SystemClock, UpdateError, edit_lease_proto, edit_permanent_proto, list_history,
    release_claim_proto, release_lease_proto, renew_proto, renew_proto_with_tag,
};

const PORT: u16 = 21234;

struct FixedClock(OffsetDateTime);

impl Clock for FixedClock {
    fn now(&self) -> OffsetDateTime {
        self.0
    }
}

fn seed(home: &TestHome, protocol: Protocol) -> (Store, Registry) {
    let mut registry: Registry = toml::from_str(
        r#"
schema = 1
[[permanent]]
port = 21234
bind = "127.0.0.1"
project = "one"
service = "first"
claimed = "2026-11-29"
claimed_by = "agent"
[[lease]]
port = 21234
bind = "127.0.0.3"
project = "one"
purpose = "first"
holder = "holder"
leased_at = "2026-11-29T00:00:00Z"
expires_at = "2026-11-30T00:00:00Z"
"#,
    )
    .unwrap();
    registry.permanent[0].protocol = protocol;
    registry.lease[0].protocol = protocol;
    let mut claim = registry.permanent[0].clone();
    claim.bind = "127.0.0.2".parse().unwrap();
    registry.permanent.push(claim);
    let mut lease = registry.lease[0].clone();
    lease.bind = "127.0.0.4".parse().unwrap();
    registry.lease.push(lease);
    let store = home.store();
    store
        .update(|current| {
            *current = registry.clone();
            Ok::<_, Infallible>(())
        })
        .unwrap();
    (store, registry)
}

fn files(home: &TestHome) -> [Option<Vec<u8>>; 3] {
    ["registry.toml", "registry.toml.bak", "history.toml"].map(|name| {
        match fs::read(home.path().join(name)) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => panic!("read {name}: {error}"),
        }
    })
}

fn refused<T: std::fmt::Debug>(result: Result<T, UpdateError<OperationError>>, expected: Refused) {
    assert!(
        matches!(result,
            Err(UpdateError::Operation(OperationError::Refused(ref actual))) if actual == &expected
        ),
        "expected {expected:?}, got {result:?}"
    );
}

#[test]
fn reviewed_edits_select_one_bind_and_reject_stale_tags_without_writes() {
    for protocol in [Protocol::Tcp, Protocol::Udp] {
        let home = TestHome::new();
        let (store, original) = seed(&home, protocol);
        let clock = FixedClock(original.lease[0].leased_at);
        let claim_tag = original.permanent[1].entry_tag();
        let lease_tag = original.lease[1].entry_tag();
        let claim = edit_permanent_proto(
            &store,
            PORT,
            protocol,
            &claim_tag,
            PermanentChanges {
                service: Some("edited".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let lease = edit_lease_proto(
            &store,
            &Policy::default(),
            &clock,
            PORT,
            protocol,
            &lease_tag,
            Some("edited".into()),
            None,
        )
        .unwrap();
        let current = store.load().unwrap();
        assert_eq!(
            current.permanent,
            vec![original.permanent[0].clone(), claim]
        );
        assert_eq!(current.lease, vec![original.lease[0].clone(), lease]);
        let before = files(&home);
        refused(
            edit_permanent_proto(
                &store,
                PORT,
                protocol,
                &claim_tag,
                PermanentChanges::default(),
            ),
            Refused::Stale { port: PORT },
        );
        refused(
            edit_lease_proto(
                &store,
                &Policy::default(),
                &clock,
                PORT,
                protocol,
                &lease_tag,
                Some("stale".into()),
                None,
            ),
            Refused::Stale { port: PORT },
        );
        assert_eq!(files(&home), before);
    }
}

#[test]
fn reviewed_renewal_keeps_identity_and_holder_guards_and_untagged_ambiguity() {
    for protocol in [Protocol::Tcp, Protocol::Udp] {
        let home = TestHome::new();
        let (store, original) = seed(&home, protocol);
        let target = &original.lease[1];
        let clock = FixedClock(target.leased_at);
        let policy = Policy::default();
        let tag = target.entry_tag();
        let before = files(&home);
        refused(
            renew_proto(&store, &policy, &clock, PORT, protocol, None, None, None),
            Refused::Ambiguous { port: PORT },
        );
        refused(
            renew_proto_with_tag(
                &store,
                &policy,
                &clock,
                PORT,
                protocol,
                Some("other"),
                None,
                None,
                &tag,
            ),
            Refused::NotHolder {
                port: PORT,
                holder: "other".into(),
            },
        );
        refused(
            renew_proto_with_tag(
                &store,
                &policy,
                &clock,
                PORT,
                protocol,
                None,
                None,
                Some(target.leased_at - SignedDuration::seconds(1)),
                &tag,
            ),
            Refused::Changed { port: PORT },
        );
        assert_eq!(files(&home), before);
        let renewed = renew_proto_with_tag(
            &store,
            &policy,
            &clock,
            PORT,
            protocol,
            Some("holder"),
            Some(SignedDuration::hours(2)),
            Some(target.leased_at),
            &tag,
        )
        .unwrap();
        assert_eq!(renewed.bind, target.bind);
        assert_eq!(renewed.leased_at, target.leased_at);
        assert_eq!(renewed.expires_at, clock.now() + SignedDuration::hours(2));
        assert_eq!(store.load().unwrap().lease[0], original.lease[0]);
        let before = files(&home);
        refused(
            renew_proto_with_tag(
                &store, &policy, &clock, PORT, protocol, None, None, None, &tag,
            ),
            Refused::Stale { port: PORT },
        );
        refused(
            release_lease_proto(&store, PORT, protocol, None, None, Some(&tag)),
            Refused::Stale { port: PORT },
        );
        assert_eq!(files(&home), before);
    }
}

#[test]
fn reviewed_releases_keep_other_binds_and_record_only_selected_rows() {
    for protocol in [Protocol::Tcp, Protocol::Udp] {
        let home = TestHome::new();
        let (store, original) = seed(&home, protocol);
        let before = files(&home);
        refused(
            release_claim_proto(&store, PORT, protocol, true, None),
            Refused::Ambiguous { port: PORT },
        );
        refused(
            release_lease_proto(&store, PORT, protocol, None, None, None),
            Refused::Ambiguous { port: PORT },
        );
        refused(
            release_claim_proto(&store, PORT, protocol, true, Some("stale")),
            Refused::Stale { port: PORT },
        );
        let lease = &original.lease[1];
        let tag = lease.entry_tag();
        refused(
            release_lease_proto(&store, PORT, protocol, Some("other"), None, Some(&tag)),
            Refused::NotHolder {
                port: PORT,
                holder: "other".into(),
            },
        );
        refused(
            release_lease_proto(
                &store,
                PORT,
                protocol,
                None,
                Some(lease.leased_at - SignedDuration::seconds(1)),
                Some(&tag),
            ),
            Refused::Changed { port: PORT },
        );
        assert_eq!(files(&home), before);
        let claim = &original.permanent[1];
        assert_eq!(
            release_claim_proto(&store, PORT, protocol, true, Some(&claim.entry_tag())).unwrap(),
            *claim
        );
        assert_eq!(
            release_lease_proto(
                &store,
                PORT,
                protocol,
                Some("holder"),
                Some(lease.leased_at),
                Some(&tag)
            )
            .unwrap(),
            *lease
        );
        let current = store.load().unwrap();
        assert_eq!(current.permanent, vec![original.permanent[0].clone()]);
        assert_eq!(current.lease, vec![original.lease[0].clone()]);
        let history = list_history(&store, &SystemClock).unwrap();
        assert_eq!(history.len(), 2);
        assert!(
            history
                .iter()
                .any(|entry| entry.permanent == vec![claim.clone()] && entry.lease.is_empty())
        );
        assert!(
            history
                .iter()
                .any(|entry| entry.lease == vec![lease.clone()] && entry.permanent.is_empty())
        );
        let before = files(&home);
        refused(
            release_claim_proto(&store, PORT, protocol, true, Some(&claim.entry_tag())),
            Refused::Stale { port: PORT },
        );
        refused(
            release_lease_proto(&store, PORT, protocol, None, None, Some(&tag)),
            Refused::Stale { port: PORT },
        );
        assert_eq!(files(&home), before);
    }
}

#[test]
fn reviewed_operations_on_missing_rows_are_not_found_without_writes() {
    let home = TestHome::new();
    let store = home.store();
    let clock = SystemClock;
    let before = files(&home);
    refused(
        edit_permanent_proto(
            &store,
            PORT,
            Protocol::Tcp,
            "missing",
            PermanentChanges::default(),
        ),
        Refused::NotFound { port: PORT },
    );
    refused(
        edit_lease_proto(
            &store,
            &Policy::default(),
            &clock,
            PORT,
            Protocol::Tcp,
            "missing",
            None,
            None,
        ),
        Refused::NotFound { port: PORT },
    );
    refused(
        release_claim_proto(&store, PORT, Protocol::Tcp, true, Some("missing")),
        Refused::NotFound { port: PORT },
    );
    refused(
        release_lease_proto(&store, PORT, Protocol::Tcp, None, None, Some("missing")),
        Refused::NotFound { port: PORT },
    );
    refused(
        renew_proto_with_tag(
            &store,
            &Policy::default(),
            &clock,
            PORT,
            Protocol::Tcp,
            None,
            None,
            None,
            "missing",
        ),
        Refused::NotFound { port: PORT },
    );
    assert_eq!(files(&home), before);
}
