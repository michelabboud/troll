use std::net::IpAddr;

use time::SignedDuration;

use crate::{
    Clock, Lease, OperationError, Permanent, Policy, Protocol, Refused, Registry, Role, Store,
    Tier, UpdateError, Web, Zone, lease::capped_expiry, ops::reviewed_match,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PermanentChanges {
    pub service: Option<String>,
    pub role: Option<Role>,
    pub bind: Option<IpAddr>,
    /// An empty list clears the current dependents.
    pub used_by: Option<Vec<String>>,
    /// Outer None leaves the field unchanged. Some(None) clears it.
    pub container: Option<Option<String>>,
    /// Outer None leaves the field unchanged. Some(None) clears it.
    pub web: Option<Option<Web>>,
    /// Outer None leaves the field unchanged. Some(None) clears it.
    pub component: Option<Option<String>>,
}

/// Edit a TCP permanent claim in place if its current tag matches.
pub fn edit_permanent(
    store: &Store,
    port: u16,
    expected_tag: &str,
    changes: PermanentChanges,
) -> Result<Permanent, UpdateError<OperationError>> {
    edit_permanent_proto(store, port, Protocol::Tcp, expected_tag, changes)
}

/// Edit a permanent claim on `(port, protocol)` in place if its current tag matches.
pub fn edit_permanent_proto(
    store: &Store,
    port: u16,
    protocol: Protocol,
    expected_tag: &str,
    changes: PermanentChanges,
) -> Result<Permanent, UpdateError<OperationError>> {
    store.update(|registry| {
        let index = find_port(registry, port, protocol, Tier::Permanent, expected_tag)?;
        let entry = &mut registry.permanent[index];
        check_tag(port, expected_tag, &entry.entry_tag())?;
        if entry.role == Role::Service
            && changes.role == Some(Role::App)
            && entry
                .used_by
                .as_ref()
                .is_some_and(|projects| !projects.is_empty())
        {
            return Err(Refused::ServiceHasDependents { port }.into());
        }

        if let Some(service) = changes.service {
            entry.service = service;
        }
        if let Some(role) = changes.role {
            entry.role = role;
        }
        if let Some(bind) = changes.bind {
            entry.bind = bind;
        }
        entry.used_by = changes
            .used_by
            .or(entry.used_by.take())
            .filter(|projects| !projects.is_empty());
        if let Some(container) = changes.container {
            entry.container = container;
        }
        if let Some(web) = changes.web {
            entry.web = web;
        }
        if let Some(component) = changes.component {
            entry.component = component;
        }
        Ok(entry.clone())
    })
}

/// Edit a TCP lease in place if its current tag matches. A supplied duration resets
/// expiry from the current time and is subject to the same cap as renew.
pub fn edit_lease(
    store: &Store,
    policy: &Policy,
    clock: &dyn Clock,
    port: u16,
    expected_tag: &str,
    purpose: Option<String>,
    expires_in: Option<SignedDuration>,
) -> Result<Lease, UpdateError<OperationError>> {
    edit_lease_proto(
        store,
        policy,
        clock,
        port,
        Protocol::Tcp,
        expected_tag,
        purpose,
        expires_in,
    )
}

/// Edit a lease on `(port, protocol)` in place if its current tag matches.
#[allow(clippy::too_many_arguments)]
pub fn edit_lease_proto(
    store: &Store,
    policy: &Policy,
    clock: &dyn Clock,
    port: u16,
    protocol: Protocol,
    expected_tag: &str,
    purpose: Option<String>,
    expires_in: Option<SignedDuration>,
) -> Result<Lease, UpdateError<OperationError>> {
    store.update(|registry| {
        let index = find_port(registry, port, protocol, Tier::Lease, expected_tag)?;
        let entry = &mut registry.lease[index];
        check_tag(port, expected_tag, &entry.entry_tag())?;
        if let Some(purpose) = purpose {
            entry.purpose = purpose;
        }
        if let Some(duration) = expires_in {
            entry.expires_at = capped_expiry(policy, clock, Some(duration))?;
        }
        Ok(entry.clone())
    })
}

fn find_port(
    registry: &Registry,
    port: u16,
    protocol: Protocol,
    expected_tier: Tier,
    expected_tag: &str,
) -> Result<usize, Refused> {
    match expected_tier {
        Tier::Permanent => reviewed_match(
            port,
            registry
                .permanent
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.port == port && entry.protocol == protocol)
                .map(|(index, entry)| (index, entry.entry_tag())),
            Some(expected_tag),
        ),
        Tier::Lease => reviewed_match(
            port,
            registry
                .lease
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.port == port && entry.protocol == protocol)
                .map(|(index, entry)| (index, entry.entry_tag())),
            Some(expected_tag),
        ),
    }
}

pub(crate) fn check_tag(port: u16, expected: &str, current: &str) -> Result<(), Refused> {
    if expected != current {
        return Err(Refused::Stale { port });
    }
    Ok(())
}

impl Registry {
    /// Compute an app tag from its member tags, independent of registry order.
    pub fn app_tag<T: AsRef<str> + Ord>(member_tags: impl Iterator<Item = T>) -> String {
        member_set_tag(b"app", member_tags)
    }

