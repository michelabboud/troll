use std::{
    collections::{BTreeSet, HashSet},
    net::IpAddr,
};

use time::{Date, OffsetDateTime, UtcOffset};

use crate::{
    Clock, DEFAULT_BIND, Entry, Lease, OperationError, Permanent, Protocol, Refused, Registry,
    Role, Store, SystemClock, Tier, UpdateError, Web,
    edit::check_tag,
    history::{HistoryReason, PendingHistory},
    validate::validate_permanent_fields,
};

#[derive(Clone, Debug)]
pub struct ClaimRequest {
    pub port: u16,
    pub protocol: Protocol,
    pub bind: Option<IpAddr>,
    pub project: String,
    pub service: String,
    pub claimed_by: String,
    pub role: Role,
    pub container: Option<String>,
    pub used_by: Option<Vec<String>>,
    pub web: Option<Web>,
    pub component: Option<String>,
}

/// Register a permanent claim, dated in UTC.
pub fn claim(
    store: &Store,
    clock: &dyn Clock,
    request: ClaimRequest,
) -> Result<Permanent, UpdateError<OperationError>> {
    validate_claim(&request).map_err(UpdateError::Operation)?;
    store.update(|registry| insert_claim(registry, request, || claim_date(clock)))
}

impl Registry {
    /// Insert a permanent claim as part of a caller's locked store update.
    pub fn insert_claim(
        &mut self,
        clock: &dyn Clock,
        request: ClaimRequest,
    ) -> Result<Permanent, OperationError> {
        validate_claim(&request)?;
        insert_claim(self, request, || claim_date(clock))
    }
}

pub(crate) fn claim_date(clock: &dyn Clock) -> Result<Date, OperationError> {
    clock
        .now()
        .checked_to_offset(UtcOffset::UTC)
        .map(OffsetDateTime::date)
        .ok_or(OperationError::TimestampOutOfRange)
}

/// Register dated permanent claims in one update. A refusal leaves the entire batch unwritten.
pub fn claim_batch(
    store: &Store,
    requests: Vec<(ClaimRequest, Date)>,
) -> Result<Vec<Permanent>, UpdateError<OperationError>> {
    if requests.is_empty() {
        return Ok(Vec::new());
    }
    store.update(|registry| {
        requests
            .into_iter()
            .map(|(request, date)| {
                validate_claim(&request)?;
                insert_claim(registry, request, || Ok(date))
            })
            .collect()
    })
}

fn validate_claim(request: &ClaimRequest) -> Result<(), OperationError> {
    validate_permanent_fields(
        Entry {
            tier: Tier::Permanent,
            index: 0,
            port: request.port.into(),
        },
        &request.project,
        &request.service,
        &request.claimed_by,
        request.role,
        request.container.as_deref(),
        request.used_by.as_deref(),
    )
    .map_err(|error| OperationError::InvalidRequest(format!("{error:#}")))
}

fn insert_claim(
    registry: &mut Registry,
    request: ClaimRequest,
    claimed: impl FnOnce() -> Result<Date, OperationError>,
) -> Result<Permanent, OperationError> {
    let port = request.port;
    let protocol = request.protocol;
    // Permanent edits cannot move the entry to another port, so only a new
    // claim needs this check.
    if let Some(label) = registry.zone_for_proto(port, protocol) {
        return Err(Refused::InZone {
            port,
            label: label.to_owned(),
        }
        .into());
    }
    check_port_unheld(registry, port, protocol)?;
    let permanent = Permanent {
        port,
        protocol,
        bind: request.bind.unwrap_or(DEFAULT_BIND),
        project: request.project,
        service: request.service,
        claimed: claimed()?,
        claimed_by: request.claimed_by,
        role: request.role,
        container: request.container,
        used_by: request.used_by,
        web: request.web,
        component: request.component,
    };
    registry.permanent.push(permanent.clone());
    Ok(permanent)
}

pub(crate) fn check_port_unheld(
    registry: &Registry,
    port: u16,
    protocol: Protocol,
) -> Result<(), Refused> {
    if let Some((_, _, project)) = registry
        .allocations()
        .find(|&(number, proto, _)| number == port && proto == protocol)
    {
        return Err(Refused::PortTaken {
            port,
            by: project.to_owned(),
        });
    }
    Ok(())
}

