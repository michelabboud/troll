use std::{
    collections::HashSet,
    fmt,
    net::IpAddr,
    ops::RangeInclusive,
    process,
    sync::atomic::{AtomicU64, Ordering},
};

use time::{OffsetDateTime, SignedDuration};

use crate::{
    Clock, DEFAULT_BIND, Entry, Lease, ListenerCheck, OperationError, ProbeError, ProcessCheck,
    Protocol, Refused, Registry, Store, SystemClock, Tier, UpdateError,
    app::validate_component_list,
    history::{HistoryReason, PendingHistory},
    model::utc_timestamp::in_utc,
    ops::{check_holder, check_lease_identity, reviewed_match},
    recovery::Recovery,
    validate::validate_lease_fields,
    zone::enabled_zone_ranges_for,
};

pub const DEFAULT_LEASE_DURATION: SignedDuration = SignedDuration::hours(24);
pub const DEFAULT_LEASE_MAX: SignedDuration = SignedDuration::days(7);
pub const DEFAULT_LEASE_RANGE: RangeInclusive<u16> = 20000..=24999;
pub const DEFAULT_APP_RANGE: RangeInclusive<u16> = 10000..=19999;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Policy {
    pub lease_default: SignedDuration,
    pub lease_max: SignedDuration,
    pub lease_range: RangeInclusive<u16>,
    pub app_range: RangeInclusive<u16>,
    /// Operating-system reserved TCP port blocks (e.g. Windows WinNAT/Hyper-V excluded ranges).
    pub excluded_ranges: Vec<RangeInclusive<u16>>,
    /// Operating-system reserved UDP port blocks (e.g. Windows WinNAT/Hyper-V excluded ranges).
    pub excluded_udp_ranges: Vec<RangeInclusive<u16>>,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            lease_default: DEFAULT_LEASE_DURATION,
            lease_max: DEFAULT_LEASE_MAX,
            lease_range: DEFAULT_LEASE_RANGE,
            app_range: DEFAULT_APP_RANGE,
            excluded_ranges: Vec::new(),
            excluded_udp_ranges: Vec::new(),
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
    EmptyAppRange,
    ZeroAppPort,
    AppLeaseOverlap,
    AppEphemeralOverlap,
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::EmptyRange => "lease range must contain at least one port",
            Self::ZeroPort => "lease range must exclude port 0",
            Self::EphemeralOverlap => "lease range overlaps the operating system's ephemeral range",
            Self::NonPositiveDuration => "lease default and maximum durations must be positive",
            Self::DefaultExceedsMax => "default lease duration exceeds the lease maximum",
            Self::EmptyAppRange => "app range must contain at least one port",
            Self::ZeroAppPort => "app range must exclude port 0",
            Self::AppLeaseOverlap => "app range overlaps the lease range",
            Self::AppEphemeralOverlap => {
                "app range overlaps the operating system's ephemeral range"
            }
        })
    }
}

impl std::error::Error for PolicyError {}

impl Policy {
    /// Return the operating-system excluded port blocks for `protocol`.
    pub fn excluded_ranges_for(&self, protocol: Protocol) -> &[RangeInclusive<u16>] {
        match protocol {
            Protocol::Tcp => &self.excluded_ranges,
            Protocol::Udp => &self.excluded_udp_ranges,
        }
    }

    /// Return the first operating-system excluded TCP range containing `port`, if any.
    pub fn excluded_range_for(&self, port: u16) -> Option<&RangeInclusive<u16>> {
        self.excluded_range_for_proto(port, Protocol::Tcp)
    }

    /// Return the first operating-system excluded range containing `(port, protocol)`, if any.
    pub fn excluded_range_for_proto(
        &self,
        port: u16,
        protocol: Protocol,
    ) -> Option<&RangeInclusive<u16>> {
        self.excluded_ranges_for(protocol)
            .iter()
            .find(|range| range.contains(&port))
    }

    /// Check allocation settings and, when supplied, separation from the OS range.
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
        if let Some(ephemeral) = &os_ephemeral
            && ranges_overlap(&self.lease_range, ephemeral)
        {
            return Err(PolicyError::EphemeralOverlap);
        }
        if self.app_range.is_empty() {
            return Err(PolicyError::EmptyAppRange);
        }
        if self.app_range.contains(&0) {
            return Err(PolicyError::ZeroAppPort);
        }
        if ranges_overlap(&self.app_range, &self.lease_range) {
            return Err(PolicyError::AppLeaseOverlap);
        }
        if let Some(ephemeral) = &os_ephemeral
            && ranges_overlap(&self.app_range, ephemeral)
        {
            return Err(PolicyError::AppEphemeralOverlap);
        }
        Ok(())
    }
}

