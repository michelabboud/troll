//! 30-day removal history and atomic restore for released apps, claims, and leases.

use std::{
    collections::HashSet,
    process,
    sync::atomic::{AtomicU64, Ordering},
};

use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, SignedDuration};

use crate::{
    Clock, Lease, OperationError, Permanent, Policy, Refused, Registry, Store, StoreError,
    UpdateError, model::utc_timestamp, ops::check_port_unheld,
};

pub const HISTORY_SCHEMA_VERSION: u32 = 1;
pub const HISTORY_RETENTION_DAYS: i64 = 30;
pub const HISTORY_RETENTION: SignedDuration = SignedDuration::days(HISTORY_RETENTION_DAYS);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryKind {
    Claim,
    Component,
    App,
    Lease,
    LeaseGroup,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryReason {
    Released,
    ComponentRemoved,
    AppReleased,
    GroupReleased,
    Swept,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryEntry {
    pub id: String,
    pub kind: HistoryKind,
    pub reason: HistoryReason,
    pub project: String,
    #[serde(with = "utc_timestamp")]
    pub removed_at: OffsetDateTime,
    #[serde(with = "utc_timestamp")]
    pub expires_at: OffsetDateTime,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub permanent: Vec<Permanent>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lease: Vec<Lease>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HistoryFile {
    pub(crate) schema: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) entry: Vec<HistoryEntry>,
}

impl Default for HistoryFile {
    fn default() -> Self {
        Self {
            schema: HISTORY_SCHEMA_VERSION,
            entry: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Restored {
    Permanent(Vec<Permanent>),
    Lease(Vec<Lease>),
}

#[derive(Clone, Debug)]
pub(crate) struct PendingHistory {
    pub(crate) kind: HistoryKind,
    pub(crate) reason: HistoryReason,
    pub(crate) project: String,
    pub(crate) permanent: Vec<Permanent>,
    pub(crate) lease: Vec<Lease>,
}

impl PendingHistory {
    pub(crate) fn claim(entry: Permanent, reason: HistoryReason) -> Self {
        let kind = if entry.component.is_some() {
            HistoryKind::Component
        } else {
            HistoryKind::Claim
        };
        Self {
            kind,
            reason,
            project: entry.project.clone(),
            permanent: vec![entry],
            lease: Vec::new(),
        }
    }

    pub(crate) fn app(project: String, entries: Vec<Permanent>) -> Self {
        Self {
            kind: HistoryKind::App,
            reason: HistoryReason::AppReleased,
            project,
            permanent: entries,
            lease: Vec::new(),
        }
    }

    pub(crate) fn lease(entry: Lease, reason: HistoryReason) -> Self {
        Self {
            kind: HistoryKind::Lease,
            reason,
            project: entry.project.clone(),
            permanent: Vec::new(),
            lease: vec![entry],
        }
    }

    pub(crate) fn lease_group(entries: Vec<Lease>, reason: HistoryReason) -> Self {
        let project = entries
            .first()
            .map(|lease| lease.project.clone())
            .unwrap_or_default();
        Self {
            kind: HistoryKind::LeaseGroup,
            reason,
            project,
            permanent: Vec::new(),
            lease: entries,
        }
    }

    pub(crate) fn into_entry(
        self,
        existing: &[HistoryEntry],
        now: OffsetDateTime,
    ) -> Option<HistoryEntry> {
        let removed_at = utc_timestamp::in_utc(now)?;
        let expires_at = removed_at
            .checked_add(HISTORY_RETENTION)
            .and_then(utc_timestamp::in_utc)?;
        Some(HistoryEntry {
            id: next_history_id(existing, removed_at),
            kind: self.kind,
            reason: self.reason,
            project: self.project,
            removed_at,
            expires_at,
            permanent: self.permanent,
            lease: self.lease,
        })
    }
}

fn next_history_id(existing: &[HistoryEntry], now: OffsetDateTime) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
    const MASK: u64 = 0xffff_ffff_ffff;
    loop {
        let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
        let bytes = now
            .unix_timestamp_nanos()
            .to_le_bytes()
            .into_iter()
            .chain(process::id().to_le_bytes())
            .chain(sequence.to_le_bytes());
        let hash = bytes.fold(FNV_OFFSET, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
        });
        let id = format!("h-{:012x}", hash & MASK);
        if !existing.iter().any(|entry| entry.id == id) {
            return id;
        }
    }
}

pub(crate) fn prune_expired(history: &mut HistoryFile, now: OffsetDateTime) {
    history.entry.retain(|entry| entry.expires_at > now);
}

/// List non-expired removal history entries (within the 30-day window), newest first.
pub fn list_history(store: &Store, clock: &dyn Clock) -> Result<Vec<HistoryEntry>, StoreError> {
    let now = clock.now();
    let mut history = store.load_history()?;
    prune_expired(&mut history, now);
    history.entry.sort_by(|left, right| {
        right
            .removed_at
            .cmp(&left.removed_at)
            .then_with(|| left.id.cmp(&right.id))
    });
    Ok(history.entry)
}

/// Find one non-expired removal history entry by ID.
pub fn show_history(
    store: &Store,
    clock: &dyn Clock,
    id: &str,
) -> Result<Option<HistoryEntry>, StoreError> {
    let now = clock.now();
    let history = store.load_history()?;
    Ok(history
        .entry
        .into_iter()
        .find(|entry| entry.id == id && entry.expires_at > now))
}

/// Restore a removed claim, component, app, lease, or lease group back into the registry
/// under one lock. Refuses conflicts and enabled red zones. For leases, also
/// require a complete listener snapshot and respect operating-system exclusions
/// for each affected protocol.
pub fn restore_history(
    scan: &dyn Fn(crate::Protocol) -> Result<HashSet<u16>, crate::ProbeError>,
    store: &Store,
    policy: &Policy,
    clock: &dyn Clock,
    id: &str,
) -> Result<(HistoryEntry, Restored), UpdateError<OperationError>> {
    policy
        .validate(None)
        .map_err(|error| UpdateError::Operation(OperationError::InvalidPolicy(error)))?;
    let now = utc_timestamp::in_utc(clock.now())
        .ok_or(UpdateError::Operation(OperationError::TimestampOutOfRange))?;
    store.update_with_history(now, |registry, history| {
        prune_expired(history, now);
        let Some(index) = history.entry.iter().position(|entry| entry.id == id) else {
            return Err(Refused::HistoryNotFound { id: id.to_owned() }.into());
        };
        let record = history.entry[index].clone();
        let mut snapshots = std::collections::HashMap::new();
        for lease in &record.lease {
            let busy = match snapshots.entry(lease.protocol) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => entry.insert(
                    scan(lease.protocol)
                        .map_err(|error| OperationError::Probe(error.to_string()))?,
                ),
            };
            if busy.contains(&lease.port) {
                return Err(Refused::PortTaken {
                    port: lease.port,
                    by: "a live listener".into(),
                }
                .into());
            }
        }
        let restored = apply_restore(registry, policy, now, &record)?;
        history.entry.remove(index);
        Ok((record, restored))
    })
}

fn apply_restore(
    registry: &mut Registry,
    policy: &Policy,
    now: OffsetDateTime,
    record: &HistoryEntry,
) -> Result<Restored, OperationError> {
    if !record.permanent.is_empty() {
        let mut seen_ports = HashSet::new();
        let mut seen_components = HashSet::new();
        for existing in &registry.permanent {
            if let Some(component) = &existing.component {
                seen_components.insert((existing.project.as_str(), component.as_str()));
            }
        }
        for entry in &record.permanent {
            if let Some(label) = registry.zone_for_proto(entry.port, entry.protocol) {
                return Err(Refused::InZone {
                    port: entry.port,
                    label: label.to_owned(),
                }
                .into());
            }
            check_port_unheld(registry, entry.port, entry.protocol)?;
            if !seen_ports.insert((entry.port, entry.protocol)) {
                return Err(Refused::PortTaken {
                    port: entry.port,
                    by: entry.project.clone(),
                }
                .into());
            }
            if let Some(component) = entry.component.as_deref()
                && seen_components.contains(&(entry.project.as_str(), component))
            {
                return Err(OperationError::InvalidRequest(format!(
                    "app {:?} already has component {:?}",
                    entry.project, component
                )));
            }
        }
        registry.permanent.extend(record.permanent.iter().cloned());
        return Ok(Restored::Permanent(record.permanent.clone()));
    }

    if !record.lease.is_empty() {
        let mut restored = Vec::with_capacity(record.lease.len());
        let mut seen_ports = HashSet::new();
        for entry in &record.lease {
            if let Some(range) = policy.excluded_range_for_proto(entry.port, entry.protocol) {
                return Err(Refused::OsExcluded {
                    port: entry.port,
                    range: range.clone(),
                }
                .into());
            }
            if let Some(label) = registry.zone_for_proto(entry.port, entry.protocol) {
                return Err(Refused::InZone {
                    port: entry.port,
                    label: label.to_owned(),
                }
                .into());
            }
            check_port_unheld(registry, entry.port, entry.protocol)?;
            if !seen_ports.insert((entry.port, entry.protocol)) {
                return Err(Refused::PortTaken {
                    port: entry.port,
                    by: entry.project.clone(),
                }
                .into());
            }
            let original = entry.expires_at - entry.leased_at;
            let duration = if original.is_positive() {
                original.min(policy.lease_max)
            } else {
                policy.lease_default
            };
            let expires_at = now
                .checked_add(duration)
                .and_then(utc_timestamp::in_utc)
                .ok_or(OperationError::TimestampOutOfRange)?;
            restored.push(Lease {
                leased_at: now,
                expires_at,
                holder_pid: None,
                ..entry.clone()
            });
        }
        registry.lease.extend(restored.iter().cloned());
        return Ok(Restored::Lease(restored));
    }

    Err(OperationError::InvalidRequest(format!(
        "history entry {id:?} has no restorable allocations",
        id = record.id
    )))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicI64, Ordering};

    use time::{Date, Month};

    use crate::{
        AppRequest, ClaimRequest, ComponentSpec, LeaseGroupRequest, LeaseRequest, ListenerCheck,
        ProbeError, ProcessCheck, Protocol, Role, Web, Zone, add_zone, claim, lease, lease_group,
        release, release_app, release_group, remove_component, reserve_app, sweep,
    };

    use super::*;

    struct TestDir(PathBuf);
    impl TestDir {
        fn new() -> Self {
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let dir = std::env::temp_dir().join(format!(
                "troll-history-test-{}-{}",
                process::id(),
                SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    struct StepClock(AtomicI64);
    impl StepClock {
        fn new(unix: i64) -> Self {
            Self(AtomicI64::new(unix))
        }
        fn advance_days(&self, days: i64) {
            self.0.fetch_add(days * 86_400, Ordering::SeqCst);
        }
    }
    impl Clock for StepClock {
        fn now(&self) -> OffsetDateTime {
            OffsetDateTime::from_unix_timestamp(self.0.load(Ordering::SeqCst)).unwrap()
        }
    }

    struct Quiet;
    impl ListenerCheck for Quiet {
        fn is_listening(&self, _port: u16) -> Result<bool, ProbeError> {
            Ok(false)
        }
    }
    impl ProcessCheck for Quiet {
        fn is_alive(&self, _pid: u32) -> Result<bool, ProbeError> {
            Ok(false)
        }
    }

    fn test_store(path: &std::path::Path) -> Store {
        let store = Store::new(path);
        #[cfg(windows)]
        let store = store.without_dir_sync();
        store
    }

    #[test]
    fn release_records_history_and_restore_recovers_claim_and_app() {
        let dir = TestDir::new();
        let store = test_store(&dir.0);
        let policy = Policy::default();
        let clock = StepClock::new(1_796_000_000);

        // Claim and release a single permanent port with web link.
        claim(
            &store,
            &clock,
            ClaimRequest {
                port: 8123,
                protocol: Protocol::Tcp,
                bind: None,
                project: "notes".into(),
                service: "Notes UI".into(),
                claimed_by: "tester".into(),
                role: Role::App,
                container: None,
                used_by: None,
                web: Some(Web::default()),
                component: None,
            },
        )
        .unwrap();
        release(&store, 8123, None, false).unwrap();

        let entries = list_history(&store, &crate::SystemClock).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].kind, HistoryKind::Claim);
        assert_eq!(entries[0].project, "notes");
        let id = entries[0].id.clone();

        let (_, restored) = restore_history(
            &|_| Ok(HashSet::new()),
            &store,
            &policy,
            &crate::SystemClock,
            &id,
        )
        .unwrap();
        assert!(
            matches!(restored, Restored::Permanent(ref rows) if rows.len() == 1 && rows[0].port == 8123)
        );
        assert!(
            list_history(&store, &crate::SystemClock)
                .unwrap()
                .is_empty()
        );
        assert_eq!(store.load().unwrap().permanent.len(), 1);

        // Reserve an app, remove one component, then release the rest, then restore both.
        reserve_app(
            &store,
            &policy,
            &|| Ok(HashSet::new()),
            &clock,
            AppRequest {
                app: "portal".into(),
                claimed_by: "tester".into(),
                bind: None,
                components: vec![
                    ComponentSpec {
                        name: "web".into(),
                        role: Role::App,
                        protocol: Protocol::Tcp,
                        pinned_port: Some(11001),
                    },
                    ComponentSpec {
                        name: "api".into(),
                        role: Role::App,
                        protocol: Protocol::Tcp,
                        pinned_port: Some(11002),
                    },
                ],
            },
        )
        .unwrap();
        remove_component(&store, "portal", "api", false, None).unwrap();
        release_app(&store, "portal", "portal", None).unwrap();

        let entries = list_history(&store, &crate::SystemClock).unwrap();
        assert_eq!(entries.len(), 2);
        for item in entries {
            restore_history(
                &|_| Ok(HashSet::new()),
                &store,
                &policy,
                &crate::SystemClock,
                &item.id,
            )
            .unwrap();
        }
        assert_eq!(store.load().unwrap().app("portal").unwrap().len(), 2);
    }

    #[test]
    fn restore_refuses_when_port_is_taken_or_in_red_zone_and_expires_after_30_days() {
        let dir = TestDir::new();
        let store = test_store(&dir.0);
        let policy = Policy::default();
        let clock = StepClock::new(1_796_000_000);

        let leased = lease(
            &store,
            &policy,
            &Quiet,
            &clock,
            LeaseRequest {
                protocol: Protocol::Tcp,
                project: "temp".into(),
                purpose: "preview".into(),
                holder: "tester".into(),
                holder_pid: None,
                duration: Some(SignedDuration::hours(1)),
                bind: None,
            },
        )
        .unwrap();
        // Expire and sweep at clock + 2h.
        clock.advance_days(1);
        let swept = sweep(&store, &Quiet, &Quiet, &clock, false, None).unwrap();
        assert_eq!(swept.removed.len(), 1);

        let entries = list_history(&store, &clock).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].reason, HistoryReason::Swept);
        let id = entries[0].id.clone();

        // Block with a red zone: restore must refuse and keep the history entry.
        add_zone(
            &store,
            Zone {
                label: "blocked".into(),
                reason: None,
                ports: vec![leased.port.to_string()],
                protocol: None,
                enabled: true,
            },
        )
        .unwrap();
        let err =
            restore_history(&|_| Ok(HashSet::new()), &store, &policy, &clock, &id).unwrap_err();
        assert!(matches!(
            err,
            UpdateError::Operation(OperationError::Refused(Refused::InZone { .. }))
        ));
        assert_eq!(list_history(&store, &clock).unwrap().len(), 1);

        // After 30 days the entry expires and is no longer listed or restorable.
        clock.advance_days(30);
        assert!(list_history(&store, &clock).unwrap().is_empty());
        let err =
            restore_history(&|_| Ok(HashSet::new()), &store, &policy, &clock, &id).unwrap_err();
        assert!(matches!(
            err,
            UpdateError::Operation(OperationError::Refused(Refused::HistoryNotFound { .. }))
        ));
    }

    #[test]
    fn lease_group_release_records_and_restores_all_members() {
        let dir = TestDir::new();
        let store = test_store(&dir.0);
        let policy = Policy::default();
        let clock = StepClock::new(1_796_000_000);

        let group = lease_group(
            &store,
            &policy,
            &|| Ok(HashSet::new()),
            &clock,
            LeaseGroupRequest {
                lease: LeaseRequest {
                    protocol: Protocol::Tcp,
                    project: "stack-app".into(),
                    purpose: "e2e".into(),
                    holder: "tester".into(),
                    holder_pid: None,
                    duration: Some(SignedDuration::hours(4)),
                    bind: None,
                },
                components: vec!["web".into(), "api".into()],
            },
        )
        .unwrap();
        let before = store.load().unwrap();
        std::fs::write(dir.0.join("history.toml"), "invalid [").unwrap();
        assert!(release_group(&store, &group.group, "tester", None).is_err());
        assert_eq!(store.load().unwrap(), before);
        std::fs::remove_file(dir.0.join("history.toml")).unwrap();
        release_group(&store, &group.group, "tester", None).unwrap();

        let entries = list_history(&store, &crate::SystemClock).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].kind, HistoryKind::LeaseGroup);
        assert_eq!(entries[0].lease.len(), 2);
        let occupied = entries[0].lease[1].port;
        for snapshot in [
            Ok(HashSet::from([occupied])),
            Err(ProbeError::new("incomplete")),
        ] {
            assert!(
                restore_history(
                    &|proto| {
                        assert_eq!(proto, Protocol::Tcp);
                        snapshot.clone()
                    },
                    &store,
                    &policy,
                    &crate::SystemClock,
                    &entries[0].id
                )
                .is_err()
            );
            assert!(store.load().unwrap().lease.is_empty());
            assert_eq!(list_history(&store, &crate::SystemClock).unwrap(), entries);
        }

        let (_, restored) = restore_history(
            &|_| Ok(HashSet::new()),
            &store,
            &policy,
            &crate::SystemClock,
            &entries[0].id,
        )
        .unwrap();
        assert!(matches!(restored, Restored::Lease(ref rows) if rows.len() == 2));
        let reg = store.load().unwrap();
        assert_eq!(reg.lease.len(), 2);
        // Ensure a calendar date is preserved for claims too.
        let _ = Date::from_calendar_date(2026, Month::December, 6).unwrap();
    }

    #[test]
    fn lease_restore_respects_protocol_exclusions_and_preserves_group_history() {
        for protocol in [Protocol::Tcp, Protocol::Udp] {
            let dir = TestDir::new();
            let store = test_store(&dir.0);
            let mut policy = Policy::default();
            let group = lease_group(
                &store,
                &policy,
                &|| Ok(HashSet::new()),
                &crate::SystemClock,
                LeaseGroupRequest {
                    lease: LeaseRequest {
                        protocol,
                        project: "restore-app".into(),
                        purpose: "preview".into(),
                        holder: "tester".into(),
                        holder_pid: None,
                        duration: None,
                        bind: None,
                    },
                    components: vec!["web".into(), "api".into()],
                },
            )
            .unwrap();
            release_group(&store, &group.group, "tester", None).unwrap();
            let history = list_history(&store, &crate::SystemClock).unwrap();
            let blocked = history[0].lease[1].port;
            let excluded = blocked..=blocked;
            match protocol {
                Protocol::Tcp => policy.excluded_ranges = vec![excluded.clone()],
                Protocol::Udp => policy.excluded_udp_ranges = vec![excluded.clone()],
            }
            let registry_bytes = std::fs::read(dir.0.join("registry.toml")).unwrap();
            let history_bytes = std::fs::read(dir.0.join("history.toml")).unwrap();
            let error = restore_history(
                &|_| Ok(HashSet::new()),
                &store,
                &policy,
                &crate::SystemClock,
                &history[0].id,
            )
            .unwrap_err();
            assert!(matches!(
                error,
                UpdateError::Operation(OperationError::Refused(Refused::OsExcluded { port, range }))
                    if port == blocked && range == excluded
            ));
            assert_eq!(
                std::fs::read(dir.0.join("registry.toml")).unwrap(),
                registry_bytes
            );
            assert_eq!(
                std::fs::read(dir.0.join("history.toml")).unwrap(),
                history_bytes
            );
            assert_eq!(list_history(&store, &crate::SystemClock).unwrap(), history);

            // An exclusion for the other protocol does not block this restore.
            std::mem::swap(&mut policy.excluded_ranges, &mut policy.excluded_udp_ranges);
            let (_, restored) = restore_history(
                &|scanned| {
                    assert_eq!(scanned, protocol);
                    Ok(HashSet::new())
                },
                &store,
                &policy,
                &crate::SystemClock,
                &history[0].id,
            )
            .unwrap();
            assert!(matches!(restored, Restored::Lease(ref rows) if rows.len() == 2));
            assert!(
                list_history(&store, &crate::SystemClock)
                    .unwrap()
                    .is_empty()
            );
        }
    }
}
