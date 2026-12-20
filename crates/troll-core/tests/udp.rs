mod common;

use std::collections::HashSet;

use common::TestHome;
use time::{OffsetDateTime, SignedDuration};
use troll_core::{
    AppRequest, ClaimRequest, Clock, DEFAULT_BIND, LeaseRequest, LeaseState, ListenerCheck,
    OperationError, PermanentChanges, Policy, ProbeError, ProcessCheck, Protocol, Refused,
    Restored, Role, SystemClock, UpdateError, Zone, add_zone, claim, drift_with_protocols,
    duplicate_ports, edit_lease_proto, edit_permanent_proto, lease, lease_state, list_history,
    parse_component_spec, release_claim_proto, release_lease_proto, release_proto, renew_proto,
    reserve_app_proto, restore_history, sweep, validate,
};

struct FixedClock(OffsetDateTime);

impl Clock for FixedClock {
    fn now(&self) -> OffsetDateTime {
        self.0
    }
}

struct ProtoListeners {
    tcp: HashSet<u16>,
    udp: HashSet<u16>,
}

impl ListenerCheck for ProtoListeners {
    fn is_listening(&self, port: u16) -> Result<bool, ProbeError> {
        Ok(self.tcp.contains(&port))
    }

    fn is_listening_proto(&self, port: u16, protocol: Protocol) -> Result<bool, ProbeError> {
        match protocol {
            Protocol::Tcp => Ok(self.tcp.contains(&port)),
            Protocol::Udp => Ok(self.udp.contains(&port)),
        }
    }
}

struct DeadProcesses;
impl ProcessCheck for DeadProcesses {
    fn is_alive(&self, _pid: u32) -> Result<bool, ProbeError> {
        Ok(false)
    }
}

fn claim_req(port: u16, protocol: Protocol, project: &str) -> ClaimRequest {
    ClaimRequest {
        port,
        protocol,
        bind: None,
        project: project.into(),
        service: format!("{project}-{protocol}"),
        claimed_by: "tester".into(),
        role: Role::App,
        container: None,
        used_by: None,
        web: None,
        component: None,
    }
}

#[test]
fn tcp_and_udp_coexist_on_same_port_and_conflict_independently() {
    let home = TestHome::new();
    let store = home.store();

    let tcp = claim(
        &store,
        &SystemClock,
        claim_req(5353, Protocol::Tcp, "mdns-tcp"),
    )
    .unwrap();
    let udp = claim(
        &store,
        &SystemClock,
        claim_req(5353, Protocol::Udp, "mdns-udp"),
    )
    .unwrap();

    assert_eq!(tcp.protocol, Protocol::Tcp);
    assert_eq!(udp.protocol, Protocol::Udp);
    assert_ne!(tcp.entry_tag(), udp.entry_tag());

    let reg = store.load().unwrap();
    assert_eq!(reg.schema, 3);
    assert!(validate(&reg).is_ok());
    assert!(duplicate_ports(&reg).is_empty());

    // TOML omits protocol for TCP and writes protocol = "udp" for UDP.
    let toml_text = std::fs::read_to_string(home.path().join("registry.toml")).unwrap();
    assert!(toml_text.contains("protocol = \"udp\""));
    assert!(!toml_text.contains("protocol = \"tcp\""));

    // Duplicate UDP claim on the same port refuses.
    let err = claim(
        &store,
        &SystemClock,
        claim_req(5353, Protocol::Udp, "rival"),
    )
    .unwrap_err();
    assert!(matches!(
        err,
        UpdateError::Operation(OperationError::Refused(Refused::PortTaken {
            port: 5353,
            ref by
        })) if by == "mdns-udp"
    ));

    // Edit UDP independently without touching TCP.
    let edited = edit_permanent_proto(
        &store,
        5353,
        Protocol::Udp,
        &udp.entry_tag(),
        PermanentChanges {
            service: Some("mDNS responder".into()),
            ..PermanentChanges::default()
        },
    )
    .unwrap();
    assert_eq!(edited.protocol, Protocol::Udp);
    assert_eq!(edited.service, "mDNS responder");

    // Release UDP independently, leaving TCP intact; restore from history works.
    let released = release_claim_proto(
        &store,
        5353,
        Protocol::Udp,
        false,
        Some(&edited.entry_tag()),
    )
    .unwrap();
    assert_eq!(released.protocol, Protocol::Udp);
    let reg_after = store.load().unwrap();
    assert_eq!(reg_after.permanent.len(), 1);
    assert_eq!(reg_after.permanent[0].protocol, Protocol::Tcp);

    let history = list_history(&store, &SystemClock).unwrap();
    assert_eq!(history.len(), 1);
    let (_, restored) = restore_history(
        &|_| panic!("claim restore must not scan"),
        &store,
        &Policy::default(),
        &SystemClock,
        &history[0].id,
    )
    .unwrap();
    assert!(matches!(restored, Restored::Permanent(ref rows) if rows[0].protocol == Protocol::Udp));
    assert_eq!(store.load().unwrap().permanent.len(), 2);

    // Release generic by protocol.
    let rel_tcp = release_proto(&store, 5353, Protocol::Tcp, None, false).unwrap();
    assert!(matches!(rel_tcp, troll_core::Released::Permanent(p) if p.protocol == Protocol::Tcp));
    assert_eq!(store.load().unwrap().permanent.len(), 1);
    assert_eq!(store.load().unwrap().permanent[0].protocol, Protocol::Udp);
}

