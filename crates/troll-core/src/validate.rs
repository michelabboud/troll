use std::{
    collections::{HashMap, HashSet},
    fmt,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use crate::{Registry, Role, SCHEMA_VERSION};

const MIN_PORT: i64 = 1;
const MAX_PORT: i64 = u16::MAX as i64;
const MIN_HOLDER_PID: i64 = 1;
const MAX_HOLDER_PID: i64 = u32::MAX as i64;
const MIN_NAME_CHARS: usize = 1;
const MAX_PROJECT_CHARS: usize = 64;
const MAX_SERVICE_OR_PURPOSE_CHARS: usize = 120;
const MAX_CLAIMED_BY_OR_HOLDER_CHARS: usize = 80;
const MAX_CONTAINER_CHARS: usize = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tier {
    Permanent,
    Lease,
}

/// An entry's zero-based location and its port as supplied, even if out of range.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Entry {
    pub tier: Tier,
    pub index: usize,
    pub port: i64,
}

impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tier = match self.tier {
            Tier::Permanent => "permanent",
            Tier::Lease => "lease",
        };
        write!(f, "{tier}[{}] (port {})", self.index, self.port)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextField {
    Service,
    Purpose,
    ClaimedBy,
    Holder,
}

impl TextField {
    fn max_chars(self) -> usize {
        match self {
            Self::Service | Self::Purpose => MAX_SERVICE_OR_PURPOSE_CHARS,
            Self::ClaimedBy | Self::Holder => MAX_CLAIMED_BY_OR_HOLDER_CHARS,
        }
    }
}

impl fmt::Display for TextField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let field = match self {
            Self::Service => "service",
            Self::Purpose => "purpose",
            Self::ClaimedBy => "claimed_by",
            Self::Holder => "holder",
        };
        f.write_str(field)
    }
}

/// A registry rule violation with the location and field of the offending entry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ValidationError {
    Schema {
        found: i64,
    },
    NewerSchema {
        found: i64,
    },
    Port {
        entry: Entry,
    },
    Project {
        entry: Entry,
    },
    TextLength {
        entry: Entry,
        field: TextField,
    },
    TextControl {
        entry: Entry,
        field: TextField,
    },
    Container {
        entry: Entry,
    },
    UsedByOnApp {
        entry: Entry,
    },
    UsedByProject {
        entry: Entry,
        item: usize,
    },
    DuplicateUsedBy {
        entry: Entry,
        item: usize,
    },
    HolderPid {
        entry: Entry,
    },
    Expiry {
        entry: Entry,
    },
    OverlappingBind {
        entry: Entry,
        bind: IpAddr,
        other: Entry,
        other_bind: IpAddr,
    },
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Alternate formatting gives field diagnostics for requests before an entry exists.
        let include_entry = !f.alternate();
        let prefix = |entry: &Entry| {
            if include_entry {
                format!("{entry}.")
            } else {
                String::new()
            }
        };
        match self {
            Self::Schema { found } => write!(f, "schema must be {SCHEMA_VERSION}, found {found}"),
            Self::NewerSchema { found } => write!(
                f,
                "schema {found} was written by a newer troll (this troll supports {SCHEMA_VERSION})"
            ),
            Self::Port { entry } => {
                write!(f, "{}port must be {MIN_PORT}–{MAX_PORT}", prefix(entry))
            }
            Self::Project { entry } => write!(
                f,
                "{}project must match [a-z0-9._-]{{{MIN_NAME_CHARS},{MAX_PROJECT_CHARS}}} and cannot be . or ..",
                prefix(entry),
            ),
            Self::TextLength { entry, field } => write!(
                f,
                "{}{field} must be {MIN_NAME_CHARS}–{} characters",
                prefix(entry),
                field.max_chars()
            ),
            Self::TextControl { entry, field } => {
                write!(
                    f,
                    "{}{field} must contain no control characters",
                    prefix(entry)
                )
            }
            Self::Container { entry } => write!(
                f,
                "{}container must be {MIN_NAME_CHARS}–{MAX_CONTAINER_CHARS} characters, start with an ASCII letter or digit, and use only ASCII letters, digits, _, . or -",
                prefix(entry),
            ),
            Self::UsedByOnApp { entry } => {
                write!(f, "{}used_by requires role = \"service\"", prefix(entry))
            }
            Self::UsedByProject { entry, item } => write!(
                f,
                "{}used_by[{item}] must match [a-z0-9._-]{{{MIN_NAME_CHARS},{MAX_PROJECT_CHARS}}} and cannot be . or ..",
                prefix(entry),
            ),
            Self::DuplicateUsedBy { entry, item } => {
                write!(
                    f,
                    "{}used_by[{item}] repeats an earlier project",
                    prefix(entry)
                )
            }
            Self::HolderPid { entry } => {
                write!(
                    f,
                    "{}holder_pid must be {MIN_HOLDER_PID}–{MAX_HOLDER_PID}",
                    prefix(entry),
                )
            }
            Self::Expiry { entry } => write!(f, "{entry}.expires_at must be after leased_at"),
            Self::OverlappingBind {
                entry,
                bind,
                other,
                other_bind,
            } => write!(f, "{entry}.bind {bind} overlaps {other}.bind {other_bind}"),
        }
    }
}

