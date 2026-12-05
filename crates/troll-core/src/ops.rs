use std::{
    collections::{BTreeSet, HashSet},
    net::IpAddr,
};

use time::{Date, OffsetDateTime, UtcOffset};

use crate::{
    Clock, DEFAULT_BIND, Entry, Lease, OperationError, Permanent, Refused, Registry, Role, Store,
    Tier, UpdateError, Web, edit::check_tag, validate::validate_permanent_fields,
};

#[derive(Clone, Debug)]
pub struct ClaimRequest {
    pub port: u16,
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
    // Permanent edits cannot move the entry to another port, so only a new
    // claim needs this check.
    if let Some(label) = registry.zone_for(port) {
        return Err(Refused::InZone {
            port,
            label: label.to_owned(),
        }
        .into());
    }
    check_port_unheld(registry, port)?;
    let permanent = Permanent {
        port,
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

pub(crate) fn check_port_unheld(registry: &Registry, port: u16) -> Result<(), Refused> {
    if let Some((_, project)) = registry.allocations().find(|&(number, _)| number == port) {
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

/// Return the sorted port numbers held by more than one registry entry.
pub fn duplicate_ports(registry: &Registry) -> Vec<u16> {
    let mut seen = HashSet::new();
    let mut duplicates = BTreeSet::new();
    for (port, _) in registry.allocations() {
        if !seen.insert(port) {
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

/// Release the sole registry entry for a port. A supplied holder is checked for leases.
/// A hand-edited registry can have multiple entries for a port, making release ambiguous.
pub fn release(
    store: &Store,
    port: u16,
    holder: Option<&str>,
    force_shared: bool,
) -> Result<Released, UpdateError<OperationError>> {
    store.update(|registry| {
        let permanent = registry
            .permanent
            .iter()
            .enumerate()
            .filter(|(_, value)| value.port == port)
            .map(|(index, _)| (Tier::Permanent, index));
        let leases = registry
            .lease
            .iter()
            .enumerate()
            .filter(|(_, value)| value.port == port)
            .map(|(index, _)| (Tier::Lease, index));
        let (tier, index) = only_match(port, permanent.chain(leases))?;

        match tier {
            Tier::Permanent => {
                check_claim_release(&registry.permanent[index], force_shared, None)?;
                Ok(Released::Permanent(registry.permanent.remove(index)))
            }
            Tier::Lease => {
                check_holder(&registry.lease[index], holder)?;
                Ok(Released::Lease(registry.lease.remove(index)))
            }
        }
    })
}

/// Release the sole permanent claim on a port, with confirmation for shared services.
/// A port held only by a lease returns [`Refused::NotFound`].
pub fn release_claim(
    store: &Store,
    port: u16,
    force_shared: bool,
    expected_tag: Option<&str>,
) -> Result<Permanent, UpdateError<OperationError>> {
    store.update(|registry| {
        let index = only_match(
            port,
            registry
                .permanent
                .iter()
                .enumerate()
                .filter(|(_, claim)| claim.port == port)
                .map(|(index, _)| index),
        )?;
        check_claim_release(&registry.permanent[index], force_shared, expected_tag)?;
        Ok(registry.permanent.remove(index))
    })
}

/// Release the sole lease on a port after checking any supplied tag, holder and start time.
/// Permanent claims are excluded from the match.
pub fn release_lease(
    store: &Store,
    port: u16,
    holder: Option<&str>,
    expected_leased_at: Option<OffsetDateTime>,
    expected_tag: Option<&str>,
) -> Result<Lease, UpdateError<OperationError>> {
    store.update(|registry| {
        let index = only_match(
            port,
            registry
                .lease
                .iter()
                .enumerate()
                .filter(|(_, lease)| lease.port == port)
                .map(|(index, _)| index),
        )?;
        let lease = &registry.lease[index];
        if let Some(expected_tag) = expected_tag {
            check_tag(port, expected_tag, &lease.entry_tag())?;
        }
        check_lease_identity(lease, expected_leased_at)?;
        check_holder(lease, holder)?;
        Ok(registry.lease.remove(index))
    })
}

pub(crate) fn only_match<T>(port: u16, mut matches: impl Iterator<Item = T>) -> Result<T, Refused> {
    let value = matches.next().ok_or(Refused::NotFound { port })?;
    if matches.next().is_some() {
        return Err(Refused::Ambiguous { port });
    }
    Ok(value)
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
