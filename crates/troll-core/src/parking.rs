//! Saved components release reservations without touching processes. All mutations
//! use the registry transaction; a saved component is never a port reservation.
use std::collections::{BTreeMap, HashSet};
use std::ops::RangeInclusive;

use crate::{
    Clock, Lease, OperationError, Permanent, Policy, ProbeError, Protocol, Refused, Registry,
    SAVED_SCHEMA_VERSION, Store, UpdateError, ValidationError,
    history::{HistoryReason, PendingHistory},
    model::utc_timestamp::in_utc,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    content = "entry",
    rename_all = "lowercase",
    deny_unknown_fields
)]
pub enum SavedReservation {
    Claim(Permanent),
    Lease(Lease),
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SavedComponent {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pool: Option<String>,
    pub reservation: SavedReservation,
}
impl SavedComponent {
    pub fn port(&self) -> u16 {
        match &self.reservation {
            SavedReservation::Claim(e) => e.port,
            SavedReservation::Lease(e) => e.port,
        }
    }
    pub fn protocol(&self) -> Protocol {
        match &self.reservation {
            SavedReservation::Claim(e) => e.protocol,
            SavedReservation::Lease(e) => e.protocol,
        }
    }
    pub fn project(&self) -> &str {
        match &self.reservation {
            SavedReservation::Claim(e) => &e.project,
            SavedReservation::Lease(e) => &e.project,
        }
    }
    pub fn component(&self) -> Option<&str> {
        match &self.reservation {
            SavedReservation::Claim(e) => e.component.as_deref(),
            SavedReservation::Lease(e) => e.component.as_deref(),
        }
    }
    pub fn kind(&self) -> &'static str {
        match self.reservation {
            SavedReservation::Claim(_) => "claim",
            SavedReservation::Lease(_) => "lease",
        }
    }
    pub fn entry_tag(&self) -> String {
        let entry = match &self.reservation {
            SavedReservation::Claim(e) => e.entry_tag(),
            SavedReservation::Lease(e) => e.entry_tag(),
        };
        Registry::app_tag(
            [
                self.id.clone(),
                entry,
                self.pool.clone().unwrap_or_default(),
            ]
            .into_iter(),
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ParkingScope {
    Claims,
    #[default]
    All,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ParkingAction {
    Park,
    #[default]
    Reactivate,
    Release,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ParkingTarget {
    pub app: String,
    #[serde(default)]
    pub scope: ParkingScope,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub protocol: Protocol,
    #[serde(default)]
    pub id: Option<String>,
}
impl ParkingTarget {
    fn matches(
        &self,
        project: &str,
        port: u16,
        protocol: Protocol,
        claim: bool,
        id: Option<&str>,
    ) -> bool {
        self.app == project
            && (self.scope == ParkingScope::All || claim)
            && self
                .port
                .is_none_or(|p| p == port && self.protocol == protocol)
            && self.id.as_deref().is_none_or(|wanted| Some(wanted) == id)
    }
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ParkingEntry {
    pub id: String,
    pub kind: String,
    pub component: Option<String>,
    pub protocol: Protocol,
    pub old_port: u16,
    pub port: Option<u16>,
    pub reason: String,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ParkingPreview {
    pub app: String,
    pub expected_tag: String,
    pub changed: bool,
    pub complete: bool,
    pub entries: Vec<ParkingEntry>,
}

fn selected(
    registry: &Registry,
    target: &ParkingTarget,
    action: ParkingAction,
) -> Vec<SavedComponent> {
    let mut entries = Vec::new();
    if action != ParkingAction::Reactivate {
        entries.extend(
            registry
                .permanent
                .iter()
                .filter(|e| target.matches(&e.project, e.port, e.protocol, true, None))
                .map(|e| SavedComponent {
                    id: format!("claim-{}", e.entry_tag()),
                    pool: None,
                    reservation: SavedReservation::Claim(e.clone()),
                }),
        );
        entries.extend(
            registry
                .lease
                .iter()
                .filter(|e| target.matches(&e.project, e.port, e.protocol, false, None))
                .map(|e| SavedComponent {
                    id: format!("lease-{}", e.entry_tag()),
                    pool: None,
                    reservation: SavedReservation::Lease(e.clone()),
                }),
        );
    }
    if action != ParkingAction::Park {
        entries.extend(
            registry
                .saved
                .iter()
                .filter(|e| {
                    target.matches(
                        e.project(),
                        e.port(),
                        e.protocol(),
                        matches!(e.reservation, SavedReservation::Claim(_)),
                        Some(&e.id),
                    )
                })
                .cloned(),
        );
    }
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    entries
}
fn target_entries(
    registry: &Registry,
    target: &ParkingTarget,
    action: ParkingAction,
) -> Result<Vec<SavedComponent>, OperationError> {
    if target.app.is_empty()
        || target.port == Some(0)
        || target.id.as_ref().is_some_and(String::is_empty)
    {
        return Err(OperationError::InvalidRequest(
            "an app and a nonzero port or nonempty saved ID are required".into(),
        ));
    }
    let entries = selected(registry, target, action);
    if entries.is_empty() {
        return Err(Refused::AppNotFound {
            app: target.app.clone(),
        }
        .into());
    }
    Ok(entries)
}
fn selection_tag(entries: &[SavedComponent]) -> String {
    Registry::app_tag(entries.iter().map(SavedComponent::entry_tag))
}
fn check_expected(
    entries: &[SavedComponent],
    target: &ParkingTarget,
    expected: &str,
) -> Result<(), OperationError> {
    if expected != selection_tag(entries) {
        return Err(Refused::StaleApp {
            app: target.app.clone(),
        }
        .into());
    }
    Ok(())
}
fn check_dependents(entries: &[SavedComponent], app: &str) -> Result<(), OperationError> {
    for entry in entries {
        if let SavedReservation::Claim(claim) = &entry.reservation {
            let used_by: Vec<_> = claim
                .used_by
                .iter()
                .flatten()
                .filter(|name| name.as_str() != app)
                .cloned()
                .collect();
            if !used_by.is_empty() {
                return Err(Refused::AppHasDependents {
                    app: app.into(),
                    port: claim.port,
                    used_by,
                }
                .into());
            }
        }
    }
    Ok(())
}
fn pool_range<'a>(
    entry: &SavedComponent,
    policy: &'a Policy,
    pools: &'a BTreeMap<String, RangeInclusive<u16>>,
) -> Result<&'a RangeInclusive<u16>, OperationError> {
    match &entry.reservation {
        SavedReservation::Claim(_) => Ok(&policy.app_range),
        SavedReservation::Lease(_) => match &entry.pool {
            None => Ok(&policy.lease_range),
            Some(pool) => pools
                .get(pool)
                .ok_or_else(|| Refused::PoolNotFound { pool: pool.clone() }.into()),
        },
    }
}

/// Preview never writes the registry. Listener scans fail closed and are captured
/// once per protocol. Original ports are considered before any replacement.
pub fn parking_preview(
    store: &Store,
    policy: &Policy,
    pools: &BTreeMap<String, RangeInclusive<u16>>,
    scan: &dyn Fn(Protocol) -> Result<HashSet<u16>, ProbeError>,
    target: &ParkingTarget,
    action: ParkingAction,
) -> Result<ParkingPreview, UpdateError<OperationError>> {
    let registry = store.load().map_err(UpdateError::Store)?;
    preview_registry(&registry, policy, pools, scan, target, action).map_err(UpdateError::Operation)
}
fn preview_registry(
    registry: &Registry,
    policy: &Policy,
    pools: &BTreeMap<String, RangeInclusive<u16>>,
    scan: &dyn Fn(Protocol) -> Result<HashSet<u16>, ProbeError>,
    target: &ParkingTarget,
    action: ParkingAction,
) -> Result<ParkingPreview, OperationError> {
    let entries = target_entries(registry, target, action)?;
    let expected_tag = selection_tag(&entries);
    let mut plan: Vec<_> = entries
        .iter()
        .map(|e| ParkingEntry {
            id: e.id.clone(),
            kind: e.kind().into(),
            component: e.component().map(str::to_owned),
            protocol: e.protocol(),
            old_port: e.port(),
            port: Some(e.port()),
            reason: if action == ParkingAction::Park {
                "Reservation will be released".into()
            } else {
                "Component will be released".into()
            },
        })
        .collect();
    if action == ParkingAction::Reactivate {
        let mut listening = BTreeMap::new();
        for e in &entries {
            if let std::collections::btree_map::Entry::Vacant(slot) = listening.entry(e.protocol())
            {
                slot.insert(
                    scan(e.protocol()).map_err(|error| OperationError::Probe(error.to_string()))?,
                );
            }
        }
        let mut taken: HashSet<_> = registry
            .allocations()
            .map(|(port, proto, _)| (port, proto))
            .collect();
        let reason = |port, proto, taken: &HashSet<(u16, Protocol)>| -> Option<&'static str> {
            if registry.zone_for_proto(port, proto).is_some() {
                Some("Excluded by zone")
            } else if policy.excluded_range_for_proto(port, proto).is_some() {
                Some("Reserved by operating system")
            } else if listening[&proto].contains(&port) {
                Some("Still listening")
            } else if taken.contains(&(port, proto)) {
                Some("Already reserved")
            } else {
                None
            }
        };
        for (entry, row) in entries.iter().zip(&mut plan) {
            let range = pool_range(entry, policy, pools)?;
            if range.is_empty() || range.contains(&0) {
                return Err(OperationError::InvalidRequest(
                    "port pools must be nonempty and exclude zero".into(),
                ));
            }
            // Claims may originally be explicitly pinned outside the app pool.
            let outside = matches!(entry.reservation, SavedReservation::Lease(_))
                && !range.contains(&entry.port());
            if let Some(why) = if outside {
                Some("Outside current lease pool")
            } else {
                reason(entry.port(), entry.protocol(), &taken)
            } {
                row.port = None;
                row.reason = why.into();
            } else {
                taken.insert((entry.port(), entry.protocol()));
                row.reason = "Reused".into();
            }
        }
        for (entry, row) in entries
            .iter()
            .zip(&mut plan)
            .filter(|(_, row)| row.port.is_none())
        {
            for port in pool_range(entry, policy, pools)?.clone() {
                if reason(port, entry.protocol(), &taken).is_none() {
                    row.port = Some(port);
                    taken.insert((port, entry.protocol()));
                    break;
                }
            }
        }
    }
    Ok(ParkingPreview {
        app: target.app.clone(),
        expected_tag,
        changed: plan.iter().any(|e| e.port != Some(e.old_port)),
        complete: plan.iter().all(|e| e.port.is_some()),
        entries: plan,
    })
}

/// Save the full metadata and release all selected reservations in one write.
pub fn park_components(
    store: &Store,
    pools: &BTreeMap<String, RangeInclusive<u16>>,
    target: &ParkingTarget,
    expected: &str,
) -> Result<Vec<SavedComponent>, UpdateError<OperationError>> {
    store.update(|registry| {
        let mut entries = target_entries(registry, target, ParkingAction::Park)?;
        check_expected(&entries, target, expected)?;
        check_dependents(&entries, &target.app)?;
        for entry in &mut entries {
            let base = format!("saved-{}", entry.id);
            entry.id = base.clone();
            let mut suffix = 0usize;
            while registry.saved.iter().any(|e| e.id == entry.id) {
                suffix += 1;
                entry.id = format!("{base}-{suffix}");
            }
            if matches!(entry.reservation, SavedReservation::Lease(_)) {
                // Legacy leases did not retain their pool name. Recover the
                // narrowest matching named pool, with lexical tie breaking.
                entry.pool = pools
                    .iter()
                    .filter(|(_, range)| range.contains(&entry.port()))
                    .min_by_key(|(name, range)| {
                        (
                            u32::from(*range.end()) - u32::from(*range.start()),
                            name.as_str(),
                        )
                    })
                    .map(|(name, _)| name.clone());
            }
            registry.saved.push(entry.clone());
        }
        registry
            .permanent
            .retain(|e| !target.matches(&e.project, e.port, e.protocol, true, None));
        registry
            .lease
            .retain(|e| !target.matches(&e.project, e.port, e.protocol, false, None));
        Ok(entries)
    })
}

/// Recompute and compare the accepted preview while holding the writer lock.
/// A partial allocation, changed component or changed replacement leaves all
/// registry bytes intact. Lease process IDs are cleared on reactivation.
#[allow(clippy::too_many_arguments)]
pub fn reactivate_components(
    store: &Store,
    policy: &Policy,
    pools: &BTreeMap<String, RangeInclusive<u16>>,
    scan: &dyn Fn(Protocol) -> Result<HashSet<u16>, ProbeError>,
    clock: &dyn Clock,
    target: &ParkingTarget,
    expected: &str,
    accepted: &[ParkingEntry],
    confirm_replacements: bool,
) -> Result<ParkingPreview, UpdateError<OperationError>> {
    store.update(|registry| {
        let plan = preview_registry(
            registry,
            policy,
            pools,
            scan,
            target,
            ParkingAction::Reactivate,
        )?;
        if plan.expected_tag != expected || plan.entries != accepted {
            return Err(Refused::StaleApp {
                app: target.app.clone(),
            }
            .into());
        }
        if !plan.complete {
            return Err(OperationError::InvalidRequest(
                "no complete allocation; no reservations changed".into(),
            ));
        }
        if plan.changed && !confirm_replacements {
            return Err(OperationError::InvalidRequest(
                "replacement port numbers require explicit confirmation".into(),
            ));
        }
        let now = in_utc(clock.now()).ok_or(OperationError::TimestampOutOfRange)?;
        let entries = target_entries(registry, target, ParkingAction::Reactivate)?;
        for (entry, row) in entries.into_iter().zip(&plan.entries) {
            let port = row
                .port
                .ok_or_else(|| OperationError::InvalidRequest("incomplete allocation".into()))?;
            match entry.reservation {
                SavedReservation::Claim(mut e) => {
                    e.port = port;
                    registry.permanent.push(e);
                }
                SavedReservation::Lease(mut e) => {
                    let duration = (e.expires_at - e.leased_at).min(policy.lease_max);
                    if !duration.is_positive() {
                        return Err(OperationError::InvalidRequest(
                            "saved lease duration must be positive".into(),
                        ));
                    }
                    e.port = port;
                    e.leased_at = now;
                    e.expires_at = now
                        .checked_add(duration)
                        .and_then(in_utc)
                        .ok_or(OperationError::TimestampOutOfRange)?;
                    e.holder_pid = None;
                    registry.lease.push(e);
                }
            }
        }
        let ids: HashSet<_> = plan.entries.iter().map(|e| e.id.as_str()).collect();
        registry.saved.retain(|e| !ids.contains(e.id.as_str()));
        Ok(plan)
    })
}

/// Release selected active and saved components after one exact scope check.
pub fn release_components(
    store: &Store,
    clock: &dyn Clock,
    target: &ParkingTarget,
    expected: &str,
    confirm: &str,
) -> Result<Vec<SavedComponent>, UpdateError<OperationError>> {
    store.update_and_record_history(clock.now(), |registry| {
        if confirm != target.app {
            return Err(Refused::ConfirmationMismatch {
                app: target.app.clone(),
            }
            .into());
        }
        let entries = target_entries(registry, target, ParkingAction::Release)?;
        check_expected(&entries, target, expected)?;
        check_dependents(&entries, &target.app)?;
        registry
            .permanent
            .retain(|e| !target.matches(&e.project, e.port, e.protocol, true, None));
        registry
            .lease
            .retain(|e| !target.matches(&e.project, e.port, e.protocol, false, None));
        registry.saved.retain(|e| {
            !target.matches(
                e.project(),
                e.port(),
                e.protocol(),
                matches!(e.reservation, SavedReservation::Claim(_)),
                Some(&e.id),
            )
        });
        let history = entries
            .iter()
            .map(|e| match &e.reservation {
                SavedReservation::Claim(e) => {
                    PendingHistory::claim(e.clone(), HistoryReason::Released)
                }
                SavedReservation::Lease(e) => {
                    PendingHistory::lease(e.clone(), HistoryReason::Released)
                }
            })
            .collect();
        Ok((entries, history))
    })
}

pub(crate) fn validate_saved(registry: &Registry) -> Result<(), ValidationError> {
    if !registry.saved.is_empty() && registry.schema < SAVED_SCHEMA_VERSION {
        return Err(ValidationError::Saved {
            index: 0,
            reason: "saved components require schema 4".into(),
        });
    }
    let mut ids = HashSet::new();
    let mut components: HashSet<_> = registry
        .permanent
        .iter()
        .filter_map(|e| e.component.as_deref().map(|c| (e.project.as_str(), c)))
        .collect();
    for (index, saved) in registry.saved.iter().enumerate() {
        let fail = |reason: &str| ValidationError::Saved {
            index,
            reason: reason.into(),
        };
        if saved.id.is_empty()
            || saved.id.len() > 128
            || !saved
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(fail("invalid saved component ID"));
        }
        if !ids.insert(saved.id.as_str()) {
            return Err(fail("duplicate saved component ID"));
        }
        if saved.pool.as_ref().is_some_and(|s| {
            s.is_empty()
                || s.len() > 64
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        }) {
            return Err(fail("invalid saved lease pool"));
        }
        let mut isolated = Registry::default();
        match &saved.reservation {
            SavedReservation::Claim(e) => {
                if saved.pool.is_some() {
                    return Err(fail("claims cannot use lease pools"));
                }
                if let Some(component) = &e.component
                    && !components.insert((e.project.as_str(), component.as_str()))
                {
                    return Err(fail("saved component duplicates an app component"));
                }
                isolated.permanent.push(e.clone());
            }
            SavedReservation::Lease(e) => {
                isolated.lease.push(e.clone());
            }
        }
        crate::validate(&isolated).map_err(|error| ValidationError::Saved {
            index,
            reason: error.to_string(),
        })?;
    }
    Ok(())
}
