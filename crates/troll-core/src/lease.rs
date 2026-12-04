use std::{collections::HashSet, fmt, net::IpAddr, ops::RangeInclusive};

use time::{OffsetDateTime, SignedDuration};

use crate::{
    Clock, DEFAULT_BIND, Entry, Lease, ListenerCheck, OperationError, ProcessCheck, Refused, Store,
    Tier, UpdateError,
    model::utc_timestamp::in_utc,
    ops::{check_holder, check_lease_identity, only_match},
    validate::validate_lease_fields,
};

pub const DEFAULT_LEASE_DURATION: SignedDuration = SignedDuration::hours(24);
pub const DEFAULT_LEASE_MAX: SignedDuration = SignedDuration::days(7);
pub const DEFAULT_LEASE_RANGE: RangeInclusive<u16> = 20000..=24999;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Policy {
    pub lease_default: SignedDuration,
    pub lease_max: SignedDuration,
    pub lease_range: RangeInclusive<u16>,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            lease_default: DEFAULT_LEASE_DURATION,
            lease_max: DEFAULT_LEASE_MAX,
            lease_range: DEFAULT_LEASE_RANGE,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PolicyError {
    EmptyRange,
    ZeroPort,
    EphemeralOverlap,
    NonPositiveDuration,
    DefaultExceedsMax,
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::EmptyRange => "lease range must contain at least one port",
            Self::ZeroPort => "lease range must exclude port 0",
            Self::EphemeralOverlap => "lease range overlaps the operating system's ephemeral range",
            Self::NonPositiveDuration => "lease default and maximum durations must be positive",
            Self::DefaultExceedsMax => "default lease duration exceeds the lease maximum",
        })
    }
}

impl std::error::Error for PolicyError {}