#[test]
fn udp_leases_respect_udp_listeners_excluded_ranges_and_sweep() {
    let home = TestHome::new();
    let store = home.store();
    let now = OffsetDateTime::from_unix_timestamp(1_796_000_000).unwrap();
    let clock = FixedClock(now);
    let listeners = ProtoListeners {
        tcp: HashSet::from([20000]),
        udp: HashSet::from([20001]),
    };
    let policy = Policy {
        lease_range: 20000..=20005,
        excluded_ranges: std::iter::once(20000..=20000).collect(),
        excluded_udp_ranges: std::iter::once(20000..=20000).collect(),
        ..Policy::default()
    };

    // Port 20000 is UDP-excluded, 20001 is UDP-listening, so UDP lease gets 20002.
    let udp_lease = lease(
        &store,
        &policy,
        &listeners,
        &clock,
        LeaseRequest {
            protocol: Protocol::Udp,
            project: "quic".into(),
            purpose: "http3".into(),
            holder: "agent".into(),
            holder_pid: None,
            duration: Some(SignedDuration::hours(1)),
            bind: None,
        },
    )
    .unwrap();
    assert_eq!(udp_lease.port, 20002);
    assert_eq!(udp_lease.protocol, Protocol::Udp);

    // TCP lease on the same port 20002 is allowed because TCP 20001 is silent (only UDP 20001 listens).
    let tcp_lease = lease(
        &store,
        &policy,
        &listeners,
        &clock,
        LeaseRequest {
            protocol: Protocol::Tcp,
            project: "web".into(),
            purpose: "http".into(),
            holder: "agent".into(),
            holder_pid: None,
            duration: Some(SignedDuration::hours(1)),
            bind: None,
        },
    )
    .unwrap();
    assert_eq!(tcp_lease.port, 20001);
    assert_eq!(tcp_lease.protocol, Protocol::Tcp);

    // Renew and edit UDP lease independently.
    let renewed = renew_proto(
        &store,
        &policy,
        &clock,
        udp_lease.port,
        Protocol::Udp,
        Some("agent"),
        Some(SignedDuration::hours(2)),
        Some(udp_lease.leased_at),
    )
    .unwrap();
    assert_eq!(renewed.protocol, Protocol::Udp);

    let edited = edit_lease_proto(
        &store,
        &policy,
        &clock,
        udp_lease.port,
        Protocol::Udp,
        &renewed.entry_tag(),
        Some("http3-preview".into()),
        None,
    )
    .unwrap();
    assert_eq!(edited.purpose, "http3-preview");

    // When expired: if UDP 20002 is listening, lease_state is Overdue; if silent, Reclaimable.
    let later = FixedClock(now + SignedDuration::hours(3));
    let busy_udp = ProtoListeners {
        tcp: HashSet::new(),
        udp: HashSet::from([20002]),
    };
    assert_eq!(
        lease_state(&edited, &busy_udp, &DeadProcesses, later.now()),
        LeaseState::Overdue
    );
    let silent = ProtoListeners {
        tcp: HashSet::from([20002]), // TCP on 20002 does NOT keep UDP 20002 alive!
        udp: HashSet::new(),
    };
    assert_eq!(
        lease_state(&edited, &silent, &DeadProcesses, later.now()),
        LeaseState::Reclaimable
    );

    let swept = sweep(&store, &silent, &DeadProcesses, &later, false, None).unwrap();
    assert_eq!(swept.removed.len(), 2);

    // Explicit release_lease_proto check.
    let udp2 = lease(
        &store,
        &policy,
        &silent,
        &clock,
        LeaseRequest {
            protocol: Protocol::Udp,
            project: "dns".into(),
            purpose: "test".into(),
            holder: "agent".into(),
            holder_pid: None,
            duration: Some(SignedDuration::hours(1)),
            bind: None,
        },
    )
    .unwrap();
    let released = release_lease_proto(
        &store,
        udp2.port,
        Protocol::Udp,
        Some("agent"),
        Some(udp2.leased_at),
        Some(&udp2.entry_tag()),
    )
    .unwrap();
    assert_eq!(released.protocol, Protocol::Udp);
}

