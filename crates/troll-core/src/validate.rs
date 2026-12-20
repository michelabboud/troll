use std::{
    collections::{HashMap, HashSet},
    fmt,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use crate::{
    MAX_SCHEMA_VERSION, Protocol, Registry, Role, SAVED_SCHEMA_VERSION, SCHEMA_VERSION, Zone,
    model::{LEGACY_SCHEMA_VERSION, SCHEMA_VERSION_2},
};

const MIN_PORT: i64 = 1;
const MAX_PORT: i64 = u16::MAX as i64;
const MIN_HOLDER_PID: i64 = 1;
const MAX_HOLDER_PID: i64 = u32::MAX as i64;
const MIN_NAME_CHARS: usize = 1;
const MAX_PROJECT_CHARS: usize = 64;
const MAX_SERVICE_OR_PURPOSE_CHARS: usize = 120;
const MAX_CLAIMED_BY_OR_HOLDER_CHARS: usize = 80;
const MAX_CONTAINER_CHARS: usize = 128;
const MAX_ZONE_LABEL_CHARS: usize = 64;
const MAX_ZONE_REASON_CHARS: usize = 120;
const MAX_WEB_PATH_CHARS: usize = 128;
const MAX_COMPONENT_CHARS: usize = 32;
const MAX_GROUP_CHARS: usize = 64;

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
    Saved {
        index: usize,
        reason: String,
    },
    Schema {
        found: i64,
    },
    NewerSchema {
        found: i64,
    },
    SchemaOneField {
        field: &'static str,
    },
    SchemaTwoField {
        field: &'static str,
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
    ZoneLabel {
        index: usize,
    },
    DuplicateZoneLabel {
        index: usize,
    },
    ZoneReason {
        index: usize,
    },
    ZonePorts {
        index: usize,
    },
    ZonePortRange {
        index: usize,
        item: usize,
    },
    WebScheme {
        entry: Entry,
    },
    WebPathStart {
        entry: Entry,
    },
    WebPathCharacters {
        entry: Entry,
    },
    WebPathLength {
        entry: Entry,
    },
    Component {
        entry: Entry,
    },
    DuplicateComponent {
        entry: Entry,
        other: Entry,
    },
    Group {
        entry: Entry,
    },
    GroupComponentMissing {
        entry: Entry,
    },
    GroupMembership {
        entry: Entry,
        other: Entry,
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
            Self::Saved { index, reason } => write!(f, "saved[{index}]: {reason}"),
            Self::Schema { found } => write!(
                f,
                "schema must be {LEGACY_SCHEMA_VERSION}, {SCHEMA_VERSION_2}, or {SCHEMA_VERSION}, found {found}"
            ),
            Self::NewerSchema { found } => write!(
                f,
                "schema {found} was written by a newer troll (this troll supports {MAX_SCHEMA_VERSION})"
            ),
            Self::SchemaOneField { field } => {
                write!(f, "schema {LEGACY_SCHEMA_VERSION} cannot contain '{field}'")
            }
            Self::SchemaTwoField { field } => {
                write!(f, "schema {SCHEMA_VERSION_2} cannot contain '{field}'")
            }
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
            Self::ZoneLabel { index } => write!(
                f,
                "zone[{index}].label must match [A-Za-z0-9._-]{{{MIN_NAME_CHARS},{MAX_ZONE_LABEL_CHARS}}}"
            ),
            Self::DuplicateZoneLabel { index } => {
                write!(f, "zone[{index}].label repeats an earlier zone label")
            }
            Self::ZoneReason { index } => write!(
                f,
                "zone[{index}].reason must be at most {MAX_ZONE_REASON_CHARS} characters with no control characters"
            ),
            Self::ZonePorts { index } => {
                write!(
                    f,
                    "zone[{index}].ports must contain at least one port or range"
                )
            }
            Self::ZonePortRange { index, item } => write!(
                f,
                "zone[{index}].ports[{item}] must be N or N-M with 0 <= N <= M <= {MAX_PORT}"
            ),
            Self::WebScheme { entry } => {
                write!(f, "{}web.scheme must be http or https", prefix(entry))
            }
            Self::WebPathStart { entry } => {
                write!(f, "{}web.path must start with /", prefix(entry))
            }
            Self::WebPathCharacters { entry } => {
                write!(
                    f,
                    "{}web.path must use only [A-Za-z0-9._~/-]",
                    prefix(entry)
                )
            }
            Self::WebPathLength { entry } => write!(
                f,
                "{}web.path must be at most {MAX_WEB_PATH_CHARS} characters",
                prefix(entry)
            ),
            Self::Component { entry } => write!(
                f,
                "{}component must match [a-z0-9-]{{{MIN_NAME_CHARS},{MAX_COMPONENT_CHARS}}}",
                prefix(entry)
            ),
            Self::DuplicateComponent { entry, other } => {
                write!(
                    f,
                    "{entry}.component repeats the component of {other} in the same project"
                )
            }
            Self::Group { entry } => write!(
                f,
                "{}group must match [a-z0-9-]{{{MIN_NAME_CHARS},{MAX_GROUP_CHARS}}}",
                prefix(entry)
            ),
            Self::GroupComponentMissing { entry } => {
                write!(f, "{entry}.component is required for a group member")
            }
            Self::GroupMembership { entry, other } => {
                write!(
                    f,
                    "{entry}.group must have the same project and holder as {other}"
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

/// Check the schema, allocations and zones, returning the first violation.
pub fn validate(registry: &Registry) -> Result<(), ValidationError> {
    validate_schema(registry.schema.into())?;
    if registry.schema == LEGACY_SCHEMA_VERSION {
        if !registry.zone.is_empty() {
            return Err(ValidationError::SchemaOneField { field: "zone" });
        }
        for value in &registry.permanent {
            if value.protocol != Protocol::Tcp {
                return Err(ValidationError::SchemaOneField {
                    field: "permanent.protocol",
                });
            }
            if value.web.is_some() {
                return Err(ValidationError::SchemaOneField {
                    field: "permanent.web",
                });
            }
            if value.component.is_some() {
                return Err(ValidationError::SchemaOneField {
                    field: "permanent.component",
                });
            }
        }
        for value in &registry.lease {
            if value.protocol != Protocol::Tcp {
                return Err(ValidationError::SchemaOneField {
                    field: "lease.protocol",
                });
            }
            if value.component.is_some() {
                return Err(ValidationError::SchemaOneField {
                    field: "lease.component",
                });
            }
            if value.group.is_some() {
                return Err(ValidationError::SchemaOneField {
                    field: "lease.group",
                });
            }
        }
    } else if registry.schema == SCHEMA_VERSION_2 {
        for value in &registry.permanent {
            if value.protocol != Protocol::Tcp {
                return Err(ValidationError::SchemaTwoField {
                    field: "permanent.protocol",
                });
            }
        }
        for value in &registry.lease {
            if value.protocol != Protocol::Tcp {
                return Err(ValidationError::SchemaTwoField {
                    field: "lease.protocol",
                });
            }
        }
        for value in &registry.zone {
            if value.protocol.is_some() {
                return Err(ValidationError::SchemaTwoField {
                    field: "zone.protocol",
                });
            }
        }
    }

    let mut bindings = Bindings::default();
    let mut components = HashMap::new();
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
        if let Some(web) = &value.web {
            if !matches!(web.scheme.as_str(), "http" | "https") {
                return Err(ValidationError::WebScheme { entry });
            }
            if !web.path.starts_with('/') {
                return Err(ValidationError::WebPathStart { entry });
            }
            if !web.path.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'~' | b'/' | b'-')
            }) {
                return Err(ValidationError::WebPathCharacters { entry });
            }
            if web.path.len() > MAX_WEB_PATH_CHARS {
                return Err(ValidationError::WebPathLength { entry });
            }
        }
        if let Some(component) = &value.component {
            validate_component(entry, component)?;
            if let Some(other) =
                components.insert((value.project.as_str(), component.as_str()), entry)
            {
                return Err(ValidationError::DuplicateComponent { entry, other });
            }
        }
        bindings.insert(entry, value.protocol, value.bind)?;
    }

    let mut groups = HashMap::new();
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
        if let Some(component) = &value.component {
            validate_component(entry, component)?;
        }
        if let Some(group) = value.group.as_deref() {
            if !valid_label(group, MAX_GROUP_CHARS, false) {
                return Err(ValidationError::Group { entry });
            }
            if value.component.is_none() {
                return Err(ValidationError::GroupComponentMissing { entry });
            }
            let (project, holder, other) = groups.entry(group).or_insert((
                value.project.as_str(),
                value.holder.as_str(),
                entry,
            ));
            if *project != value.project || *holder != value.holder {
                return Err(ValidationError::GroupMembership {
                    entry,
                    other: *other,
                });
            }
        }
        bindings.insert(entry, value.protocol, value.bind)?;
    }

    crate::parking::validate_saved(registry)?;
    validate_zones(&registry.zone)
}

