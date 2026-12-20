mod common;

use std::{
    convert::Infallible,
    fs,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use common::TestHome;

use time::UtcOffset;
use troll_core::{
    DEFAULT_BIND, Entry, Registry, Role, SCHEMA_VERSION, StoreError, TextField, Tier, UpdateError,
    ValidationError, Web, Zone, binds_overlap, validate,
};

const SPEC_EXAMPLE: &str = r#"
# registry.toml — managed by troll. Do not edit by hand; use `troll`.
schema = 3

[[permanent]]
port = 8123
bind = "127.0.0.1"
project = "notes-app"           # [a-z0-9._-]{1,64}
service = "web UI"               # free text, 120 chars max, no control chars
claimed = "2026-06-13"
claimed_by = "agent@notes-app"   # free text, 80 chars max
role = "app"                    # "app" | "service"; default "app"

[[permanent]]
port = 6379
bind = "127.0.0.1"
project = "shared-cache"
service = "Redis"
role = "service"
container = "shared-redis"      # optional; a name, never used to touch the container
used_by = ["notes-app", "blog"] # optional; projects that depend on it
claimed = "2026-06-13"
claimed_by = "admin"

[[lease]]
port = 20017
bind = "127.0.0.1"
project = "blog"
purpose = "preview for review"
holder = "agent@blog"
holder_pid = 12345              # optional
leased_at = "2026-11-29T10:00:00Z"
expires_at = "2026-11-30T10:00:00Z"
"#;

fn example() -> Registry {
    toml::from_str(SPEC_EXAMPLE).unwrap()
}

fn permanent(index: usize, port: i64) -> Entry {
    Entry {
        tier: Tier::Permanent,
        index,
        port,
    }
}

fn lease(index: usize, port: i64) -> Entry {
    Entry {
        tier: Tier::Lease,
        index,
        port,
    }
}

#[test]
fn spec_example_round_trips_stably() {
    let registry = example();
    assert_eq!(registry.schema, SCHEMA_VERSION);
    assert_eq!(registry.permanent.len(), 2);
    assert_eq!(registry.lease.len(), 1);
    validate(&registry).unwrap();

    let serialized = toml::to_string(&registry).unwrap();
    assert_eq!(serialized.matches("[[permanent]]").count(), 2);
    assert_eq!(serialized.matches("[[lease]]").count(), 1);
    assert!(serialized.contains("claimed = \"2026-06-13\""));
    assert!(serialized.contains("expires_at = \"2026-11-30T10:00:00Z\""));
    let reloaded: Registry = toml::from_str(&serialized).unwrap();
    validate(&reloaded).unwrap();
    assert_eq!(reloaded, registry);
    assert_eq!(toml::to_string(&reloaded).unwrap(), serialized);
}

#[test]
fn omitted_fields_have_the_spec_defaults() {
    let without_bind_or_role = SPEC_EXAMPLE
        .replace("bind = \"127.0.0.1\"\n", "")
        .replace("role = \"app\"", "# role omitted");
    let registry: Registry = toml::from_str(&without_bind_or_role).unwrap();
    validate(&registry).unwrap();
    assert_eq!(registry.permanent[0].bind, DEFAULT_BIND);
    assert_eq!(registry.permanent[0].role, Role::App);
    assert_eq!(registry.lease[0].bind, DEFAULT_BIND);
    assert!(registry.permanent[0].container.is_none());
    assert!(registry.permanent[0].used_by.is_none());

    let empty: Registry = toml::from_str("schema = 3\n").unwrap();
    assert_eq!(empty, Registry::default());
    assert_eq!(toml::to_string(&empty).unwrap(), "schema = 3\n");

    let mut registry = registry;
    registry.permanent[1].used_by = Some(Vec::new());
    registry.lease[0].holder_pid = None;
    validate(&registry).unwrap();
    let serialized = toml::to_string(&registry).unwrap();
    assert!(!serialized.contains("used_by"));
    assert!(!serialized.contains("holder_pid"));
}

#[test]
fn timestamp_offsets_are_normalized_to_utc() {
    let offset_example = SPEC_EXAMPLE
        .replace("2026-11-29T10:00:00Z", "2026-11-29T12:30:00.125+02:30")
        .replace("2026-11-30T10:00:00Z", "2026-11-30T05:00:00-05:00");
    let registry: Registry = toml::from_str(&offset_example).unwrap();
    validate(&registry).unwrap();
    assert_eq!(registry.lease[0].leased_at.offset(), UtcOffset::UTC);
    assert_eq!(registry.lease[0].expires_at.offset(), UtcOffset::UTC);
    let serialized = toml::to_string(&registry).unwrap();
    assert!(serialized.contains("leased_at = \"2026-11-29T10:00:00.125Z\""));
    assert!(serialized.contains("expires_at = \"2026-11-30T10:00:00Z\""));
}

#[test]
fn date_and_timestamp_require_valid_string_formats() {
    for invalid in ["2026-02-29", "20260613", "2026-164"] {
        let text = SPEC_EXAMPLE.replace("2026-06-13", invalid);
        let error = toml::from_str::<Registry>(&text).unwrap_err();
        assert!(error.to_string().contains("claimed"), "{error}");
    }
    for invalid in [
        "2026-11-29 10:00:00",
        "2026-11-29T10:00:00+24:00",
        "0000-01-01T00:00:00+01:00",
        "9999-12-31T23:59:59-01:00",
    ] {
        let text = SPEC_EXAMPLE.replace("2026-11-29T10:00:00Z", invalid);
        let error = toml::from_str::<Registry>(&text).unwrap_err();
        assert!(error.to_string().contains("leased_at"), "{error}");
    }
    for quoted in ["\"2026-06-13\"", "\"2026-11-29T10:00:00Z\""] {
        let text = SPEC_EXAMPLE.replace(quoted, quoted.trim_matches('"'));
        assert!(toml::from_str::<Registry>(&text).is_err());
    }
    let leap_day = SPEC_EXAMPLE.replace("2026-06-13", "2024-02-29");
    validate(&toml::from_str(&leap_day).unwrap()).unwrap();
}

#[test]
fn unknown_fields_are_rejected_at_every_level() {
    for (marker, field) in [
        ("schema = 3", "future_registry"),
        ("[[permanent]]", "future_permanent"),
        ("[[lease]]", "future_lease"),
    ] {
        let text = SPEC_EXAMPLE.replacen(marker, &format!("{marker}\n{field} = 1"), 1);
        let error = toml::from_str::<Registry>(&text).unwrap_err();
        let message = error.to_string();
        assert!(
            message.contains("unknown field") && message.contains(field),
            "{message}"
        );
    }
}

#[test]
fn schema_accepts_only_versions_one_through_four() {
    let mut registry = example();
    assert_eq!(validate(&registry), Ok(()));
    registry.schema = 2;
    assert_eq!(validate(&registry), Ok(()));
    registry.schema = 1;
    assert_eq!(validate(&registry), Ok(()));
    registry.schema = 0;
    assert_eq!(
        validate(&registry),
        Err(ValidationError::Schema { found: 0 })
    );
    registry.schema = troll_core::MAX_SCHEMA_VERSION + 1;
    assert_eq!(
        validate(&registry),
        Err(ValidationError::NewerSchema {
            found: i64::from(troll_core::MAX_SCHEMA_VERSION) + 1
        })
    );
}

#[test]
fn port_zero_is_reserved_and_valid_port_boundaries_pass() {
    let mut registry = example();
    registry.permanent[0].port = 0;
    assert_eq!(
        validate(&registry),
        Err(ValidationError::Port {
            entry: permanent(0, 0)
        })
    );

    registry.permanent[0].port = u16::MAX;
    registry.lease[0].port = 0;
    assert_eq!(
        validate(&registry),
        Err(ValidationError::Port { entry: lease(0, 0) })
    );
    registry.lease[0].port = 1;
    assert_eq!(validate(&registry), Ok(()));
}

#[test]
fn project_names_share_the_same_rules_in_both_tiers_and_used_by() {
    let long = "x".repeat(65);
    for invalid in ["", ".", "..", "A", "a/b", "é", "a b", &long] {
        let mut registry = example();
        registry.permanent[0].project = invalid.into();
        assert_eq!(
            validate(&registry),
            Err(ValidationError::Project {
                entry: permanent(0, 8123)
            }),
        );
        registry.permanent[0].project = "a".into();
        registry.lease[0].project = invalid.into();
        assert_eq!(
            validate(&registry),
            Err(ValidationError::Project {
                entry: lease(0, 20017)
            }),
        );
        registry.lease[0].project = "a".into();
        registry.permanent[1].used_by = Some(vec!["valid".into(), invalid.into()]);
        assert_eq!(
            validate(&registry),
            Err(ValidationError::UsedByProject {
                entry: permanent(1, 6379),
                item: 1
            }),
        );
    }

    let mut registry = example();
    registry.permanent[0].project = "a0._-".repeat(12) + "abcd";
    registry.lease[0].project = "-".into();
    registry.permanent[1].used_by = Some(vec!["_".into(), "0".repeat(64)]);
    assert_eq!(validate(&registry), Ok(()));
}

#[test]
fn text_fields_use_character_limits_and_reject_controls() {
    for (field, entry, max_chars) in [
        (TextField::Service, permanent(0, 8123), 120),
        (TextField::Purpose, lease(0, 20017), 120),
        (TextField::ClaimedBy, permanent(0, 8123), 80),
        (TextField::Holder, lease(0, 20017), 80),
    ] {
        let mut registry = example();
        let mut assign = |value: String| {
            let target = match field {
                TextField::Service => &mut registry.permanent[0].service,
                TextField::Purpose => &mut registry.lease[0].purpose,
                TextField::ClaimedBy => &mut registry.permanent[0].claimed_by,
                TextField::Holder => &mut registry.lease[0].holder,
            };
            *target = value;
            validate(&registry)
        };

        assert_eq!(
            assign(String::new()),
            Err(ValidationError::TextLength { entry, field })
        );
        assert_eq!(
            assign("界".repeat(max_chars + 1)),
            Err(ValidationError::TextLength { entry, field })
        );
        assert_eq!(
            assign("line\nbreak".into()),
            Err(ValidationError::TextControl { entry, field })
        );
        assert_eq!(
            assign("a\u{0085}b".into()),
            Err(ValidationError::TextControl { entry, field })
        );
        assert_eq!(assign("界".into()), Ok(()));
        assert_eq!(assign("界".repeat(max_chars)), Ok(()));
    }
}

#[test]
fn container_names_require_an_ascii_alphanumeric_start_and_valid_length() {
    let mut registry = example();
    let long = "x".repeat(129);
    for invalid in ["", "-a", ".a", "_a", "a/b", "a b", "é", "aé", &long] {
        registry.permanent[1].container = Some(invalid.into());
        assert_eq!(
            validate(&registry),
            Err(ValidationError::Container {
                entry: permanent(1, 6379)
            })
        );
    }
    for valid in ["A", "0", &("A0_.-".repeat(25) + "ABC")] {
        registry.permanent[1].container = Some(valid.into());
        assert_eq!(validate(&registry), Ok(()));
    }
}

#[test]
fn used_by_requires_service_role_even_when_explicitly_empty() {
    let mut registry = example();
    let entry = permanent(0, 8123);
    for value in [vec![], vec!["notes".into()]] {
        registry.permanent[0].used_by = Some(value);
        assert_eq!(
            validate(&registry),
            Err(ValidationError::UsedByOnApp { entry })
        );
    }
    registry.permanent[0].role = Role::Service;
    assert_eq!(validate(&registry), Ok(()));
    registry.permanent[0].used_by = Some(vec![]);
    assert_eq!(validate(&registry), Ok(()));
}

#[test]
fn used_by_projects_must_be_unique_within_an_entry() {
    let mut registry = example();
    registry.permanent[1].used_by = Some(vec!["a".into(), "b".into(), "a".into()]);
    assert_eq!(
        validate(&registry),
        Err(ValidationError::DuplicateUsedBy {
            entry: permanent(1, 6379),
            item: 2
        })
    );
    registry.permanent[1].used_by.as_mut().unwrap().pop();
    assert_eq!(validate(&registry), Ok(()));
}

#[test]
fn holder_pid_must_be_positive_when_present() {
    let mut registry = example();
    registry.lease[0].holder_pid = Some(0);
    assert_eq!(
        validate(&registry),
        Err(ValidationError::HolderPid {
            entry: lease(0, 20017)
        }),
    );
    for pid in [None, Some(1), Some(u32::MAX)] {
        registry.lease[0].holder_pid = pid;
        assert_eq!(validate(&registry), Ok(()));
    }
}

#[test]
fn expiry_must_be_strictly_later_as_an_instant() {
    let mut registry = example();
    let value = &mut registry.lease[0];
    let start = value.leased_at;
    value.expires_at = start.to_offset(UtcOffset::from_hms(2, 0, 0).unwrap());
    assert_eq!(
        validate(&registry),
        Err(ValidationError::Expiry {
            entry: lease(0, 20017)
        })
    );
    registry.lease[0].expires_at = start - time::Duration::nanoseconds(1);
    assert_eq!(
        validate(&registry),
        Err(ValidationError::Expiry {
            entry: lease(0, 20017)
        })
    );
    registry.lease[0].expires_at = start + time::Duration::nanoseconds(1);
    assert_eq!(validate(&registry), Ok(()));
}

#[test]
fn exact_bind_collisions_are_rejected_within_and_between_tiers() {
    let mut registry = example();
    registry.permanent[1].port = 8123;
    assert_eq!(
        validate(&registry),
        Err(ValidationError::OverlappingBind {
            entry: permanent(1, 8123),
            bind: DEFAULT_BIND,
            other: permanent(0, 8123),
            other_bind: DEFAULT_BIND,
        })
    );

    registry.permanent[1].port = 6379;
    registry.lease[0].port = 8123;
    assert_eq!(
        validate(&registry),
        Err(ValidationError::OverlappingBind {
            entry: lease(0, 8123),
            bind: DEFAULT_BIND,
            other: permanent(0, 8123),
            other_bind: DEFAULT_BIND,
        })
    );

    registry.permanent.clear();
    registry.lease.push(registry.lease[0].clone());
    assert_eq!(
        validate(&registry),
        Err(ValidationError::OverlappingBind {
            entry: lease(1, 8123),
            bind: DEFAULT_BIND,
            other: lease(0, 8123),
            other_bind: DEFAULT_BIND,
        })
    );
}

fn assert_bind_pair_in_each_tier(first: IpAddr, second: IpAddr, overlaps: bool) {
    let port = 8123;
    let registry = example();
    let claim = |bind| {
        let mut claim = registry.permanent[0].clone();
        claim.port = port;
        claim.bind = bind;
        claim
    };
    let reservation = |bind| {
        let mut reservation = registry.lease[0].clone();
        reservation.port = port;
        reservation.bind = bind;
        reservation
    };

    for (claims, leases, other, entry) in [
        (
            vec![claim(first), claim(second)],
            vec![],
            permanent(0, port.into()),
            permanent(1, port.into()),
        ),
        (
            vec![],
            vec![reservation(first), reservation(second)],
            lease(0, port.into()),
            lease(1, port.into()),
        ),
        (
            vec![claim(first)],
            vec![reservation(second)],
            permanent(0, port.into()),
            lease(0, port.into()),
        ),
    ] {
        let registry = Registry {
            permanent: claims,
            lease: leases,
            ..Registry::default()
        };
        let expected = if overlaps {
            Err(ValidationError::OverlappingBind {
                entry,
                bind: second,
                other,
                other_bind: first,
            })
        } else {
            Ok(())
        };
        assert_eq!(
            validate(&registry),
            expected,
            "{first} and {second} ({other}, {entry})"
        );
    }
}

#[test]
fn wildcards_overlap_their_family_and_the_ipv6_wildcard_also_overlaps_ipv4() {
    let mut registry = example();
    registry.lease[0].port = 8123;
    let v4_any = IpAddr::V4(Ipv4Addr::UNSPECIFIED);
    let v6_any = IpAddr::V6(Ipv6Addr::UNSPECIFIED);
    let v6_loopback = IpAddr::V6(Ipv6Addr::LOCALHOST);
    for (first, second) in [
        (v4_any, DEFAULT_BIND),
        (DEFAULT_BIND, v4_any),
        (v4_any, v4_any),
        (v6_any, v6_loopback),
        (v6_loopback, v6_any),
        (v6_any, v6_any),
        (v4_any, v6_any),
        (v6_any, v4_any),
        (DEFAULT_BIND, v6_any),
        (v6_any, DEFAULT_BIND),
        (v6_any, "::ffff:127.0.0.1".parse().unwrap()),
        ("::ffff:127.0.0.1".parse().unwrap(), v6_any),
    ] {
        assert_bind_pair_in_each_tier(first, second, true);
    }

    for (first, second) in [
        (v4_any, v6_loopback),
        (v6_loopback, v4_any),
        (DEFAULT_BIND, v6_loopback),
        (v6_loopback, DEFAULT_BIND),
        (DEFAULT_BIND, "127.0.0.2".parse().unwrap()),
        (v6_loopback, "2001:db8::1".parse().unwrap()),
    ] {
        assert_bind_pair_in_each_tier(first, second, false);
    }

    registry.permanent[0].bind = v6_any;
    registry.lease[0].bind = v4_any;
    registry.lease[0].port = 8124;
    assert_eq!(validate(&registry), Ok(()));
}

#[test]
fn mapped_ipv6_and_native_binds_follow_canonical_overlap_in_both_orders_and_tiers() {
    let v4_any = IpAddr::V4(Ipv4Addr::UNSPECIFIED);
    let v6_any = IpAddr::V6(Ipv6Addr::UNSPECIFIED);
    let v6_loopback = IpAddr::V6(Ipv6Addr::LOCALHOST);
    let mapped_loopback = "::ffff:127.0.0.1".parse().unwrap();
    let mapped_any = "::ffff:0.0.0.0".parse().unwrap();
    for (left, right, overlaps) in [
        (DEFAULT_BIND, mapped_loopback, true),
        (v4_any, mapped_loopback, true),
        (v4_any, mapped_any, true),
        (DEFAULT_BIND, mapped_any, true),
        (v6_any, mapped_any, true),
        (mapped_any, mapped_loopback, true),
        (mapped_loopback, mapped_loopback, true),
        (v6_loopback, v6_loopback, true),
        (v6_loopback, mapped_loopback, false),
        (v6_loopback, mapped_any, false),
    ] {
        for (first, second) in [(left, right), (right, left)] {
            assert_bind_pair_in_each_tier(first, second, overlaps);
        }
    }
}

#[test]
fn binds_overlap_agrees_with_registry_validation_and_is_symmetric() {
    let v4_loopback = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let v4_any = IpAddr::V4(Ipv4Addr::UNSPECIFIED);
    let v6_any = IpAddr::V6(Ipv6Addr::UNSPECIFIED);
    let v6_loopback = IpAddr::V6(Ipv6Addr::LOCALHOST);
    let binds = [
        v4_loopback,
        "127.0.0.2".parse().unwrap(),
        v4_any,
        v6_any,
        v6_loopback,
        "::ffff:127.0.0.1".parse().unwrap(),
        "::ffff:0.0.0.0".parse().unwrap(),
        "::ffff:127.0.0.2".parse().unwrap(),
    ];

    let mut registry = example();
    registry.permanent.truncate(1);
    let port = registry.permanent[0].port;
    registry.lease[0].port = port;

    for a in binds {
        for b in binds {
            registry.permanent[0].bind = a;
            registry.lease[0].bind = b;
            let overlaps = binds_overlap(a, b);
            let expected = if overlaps {
                Err(ValidationError::OverlappingBind {
                    entry: lease(0, port.into()),
                    bind: b,
                    other: permanent(0, port.into()),
                    other_bind: a,
                })
            } else {
                Ok(())
            };
            assert_eq!(validate(&registry), expected, "validation for ({a}, {b})");
            assert_eq!(overlaps, binds_overlap(b, a), "symmetry for ({a}, {b})");
        }
    }

    for (a, b, expected) in [
        (v4_loopback, v6_loopback, false),
        (v6_any, v4_loopback, true),
        (v4_any, v6_loopback, false),
    ] {
        assert_eq!(binds_overlap(a, b), expected, "overlap for ({a}, {b})");
    }
}

#[test]
fn mapped_ipv6_bind_is_preserved_on_round_trip() {
    let mut registry = example();
    let mapped = "::ffff:127.0.0.1".parse().unwrap();
    registry.permanent[0].bind = mapped;
    validate(&registry).unwrap();
    registry.lease[0].port = registry.permanent[0].port;

    let serialized = toml::to_string(&registry).unwrap();
    let reloaded: Registry = toml::from_str(&serialized).unwrap();
    assert_eq!(reloaded.permanent[0].bind, mapped);
    assert_eq!(
        validate(&reloaded),
        Err(ValidationError::OverlappingBind {
            entry: lease(0, 8123),
            bind: DEFAULT_BIND,
            other: permanent(0, 8123),
            other_bind: mapped,
        })
    );
}

fn example_zone() -> Zone {
    Zone {
        label: "system.ports_1".into(),
        reason: Some("Reserved system ports".into()),
        ports: vec![
            "0-1023".into(),
            "8123".into(),
            "20017".into(),
            "65535".into(),
        ],
        protocol: None,
        enabled: true,
    }
}

fn assert_invalid_schema_two(registry: Registry, message: &str) {
    let home = TestHome::new();
    let store = home.store();
    let path = home.path().join("registry.toml");
    let assert_error = |error| {
        let StoreError::Invalid {
            path: found,
            source,
        } = error
        else {
            panic!("expected invalid registry with {message:?}: {error:?}");
        };
        assert_eq!(found, path);
        assert_eq!(source.to_string(), message);
    };

    let result = store.update(|target| {
        *target = registry.clone();
        Ok::<_, Infallible>(())
    });
    let Err(UpdateError::Store(StoreError::InvalidChange { source })) = result else {
        panic!("expected an invalid change with {message:?}: {result:?}");
    };
    assert_eq!(source.to_string(), message);
    assert!(!path.exists());
    assert!(!home.path().join("registry.toml.bak").exists());

    fs::write(&path, toml::to_string(&registry).unwrap()).unwrap();
    assert_error(store.load().unwrap_err());
}

#[test]
fn schema_two_fields_round_trip_and_web_fields_default_independently() {
    let source = SPEC_EXAMPLE
        .replace(
            "role = \"app\"",
            "web = {}\ncomponent = 'ui'\nrole = \"app\"",
        )
        .replace(
            "role = \"service\"",
            "web = { scheme = 'https' }\ncomponent = 'ui'\nrole = \"service\"",
        )
        .replace(
            "purpose = ",
            "component = 'ui'\ngroup = 'preview-1'\npurpose = ",
        );
    let home = TestHome::new();
    let store = home.store();
    let path = home.path().join("registry.toml");
    fs::write(&path, source).unwrap();
    let mut registry = store.load().unwrap();
    assert_eq!(registry.permanent[0].web, Some(Web::default()));
    assert_eq!(
        registry.permanent[1].web,
        Some(Web {
            scheme: "https".into(),
            ..Web::default()
        })
    );
    assert_eq!(registry.permanent[0].component.as_deref(), Some("ui"));
    assert_eq!(registry.permanent[1].component.as_deref(), Some("ui"));
    assert_eq!(registry.lease[0].component.as_deref(), Some("ui"));
    assert_eq!(registry.lease[0].group.as_deref(), Some("preview-1"));

    let mut zone = example_zone();
    zone.reason = Some("é".repeat(120));
    let mut disabled_zone = zone.clone();
    disabled_zone.label = "disabled".into();
    disabled_zone.reason = None;
    disabled_zone.enabled = false;
    registry.zone = vec![zone, disabled_zone];
    registry.permanent[0].web = Some(Web {
        scheme: "http".into(),
        path: format!("/{}", "a".repeat(127)),
    });

    store
        .update(|target| {
            *target = registry.clone();
            Ok::<_, Infallible>(())
        })
        .unwrap();

    let mut expected = registry.clone();
    expected.schema = SCHEMA_VERSION;
    assert_eq!(store.load().unwrap(), expected);
    let stored = fs::read_to_string(&path).unwrap();
    assert!(stored.contains("schema = 3"));
    assert_eq!(stored.matches("[[zone]]").count(), 2);
    assert!(stored.contains("enabled = false"));
}

#[test]
fn schema_two_preserves_blank_zone_reason_on_update() {
    let home = TestHome::new();
    let store = home.store();
    fs::write(
        home.path().join("registry.toml"),
        r#"schema = 2

[[zone]]
label = "well-known"
reason = ""
ports = ["0-1023"]
enabled = true
"#,
    )
    .unwrap();

    let loaded = store.load().unwrap();
    assert_eq!(loaded.zone[0].reason.as_deref(), Some(""));
    assert!(loaded.zone[0].enabled);

    store
        .update(|registry| {
            registry.zone[0].enabled = false;
            Ok::<_, Infallible>(())
        })
        .unwrap();

    let updated = store.load().unwrap();
    assert_eq!(updated.zone[0].reason.as_deref(), Some(""));
    assert!(!updated.zone[0].enabled);
}

#[test]
fn invalid_zone_labels_reasons_and_ports_have_field_diagnostics() {
    let mut registry = example();
    for label in ["", "bad label", "bad/label", &"x".repeat(65)] {
        registry.zone = vec![Zone {
            label: label.into(),
            ..example_zone()
        }];
        assert_invalid_schema_two(
            registry.clone(),
            "zone[0].label must match [A-Za-z0-9._-]{1,64}",
        );
    }
    registry.zone = vec![
        Zone {
            label: "Prod".into(),
            ..example_zone()
        },
        Zone {
            label: "prod".into(),
            ..example_zone()
        },
    ];
    assert_invalid_schema_two(
        registry.clone(),
        "zone[1].label repeats an earlier zone label",
    );
    for reason in ["line\nbreak", &"é".repeat(121)] {
        registry.zone = vec![Zone {
            reason: Some(reason.into()),
            ..example_zone()
        }];
        assert_invalid_schema_two(
            registry.clone(),
            "zone[0].reason must be at most 120 characters with no control characters",
        );
    }
    for range in [
        "", "2-1", "65536", "0-65536", "-1", "+1", "1-", "1-2-3", "1 - 2", "１",
    ] {
        registry.zone = vec![Zone {
            ports: vec![range.into()],
            ..example_zone()
        }];
        assert_invalid_schema_two(
            registry.clone(),
            "zone[0].ports[0] must be N or N-M with 0 <= N <= M <= 65535",
        );
    }
    registry.zone = vec![Zone {
        ports: Vec::new(),
        ..example_zone()
    }];
    assert_invalid_schema_two(
        registry.clone(),
        "zone[0].ports must contain at least one port or range",
    );

    registry.zone = vec![example_zone(), example_zone()];
    registry.zone[1].enabled = false;
    assert_invalid_schema_two(registry, "zone[1].label repeats an earlier zone label");
}

#[test]
fn invalid_web_scheme_and_path_have_field_diagnostics() {
    for (scheme, path, message) in [
        ("ftp", "/", "web.scheme must be http or https"),
        ("https", "profile", "web.path must start with /"),
        (
            "http",
            "/a?query",
            "web.path must use only [A-Za-z0-9._~/-]",
        ),
        ("http", "/a\\b", "web.path must use only [A-Za-z0-9._~/-]"),
        ("http", "/a%20b", "web.path must use only [A-Za-z0-9._~/-]"),
        (
            "http",
            &format!("/{}", "a".repeat(128)),
            "web.path must be at most 128 characters",
        ),
    ] {
        let mut registry = example();
        registry.permanent[0].web = Some(Web {
            scheme: scheme.into(),
            path: path.into(),
        });
        assert_invalid_schema_two(registry, &format!("permanent[0] (port 8123).{message}"));
    }
}

#[test]
fn invalid_component_and_group_labels_have_field_diagnostics() {
    for component in ["", "ui_name", "UI", "é", &"a".repeat(33)] {
        let mut registry = example();
        registry.permanent[0].component = Some(component.into());
        assert_invalid_schema_two(
            registry,
            "permanent[0] (port 8123).component must match [a-z0-9-]{1,32}",
        );

        let mut registry = example();
        registry.lease[0].component = Some(component.into());
        assert_invalid_schema_two(
            registry,
            "lease[0] (port 20017).component must match [a-z0-9-]{1,32}",
        );
    }

    let mut registry = example();
    registry.permanent[1].project = registry.permanent[0].project.clone();
    for entry in &mut registry.permanent {
        entry.component = Some("frontend".into());
    }
    assert_invalid_schema_two(
        registry,
        "permanent[1] (port 6379).component repeats the component of permanent[0] (port 8123) in the same project",
    );

    for group in ["", "group_id", "GROUP", &"g".repeat(65)] {
        let mut registry = example();
        registry.lease[0].group = Some(group.into());
        assert_invalid_schema_two(
            registry,
            "lease[0] (port 20017).group must match [a-z0-9-]{1,64}",
        );
    }
}
