mod common;

use std::{
    convert::Infallible,
    time::{Duration, Instant},
};

use time::{Date, Month, OffsetDateTime, SignedDuration};
use troll_core::{DEFAULT_BIND, Lease, Permanent, Registry, Role, Web, Zone};

use common::TestHome;

const ENTRY_COUNT: usize = 1_000;
const SAMPLES: usize = 5;

// Debug median: 40.683 ms on 2026-12-05. The maintainer's rule is 10–20×.
const LOAD_LIMIT: Duration = Duration::from_millis(650);
// Debug median: 107.598 ms on 2026-12-05. The maintainer's rule is 10–20×.
const UPDATE_LIMIT: Duration = Duration::from_millis(1_650);

#[test]
fn times_load_and_locked_update_at_1_000_entries() {
    let leased_at = Date::from_calendar_date(2026, Month::November, 29)
        .unwrap()
        .midnight()
        .assume_utc();
    let fixture = sample_registry(leased_at);
    assert_eq!(
        fixture.permanent.len() + fixture.lease.len() + fixture.zone.len(),
        ENTRY_COUNT
    );

    let added_lease = sample_lease(20_100, "new-preview".into(), leased_at);
    let mut updated = fixture.clone();
    updated.lease.push(added_lease.clone());

    let mut loads = [Duration::ZERO; SAMPLES];
    let mut updates = [Duration::ZERO; SAMPLES];
    for (load_sample, update_sample) in loads.iter_mut().zip(&mut updates) {
        // Each sample starts with the same registry and adds exactly one lease.
        let home = TestHome::new();
        let store = home.store();
        store
            .update::<_, Infallible>(|registry| {
                *registry = fixture.clone();
                Ok(())
            })
            .expect("write the sample registry");

        let start = Instant::now();
        let loaded = store.load();
        *load_sample = start.elapsed();
        assert_eq!(loaded.expect("load the sample registry"), fixture);

        let lease = added_lease.clone();
        let start = Instant::now();
        let result = store.update::<_, Infallible>(|registry| {
            registry.lease.push(lease);
            Ok(())
        });
        *update_sample = start.elapsed();
        result.expect("add a lease under the registry lock");
        assert_eq!(store.load().expect("reload after the update"), updated);
    }

    loads.sort_unstable();
    updates.sort_unstable();
    let load_median = loads[SAMPLES / 2];
    let update_median = updates[SAMPLES / 2];
    println!(
        "{ENTRY_COUNT}-entry registry medians ({SAMPLES} samples): load {load_median:?}, locked update {update_median:?}"
    );
    assert!(
        load_median <= LOAD_LIMIT,
        "median registry load {load_median:?} exceeded {LOAD_LIMIT:?}"
    );
    assert!(
        update_median <= UPDATE_LIMIT,
        "median locked registry update {update_median:?} exceeded {UPDATE_LIMIT:?}"
    );
}

fn sample_registry(leased_at: OffsetDateTime) -> Registry {
    let mut registry = Registry::default();
    let claimed = leased_at.date();

    // 800 standalone claims across 400 projects and 120 components across 40 apps.
    let mut ports = 7_201..;
    for index in 0..400 {
        for service in ["postgres", "redis"] {
            registry.permanent.push(sample_claim(
                ports.next().unwrap(),
                format!("service-project-{index}"),
                service,
                Role::Service,
                claimed,
            ));
        }
    }
    let mut ports = 10_000..;
    for index in 0..40 {
        for component in ["web", "api", "metrics"] {
            registry.permanent.push(Permanent {
                component: Some(component.into()),
                web: (component == "web").then(Web::default),
                ..sample_claim(
                    ports.next().unwrap(),
                    format!("app-{index}"),
                    component,
                    Role::App,
                    claimed,
                )
            });
        }
    }

    // 30 standalone leases and 48 grouped leases across 16 temporary stacks.
    let mut ports = 20_000..;
    for index in 0..30 {
        registry.lease.push(sample_lease(
            ports.next().unwrap(),
            format!("preview-{index}"),
            leased_at,
        ));
    }
    for index in 0..16 {
        for component in ["web", "api", "db"] {
            registry.lease.push(Lease {
                component: Some(component.into()),
                group: Some(format!("g-{index:012x}")),
                ..sample_lease(ports.next().unwrap(), format!("stack-{index}"), leased_at)
            });
        }
    }

    registry.zone = vec![
        Zone {
            label: "well-known".into(),
            reason: Some("Well-known ports".into()),
            ports: vec!["0-1023".into()],
            protocol: None,
            enabled: true,
        },
        Zone {
            label: "maintenance".into(),
            reason: None,
            ports: vec!["24000-24099".into()],
            protocol: None,
            enabled: false,
        },
    ];
    registry
}

fn sample_claim(port: u16, project: String, service: &str, role: Role, claimed: Date) -> Permanent {
    Permanent {
        port,
        protocol: troll_core::Protocol::Tcp,
        bind: DEFAULT_BIND,
        project,
        service: service.into(),
        claimed,
        claimed_by: "sample-maintainer".into(),
        role,
        container: None,
        used_by: None,
        web: None,
        component: None,
    }
}

fn sample_lease(port: u16, project: String, leased_at: OffsetDateTime) -> Lease {
    Lease {
        port,
        protocol: troll_core::Protocol::Tcp,
        bind: DEFAULT_BIND,
        project,
        purpose: "preview".into(),
        holder: "sample-runner".into(),
        holder_pid: None,
        leased_at,
        expires_at: leased_at + SignedDuration::hours(24),
        component: None,
        group: None,
    }
}