#[test]
fn protocol_scoped_zones_drift_and_mixed_app_components() {
    let home = TestHome::new();
    let store = home.store();

    // UDP-only zone blocks 53/udp but allows 53/tcp.
    add_zone(
        &store,
        Zone {
            label: "dns-udp".into(),
            reason: Some("DNS UDP reserved".into()),
            ports: vec!["53".into()],
            protocol: Some(Protocol::Udp),
            enabled: true,
        },
    )
    .unwrap();

    claim(
        &store,
        &SystemClock,
        claim_req(53, Protocol::Tcp, "dns-tcp"),
    )
    .unwrap();
    let err = claim(
        &store,
        &SystemClock,
        claim_req(53, Protocol::Udp, "dns-udp"),
    )
    .unwrap_err();
    assert!(matches!(
        err,
        UpdateError::Operation(OperationError::Refused(Refused::InZone { port: 53, .. }))
    ));

    // Mixed TCP + UDP app component specs.
    let web = parse_component_spec("web").unwrap();
    let dns = parse_component_spec("dns:service/udp").unwrap();
    let metrics = parse_component_spec("metrics/udp").unwrap();
    assert_eq!(web.protocol, Protocol::Tcp);
    assert_eq!(dns.role, Role::Service);
    assert_eq!(dns.protocol, Protocol::Udp);
    assert_eq!(metrics.protocol, Protocol::Udp);
    assert!(parse_component_spec("bad/sctp").is_err());

    let policy = Policy {
        app_range: 10000..=10010,
        ..Policy::default()
    };
    let reserved = reserve_app_proto(
        &store,
        &policy,
        &|proto| match proto {
            Protocol::Tcp => Ok(HashSet::from([10000])),
            Protocol::Udp => Ok(HashSet::from([10001])),
        },
        &SystemClock,
        AppRequest {
            app: "edge".into(),
            claimed_by: "tester".into(),
            bind: None,
            components: vec![web, dns, metrics],
        },
    )
    .unwrap();
    assert_eq!(reserved.entries[0].port, 10001);
    assert_eq!(reserved.entries[0].protocol, Protocol::Tcp);
    // UDP skips 10001 (listening) so takes contiguous 10002, 10003!
    assert_eq!(reserved.entries[1].port, 10002);
    assert_eq!(reserved.entries[1].protocol, Protocol::Udp);
    assert_eq!(reserved.entries[2].port, 10003);
    assert_eq!(reserved.entries[2].protocol, Protocol::Udp);

    // Drift matches on (port, protocol, bind): TCP 53 is live, UDP 53 is unclaimed.
    let reg = store.load().unwrap();
    let report = drift_with_protocols(
        &reg,
        &[
            (53, Protocol::Tcp, DEFAULT_BIND),
            (53, Protocol::Udp, DEFAULT_BIND),
            (10002, Protocol::Udp, DEFAULT_BIND),
        ],
        SystemClock.now(),
    );
    assert_eq!(
        report.listening_unclaimed_sockets,
        vec![(53, Protocol::Udp, DEFAULT_BIND)]
    );
    // 10001/tcp and 10003/udp are silent; 53/tcp and 10002/udp are live.
    assert_eq!(report.claimed_silent.len(), 2);
}
