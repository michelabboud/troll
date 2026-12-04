use std::collections::HashSet;

use time::OffsetDateTime;

use crate::{
    Clock, Lease, LeaseState, ListenerCheck, ProcessCheck, Registry, Store, StoreError,
    UpdateError, lease_state,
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
    pub kept: Vec<(u16, OffsetDateTime)>,
}

/// Sweep reclaimable leases in one locked update, or preview it without saving.
pub fn sweep(
    store: &Store,
    listeners: &dyn ListenerCheck,
    processes: &dyn ProcessCheck,
    clock: &dyn Clock,
    dry_run: bool,
    approved: Option<&[(u16, OffsetDateTime)]>,
) -> Result<SweepReport, StoreError> {
    if dry_run || approved.is_none() {
        let preview = evaluate(&mut store.load()?, listeners, processes, clock.now(), None);
        if dry_run || preview.removed.is_empty() {
            return Ok(preview);
        }
    }

    match store.update(|registry| {
        // Re-check lease identity and reclaimability with the registry locked.
        let report = evaluate(registry, listeners, processes, clock.now(), approved);
        if report.removed.is_empty() {
            // Abort even if the loaded file would serialize differently.
            return Err(report);
        }
        Ok(report)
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
    approved: Option<&[(u16, OffsetDateTime)]>,
) -> SweepReport {
    let mut remaining = approved.map(|pairs| pairs.iter().copied().collect::<HashSet<_>>());
    // Legacy registries can hold a port on distinct binds. An approved
    // identity must match a single allocation to authorize removal.
    let mut ambiguous = HashSet::new();
    if let Some(approved) = &remaining {
        let mut seen = HashSet::new();
        for lease in &registry.lease {
            let identity = (lease.port, lease.leased_at);
            if approved.contains(&identity) && !seen.insert(identity) {
                ambiguous.insert(identity);
            }
        }
    }
    let mut report = SweepReport::default();
    report.removed = registry
        .lease
        .extract_if(.., |lease| {
            let identity = (lease.port, lease.leased_at);
            if remaining
                .as_ref()
                .is_some_and(|pairs| !pairs.contains(&identity) || ambiguous.contains(&identity))
            {
                return false;
            }
            match lease_state(lease, listeners, processes, now) {
                LeaseState::Reclaimable => {
                    if let Some(pairs) = &mut remaining {
                        pairs.remove(&identity);
                    }
                    true
                }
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