fn validate_component(entry: Entry, component: &str) -> Result<(), ValidationError> {
    if !valid_label(component, MAX_COMPONENT_CHARS, false) {
        return Err(ValidationError::Component { entry });
    }
    Ok(())
}

fn validate_zones(zones: &[Zone]) -> Result<(), ValidationError> {
    let mut labels = HashSet::new();
    for (index, zone) in zones.iter().enumerate() {
        if !valid_zone_label(&zone.label) {
            return Err(ValidationError::ZoneLabel { index });
        }
        if !labels.insert(zone.label.to_ascii_lowercase()) {
            return Err(ValidationError::DuplicateZoneLabel { index });
        }
        if zone.reason.as_ref().is_some_and(|reason| {
            reason.chars().count() > MAX_ZONE_REASON_CHARS || reason.chars().any(char::is_control)
        }) {
            return Err(ValidationError::ZoneReason { index });
        }
        if zone.ports.is_empty() {
            return Err(ValidationError::ZonePorts { index });
        }
        for (item, range) in zone.ports.iter().enumerate() {
            if !valid_zone_range(range) {
                return Err(ValidationError::ZonePortRange { index, item });
            }
        }
    }
    Ok(())
}

fn valid_zone_range(range: &str) -> bool {
    fn decimal_port(value: &str) -> Option<u16> {
        if value.bytes().all(|byte| byte.is_ascii_digit()) {
            return value.parse().ok();
        }
        None
    }

    match range.split_once('-') {
        None => decimal_port(range).is_some(),
        Some((start, end)) => {
            matches!((decimal_port(start), decimal_port(end)), (Some(start), Some(end)) if start <= end)
        }
    }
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
    if found < i64::from(LEGACY_SCHEMA_VERSION) {
        return Err(ValidationError::Schema { found });
    }
    if found > i64::from(MAX_SCHEMA_VERSION) {
        return Err(ValidationError::NewerSchema { found });
    }
    Ok(())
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

/// Check key presence even if a newer-schema field is empty or fails to decode.
pub(crate) fn validate_toml_legacy_schema(document: &toml::Table) -> Result<(), ValidationError> {
    let Some(schema) = document.get("schema").and_then(toml::Value::as_integer) else {
        return Ok(());
    };
    if schema < i64::from(SAVED_SCHEMA_VERSION) && document.contains_key("saved") {
        return Err(ValidationError::Saved {
            index: 0,
            reason: "saved components require schema 4".into(),
        });
    }
    if schema == i64::from(LEGACY_SCHEMA_VERSION) {
        if document.contains_key("zone") {
            return Err(ValidationError::SchemaOneField { field: "zone" });
        }
        for (tier, key, field) in [
            ("permanent", "protocol", "permanent.protocol"),
            ("permanent", "web", "permanent.web"),
            ("permanent", "component", "permanent.component"),
            ("lease", "protocol", "lease.protocol"),
            ("lease", "component", "lease.component"),
            ("lease", "group", "lease.group"),
        ] {
            if let Some(entries) = document.get(tier).and_then(toml::Value::as_array)
                && entries.iter().any(|entry| entry.get(key).is_some())
            {
                return Err(ValidationError::SchemaOneField { field });
            }
        }
    } else if schema == i64::from(SCHEMA_VERSION_2) {
        for (tier, key, field) in [
            ("permanent", "protocol", "permanent.protocol"),
            ("lease", "protocol", "lease.protocol"),
            ("zone", "protocol", "zone.protocol"),
        ] {
            if let Some(entries) = document.get(tier).and_then(toml::Value::as_array)
                && entries.iter().any(|entry| entry.get(key).is_some())
            {
                return Err(ValidationError::SchemaTwoField { field });
            }
        }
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
    valid_label(name, MAX_PROJECT_CHARS, true) && !matches!(name, "." | "..")
}

fn valid_label(name: &str, max: usize, allow_dots_and_underscores: bool) -> bool {
    (MIN_NAME_CHARS..=max).contains(&name.len())
        && name.bytes().all(|byte| {
            matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-')
                || allow_dots_and_underscores && matches!(byte, b'.' | b'_')
        })
}

fn valid_zone_label(name: &str) -> bool {
    (MIN_NAME_CHARS..=MAX_ZONE_LABEL_CHARS).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_'))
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
    exact: HashMap<(i64, Protocol, IpAddr), (Entry, IpAddr)>,
    // A wildcard only needs one witness from its family, regardless of how many
    // specific addresses use this port.
    first_in_family: HashMap<(i64, Protocol, IpAddr), (Entry, IpAddr)>,
}

impl Bindings {
    fn conflict(&self, port: i64, protocol: Protocol, bind: IpAddr) -> Option<(Entry, IpAddr)> {
        find_conflict(
            bind,
            |addr| self.exact.get(&(port, protocol, addr)).copied(),
            |family| self.first_in_family.get(&(port, protocol, family)).copied(),
        )
    }

    fn insert(
        &mut self,
        entry: Entry,
        protocol: Protocol,
        bind: IpAddr,
    ) -> Result<(), ValidationError> {
        if let Some((other, other_bind)) = self.conflict(entry.port, protocol, bind) {
            return Err(ValidationError::OverlappingBind {
                entry,
                bind,
                other,
                other_bind,
            });
        }
        let canonical = bind.to_canonical();
        let family = (entry.port, protocol, family_wildcard(canonical));
        self.exact
            .insert((entry.port, protocol, canonical), (entry, bind));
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
