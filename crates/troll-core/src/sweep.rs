use std::{
    collections::{BTreeMap, HashSet},
    net::IpAddr,
};

use time::OffsetDateTime;

use crate::{
    Clock, Lease, LeaseState, ListenerCheck, ProcessCheck, Protocol, Registry, Store, StoreError,
    UpdateError,
    history::{HistoryReason, PendingHistory},
    lease_state,
};

/// List the leases in a registry snapshot with their live, computed states.
pub fn list_leases(
    store: &Store,
    listeners: &dyn ListenerCheck,
    processes: &dyn ProcessCheck,
    clock: &dyn Clock,
) -> Result<Vec<(Lease, LeaseState)>, StoreError> {
    let registry = store.load()?;
    let now = clock.now();
    Ok(registry
        .lease
        .into_iter()
        .map(|lease| {
            let state = lease_state(&lease, listeners, processes, now);
            (lease, state)
        })
        .collect())
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SweepReport {
    /// In a dry run, these are the leases that would be removed.
    pub removed: Vec<Lease>,
    pub kept_overdue: Vec<Lease>,
    pub kept_unknown: Vec<Lease>,
    /// Requested identities that were not removed, including ones no longer present.
    pub kept: Vec<(u16, Protocol, IpAddr, OffsetDateTime)>,
}

/// Sweep reclaimable leases in one locked update, or preview it without saving.
pub fn sweep(
    store: &Store,
    listeners: &dyn ListenerCheck,
    processes: &dyn ProcessCheck,
    clock: &dyn Clock,
    dry_run: bool,
    approved: Option<&[(u16, Protocol, IpAddr, OffsetDateTime)]>,
) -> Result<SweepReport, StoreError> {
    if dry_run || approved.is_none() {
        let preview = evaluate(&mut store.load()?, listeners, processes, clock.now(), None);
        if dry_run || preview.removed.is_empty() {
            return Ok(preview);
        }
    }

    let now = clock.now();
    match store.update_and_record_history(now, |registry| {
        // Re-check lease identity and reclaimability with the registry locked.
        let report = evaluate(registry, listeners, processes, now, approved);
        if report.removed.is_empty() {
            // Abort even if the loaded file would serialize differently.
            return Err(report);
        }
        let mut grouped: BTreeMap<String, Vec<Lease>> = BTreeMap::new();
        let mut history = Vec::new();
        for lease in &report.removed {
            if let Some(group) = &lease.group {
                grouped
                    .entry(group.clone())
                    .or_default()
                    .push(lease.clone());
            } else {
                history.push(PendingHistory::lease(lease.clone(), HistoryReason::Swept));
            }
        }
        for (_, leases) in grouped {
            history.push(PendingHistory::lease_group(leases, HistoryReason::Swept));
        }
        Ok((report, history))
    }) {
        Ok(report) | Err(UpdateError::Operation(report)) => Ok(report),
        Err(UpdateError::Store(error)) => Err(error),
    }
}

fn evaluate(
    registry: &mut Registry,
    listeners: &dyn ListenerCheck,
    processes: &dyn ProcessCheck,
    now: OffsetDateTime,
    approved: Option<&[(u16, Protocol, IpAddr, OffsetDateTime)]>,
) -> SweepReport {
    let mut remaining = approved.map(|leases| leases.iter().copied().collect::<HashSet<_>>());
    let mut report = SweepReport::default();
    report.removed = registry
        .lease
        .extract_if(.., |lease| {
            match lease_state(lease, listeners, processes, now) {
                // Legacy registries can hold the same port on distinct binds.
                LeaseState::Reclaimable => remaining.as_mut().is_none_or(|identities| {
                    identities.remove(&(lease.port, lease.protocol, lease.bind, lease.leased_at))
                }),
                LeaseState::Active => false,
                LeaseState::Overdue => {
                    report.kept_overdue.push(lease.clone());
                    false
                }
                LeaseState::Unknown => {
                    report.kept_unknown.push(lease.clone());
                    false
                }
            }
        })
        .collect();
    if let Some(remaining) = remaining {
        report.kept = remaining.into_iter().collect();
        report.kept.sort_unstable();
    }
    report
}