fn ranges_overlap(left: &RangeInclusive<u16>, right: &RangeInclusive<u16>) -> bool {
    !right.is_empty() && left.start() <= right.end() && right.start() <= left.end()
}

#[derive(Clone, Debug)]
pub struct LeaseRequest {
    pub protocol: Protocol,
    pub project: String,
    pub purpose: String,
    pub holder: String,
    pub holder_pid: Option<u32>,
    pub duration: Option<SignedDuration>,
    pub bind: Option<IpAddr>,
}

impl LeaseRequest {
    fn into_lease(self, port: u16, leased_at: OffsetDateTime, expires_at: OffsetDateTime) -> Lease {
        Lease {
            port,
            protocol: self.protocol,
            bind: self.bind.unwrap_or(DEFAULT_BIND),
            project: self.project,
            purpose: self.purpose,
            holder: self.holder,
            holder_pid: self.holder_pid,
            leased_at,
            expires_at,
            component: None,
            group: None,
        }
    }

    fn validate_fields(&self, policy: &Policy) -> Result<(), UpdateError<OperationError>> {
        validate_lease_fields(
            Entry {
                tier: Tier::Lease,
                index: 0,
                port: (*policy.lease_range.start()).into(),
            },
            &self.project,
            &self.purpose,
            &self.holder,
            self.holder_pid,
        )
        .map_err(UpdateError::invalid_request)
    }
}

/// Find the lowest run of free ports for `protocol`, or the lowest free numbers if no run fits.
/// Call while holding the registry lock. `chosen` holds pending pins for `protocol`.
pub(crate) fn allocate_ports(
    registry: &Registry,
    protocol: Protocol,
    range: &RangeInclusive<u16>,
    excluded: &[RangeInclusive<u16>],
    wanted: usize,
    scan_listeners: &dyn Fn() -> Result<HashSet<u16>, ProbeError>,
    chosen: &HashSet<u16>,
) -> Result<(Vec<u16>, bool), OperationError> {
    if wanted == 0 {
        return Ok((Vec::new(), true));
    }

    let listening = scan_listeners().map_err(|error| OperationError::Probe(error.to_string()))?;
    let held: HashSet<_> = registry
        .allocations()
        .filter(|&(_, proto, _)| proto == protocol)
        .map(|(port, _, _)| port)
        .collect();
    let zones: Vec<_> = enabled_zone_ranges_for(registry, protocol)
        .map(|(range, _)| range)
        .collect();
    let mut first_free = Vec::new();
    let mut run_start = None;
    for port in range.clone() {
        let free = !held.contains(&port)
            && !chosen.contains(&port)
            && !zones.iter().any(|zone| zone.contains(&port))
            && !excluded.iter().any(|ex| ex.contains(&port))
            && !listening.contains(&port);
        if !free {
            run_start = None;
            continue;
        }
        if first_free.len() < wanted {
            first_free.push(port);
        }
        let start = *run_start.get_or_insert(port);
        if usize::from(port - start) + 1 == wanted {
            return Ok(((start..=port).collect(), true));
        }
    }

    if first_free.len() == wanted {
        return Ok((first_free, false));
    }
    Err(Refused::AllocationExhausted {
        range: range.clone(),
        wanted,
    }
    .into())
}

/// Lease the lowest unregistered, unzoned port verified to be silent.
/// If none is found, report the first probe failure, if any.
pub fn lease(
    store: &Store,
    policy: &Policy,
    listeners: &dyn ListenerCheck,
    clock: &dyn Clock,
    request: LeaseRequest,
) -> Result<Lease, UpdateError<OperationError>> {
    lease_with_request_id(store, policy, listeners, clock, request, None, None)
}

/// Like [`lease()`], with optional lost-reply recovery in this registry home.
/// Use a fresh 32-character lowercase hex ID per intent. Repeat all arguments
/// (including pool and explicit defaults) to recover the unchanged live result.
/// Keep the home private. Opaque receipts inherit normal file creation permissions.
pub fn lease_with_request_id(
    store: &Store,
    policy: &Policy,
    listeners: &dyn ListenerCheck,
    clock: &dyn Clock,
    request: LeaseRequest,
    request_id: Option<&str>,
    pool: Option<&str>,
) -> Result<Lease, UpdateError<OperationError>> {
    lease_inner(
        store,
        policy,
        listeners,
        clock,
        request,
        (request_id, pool),
        |_| {},
    )
}

