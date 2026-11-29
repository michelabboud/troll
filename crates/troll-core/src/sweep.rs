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
}

/// Sweep reclaimable leases in one locked update, or preview it without saving.
pub fn sweep(
    store: &Store,
    listeners: &dyn ListenerCheck,
    processes: &dyn ProcessCheck,
    clock: &dyn Clock,
    dry_run: bool,
) -> Result<SweepReport, StoreError> {
    let preview = evaluate(&mut store.load()?, listeners, processes, clock.now());
    if dry_run || preview.removed.is_empty() {
        return Ok(preview);
    }

    match store.update(|registry| {
        // A lease may have been renewed or a listener started since the preview.
        let report = evaluate(registry, listeners, processes, clock.now());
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
) -> SweepReport {
    let mut report = SweepReport::default();
    report.removed = registry
        .lease
        .extract_if(.., |lease| {
            match lease_state(lease, listeners, processes, now) {
                LeaseState::Reclaimable => true,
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
    report
}