pub(crate) fn check_claim_release(
    permanent: &Permanent,
    force_shared: bool,
    expected_tag: Option<&str>,
) -> Result<(), Refused> {
    if let Some(expected) = expected_tag {
        check_tag(permanent.port, expected, &permanent.entry_tag())?;
    }
    if !force_shared
        && permanent.role == Role::Service
        && let Some(used_by) = &permanent.used_by
        && !used_by.is_empty()
    {
        return Err(Refused::SharedService {
            port: permanent.port,
            used_by: used_by.clone(),
        });
    }
    Ok(())
}

/// Return the sorted port numbers held by more than one registry entry on the same protocol.
pub fn duplicate_ports(registry: &Registry) -> Vec<u16> {
    let mut seen = HashSet::new();
    let mut duplicates = BTreeSet::new();
    for (port, protocol, _) in registry.allocations() {
        if !seen.insert((port, protocol)) {
            duplicates.insert(port);
        }
    }
    duplicates.into_iter().collect()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Released {
    Permanent(Permanent),
    Lease(Lease),
}

/// Release the sole TCP registry entry for a port. A supplied holder is checked for leases.
/// A hand-edited registry can have multiple entries for a port, making release ambiguous.
pub fn release(
    store: &Store,
    port: u16,
    holder: Option<&str>,
    force_shared: bool,
) -> Result<Released, UpdateError<OperationError>> {
    release_proto(store, port, Protocol::Tcp, holder, force_shared)
}

/// Release the sole registry entry for `(port, protocol)`. A supplied holder is checked for leases.
pub fn release_proto(
    store: &Store,
    port: u16,
    protocol: Protocol,
    holder: Option<&str>,
    force_shared: bool,
) -> Result<Released, UpdateError<OperationError>> {
    store.update_and_record_history(SystemClock.now(), |registry| {
        let permanent = registry
            .permanent
            .iter()
            .enumerate()
            .filter(|(_, value)| value.port == port && value.protocol == protocol)
            .map(|(index, _)| (Tier::Permanent, index));
        let leases = registry
            .lease
            .iter()
            .enumerate()
            .filter(|(_, value)| value.port == port && value.protocol == protocol)
            .map(|(index, _)| (Tier::Lease, index));
        let (tier, index) = only_match(port, permanent.chain(leases))?;

        match tier {
            Tier::Permanent => {
                check_claim_release(&registry.permanent[index], force_shared, None)?;
                let removed = registry.permanent.remove(index);
                let history = vec![PendingHistory::claim(
                    removed.clone(),
                    HistoryReason::Released,
                )];
                Ok((Released::Permanent(removed), history))
            }
            Tier::Lease => {
                check_holder(&registry.lease[index], holder)?;
                let removed = registry.lease.remove(index);
                let history = vec![PendingHistory::lease(
                    removed.clone(),
                    HistoryReason::Released,
                )];
                Ok((Released::Lease(removed), history))
            }
        }
    })
}

/// Release the sole TCP permanent claim on a port, with confirmation for shared services.
/// A port held only by a lease returns [`Refused::NotFound`].
pub fn release_claim(
    store: &Store,
    port: u16,
    force_shared: bool,
    expected_tag: Option<&str>,
) -> Result<Permanent, UpdateError<OperationError>> {
    release_claim_proto(store, port, Protocol::Tcp, force_shared, expected_tag)
}

/// Release a permanent claim on `(port, protocol)`, using a supplied tag to select
/// the reviewed bind, with confirmation for shared services.
pub fn release_claim_proto(
    store: &Store,
    port: u16,
    protocol: Protocol,
    force_shared: bool,
    expected_tag: Option<&str>,
) -> Result<Permanent, UpdateError<OperationError>> {
    store.update_and_record_history(SystemClock.now(), |registry| {
        let index = reviewed_match(
            port,
            registry
                .permanent
                .iter()
                .enumerate()
                .filter(|(_, claim)| claim.port == port && claim.protocol == protocol)
                .map(|(index, claim)| (index, claim.entry_tag())),
            expected_tag,
        )?;
        check_claim_release(&registry.permanent[index], force_shared, expected_tag)?;
        let removed = registry.permanent.remove(index);
        let history = vec![PendingHistory::claim(
            removed.clone(),
            HistoryReason::Released,
        )];
        Ok((removed, history))
    })
}

/// Release the sole TCP lease on a port after checking any supplied tag, holder and start time.
/// Permanent claims are excluded from the match.
pub fn release_lease(
    store: &Store,
    port: u16,
    holder: Option<&str>,
    expected_leased_at: Option<OffsetDateTime>,
    expected_tag: Option<&str>,
) -> Result<Lease, UpdateError<OperationError>> {
    release_lease_proto(
        store,
        port,
        Protocol::Tcp,
        holder,
        expected_leased_at,
        expected_tag,
    )
}

/// Release a lease on `(port, protocol)`, using a supplied tag to select the
/// reviewed bind, after checking any supplied holder and start time.
pub fn release_lease_proto(
    store: &Store,
    port: u16,
    protocol: Protocol,
    holder: Option<&str>,
    expected_leased_at: Option<OffsetDateTime>,
    expected_tag: Option<&str>,
) -> Result<Lease, UpdateError<OperationError>> {
    store.update_and_record_history(SystemClock.now(), |registry| {
        let index = reviewed_match(
            port,
            registry
                .lease
                .iter()
                .enumerate()
                .filter(|(_, lease)| lease.port == port && lease.protocol == protocol)
                .map(|(index, lease)| (index, lease.entry_tag())),
            expected_tag,
        )?;
        let lease = &registry.lease[index];
        if let Some(expected_tag) = expected_tag {
            check_tag(port, expected_tag, &lease.entry_tag())?;
        }
        check_lease_identity(lease, expected_leased_at)?;
        check_holder(lease, holder)?;
        let removed = registry.lease.remove(index);
        let history = vec![PendingHistory::lease(
            removed.clone(),
            HistoryReason::Released,
        )];
        Ok((removed, history))
    })
}

pub(crate) fn only_match<T>(port: u16, mut matches: impl Iterator<Item = T>) -> Result<T, Refused> {
    let value = matches.next().ok_or(Refused::NotFound { port })?;
    if matches.next().is_some() {
        return Err(Refused::Ambiguous { port });
    }
    Ok(value)
}

/// Select a reviewed row within an already scoped tier, port and protocol.
/// A stale tag must never fall back to another allocation.
pub(crate) fn reviewed_match(
    port: u16,
    matches: impl Iterator<Item = (usize, String)>,
    expected_tag: Option<&str>,
) -> Result<usize, Refused> {
    let Some(expected_tag) = expected_tag else {
        return only_match(port, matches.map(|(index, _)| index));
    };
    let mut matches = matches.peekable();
    if matches.peek().is_none() {
        return Err(Refused::NotFound { port });
    }
    let mut reviewed = matches
        .filter(|(_, tag)| tag == expected_tag)
        .map(|(index, _)| index);
    let index = reviewed.next().ok_or(Refused::Stale { port })?;
    if reviewed.next().is_some() {
        return Err(Refused::Ambiguous { port });
    }
    Ok(index)
}

pub(crate) fn check_holder(lease: &Lease, holder: Option<&str>) -> Result<(), Refused> {
    if let Some(holder) = holder
        && holder != lease.holder
    {
        return Err(Refused::NotHolder {
            port: lease.port,
            holder: holder.to_owned(),
        });
    }
    Ok(())
}

pub(crate) fn check_lease_identity(
    lease: &Lease,
    expected_leased_at: Option<OffsetDateTime>,
) -> Result<(), Refused> {
    if expected_leased_at.is_some_and(|expected| expected != lease.leased_at) {
        return Err(Refused::Changed { port: lease.port });
    }
    Ok(())
}

#[cfg(test)]
mod selection_tests {
    use super::reviewed_match;
    use crate::Refused;

    #[test]
    fn a_tag_matching_multiple_rows_is_ambiguous() {
        let port = 21234;
        assert_eq!(
            reviewed_match(
                port,
                [(0, "same".to_owned()), (1, "same".to_owned())].into_iter(),
                Some("same"),
            ),
            Err(Refused::Ambiguous { port }),
        );
    }
}
