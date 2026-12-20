use std::net::IpAddr;

use serde::Serialize;
use time::{OffsetDateTime, SignedDuration};

use crate::{Lease, Permanent, Protocol, Registry, ZoneConflict, binds_overlap};

/// The fixed horizon for leases needing attention.
pub const DRIFT_EXPIRY_WINDOW: SignedDuration = SignedDuration::hours(2);

#[derive(Clone, Debug, Serialize)]
pub struct DriftCounts {
    pub listening_unclaimed: usize,
    pub claimed_silent: usize,
    pub leases_expiring: usize,
    pub zone_conflicts: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "tier", rename_all = "lowercase")]
pub enum SilentEntry {
    Permanent(Permanent),
    Lease(Lease),
}

#[derive(Clone, Debug)]
pub struct DriftReport {
    pub listening_unclaimed: Vec<(u16, IpAddr)>,
    pub listening_unclaimed_sockets: Vec<(u16, Protocol, IpAddr)>,
    pub claimed_silent: Vec<SilentEntry>,
    pub leases_expiring: Vec<Lease>,
    pub zone_conflicts: Vec<ZoneConflict>,
}

impl DriftReport {
    pub fn counts(&self) -> DriftCounts {
        DriftCounts {
            listening_unclaimed: self.listening_unclaimed_sockets.len(),
            claimed_silent: self.claimed_silent.len(),
            leases_expiring: self.leases_expiring.len(),
            zone_conflicts: self.zone_conflicts.len(),
        }
    }
}

/// Compare observed TCP socket addresses with the complete registry.
pub fn drift(registry: &Registry, listeners: &[(u16, IpAddr)], now: OffsetDateTime) -> DriftReport {
    let sockets: Vec<_> = listeners
        .iter()
        .map(|&(port, bind)| (port, Protocol::Tcp, bind))
        .collect();
    drift_with_protocols(registry, &sockets, now)
}

/// Compare observed TCP/UDP socket addresses with the complete registry.
pub fn drift_with_protocols(
    registry: &Registry,
    listeners: &[(u16, Protocol, IpAddr)],
    now: OffsetDateTime,
) -> DriftReport {
    let covers = |port, protocol, bind, socket: &(u16, Protocol, IpAddr)| {
        port == socket.0 && protocol == socket.1 && binds_overlap(bind, socket.2)
    };
    let listening_unclaimed_sockets: Vec<_> = listeners
        .iter()
        .copied()
        .filter(|socket| {
            !registry
                .permanent
                .iter()
                .any(|e| covers(e.port, e.protocol, e.bind, socket))
                && !registry
                    .lease
                    .iter()
                    .any(|e| covers(e.port, e.protocol, e.bind, socket))
        })
        .collect();
    let listening_unclaimed = listening_unclaimed_sockets
        .iter()
        .map(|&(port, _, bind)| (port, bind))
        .collect();
    let mut claimed_silent: Vec<_> = registry
        .permanent
        .iter()
        .filter(|e| {
            !listeners
                .iter()
                .any(|s| covers(e.port, e.protocol, e.bind, s))
        })
        .cloned()
        .map(SilentEntry::Permanent)
        .collect();
    claimed_silent.extend(
        registry
            .lease
            .iter()
            .filter(|e| {
                !listeners
                    .iter()
                    .any(|s| covers(e.port, e.protocol, e.bind, s))
            })
            .cloned()
            .map(SilentEntry::Lease),
    );
    let leases_expiring = registry
        .lease
        .iter()
        .filter(|e| e.expires_at > now && e.expires_at - now <= DRIFT_EXPIRY_WINDOW)
        .cloned()
        .collect();
    DriftReport {
        listening_unclaimed,
        listening_unclaimed_sockets,
        claimed_silent,
        leases_expiring,
        zone_conflicts: registry.zone_conflicts(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Role, SCHEMA_VERSION};
    use time::{Date, Month};

    fn permanent(port: u16) -> Permanent {
        Permanent {
            port,
            protocol: Protocol::Tcp,
            bind: "127.0.0.1".parse().unwrap(),
            project: "test".into(),
            service: "web".into(),
            claimed: Date::from_calendar_date(2026, Month::January, 1).unwrap(),
            claimed_by: "test".into(),
            role: Role::App,
            container: None,
            used_by: None,
            web: None,
            component: None,
        }
    }
    fn lease(port: u16, now: OffsetDateTime, minutes: i64) -> Lease {
        Lease {
            port,
            protocol: Protocol::Tcp,
            bind: "127.0.0.1".parse().unwrap(),
            project: "test".into(),
            purpose: "test".into(),
            holder: "test".into(),
            holder_pid: None,
            leased_at: now - SignedDuration::hours(1),
            expires_at: now + SignedDuration::minutes(minutes),
            component: None,
            group: None,
        }
    }
    #[test]
    fn detects_each_kind_wildcards_and_expiry_boundaries() {
        let now = OffsetDateTime::now_utc();
        let registry = Registry {
            schema: SCHEMA_VERSION,
            permanent: vec![permanent(8000), permanent(8001)],
            lease: vec![
                lease(8002, now, 119),
                lease(8003, now, 121),
                lease(8004, now, -1),
                lease(8005, now, 120),
                lease(8006, now, 0),
            ],
            zone: Vec::new(),
            saved: Vec::new(),
        };
        let listeners = [
            (8000, "::".parse().unwrap()),
            (9999, "127.0.0.1".parse().unwrap()),
        ];
        let report = drift(&registry, &listeners, now);
        assert_eq!(report.listening_unclaimed, vec![listeners[1]]);
        assert_eq!(report.claimed_silent.len(), 6);
        assert_eq!(
            report
                .leases_expiring
                .iter()
                .map(|l| l.port)
                .collect::<Vec<_>>(),
            vec![8002, 8005]
        );
        let counts = report.counts();
        assert_eq!(
            (
                counts.listening_unclaimed,
                counts.claimed_silent,
                counts.leases_expiring
            ),
            (1, 6, 2)
        );
    }
    #[test]
    fn empty_inputs_produce_empty_report() {
        let report = drift(&Registry::default(), &[], OffsetDateTime::now_utc());
        let counts = report.counts();
        assert_eq!(
            (
                counts.listening_unclaimed,
                counts.claimed_silent,
                counts.leases_expiring
            ),
            (0, 0, 0)
        );
    }
}
