use std::{
    fmt,
    net::{IpAddr, Ipv4Addr},
    str::FromStr,
};

use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};

pub const SCHEMA_VERSION: u32 = 3;
/// Parking is opt-in: ordinary registry writes retain schema 3.
pub const SAVED_SCHEMA_VERSION: u32 = 4;
pub const MAX_SCHEMA_VERSION: u32 = SAVED_SCHEMA_VERSION;
pub(crate) const SCHEMA_VERSION_2: u32 = 2;
pub(crate) const LEGACY_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_BIND: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

/// Transport protocol for a port allocation or zone.
#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    #[default]
    Tcp,
    Udp,
}

impl Protocol {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Tcp => "tcp",
            Self::Udp => "udp",
        }
    }

    pub const fn is_tcp(&self) -> bool {
        matches!(self, Self::Tcp)
    }

    pub const fn is_udp(&self) -> bool {
        matches!(self, Self::Udp)
    }
}

impl fmt::Display for Protocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Protocol {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.eq_ignore_ascii_case("tcp") {
            Ok(Self::Tcp)
        } else if value.eq_ignore_ascii_case("udp") {
            Ok(Self::Udp)
        } else {
            Err(format!(
                "invalid protocol {value:?}, expected \"tcp\" or \"udp\""
            ))
        }
    }
}

/// Persisted allocations and zone policy. Ephemeral ports are allocated by the OS.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Registry {
    pub schema: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub permanent: Vec<Permanent>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lease: Vec<Lease>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zone: Vec<Zone>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saved: Vec<crate::parking::SavedComponent>,
}

impl Default for Registry {
    fn default() -> Self {
        Self {
            schema: SCHEMA_VERSION,
            permanent: Vec::new(),
            lease: Vec::new(),
            zone: Vec::new(),
            saved: Vec::new(),
        }
    }
}

impl Registry {
    pub(crate) fn allocations(&self) -> impl Iterator<Item = (u16, Protocol, &str)> {
        self.permanent
            .iter()
            .map(|entry| (entry.port, entry.protocol, entry.project.as_str()))
            .chain(
                self.lease
                    .iter()
                    .map(|entry| (entry.port, entry.protocol, entry.project.as_str())),
            )
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Permanent {
    pub port: u16,
    #[serde(default, skip_serializing_if = "Protocol::is_tcp")]
    pub protocol: Protocol,
    #[serde(default = "default_bind")]
    pub bind: IpAddr,
    pub project: String,
    pub service: String,
    #[serde(with = "calendar_date")]
    pub claimed: Date,
    pub claimed_by: String,
    #[serde(default)]
    pub role: Role,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
    /// An explicit list is allowed on services only. Empty lists serialize as absent.
    #[serde(skip_serializing_if = "used_by_is_empty")]
    pub used_by: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub web: Option<Web>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component: Option<String>,
}

/// The scheme and path used to build a link to a permanent claim.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Web {
    pub scheme: String,
    pub path: String,
}

impl Default for Web {
    fn default() -> Self {
        Self {
            scheme: "http".into(),
            path: "/".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    #[default]
    App,
    Service,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Lease {
    pub port: u16,
    #[serde(default, skip_serializing_if = "Protocol::is_tcp")]
    pub protocol: Protocol,
    #[serde(default = "default_bind")]
    pub bind: IpAddr,
    pub project: String,
    pub purpose: String,
    pub holder: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holder_pid: Option<u32>,
    #[serde(with = "utc_timestamp")]
    pub leased_at: OffsetDateTime,
    #[serde(with = "utc_timestamp")]
    pub expires_at: OffsetDateTime,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Zone {
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub ports: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocol: Option<Protocol>,
    pub enabled: bool,
}

fn default_bind() -> IpAddr {
    DEFAULT_BIND
}

fn used_by_is_empty(projects: &Option<Vec<String>>) -> bool {
    projects.as_ref().is_none_or(Vec::is_empty)
}

mod calendar_date {
    use serde::{Deserialize, Deserializer, Serializer, de, ser};
    use time::{Date, format_description::well_known::Iso8601};

    pub fn serialize<S: Serializer>(value: &Date, serializer: S) -> Result<S::Ok, S::Error> {
        let text = value.format(&Iso8601::DATE).map_err(ser::Error::custom)?;
        serializer.serialize_str(&text)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Date, D::Error> {
        let text = String::deserialize(deserializer)?;
        let value = Date::parse(&text, &Iso8601::DATE).map_err(de::Error::custom)?;
        // The ISO parser also accepts other date forms. The registry uses only YYYY-MM-DD.
        if value.format(&Iso8601::DATE).map_err(de::Error::custom)? != text {
            return Err(de::Error::custom(
                "expected a calendar date in YYYY-MM-DD format",
            ));
        }
        Ok(value)
    }
}

pub(crate) mod utc_timestamp {
    use serde::{Deserialize, Deserializer, Serializer, de, ser};
    use time::{OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};

    const UTC_RANGE_ERROR: &str = "timestamp is outside the RFC 3339 range when converted to UTC";
    const RFC_3339_YEARS: std::ops::RangeInclusive<i32> = 0..=9999;

    pub(crate) fn in_utc(value: OffsetDateTime) -> Option<OffsetDateTime> {
        // RFC 3339 permits four-digit unsigned years.
        value
            .checked_to_offset(UtcOffset::UTC)
            .filter(|utc| RFC_3339_YEARS.contains(&utc.year()))
    }

    pub fn serialize<S: Serializer>(
        value: &OffsetDateTime,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let utc = in_utc(*value).ok_or_else(|| ser::Error::custom(UTC_RANGE_ERROR))?;
        let text = utc.format(&Rfc3339).map_err(ser::Error::custom)?;
        serializer.serialize_str(&text)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<OffsetDateTime, D::Error> {
        let text = String::deserialize(deserializer)?;
        let value = OffsetDateTime::parse(&text, &Rfc3339).map_err(de::Error::custom)?;
        in_utc(value).ok_or_else(|| de::Error::custom(UTC_RANGE_ERROR))
    }
}