/// Observe the proposed allocation for cleanup on CommittedNotDurable.
/// The observer runs under lock before publication. It must not reenter
/// the store or assume that the proposed allocation has been committed.
pub fn lease_supervised(
    store: &Store,
    policy: &Policy,
    listeners: &dyn ListenerCheck,
    clock: &dyn Clock,
    request: LeaseRequest,
    observe: impl FnOnce(&Lease),
) -> Result<Lease, UpdateError<OperationError>> {
    lease_inner(
        store,
        policy,
        listeners,
        clock,
        request,
        (None, None),
        observe,
    )
}

fn lease_inner(
    store: &Store,
    policy: &Policy,
    listeners: &dyn ListenerCheck,
    clock: &dyn Clock,
    request: LeaseRequest,
    (request_id, pool): (Option<&str>, Option<&str>),
    observe: impl FnOnce(&Lease),
) -> Result<Lease, UpdateError<OperationError>> {
    let duration = requested_duration(policy, request.duration).map_err(UpdateError::Operation)?;
    request.validate_fields(policy)?;

    let recovery = Recovery::new(request_id, pool, &request, &[], duration, clock)
        .map_err(UpdateError::Operation)?;
    crate::recovery::allocate(store, recovery, |registry| {
        if duration > policy.lease_max {
            return Err(Refused::DurationTooLong {
                max: policy.lease_max,
            }
            .into());
        }

        let protocol = request.protocol;
        let held: HashSet<_> = registry
            .allocations()
            .filter(|&(_, proto, _)| proto == protocol)
            .map(|(port, _, _)| port)
            .collect();
        let zones: Vec<_> = enabled_zone_ranges_for(registry, protocol)
            .map(|(range, _)| range)
            .collect();
        let mut first_probe_error = None;
        let port = policy
            .lease_range
            .clone()
            .filter(|port| {
                !held.contains(port)
                    && !zones.iter().any(|zone| zone.contains(port))
                    && policy.excluded_range_for_proto(*port, protocol).is_none()
            })
            .find(|&port| match listeners.is_listening_proto(port, protocol) {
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
        let lease = request.into_lease(port, leased_at, expires_at);
        registry.lease.push(lease.clone());
        observe(&lease);
        Ok(lease)
    })
}

#[derive(Clone, Debug)]
pub struct LeaseGroupRequest {
    pub lease: LeaseRequest,
    pub components: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LeaseGroup {
    pub group: String,
    pub leases: Vec<Lease>,
    pub contiguous: bool,
}

/// Allocate one temporary lease per component, in request order.
pub fn lease_group(
    store: &Store,
    policy: &Policy,
    scan_listeners: &dyn Fn() -> Result<HashSet<u16>, ProbeError>,
    clock: &dyn Clock,
    request: LeaseGroupRequest,
) -> Result<LeaseGroup, UpdateError<OperationError>> {
    lease_group_with_request_id(store, policy, scan_listeners, clock, request, None, None)
}

/// Like [`lease_group()`], with optional lost-reply recovery in this registry home.
/// Use a fresh 32-character lowercase hex ID per intent. Repeat all arguments
/// (including pool and explicit defaults) to recover the unchanged live result.
/// Keep the home private. Opaque receipts inherit normal file creation permissions.
pub fn lease_group_with_request_id(
    store: &Store,
    policy: &Policy,
    scan_listeners: &dyn Fn() -> Result<HashSet<u16>, ProbeError>,
    clock: &dyn Clock,
    request: LeaseGroupRequest,
    request_id: Option<&str>,
    pool: Option<&str>,
) -> Result<LeaseGroup, UpdateError<OperationError>> {
    lease_group_inner(
        store,
        policy,
        scan_listeners,
        clock,
        request,
        (request_id, pool),
        |_| {},
    )
}

/// Observe the proposed allocation for cleanup on CommittedNotDurable.
/// The observer runs under lock before publication. It must not reenter
/// the store or assume that the proposed allocation has been committed.
pub fn lease_group_supervised(
    store: &Store,
    policy: &Policy,
    scan_listeners: &dyn Fn() -> Result<HashSet<u16>, ProbeError>,
    clock: &dyn Clock,
    request: LeaseGroupRequest,
    observe: impl FnOnce(&LeaseGroup),
) -> Result<LeaseGroup, UpdateError<OperationError>> {
    lease_group_inner(
        store,
        policy,
        scan_listeners,
        clock,
        request,
        (None, None),
        observe,
    )
}

fn lease_group_inner(
    store: &Store,
    policy: &Policy,
    scan_listeners: &dyn Fn() -> Result<HashSet<u16>, ProbeError>,
    clock: &dyn Clock,
    request: LeaseGroupRequest,
    (request_id, pool): (Option<&str>, Option<&str>),
    observe: impl FnOnce(&LeaseGroup),
) -> Result<LeaseGroup, UpdateError<OperationError>> {
    let duration =
        requested_duration(policy, request.lease.duration).map_err(UpdateError::Operation)?;
    request.lease.validate_fields(policy)?;
    validate_component_list(request.components.iter().map(String::as_str))
        .map_err(UpdateError::Operation)?;

    let recovery = Recovery::new(
        request_id,
        pool,
        &request.lease,
        &request.components,
        duration,
        clock,
    )
    .map_err(UpdateError::Operation)?;
    crate::recovery::allocate(store, recovery, |registry| {
        if duration > policy.lease_max {
            return Err(Refused::DurationTooLong {
                max: policy.lease_max,
            }
            .into());
        }
        let protocol = request.lease.protocol;
        let (ports, contiguous) = allocate_ports(
            registry,
            protocol,
            &policy.lease_range,
            policy.excluded_ranges_for(protocol),
            request.components.len(),
            scan_listeners,
            &HashSet::new(),
        )?;
        let (leased_at, expires_at) = lease_times(clock, duration)?;
        let group = next_group(registry, leased_at);
        let leases: Vec<_> = ports
            .into_iter()
            .zip(request.components)
            .map(|(port, component)| Lease {
                component: Some(component),
                group: Some(group.clone()),
                ..request
                    .lease
                    .clone()
                    .into_lease(port, leased_at, expires_at)
            })
            .collect();
        registry.lease.extend(leases.iter().cloned());
        let proposal = LeaseGroup {
            group,
            leases,
            contiguous,
        };
        observe(&proposal);
        Ok(proposal)
    })
}

fn next_group(registry: &Registry, now: OffsetDateTime) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
    const GROUP_MASK: u64 = 0xffff_ffff_ffff;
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
        let id = format!("g-{:012x}", hash & GROUP_MASK);
        if !registry
            .lease
            .iter()
            .any(|lease| lease.group.as_deref() == Some(&id))
        {
            return id;
        }
    }
}

/// Renew every lease in the group to a common expiry under one lock.
pub fn renew_group(
    store: &Store,
    policy: &Policy,
    clock: &dyn Clock,
    group: &str,
    holder: &str,
    duration: Option<SignedDuration>,
) -> Result<Vec<Lease>, UpdateError<OperationError>> {
    renew_group_matching(store, policy, clock, group, holder, duration, None)
}

/// Renew the whole group only if its complete current member tags match.
pub fn renew_group_with_tag(
    store: &Store,
    policy: &Policy,
    clock: &dyn Clock,
    group: &str,
    holder: &str,
    duration: Option<SignedDuration>,
    expected_tag: &str,
) -> Result<Vec<Lease>, UpdateError<OperationError>> {
    renew_group_matching(
        store,
        policy,
        clock,
        group,
        holder,
        duration,
        Some(expected_tag),
    )
}

fn renew_group_matching(
    store: &Store,
    policy: &Policy,
    clock: &dyn Clock,
    group: &str,
    holder: &str,
    duration: Option<SignedDuration>,
    expected_tag: Option<&str>,
) -> Result<Vec<Lease>, UpdateError<OperationError>> {
    store.update(|registry| {
        if let Some(expected_tag) = expected_tag {
            let mut members = registry
                .lease
                .iter()
                .filter(|lease| lease.group.as_deref() == Some(group))
                .peekable();
            if members.peek().is_none()
                || expected_tag != Registry::group_tag(members.map(Lease::entry_tag))
            {
                return Err(Refused::StaleGroup {
                    group: group.into(),
                }
                .into());
            }
        }
        check_group(registry, group, holder)?;
        let expiry = capped_expiry(policy, clock, duration)?;
        let leases = registry
            .lease
            .iter_mut()
            .filter(|lease| lease.group.as_deref() == Some(group))
            .map(|lease| {
                lease.expires_at = expiry;
                lease.clone()
            })
            .collect();
        Ok(leases)
    })
}

/// Release a group, optionally removing only the original (port, start time) pairs
/// still present. Check the holder of every current member before removing any.
pub fn release_group(
    store: &Store,
    group: &str,
    holder: &str,
    expected: Option<&[(u16, OffsetDateTime)]>,
) -> Result<Vec<Lease>, UpdateError<OperationError>> {
    release_group_matching(store, group, holder, expected, None)
}

/// Release the whole group if its current member tags match the expected tag.
pub fn release_group_with_tag(
    store: &Store,
    group: &str,
    holder: &str,
    expected_tag: &str,
) -> Result<Vec<Lease>, UpdateError<OperationError>> {
    release_group_matching(store, group, holder, None, Some(expected_tag))
}

fn release_group_matching(
    store: &Store,
    group: &str,
    holder: &str,
    expected: Option<&[(u16, OffsetDateTime)]>,
    expected_tag: Option<&str>,
) -> Result<Vec<Lease>, UpdateError<OperationError>> {
    let expected = expected.map(|pairs| pairs.iter().copied().collect::<HashSet<_>>());
    store.update_and_record_history(SystemClock.now(), |registry| {
        if let Some(expected_tag) = expected_tag {
            let members = registry
                .lease
                .iter()
                .filter(|lease| lease.group.as_deref() == Some(group));
            if expected_tag != Registry::group_tag(members.map(Lease::entry_tag)) {
                return Err(Refused::StaleGroup {
                    group: group.into(),
                }
                .into());
            }
        }
        check_group(registry, group, holder)?;
        let removed: Vec<_> = registry
            .lease
            .extract_if(.., |lease| {
                lease.group.as_deref() == Some(group)
                    && expected
                        .as_ref()
                        .is_none_or(|pairs| pairs.contains(&(lease.port, lease.leased_at)))
            })
            .collect();
        let history = if removed.is_empty() {
            Vec::new()
        } else {
            vec![PendingHistory::lease_group(
                removed.clone(),
                HistoryReason::GroupReleased,
            )]
        };
        Ok((removed, history))
    })
}

fn check_group(registry: &Registry, group: &str, holder: &str) -> Result<(), Refused> {
    let mut matches = registry
        .lease
        .iter()
        .filter(|lease| lease.group.as_deref() == Some(group));
    let first = matches.next().ok_or_else(|| Refused::GroupNotFound {
        group: group.to_owned(),
    })?;
    std::iter::once(first)
        .chain(matches)
        .try_for_each(|lease| check_holder(lease, Some(holder)))
}

/// Reset a TCP lease's expiry from the current time, capping the duration at the policy maximum.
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
    renew_proto(
        store,
        policy,
        clock,
        port,
        Protocol::Tcp,
        holder,
        duration,
        expected_leased_at,
    )
}