    /// Compute a lease group tag from all its member tags, independent of order.
    pub fn group_tag<T: AsRef<str> + Ord>(member_tags: impl Iterator<Item = T>) -> String {
        member_set_tag(b"lease-group", member_tags)
    }
}

fn member_set_tag<T: AsRef<str> + Ord>(
    domain: &[u8],
    member_tags: impl Iterator<Item = T>,
) -> String {
    let mut member_tags: Vec<_> = member_tags.collect();
    member_tags.sort_unstable();
    let mut tag = Tag::new(domain);
    tag.length(member_tags.len());
    for member in member_tags {
        tag.text(member.as_ref());
    }
    tag.finish()
}

impl Permanent {
    /// Compute a stable content tag for this claim.
    pub fn entry_tag(&self) -> String {
        let Self {
            port,
            protocol,
            bind,
            project,
            service,
            claimed,
            claimed_by,
            role,
            container,
            used_by,
            web,
            component,
        } = self;
        let mut tag = Tag::new(b"permanent");
        tag.bytes(&port.to_le_bytes());
        tag.address(*bind);
        tag.text(project);
        tag.text(service);
        tag.bytes(&claimed.to_julian_day().to_le_bytes());
        tag.text(claimed_by);
        tag.bytes(match role {
            Role::App => b"A",
            Role::Service => b"S",
        });
        tag.optional_text(container.as_deref());
        // The registry omits an empty used_by list. Give it the same tag as absence.
        let projects = used_by.as_deref().unwrap_or_default();
        tag.length(projects.len());
        for project in projects {
            tag.text(project);
        }
        tag.optional(web.as_ref(), |tag, web| {
            let Web { scheme, path } = web;
            tag.text(scheme);
            tag.text(path);
        });
        tag.optional_text(component.as_deref());
        // Preserve existing TCP entry tags; append protocol marker only for UDP.
        if *protocol != Protocol::Tcp {
            tag.bytes(b"U");
        }
        tag.finish()
    }
}

impl Lease {
    /// Compute a stable content tag for this lease.
    pub fn entry_tag(&self) -> String {
        let Self {
            port,
            protocol,
            bind,
            project,
            purpose,
            holder,
            holder_pid,
            leased_at,
            expires_at,
            component,
            group,
        } = self;
        let mut tag = Tag::new(b"lease");
        tag.bytes(&port.to_le_bytes());
        tag.address(*bind);
        tag.text(project);
        tag.text(purpose);
        tag.text(holder);
        tag.optional(*holder_pid, |tag, pid| tag.bytes(&pid.to_le_bytes()));
        tag.bytes(&leased_at.unix_timestamp_nanos().to_le_bytes());
        tag.bytes(&expires_at.unix_timestamp_nanos().to_le_bytes());
        tag.optional_text(component.as_deref());
        tag.optional_text(group.as_deref());
        if *protocol != Protocol::Tcp {
            tag.bytes(b"U");
        }
        tag.finish()
    }
}

impl Zone {
    /// Compute a stable content tag for this zone.
    pub fn entry_tag(&self) -> String {
        let Self {
            label,
            reason,
            ports,
            protocol,
            enabled,
        } = self;
        let mut tag = Tag::new(b"zone");
        tag.text(label);
        tag.optional_text(reason.as_deref());
        tag.length(ports.len());
        for range in ports {
            tag.text(range);
        }
        tag.bytes(&[u8::from(*enabled)]);
        if let Some(protocol) = *protocol {
            tag.bytes(match protocol {
                Protocol::Tcp => b"T",
                Protocol::Udp => b"U",
            });
        }
        tag.finish()
    }
}

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

// FNV-1a is a change detector, not a security primitive. Fixed-width integers,
// length-prefixed UTF-8 and explicit markers avoid dependence on Rust's Hash
// implementation, presentation formats or TOML key ordering.
struct Tag(u64);

impl Tag {
    fn new(kind: &[u8]) -> Self {
        let mut tag = Self(FNV_OFFSET_BASIS);
        tag.length(kind.len());
        tag.bytes(kind);
        tag
    }

    fn bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(FNV_PRIME);
        }
    }

    fn length(&mut self, length: usize) {
        self.bytes(&(length as u64).to_le_bytes());
    }

    fn text(&mut self, value: &str) {
        self.length(value.len());
        self.bytes(value.as_bytes());
    }

    fn optional<T>(&mut self, value: Option<T>, encode: impl FnOnce(&mut Self, T)) {
        if let Some(value) = value {
            self.bytes(&[1]);
            encode(self, value);
        } else {
            self.bytes(&[0]);
        }
    }

    fn optional_text(&mut self, value: Option<&str>) {
        self.optional(value, Self::text);
    }

    fn address(&mut self, address: IpAddr) {
        match address {
            IpAddr::V4(address) => {
                self.bytes(&[4]);
                self.bytes(&address.octets());
            }
            IpAddr::V6(address) => {
                self.bytes(&[6]);
                self.bytes(&address.octets());
            }
        }
    }

    fn finish(self) -> String {
        format!("{:016x}", self.0)
    }
}