impl std::error::Error for ValidationError {}

/// Check the schema, permanent entries and leases, returning the first violation.
pub fn validate(registry: &Registry) -> Result<(), ValidationError> {
    validate_schema(registry.schema.into())?;

    let mut bindings = Bindings::default();
    for (index, value) in registry.permanent.iter().enumerate() {
        let entry = Entry {
            tier: Tier::Permanent,
            index,
            port: value.port.into(),
        };
        validate_permanent_fields(
            entry,
            &value.project,
            &value.service,
            &value.claimed_by,
            value.role,
            value.container.as_deref(),
            value.used_by.as_deref(),
        )?;
        bindings.insert(entry, value.bind)?;
    }

    for (index, value) in registry.lease.iter().enumerate() {
        let entry = Entry {
            tier: Tier::Lease,
            index,
            port: value.port.into(),
        };
        validate_lease_fields(
            entry,
            &value.project,
            &value.purpose,
            &value.holder,
            value.holder_pid,
        )?;
        if value.expires_at <= value.leased_at {
            return Err(ValidationError::Expiry { entry });
        }
        bindings.insert(entry, value.bind)?;
    }

    Ok(())
}

pub(crate) fn validate_permanent_fields(
    entry: Entry,
    project: &str,
    service: &str,
    claimed_by: &str,
    role: Role,
    container: Option<&str>,
    used_by: Option<&[String]>,
) -> Result<(), ValidationError> {
    validate_allocation(entry, project)?;
    validate_text(entry, TextField::Service, service)?;
    validate_text(entry, TextField::ClaimedBy, claimed_by)?;
    if container.is_some_and(|name| !valid_container(name)) {
        return Err(ValidationError::Container { entry });
    }
    if let Some(projects) = used_by {
        if role != Role::Service {
            return Err(ValidationError::UsedByOnApp { entry });
        }
        validate_used_by(entry, projects)?;
    }
    Ok(())
}

pub(crate) fn validate_lease_fields(
    entry: Entry,
    project: &str,
    purpose: &str,
    holder: &str,
    holder_pid: Option<u32>,
) -> Result<(), ValidationError> {
    validate_allocation(entry, project)?;
    validate_text(entry, TextField::Purpose, purpose)?;
    validate_text(entry, TextField::Holder, holder)?;
    validate_holder_pid(entry, holder_pid.map(i64::from))
}

fn validate_allocation(entry: Entry, project: &str) -> Result<(), ValidationError> {
    validate_port(entry)?;
    if !valid_project(project) {
        return Err(ValidationError::Project { entry });
    }
    Ok(())
}

fn validate_schema(found: i64) -> Result<(), ValidationError> {
    match found.cmp(&i64::from(SCHEMA_VERSION)) {
        std::cmp::Ordering::Less => Err(ValidationError::Schema { found }),
        std::cmp::Ordering::Greater => Err(ValidationError::NewerSchema { found }),
        std::cmp::Ordering::Equal => Ok(()),
    }
}

fn validate_port(entry: Entry) -> Result<(), ValidationError> {
    if !(MIN_PORT..=MAX_PORT).contains(&entry.port) {
        return Err(ValidationError::Port { entry });
    }
    Ok(())
}

fn validate_holder_pid(entry: Entry, pid: Option<i64>) -> Result<(), ValidationError> {
    if pid.is_some_and(|pid| !(MIN_HOLDER_PID..=MAX_HOLDER_PID).contains(&pid)) {
        return Err(ValidationError::HolderPid { entry });
    }
    Ok(())
}

