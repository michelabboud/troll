use std::{fmt, ops::RangeInclusive};

use serde::{Serialize, Serializer};

use crate::{OperationError, Protocol, Refused, Registry, Store, Tier, UpdateError, Zone};

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ZoneConflict {
    pub label: String,
    pub port: u16,
    #[serde(skip_serializing_if = "Protocol::is_tcp")]
    pub protocol: Protocol,
    #[serde(serialize_with = "serialize_tier")]
    pub tier: Tier,
    pub project: String,
}

fn tier_name(tier: Tier) -> &'static str {
    match tier {
        Tier::Permanent => "permanent",
        Tier::Lease => "lease",
    }
}

fn serialize_tier<S: Serializer>(tier: &Tier, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(tier_name(*tier))
}

impl fmt::Display for ZoneConflict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.protocol == Protocol::Udp {
            write!(
                f,
                "{}/udp {} ({}) in zone {:?}",
                self.port,
                self.project,
                tier_name(self.tier),
                self.label
            )
        } else {
            write!(
                f,
                "{} {} ({}) in zone {:?}",
                self.port,
                self.project,
                tier_name(self.tier),
                self.label
            )
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ZoneResult {
    pub zone: Zone,
    pub conflicts: Vec<ZoneConflict>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ZoneChanges {
    /// None leaves the reason unchanged. Some(None) clears it.
    pub reason: Option<Option<String>>,
    pub ports: Option<Vec<String>>,
    /// Outer None leaves protocol unchanged. Some(None) matches both TCP and UDP.
    pub protocol: Option<Option<Protocol>>,
}

impl Registry {
    /// The first enabled zone containing this TCP port, in registry order.
    pub fn zone_for(&self, port: u16) -> Option<&str> {
        self.zone_for_proto(port, Protocol::Tcp)
    }

    /// The first enabled zone containing `(port, protocol)`, in registry order.
    pub fn zone_for_proto(&self, port: u16, protocol: Protocol) -> Option<&str> {
        enabled_zone_ranges_for(self, protocol)
            .find_map(|(range, label)| range.contains(&port).then_some(label))
    }

    /// Existing allocations that fall in an enabled zone, sorted by `(port, protocol)`.
    /// An allocation in overlapping zones is listed under the first one.
    pub fn zone_conflicts(&self) -> Vec<ZoneConflict> {
        let zones: Vec<_> = self
            .zone
            .iter()
            .filter(|zone| zone.enabled)
            .map(|zone| {
                (
                    zone.protocol,
                    zone.ranges().collect::<Vec<_>>(),
                    zone.label.as_str(),
                )
            })
            .collect();
        self.conflicts_with(|port, protocol| {
            zones.iter().find_map(|(zone_proto, ranges, label)| {
                (zone_proto.is_none_or(|p| p == protocol)
                    && ranges.iter().any(|range| range.contains(&port)))
                .then_some(*label)
            })
        })
    }

    fn conflicts_with<'a>(
        &self,
        label_for: impl Fn(u16, Protocol) -> Option<&'a str>,
    ) -> Vec<ZoneConflict> {
        let permanent = self
            .permanent
            .iter()
            .map(|entry| (entry.port, entry.protocol, Tier::Permanent, &entry.project));
        let leases = self
            .lease
            .iter()
            .map(|entry| (entry.port, entry.protocol, Tier::Lease, &entry.project));
        let mut conflicts: Vec<_> = permanent
            .chain(leases)
            .filter_map(|(port, protocol, tier, project)| {
                Some(ZoneConflict {
                    label: label_for(port, protocol)?.to_owned(),
                    port,
                    protocol,
                    tier,
                    project: project.clone(),
                })
            })
            .collect();
        conflicts.sort_by_key(|conflict| (conflict.port, conflict.protocol));
        conflicts
    }
}

impl Zone {
    fn ranges(&self) -> impl Iterator<Item = RangeInclusive<u16>> {
        self.ports.iter().filter_map(|ports| {
            // Store::update validates the registry before publishing any edits.
            let (first, last) = ports.split_once('-').unwrap_or((ports, ports));
            Some(first.parse().ok()?..=last.parse().ok()?)
        })
    }

    /// Whether this zone applies to `protocol`. `None` applies to both TCP and UDP.
    pub fn applies_to(&self, protocol: Protocol) -> bool {
        self.protocol.is_none_or(|p| p == protocol)
    }

    /// Whether the enabled zone contains this TCP port.
    pub fn contains(&self, port: u16) -> bool {
        self.contains_proto(port, Protocol::Tcp)
    }

    /// Whether the enabled zone contains `(port, protocol)`.
    pub fn contains_proto(&self, port: u16, protocol: Protocol) -> bool {
        self.enabled
            && self.applies_to(protocol)
            && self.ranges().any(|range| range.contains(&port))
    }

    /// Preview the conflicts for this zone, independently of other zones.
    pub fn conflicts(&self, registry: &Registry) -> Vec<ZoneConflict> {
        if !self.enabled {
            return Vec::new();
        }
        let ranges: Vec<_> = self.ranges().collect();
        registry.conflicts_with(|port, protocol| {
            (self.applies_to(protocol) && ranges.iter().any(|range| range.contains(&port)))
                .then_some(self.label.as_str())
        })
    }
}

pub(crate) fn enabled_zone_ranges_for(
    registry: &Registry,
    protocol: Protocol,
) -> impl Iterator<Item = (RangeInclusive<u16>, &str)> {
    registry
        .zone
        .iter()
        .filter(move |zone| zone.enabled && zone.applies_to(protocol))
        .flat_map(|zone| zone.ranges().map(|range| (range, zone.label.as_str())))
}

/// Add a zone and report the existing allocations it covers.
pub fn add_zone(store: &Store, zone: Zone) -> Result<ZoneResult, UpdateError<OperationError>> {
    store.update(|registry| {
        if matches!(zone.label.as_str(), "." | "..") {
            return Err(OperationError::InvalidRequest(format!(
                "zone label {:?} is a reserved URL path segment",
                zone.label
            )));
        }
        if registry
            .zone
            .iter()
            .any(|entry| entry.label.eq_ignore_ascii_case(&zone.label))
        {
            return Err(Refused::ZoneExists { label: zone.label }.into());
        }
        let conflicts = zone.conflicts(registry);
        registry.zone.push(zone.clone());
        Ok(ZoneResult { zone, conflicts })
    })
}

/// Set a zone's enabled flag without changing any allocations.
pub fn set_zone_enabled(
    store: &Store,
    label: &str,
    enabled: bool,
) -> Result<ZoneResult, UpdateError<OperationError>> {
    edit_zone_fields(store, label, None, ZoneChanges::default(), Some(enabled))
}

/// Edit a zone's reason or replace its port list.
pub fn edit_zone(
    store: &Store,
    label: &str,
    changes: ZoneChanges,
) -> Result<ZoneResult, UpdateError<OperationError>> {
    edit_zone_fields(store, label, None, changes, None)
}

/// Edit zone fields and enabled state together if the tag matches under the lock.
pub fn edit_zone_if_match(
    store: &Store,
    label: &str,
    expected_tag: &str,
    changes: ZoneChanges,
    enabled: Option<bool>,
) -> Result<ZoneResult, UpdateError<OperationError>> {
    edit_zone_fields(store, label, Some(expected_tag), changes, enabled)
}

fn edit_zone_fields(
    store: &Store,
    label: &str,
    expected_tag: Option<&str>,
    changes: ZoneChanges,
    enabled: Option<bool>,
) -> Result<ZoneResult, UpdateError<OperationError>> {
    store.update(|registry| {
        let index = zone_index(registry, label)?;
        let zone = &mut registry.zone[index];
        check_zone_tag(zone, expected_tag)?;
        if let Some(reason) = changes.reason {
            zone.reason = reason;
        }
        if let Some(ports) = changes.ports {
            zone.ports = ports;
        }
        if let Some(protocol) = changes.protocol {
            zone.protocol = protocol;
        }
        if let Some(enabled) = enabled {
            zone.enabled = enabled;
        }
        let zone = zone.clone();
        let conflicts = zone.conflicts(registry);
        Ok(ZoneResult { zone, conflicts })
    })
}

/// Remove a zone, leaving its former conflicts alone.
pub fn remove_zone(
    store: &Store,
    label: &str,
    expected_tag: Option<&str>,
) -> Result<Zone, UpdateError<OperationError>> {
    store.update(|registry| {
        let index = zone_index(registry, label)?;
        check_zone_tag(&registry.zone[index], expected_tag)?;
        Ok(registry.zone.remove(index))
    })
}

fn check_zone_tag(zone: &Zone, expected_tag: Option<&str>) -> Result<(), Refused> {
    if expected_tag.is_some_and(|expected| expected != zone.entry_tag()) {
        return Err(Refused::StaleZone {
            label: zone.label.clone(),
        });
    }
    Ok(())
}

fn zone_index(registry: &Registry, label: &str) -> Result<usize, Refused> {
    registry
        .zone
        .iter()
        .position(|zone| zone.label.eq_ignore_ascii_case(label))
        .ok_or_else(|| Refused::ZoneNotFound {
            label: label.to_owned(),
        })
}