impl Policy {
    /// Check lease settings and, when supplied, their separation from the OS range.
    pub fn validate(&self, os_ephemeral: Option<RangeInclusive<u16>>) -> Result<(), PolicyError> {
        if self.lease_range.is_empty() {
            return Err(PolicyError::EmptyRange);
        }
        if self.lease_range.contains(&0) {
            return Err(PolicyError::ZeroPort);
        }
        if !self.lease_default.is_positive() || !self.lease_max.is_positive() {
            return Err(PolicyError::NonPositiveDuration);
        }
        if self.lease_default > self.lease_max {
            return Err(PolicyError::DefaultExceedsMax);
        }
        if let Some(ephemeral) = os_ephemeral
            && !ephemeral.is_empty()
            && self.lease_range.start() <= ephemeral.end()
            && ephemeral.start() <= self.lease_range.end()
        {
            return Err(PolicyError::EphemeralOverlap);
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct LeaseRequest {
    pub project: String,
    pub purpose: String,
    pub holder: String,
    pub holder_pid: Option<u32>,
    pub duration: Option<SignedDuration>,
    pub bind: Option<IpAddr>,
}

/// Lease the lowest unregistered port verified to be silent.
/// If none is found, report the first probe failure, if any.
pub fn lease(
    store: &Store,
    policy: &Policy,
    listeners: &dyn ListenerCheck,
    clock: &dyn Clock,
    request: LeaseRequest,
) -> Result<Lease, UpdateError<OperationError>> {
    let duration = requested_duration(policy, request.duration).map_err(UpdateError::Operation)?;
    validate_lease_fields(
        Entry {
            tier: Tier::Lease,
            index: 0,
            port: (*policy.lease_range.start()).into(),
        },
        &request.project,
        &request.purpose,
        &request.holder,
        request.holder_pid,
    )
    .map_err(UpdateError::invalid_request)?;

    store.update(|registry| {
        if duration > policy.lease_max {
            return Err(Refused::DurationTooLong {
                max: policy.lease_max,
            }
            .into());
        }

        let held: HashSet<_> = registry.allocations().map(|(port, _)| port).collect();
        let mut first_probe_error = None;
        let port = policy
            .lease_range
            .clone()
            .filter(|port| !held.contains(port))
            .find(|&port| match listeners.is_listening(port) {
                Ok(listening) => !listening,
                Err(error) => {
                    first_probe_error.get_or_insert(error);
                    false
                }
            })
            .ok_or_else(|| match first_probe_error {
                Some(error) => OperationError::Probe(error.to_string()),
                None => Refused::RangeExhausted {
                    range: policy.lease_range.clone(),
                }
                .into(),
            })?;
        let (leased_at, expires_at) = lease_times(clock, duration)?;
        let lease = Lease {
            port,
            bind: request.bind.unwrap_or(DEFAULT_BIND),
            project: request.project,
            purpose: request.purpose,
            holder: request.holder,
            holder_pid: request.holder_pid,
            leased_at,
            expires_at,
            component: None,
            group: None,
        };
        registry.lease.push(lease.clone());
        Ok(lease)
    })
}

/// Reset a lease's expiry from the current time, capping the duration at the policy maximum.
/// Check any supplied start time before renewing. Multiple leases on the same port are ambiguous.
pub fn renew(
    store: &Store,
    policy: &Policy,
    clock: &dyn Clock,
    port: u16,
    holder: Option<&str>,
    duration: Option<SignedDuration>,
    expected_leased_at: Option<OffsetDateTime>,
) -> Result<Lease, UpdateError<OperationError>> {
    store.update(|registry| {
        let lease = only_match(
            port,
            registry.lease.iter_mut().filter(|lease| lease.port == port),
        )?;
        check_lease_identity(lease, expected_leased_at)?;
        check_holder(lease, holder)?;
        lease.expires_at = capped_expiry(policy, clock, duration)?;
        Ok(lease.clone())
    })
}

pub(crate) fn capped_expiry(
    policy: &Policy,
    clock: &dyn Clock,
    duration: Option<SignedDuration>,
) -> Result<OffsetDateTime, OperationError> {
    let duration = requested_duration(policy, duration)?.min(policy.lease_max);
    let (_, expiry) = lease_times(clock, duration)?;
    Ok(expiry)
}

fn requested_duration(
    policy: &Policy,
    duration: Option<SignedDuration>,
) -> Result<SignedDuration, OperationError> {
    policy
        .validate(None)
        .map_err(OperationError::InvalidPolicy)?;
    let duration = duration.unwrap_or(policy.lease_default);
    if !duration.is_positive() {
        return Err(OperationError::NonPositiveDuration);
    }
    Ok(duration)
}

fn lease_times(
    clock: &dyn Clock,
    duration: SignedDuration,
) -> Result<(OffsetDateTime, OffsetDateTime), OperationError> {
    let now = in_utc(clock.now()).ok_or(OperationError::TimestampOutOfRange)?;
    let expiry = now
        .checked_add(duration)
        .and_then(in_utc)
        .ok_or(OperationError::TimestampOutOfRange)?;
    Ok((now, expiry))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LeaseState {
    Active,
    Overdue,
    Reclaimable,
    Unknown,
}

/// Determine the lease's state. Only probe when the answer could affect the state.
pub fn lease_state(
    lease: &Lease,
    listeners: &dyn ListenerCheck,
    processes: &dyn ProcessCheck,
    now: OffsetDateTime,
) -> LeaseState {
    let expired = now >= lease.expires_at;
    if !expired {
        let Some(pid) = lease.holder_pid else {
            return LeaseState::Active;
        };
        match processes.is_alive(pid) {
            Ok(true) => return LeaseState::Active,
            Err(_) => return LeaseState::Unknown,
            Ok(false) => {}
        }
    }

    match listeners.is_listening(lease.port) {
        Ok(false) => LeaseState::Reclaimable,
        Ok(true) if expired => LeaseState::Overdue,
        Ok(true) => LeaseState::Active,
        Err(_) => LeaseState::Unknown,
    }
}