/// Reset a lease's expiry for `(port, protocol)` from the current time, capping the duration at the policy maximum.
#[allow(clippy::too_many_arguments)]
pub fn renew_proto(
    store: &Store,
    policy: &Policy,
    clock: &dyn Clock,
    port: u16,
    protocol: Protocol,
    holder: Option<&str>,
    duration: Option<SignedDuration>,
    expected_leased_at: Option<OffsetDateTime>,
) -> Result<Lease, UpdateError<OperationError>> {
    renew_proto_matching(
        store,
        policy,
        clock,
        port,
        protocol,
        holder,
        duration,
        expected_leased_at,
        None,
    )
}

/// Renew the reviewed lease on `(port, protocol)` after checking its current tag.
#[allow(clippy::too_many_arguments)]
pub fn renew_proto_with_tag(
    store: &Store,
    policy: &Policy,
    clock: &dyn Clock,
    port: u16,
    protocol: Protocol,
    holder: Option<&str>,
    duration: Option<SignedDuration>,
    expected_leased_at: Option<OffsetDateTime>,
    expected_tag: &str,
) -> Result<Lease, UpdateError<OperationError>> {
    renew_proto_matching(
        store,
        policy,
        clock,
        port,
        protocol,
        holder,
        duration,
        expected_leased_at,
        Some(expected_tag),
    )
}

#[allow(clippy::too_many_arguments)]
fn renew_proto_matching(
    store: &Store,
    policy: &Policy,
    clock: &dyn Clock,
    port: u16,
    protocol: Protocol,
    holder: Option<&str>,
    duration: Option<SignedDuration>,
    expected_leased_at: Option<OffsetDateTime>,
    expected_tag: Option<&str>,
) -> Result<Lease, UpdateError<OperationError>> {
    store.update(|registry| {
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
        let lease = &mut registry.lease[index];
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

    match listeners.is_listening_proto(lease.port, lease.protocol) {
        Ok(false) => LeaseState::Reclaimable,
        Ok(true) if expired => LeaseState::Overdue,
        Ok(true) => LeaseState::Active,
        Err(_) => LeaseState::Unknown,
    }
}
