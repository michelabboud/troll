mod common;

use std::{convert::Infallible, fs};

use common::TestHome;
use time::{OffsetDateTime, SignedDuration, UtcOffset};
use troll_core::{
    Clock, Lease, OperationError, Permanent, PermanentChanges, Policy, Refused, Registry, Role,
    Store, StoreError, UpdateError, Web, edit_lease, edit_permanent,
};

type FieldChange<T> = (&'static str, fn(&mut T));

const CLAIM_PORT: u16 = 8123;
const LEASE_PORT: u16 = 20017;
const REGISTRY: &str = r#"
schema = 2

[[permanent]]
port = 8123
bind = "127.0.0.1"
project = "notes"
service = "web"
claimed = "2026-06-13"
claimed_by = "agent"
role = "service"
container = "notes-ui"
used_by = ["blog"]
component = "frontend"
web = { scheme = "https", path = "/ui" }

[[lease]]
port = 20017
bind = "127.0.0.1"
project = "notes"
purpose = "preview"
holder = "agent"
holder_pid = 12345
leased_at = "2026-11-29T10:00:00Z"
expires_at = "2026-11-30T10:00:00Z"
component = "backend"
group = "demo-1"
"#;

struct FixedClock(OffsetDateTime);

impl Clock for FixedClock {
    fn now(&self) -> OffsetDateTime {
        self.0
    }
}

fn seed(home: &TestHome) -> Store {
    fs::write(home.path().join("registry.toml"), REGISTRY).unwrap();
    home.store()
}

fn saved_files(home: &TestHome) -> (Vec<u8>, Vec<u8>) {
    (
        fs::read(home.path().join("registry.toml")).unwrap(),
        fs::read(home.path().join("registry.toml.bak")).unwrap(),
    )
}

fn assert_refused<T: std::fmt::Debug>(
    result: Result<T, UpdateError<OperationError>>,
    refusal: Refused,
) {
    match result {
        Err(UpdateError::Operation(OperationError::Refused(actual))) => assert_eq!(actual, refusal),
        result => panic!("expected refusal {refusal:?}, got {result:?}"),
    }
}

#[test]
fn both_edits_refuse_stale_tags_without_writing_either_file() {
    let home = TestHome::new();
    let store = seed(&home);
    let original = store.load().unwrap();
    let permanent_tag = original.permanent[0].entry_tag();
    let lease_tag = original.lease[0].entry_tag();
    let clock = FixedClock(original.lease[0].leased_at);
    let policy = Policy::default();

    edit_permanent(
        &store,
        CLAIM_PORT,
        &permanent_tag,
        PermanentChanges {
            service: Some("already edited".into()),
            ..PermanentChanges::default()
        },
    )
    .unwrap();
    edit_lease(
        &store,
        &policy,
        &clock,
        LEASE_PORT,
        &lease_tag,
        Some("already edited".into()),
        None,
    )
    .unwrap();
    let before = saved_files(&home);

    assert_refused(
        edit_permanent(
            &store,
            CLAIM_PORT,
            &permanent_tag,
            PermanentChanges {
                service: Some("stale edit".into()),
                ..PermanentChanges::default()
            },
        ),
        Refused::Stale { port: CLAIM_PORT },
    );
    assert_eq!(saved_files(&home), before);
    assert_refused(
        edit_lease(
            &store,
            &policy,
            &clock,
            LEASE_PORT,
            &lease_tag,
            Some("stale edit".into()),
            None,
        ),
        Refused::Stale { port: LEASE_PORT },
    );
    assert_eq!(saved_files(&home), before);
}

#[test]
fn permanent_edit_sets_fields_and_requires_dependents_to_be_cleared_before_role_change() {
    let home = TestHome::new();
    let store = seed(&home);
    let original = store.load().unwrap().permanent.remove(0);
    let changed = edit_permanent(
        &store,
        CLAIM_PORT,
        &original.entry_tag(),
        PermanentChanges {
            service: Some("admin".into()),
            role: None,
            bind: Some("::1".parse().unwrap()),
            used_by: Some(vec!["another-app".into()]),
            container: Some(Some("notes-admin".into())),
            web: Some(Some(Web {
                scheme: "http".into(),
                path: "/admin._~-".into(),
            })),
            component: Some(Some("admin".into())),
        },
    )
    .unwrap();
    assert_eq!(
        changed,
        Permanent {
            service: "admin".into(),
            bind: "::1".parse().unwrap(),
            used_by: Some(vec!["another-app".into()]),
            container: Some("notes-admin".into()),
            web: Some(Web {
                scheme: "http".into(),
                path: "/admin._~-".into()
            }),
            component: Some("admin".into()),
            ..original
        },
    );
    assert_eq!(
        store.load().unwrap().permanent,
        std::slice::from_ref(&changed)
    );
    let before = saved_files(&home);
    for used_by in [None, Some(Vec::new())] {
        assert_refused(
            edit_permanent(
                &store,
                CLAIM_PORT,
                &changed.entry_tag(),
                PermanentChanges {
                    role: Some(Role::App),
                    used_by,
                    ..PermanentChanges::default()
                },
            ),
            Refused::ServiceHasDependents { port: CLAIM_PORT },
        );
        assert_eq!(saved_files(&home), before);
    }

    let cleared = edit_permanent(
        &store,
        CLAIM_PORT,
        &changed.entry_tag(),
        PermanentChanges {
            used_by: Some(Vec::new()),
            web: Some(None),
            component: Some(None),
            ..PermanentChanges::default()
        },
    )
    .unwrap();
    assert_eq!(
        cleared,
        Permanent {
            used_by: None,
            web: None,
            component: None,
            ..changed
        },
    );
    let app = edit_permanent(
        &store,
        CLAIM_PORT,
        &cleared.entry_tag(),
        PermanentChanges {
            role: Some(Role::App),
            ..PermanentChanges::default()
        },
    )
    .unwrap();
    assert_eq!(
        app,
        Permanent {
            role: Role::App,
            ..cleared
        }
    );
    assert_eq!(store.load().unwrap().permanent, [app]);
}

#[test]
fn a_service_with_an_explicitly_empty_dependency_list_can_become_an_app() {
    let home = TestHome::new();
    let text = REGISTRY.replace(r#"used_by = ["blog"]"#, "used_by = []");
    fs::write(home.path().join("registry.toml"), text).unwrap();
    let store = home.store();
    let original = store.load().unwrap().permanent.remove(0);
    assert_eq!(original.used_by, Some(Vec::new()));

    let edited = edit_permanent(
        &store,
        CLAIM_PORT,
        &original.entry_tag(),
        PermanentChanges {
            role: Some(Role::App),
            ..PermanentChanges::default()
        },
    )
    .unwrap();
    assert_eq!(edited.role, Role::App);
    assert_eq!(edited.used_by, None);
    assert_eq!(store.load().unwrap().permanent, [edited]);
}

#[test]
fn lease_edit_changes_purpose_and_caps_expiry_from_now_like_renew() {
    let home = TestHome::new();
    let store = seed(&home);
    let original = store.load().unwrap().lease.remove(0);
    let clock = FixedClock(original.leased_at + SignedDuration::minutes(10));
    let policy = Policy {
        app_range: troll_core::DEFAULT_APP_RANGE,
        lease_max: SignedDuration::hours(36),
        ..Policy::default()
    };

    let purpose = edit_lease(
        &store,
        &policy,
        &clock,
        LEASE_PORT,
        &original.entry_tag(),
        Some("new purpose".into()),
        None,
    )
    .unwrap();
    assert_eq!(
        purpose,
        Lease {
            purpose: "new purpose".into(),
            ..original
        }
    );

    let updated = edit_lease(
        &store,
        &policy,
        &clock,
        LEASE_PORT,
        &purpose.entry_tag(),
        None,
        Some(SignedDuration::days(10)),
    )
    .unwrap();
    assert_eq!(
        updated,
        Lease {
            expires_at: clock.now() + policy.lease_max,
            ..purpose
        }
    );
    assert_eq!(store.load().unwrap().lease, [updated]);
}

#[test]
fn permanent_edit_can_clear_container_and_publishes_a_new_tag() {
    let home = TestHome::new();
    let store = seed(&home);
    let original = store.load().unwrap().permanent.remove(0);
    assert!(original.container.is_some());
    let tag = original.entry_tag();
    let changed = edit_permanent(
        &store,
        CLAIM_PORT,
        &tag,
        PermanentChanges {
            container: Some(None),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(changed.container.is_none());
    assert_ne!(changed.entry_tag(), tag);
    assert_eq!(store.load().unwrap().permanent, [changed]);
}

#[test]
fn edits_validate_changed_fields_and_never_publish_a_partial_edit() {
    let home = TestHome::new();
    let store = seed(&home);
    store.update(|_| Ok::<_, Infallible>(())).unwrap();
    let before = saved_files(&home);
    let registry = store.load().unwrap();
    let permanent_tag = registry.permanent[0].entry_tag();
    let lease_tag = registry.lease[0].entry_tag();
    let clock = FixedClock(registry.lease[0].leased_at);
    let policy = Policy::default();

    for (changes, expected) in [
        (
            PermanentChanges {
                service: Some("".into()),
                ..PermanentChanges::default()
            },
            "service must be 1–120 characters",
        ),
        (
            PermanentChanges {
                service: Some("would be valid".into()),
                web: Some(Some(Web {
                    path: "https://example.invalid/".into(),
                    ..Web::default()
                })),
                ..PermanentChanges::default()
            },
            "web.path must start with /",
        ),
        (
            PermanentChanges {
                container: Some(Some("bad/container".into())),
                ..PermanentChanges::default()
            },
            "container must be",
        ),
    ] {
        let error = edit_permanent(&store, CLAIM_PORT, &permanent_tag, changes).unwrap_err();
        assert!(
            matches!(error, UpdateError::Store(StoreError::InvalidChange { source })
            if source.to_string().contains(expected))
        );
        assert_eq!(saved_files(&home), before);
    }

    let error = edit_lease(
        &store,
        &policy,
        &clock,
        LEASE_PORT,
        &lease_tag,
        Some("invalid\npurpose".into()),
        Some(SignedDuration::hours(1)),
    )
    .unwrap_err();
    assert!(
        matches!(error, UpdateError::Store(StoreError::InvalidChange { source })
        if source.to_string().contains("purpose must contain no control characters"))
    );
    assert_eq!(saved_files(&home), before);

    let error = edit_lease(
        &store,
        &policy,
        &clock,
        LEASE_PORT,
        &lease_tag,
        Some("valid purpose".into()),
        Some(SignedDuration::ZERO),
    )
    .unwrap_err();
    assert!(matches!(
        error,
        UpdateError::Operation(OperationError::NonPositiveDuration)
    ));
    assert_eq!(saved_files(&home), before);
}

#[test]
fn edits_refuse_ambiguous_port_numbers_across_tiers() {
    let home = TestHome::new();
    let store = seed(&home);
    let registry = store
        .update(|registry| {
            registry.lease[0].port = CLAIM_PORT;
            registry.lease[0].bind = "127.0.0.2".parse().unwrap();
            Ok::<_, Infallible>(registry.clone())
        })
        .unwrap();
    let before = saved_files(&home);

    assert_refused(
        edit_permanent(
            &store,
            CLAIM_PORT,
            &registry.permanent[0].entry_tag(),
            PermanentChanges {
                bind: Some("::1".parse().unwrap()),
                ..PermanentChanges::default()
            },
        ),
        Refused::Ambiguous { port: CLAIM_PORT },
    );
    assert_refused(
        edit_lease(
            &store,
            &Policy::default(),
            &FixedClock(registry.lease[0].leased_at),
            CLAIM_PORT,
            &registry.lease[0].entry_tag(),
            Some("changed".into()),
            None,
        ),
        Refused::Ambiguous { port: CLAIM_PORT },
    );
    assert_eq!(saved_files(&home), before);
}

#[test]
fn permanent_tag_is_stable_and_includes_every_persisted_field() {
    let registry: Registry = toml::from_str(REGISTRY).unwrap();
    let claim = &registry.permanent[0];
    let tag = claim.entry_tag();
    let reordered = REGISTRY
        .replace(
            "project = \"notes\"\nservice = \"web\"",
            "service = \"web\"\nproject = \"notes\"",
        )
        .replace(
            "web = { scheme = \"https\", path = \"/ui\" }",
            "web = { path = \"/ui\", scheme = \"https\" }",
        );
    let reordered: Registry = toml::from_str(&reordered).unwrap();
    assert_eq!(reordered.permanent[0], *claim);
    assert_eq!(reordered.permanent[0].entry_tag(), tag);

    let changes: [FieldChange<Permanent>; 12] = [
        ("port", |entry| entry.port += 1),
        ("bind", |entry| entry.bind = "::1".parse().unwrap()),
        ("project", |entry| entry.project.push('x')),
        ("service", |entry| entry.service.push('x')),
        ("claimed", |entry| {
            entry.claimed = entry.claimed.next_day().unwrap()
        }),
        ("claimed_by", |entry| entry.claimed_by.push('x')),
        ("role", |entry| entry.role = Role::App),
        ("container", |entry| entry.container = None),
        ("used_by", |entry| {
            entry.used_by.as_mut().unwrap().push("docs".into())
        }),
        ("web.scheme", |entry| {
            entry.web.as_mut().unwrap().scheme = "http".into()
        }),
        ("web.path", |entry| {
            entry.web.as_mut().unwrap().path.push('x')
        }),
        ("component", |entry| entry.component = None),
    ];
    for (field, mutate) in changes {
        let mut changed = claim.clone();
        mutate(&mut changed);
        assert_ne!(changed.entry_tag(), tag, "{field}");
    }

    let mut without_dependents = claim.clone();
    without_dependents.used_by = Some(Vec::new());
    let empty_dependents_tag = without_dependents.entry_tag();
    assert_ne!(empty_dependents_tag, tag);
    without_dependents.used_by = None;
    assert_eq!(without_dependents.entry_tag(), empty_dependents_tag);
}

#[test]
fn permanent_tag_distinguishes_project_and_service_boundaries() {
    let registry: Registry = toml::from_str(REGISTRY).unwrap();
    let mut claim = registry.permanent[0].clone();
    claim.project = "ab".into();
    claim.service = "c".into();

    let mut different = claim.clone();
    different.project = "a".into();
    different.service = "bc".into();

    assert_ne!(claim.entry_tag(), different.entry_tag());
}

#[test]
fn entry_tags_match_reference_values() {
    let registry: Registry = toml::from_str(REGISTRY).unwrap();
    // Captured by running this test once with the reference tags printed.
    assert_eq!(registry.permanent[0].entry_tag(), "78b5201387530616");
    assert_eq!(registry.lease[0].entry_tag(), "6b143e78f71081e3");
}

#[test]
fn lease_tag_is_stable_and_includes_every_persisted_field() {
    let registry: Registry = toml::from_str(REGISTRY).unwrap();
    let lease = &registry.lease[0];
    let tag = lease.entry_tag();
    let mut same_instant = lease.clone();
    same_instant.leased_at = lease
        .leased_at
        .to_offset(UtcOffset::from_hms(2, 0, 0).unwrap());
    assert_eq!(same_instant, *lease);
    assert_eq!(same_instant.entry_tag(), tag);

    let changes: [FieldChange<Lease>; 10] = [
        ("port", |entry| entry.port += 1),
        ("bind", |entry| entry.bind = "::1".parse().unwrap()),
        ("project", |entry| entry.project.push('x')),
        ("purpose", |entry| entry.purpose.push('x')),
        ("holder", |entry| entry.holder.push('x')),
        ("holder_pid", |entry| entry.holder_pid = None),
        ("leased_at", |entry| {
            entry.leased_at += SignedDuration::nanoseconds(1)
        }),
        ("expires_at", |entry| {
            entry.expires_at += SignedDuration::nanoseconds(1)
        }),
        ("component", |entry| entry.component = None),
        ("group", |entry| entry.group = None),
    ];
    for (field, mutate) in changes {
        let mut changed = lease.clone();
        mutate(&mut changed);
        assert_ne!(changed.entry_tag(), tag, "{field}");
    }
}