/// Recover domain errors for integers that cannot be represented by the model.
/// Called only when strict TOML decoding has already failed.
pub(crate) fn validate_toml_integers(document: &toml::Table) -> Result<(), ValidationError> {
    let Some(schema) = document.get("schema").and_then(toml::Value::as_integer) else {
        return Ok(());
    };
    validate_schema(schema)?;

    for (key, tier) in [("permanent", Tier::Permanent), ("lease", Tier::Lease)] {
        let Some(entries) = document.get(key).and_then(toml::Value::as_array) else {
            continue;
        };
        for (index, value) in entries.iter().enumerate() {
            let Some(port) = value.get("port").and_then(toml::Value::as_integer) else {
                continue;
            };
            let entry = Entry { tier, index, port };
            validate_port(entry)?;
            if tier == Tier::Lease {
                validate_holder_pid(
                    entry,
                    value.get("holder_pid").and_then(toml::Value::as_integer),
                )?;
            }
        }
    }
    Ok(())
}

fn valid_project(name: &str) -> bool {
    (MIN_NAME_CHARS..=MAX_PROJECT_CHARS).contains(&name.len())
        && !matches!(name, "." | "..")
        && name
            .bytes()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-'))
}

fn valid_container(name: &str) -> bool {
    (MIN_NAME_CHARS..=MAX_CONTAINER_CHARS).contains(&name.len())
        && name
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
}

fn validate_text(entry: Entry, field: TextField, value: &str) -> Result<(), ValidationError> {
    if !(MIN_NAME_CHARS..=field.max_chars()).contains(&value.chars().count()) {
        return Err(ValidationError::TextLength { entry, field });
    }
    if value.chars().any(char::is_control) {
        return Err(ValidationError::TextControl { entry, field });
    }
    Ok(())
}

fn validate_used_by(entry: Entry, projects: &[String]) -> Result<(), ValidationError> {
    let mut seen = HashSet::new();
    for (item, name) in projects.iter().enumerate() {
        if !valid_project(name) {
            return Err(ValidationError::UsedByProject { entry, item });
        }
        if !seen.insert(name.as_str()) {
            return Err(ValidationError::DuplicateUsedBy { entry, item });
        }
    }
    Ok(())
}

#[derive(Default)]
struct Bindings {
    exact: HashMap<(i64, IpAddr), (Entry, IpAddr)>,
    // A wildcard only needs one witness from its family, regardless of how many
    // specific addresses use this port.
    first_in_family: HashMap<(i64, IpAddr), (Entry, IpAddr)>,
}

impl Bindings {
    fn conflict(&self, port: i64, bind: IpAddr) -> Option<(Entry, IpAddr)> {
        find_conflict(
            bind,
            |addr| self.exact.get(&(port, addr)).copied(),
            |family| self.first_in_family.get(&(port, family)).copied(),
        )
    }

    fn insert(&mut self, entry: Entry, bind: IpAddr) -> Result<(), ValidationError> {
        if let Some((other, other_bind)) = self.conflict(entry.port, bind) {
            return Err(ValidationError::OverlappingBind {
                entry,
                bind,
                other,
                other_bind,
            });
        }
        let canonical = bind.to_canonical();
        let family = (entry.port, family_wildcard(canonical));
        self.exact.insert((entry.port, canonical), (entry, bind));
        self.first_in_family.entry(family).or_insert((entry, bind));
        Ok(())
    }
}

/// Whether two bind addresses overlap on the same port under the registry's rules.
pub fn binds_overlap(bind: IpAddr, other: IpAddr) -> bool {
    let other = other.to_canonical();
    find_conflict(
        bind,
        |addr| (addr == other).then_some(()),
        |family| (family == family_wildcard(other)).then_some(()),
    )
    .is_some()
}

fn find_conflict<T>(
    bind: IpAddr,
    exact: impl Fn(IpAddr) -> Option<T>,
    first_in_family: impl Fn(IpAddr) -> Option<T>,
) -> Option<T> {
    let canonical = bind.to_canonical();
    let ipv4_any = IpAddr::V4(Ipv4Addr::UNSPECIFIED);
    let ipv6_any = IpAddr::V6(Ipv6Addr::UNSPECIFIED);
    // The IPv6 wildcard covers both families, including mapped addresses.
    if canonical == ipv6_any {
        first_in_family(ipv6_any).or_else(|| first_in_family(ipv4_any))
    } else if canonical == ipv4_any {
        first_in_family(ipv4_any).or_else(|| exact(ipv6_any))
    } else {
        exact(canonical)
            .or_else(|| exact(family_wildcard(canonical)))
            .or_else(|| exact(ipv6_any))
    }
}

fn family_wildcard(bind: IpAddr) -> IpAddr {
    match bind {
        IpAddr::V4(_) => IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        IpAddr::V6(_) => IpAddr::V6(Ipv6Addr::UNSPECIFIED),
    }
}
