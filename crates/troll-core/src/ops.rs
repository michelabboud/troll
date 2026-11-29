use std::net::IpAddr;

use time::UtcOffset;

use crate::{
    Clock, DEFAULT_BIND, Lease, OperationError, Permanent, Refused, Role, Store, Tier, UpdateError,
    validate::Bindings,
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
}

/// Register a permanent claim, dated in UTC.
pub fn claim(
    store: &Store,
    clock: &dyn Clock,
    request: ClaimRequest,
) -> Result<Permanent, UpdateError<OperationError>> {
    store.update(|registry| {
        let port = request.port;
        let bind = request.bind.unwrap_or(DEFAULT_BIND);
        if let Some((entry, _)) = Bindings::from_registry(registry).conflict(port.into(), bind) {
            let project = match entry.tier {
                Tier::Permanent => &registry.permanent[entry.index].project,
                Tier::Lease => &registry.lease[entry.index].project,
            };
            return Err(Refused::PortTaken {
                port,
                by: project.clone(),
            }
            .into());
        }

        let now = clock
            .now()
            .checked_to_offset(UtcOffset::UTC)
            .ok_or(OperationError::TimestampOutOfRange)?;
        let permanent = Permanent {
            port,
            bind,
            project: request.project,
            service: request.service,
            claimed: now.date(),
            claimed_by: request.claimed_by,
            role: request.role,
            container: request.container,
            used_by: request.used_by,
        };
        registry.permanent.push(permanent.clone());
        Ok(permanent)
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Released {
    Permanent(Permanent),
    Lease(Lease),
}

/// Release the sole registry entry for a port. A supplied holder is checked for leases.
/// Multiple entries can share a port on separate binds and make release ambiguous.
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
                let permanent = &registry.permanent[index];
                if !force_shared
                    && permanent.role == Role::Service
                    && let Some(used_by) = &permanent.used_by
                    && !used_by.is_empty()
                {
                    return Err(Refused::SharedService {
                        port,
                        used_by: used_by.clone(),
                    }
                    .into());
                }
                Ok(Released::Permanent(registry.permanent.remove(index)))
            }
            Tier::Lease => {
                check_holder(&registry.lease[index], holder)?;
                Ok(Released::Lease(registry.lease.remove(index)))
            }
        }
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
