//! Parse and classify legacy claims without filesystem or platform access.

use std::{collections::BTreeMap, net::IpAddr, ops::RangeInclusive, path::Path, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::IgnoredAny};
use time::{
    Date, OffsetDateTime, PrimitiveDateTime,
    format_description::well_known::{Iso8601, Rfc3339},
};
use toml::{Table, Value};

use crate::{
    DEFAULT_BIND, Entry, ListenerCheck, ProbeError, ProcessCheck, Registry, Role, Tier,
    validate::validate_permanent_fields,
};

const EPHEMERAL_START: u16 = 32768;
const RELEASED: &str = "released";
const DESCRIPTION_FIELDS: [&str; 5] = ["service", "name", "purpose", "note", "notes"];
// The remaining fields of Record, using their serialized names.
const OTHER_RECORD_FIELDS: &[&str] = &[
    "port",
    "project",
    "bind",
    "host",
    "claimed",
    "claimed_on",
    "claimedAt",
    "role",
    "container",
    "runtime",
    "status",
    "state",
    "pid",
    "processStartTicks",
];
const REGISTRY_YEARS: std::ops::RangeInclusive<i32> = 0..=9999;
const MARKDOWN_FENCE_REVIEW: &str =
    "Markdown file contains a code fence; claims are not imported automatically, review the file";

/// Where a row came from. Line and entry numbers are one-based.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Source {
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<usize>,
}

impl Source {
    fn file(file: &str) -> Self {
        Self {
            file: file.to_owned(),
            line: None,
            section: None,
            entry: None,
        }
    }

    fn entry(file: &str, section: Option<&str>, entry: usize) -> Self {
        Self {
            section: section.map(str::to_owned),
            entry: Some(entry),
            ..Self::file(file)
        }
    }

    fn line(file: &str, line: usize) -> Self {
        Self {
            line: Some(line),
            ..Self::file(file)
        }
    }
}

/// Plain legacy record fields, also used by the CLI's JSON decoder.
#[derive(Debug, Default, Deserialize)]
pub struct Record {
    port: u16,
    project: Option<String>,
    service: Option<String>,
    name: Option<String>,
    purpose: Option<String>,
    note: Option<String>,
    notes: Option<String>,
    bind: Option<String>,
    host: Option<String>,
    claimed: Option<String>,
    claimed_on: Option<String>,
    #[serde(rename = "claimedAt")]
    claimed_at: Option<String>,
    role: Option<String>,
    container: Option<String>,
    runtime: Option<String>,
    status: Option<String>,
    state: Option<String>,
    #[serde(default, deserialize_with = "optional_decimal")]
    pid: Decimal<u32>,
    #[serde(
        rename = "processStartTicks",
        default,
        deserialize_with = "optional_decimal"
    )]
    start_ticks: Decimal<u64>,
}

#[derive(Debug, Default)]
enum Decimal<T> {
    #[default]
    Absent,
    Valid(T),
    Invalid,
}

impl<T: Copy> Decimal<T> {
    fn value(&self) -> Option<T> {
        match self {
            Self::Valid(number) => Some(*number),
            _ => None,
        }
    }
}

// Harnesses can preserve process identifiers as decimal strings.
fn optional_decimal<'de, D, T>(deserializer: D) -> Result<Decimal<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + FromStr,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Value<T> {
        Integer(T),
        Text(String),
        Invalid(IgnoredAny),
    }

    Ok(match Option::<Value<T>>::deserialize(deserializer)? {
        None => Decimal::Absent,
        Some(Value::Integer(number)) => Decimal::Valid(number),
        Some(Value::Text(text)) => text.trim().parse().map_or(Decimal::Invalid, Decimal::Valid),
        Some(Value::Invalid(_)) => Decimal::Invalid,
    })
}

/// Fields that can establish whether a row might still claim a port, even if
/// the full claim failed to decode.
#[derive(Default, Deserialize)]
pub struct ClaimIdentity {
    #[serde(default, deserialize_with = "optional_decimal")]
    port: Decimal<u16>,
    status: Option<IdentityStatus>,
    state: Option<IdentityStatus>,
    #[serde(default, deserialize_with = "optional_decimal")]
    pid: Decimal<u32>,
    #[serde(
        rename = "processStartTicks",
        default,
        deserialize_with = "optional_decimal"
    )]
    start_ticks: Decimal<u64>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum IdentityStatus {
    Text(String),
    Invalid(IgnoredAny),
}

impl IdentityStatus {
    fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Invalid(_) => None,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Diagnostic {
    pub source: Source,
    pub reason: String,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct ProcessIdentity {
    pub pid: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_ticks: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct Candidate {
    pub source: Source,
    pub port: u16,
    pub project: String,
    pub service: String,
    pub bind: IpAddr,
    pub role: Role,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
    #[serde(serialize_with = "serialize_date")]
    pub claimed: Option<Date>,
    pub source_text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process: Option<ProcessIdentity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process_check_error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct DeadClaim {
    pub source: Source,
    pub port: u16,
    pub project: String,
    pub source_text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process: Option<ProcessIdentity>,
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct LeaseRangeClaim {
    pub source: Source,
    pub port: u16,
    pub project: String,
}

#[derive(Debug, Serialize)]
pub struct UnknownLeaseRangeClaim {
    #[serde(flatten)]
    pub claim: LeaseRangeClaim,
    pub listener_check_error: String,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Registered<'a> {
    pub project: &'a str,
    pub bind: IpAddr,
    /// A lease has no service field.
    pub service: Option<&'a str>,
}

#[derive(Debug, Serialize)]
pub struct Conflict<'a> {
    pub port: u16,
    pub reason: &'static str,
    pub candidates: Vec<Candidate>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub invalid_claimants: Vec<Diagnostic>,
    pub registry: Vec<Registered<'a>>,
}

#[derive(Debug, Default, Serialize)]
pub struct Report<'a> {
    pub permanent_candidates: Vec<Candidate>,
    pub dead_claims: Vec<DeadClaim>,
    pub live_lease_range_claims: Vec<LeaseRangeClaim>,
    pub unknown_lease_range_claims: Vec<UnknownLeaseRangeClaim>,
    pub unparseable: Vec<Diagnostic>,
    pub conflicts: Vec<Conflict<'a>>,
    pub already_registered: Vec<Candidate>,
    pub skipped: Vec<Diagnostic>,
}

/// Parsed rows and diagnostics from an inventory of files.
#[derive(Default)]
pub struct Input {
    records: Vec<(Source, Record)>,
    invalid_claims: Vec<(Diagnostic, ClaimIdentity)>,
    unparseable: Vec<Diagnostic>,
    skipped: Vec<Diagnostic>,
}

impl Input {
    pub fn skip(&mut self, file: &str, reason: impl Into<String>) {
        self.skipped.push(Diagnostic {
            source: Source::file(file),
            reason: reason.into(),
        });
    }

    pub fn file_error(&mut self, file: &str, reason: impl Into<String>) {
        self.record_error(Source::file(file), reason);
    }

    pub fn json_record(&mut self, file: &str, record: Record) {
        self.records.push((Source::entry(file, None, 1), record));
    }

    pub fn json_record_error(
        &mut self,
        file: &str,
        reason: String,
        identity: Option<ClaimIdentity>,
    ) {
        if let Some(identity) = identity.filter(|identity| identity.port.value().is_some()) {
            self.invalid_claim(Source::entry(file, None, 1), reason, identity);
        } else {
            self.file_error(file, reason);
        }
    }

    pub fn parse_toml(&mut self, file: &str, text: &str) {
        let table = match toml::from_str::<Table>(text) {
            Ok(table) => table,
            Err(error) => {
                let source = error.span().map_or_else(
                    || Source::file(file),
                    |span| {
                        let line = text.as_bytes()[..span.start.min(text.len())]
                            .iter()
                            .filter(|&&byte| byte == b'\n')
                            .count()
                            + 1;
                        Source::line(file, line)
                    },
                );
                self.record_error(source, format!("invalid TOML: {}", error.message()));
                return;
            }
        };

        let has_flat = table
            .get("port")
            .is_some_and(|port| !matches!(port, Value::Table(_) | Value::Array(_)));
        let mut flat = Table::new();
        let mut found = false;
        for (key, value) in table {
            match value {
                Value::Array(entries) if matches!(key.as_str(), "port" | "ports") => {
                    found = true;
                    if entries.is_empty() {
                        self.file_error(file, format!("{key} contains no claims"));
                    }
                    for (index, entry) in entries.into_iter().enumerate() {
                        let source = Source::entry(file, Some(&key), index + 1);
                        if let Value::Table(table) = entry {
                            self.toml_record(source, table);
                        } else {
                            self.record_error(source, "expected a claim table");
                        }
                    }
                }
                Value::Table(table) if table.contains_key("port") => {
                    let has_description = DESCRIPTION_FIELDS
                        .iter()
                        .any(|field| table.contains_key(*field));
                    if !has_description
                        && has_flat
                        && (DESCRIPTION_FIELDS.contains(&key.as_str())
                            || OTHER_RECORD_FIELDS.contains(&key.as_str()))
                    {
                        flat.insert(key, Value::Table(table));
                        continue;
                    }

                    found = true;
                    let source = Source::entry(file, Some(&key), 1);
                    if has_description {
                        self.toml_record(source, table);
                    } else {
                        self.skipped.push(Diagnostic {
                            source,
                            reason: format!("table {key:?} has a port but no service, name, purpose, note, or notes"),
                        });
                    }
                }
                value => {
                    flat.insert(key, value);
                }
            }
        }
        if has_flat {
            let source = Source::entry(file, None, 1);
            // The process decoders tolerate malformed identifiers. A table in
            // a flat field is a shape error even for those fields.
            if let Some(field) = ["pid", "processStartTicks"]
                .into_iter()
                .find(|key| flat.get(*key).is_some_and(Value::is_table))
            {
                self.invalid_toml_record(
                    source,
                    Value::Table(flat),
                    format!("invalid claim: {field} must be a decimal integer, optionally quoted"),
                );
            } else {
                self.toml_record(source, flat);
            }
        } else if !found {
            self.file_error(file, "no legacy claims found in TOML");
        }
    }

    fn toml_record(&mut self, source: Source, mut table: Table) {
        for key in ["claimed", "claimed_on", "claimedAt"] {
            if let Some(value) = table.get_mut(key)
                && let Value::Datetime(datetime) = value
            {
                *value = Value::String(datetime.to_string());
            }
        }
        let row = Value::Table(table);
        match row.clone().try_into() {
            Ok(record) => self.records.push((source, record)),
            Err(error) => {
                self.invalid_toml_record(source, row, format!("invalid claim: {}", error.message()))
            }
        }
    }

    fn invalid_toml_record(&mut self, source: Source, row: Value, reason: String) {
        match row.try_into() {
            Ok(identity) => self.invalid_claim(source, reason, identity),
            Err(_) => self.record_error(source, reason),
        }
    }

    pub fn parse_markdown(&mut self, file: &str, text: &str) {
        if text.lines().any(|line| {
            let content = line.trim_start_matches([' ', '\t']);
            content.starts_with("```") || content.starts_with("~~~")
        }) {
            self.report_fenced_markdown(file, text);
            return;
        }

        let mut lines = text.lines().enumerate().peekable();
        let mut found = false;
        while let Some((index, line)) = lines.next() {
            let Some(bullet) = line.strip_prefix("- **") else {
                continue;
            };
            found = true;
            let source = Source::line(file, index + 1);
            let closed = bullet.split_once("**");
            let Some((port, tail)) =
                closed.and_then(|(port, tail)| port.trim().parse().ok().map(|port| (port, tail)))
            else {
                if let Some(port) = unclosed_markdown_port(bullet) {
                    self.invalid_claim(
                        source,
                        "missing closing bold marker on port",
                        ClaimIdentity::recovered_port_only(port),
                    );
                } else if closed.is_some() {
                    self.record_error(source, "invalid port number");
                } else {
                    self.record_error(source, "missing closing bold marker on port");
                }
                continue;
            };
            match markdown_record(port, tail) {
                Ok(mut record) => {
                    if let Some(claimed) = lines
                        .peek()
                        .and_then(|(_, line)| line.trim().strip_prefix("Claimed:"))
                    {
                        record.claimed = Some(claimed.trim().trim_end_matches('.').to_owned());
                        lines.next();
                    }
                    self.records.push((source, record));
                }
                Err(reason) => {
                    self.invalid_claim(source, reason, ClaimIdentity::recovered_port_only(port))
                }
            }
        }
        if !found {
            self.file_error(file, "no legacy port bullets found in Markdown");
        }
    }

    fn report_fenced_markdown(&mut self, file: &str, text: &str) {
        let mut found = false;
        for (index, line) in text.lines().enumerate() {
            let Some(bullet) = line.trim_start_matches([' ', '\t']).strip_prefix("- **") else {
                continue;
            };
            let bullet = bullet.trim_start();
            let number = bullet.strip_prefix('+').unwrap_or(bullet);
            let digits = number.bytes().take_while(u8::is_ascii_digit).count();
            let (port, tail) = number.split_at(digits);
            // Recover a standalone number even when the bold marker or dash is missing.
            if port.is_empty()
                || tail.starts_with(|ch: char| {
                    !ch.is_whitespace() && !matches!(ch, '*' | '—' | '–' | '-')
                })
            {
                continue;
            }
            found = true;
            let source = Source::line(file, index + 1);
            let Ok(port) = port.parse() else {
                self.record_error(source, MARKDOWN_FENCE_REVIEW);
                continue;
            };
            self.invalid_claim(
                source,
                MARKDOWN_FENCE_REVIEW,
                ClaimIdentity::recovered_port_only(port),
            );
        }
        if !found {
            self.file_error(file, MARKDOWN_FENCE_REVIEW);
        }
    }

    fn invalid_claim(
        &mut self,
        source: Source,
        reason: impl Into<String>,
        identity: ClaimIdentity,
    ) {
        self.invalid_claims.push((
            Diagnostic {
                source,
                reason: reason.into(),
            },
            identity,
        ));
    }

    fn record_error(&mut self, source: Source, reason: impl Into<String>) {
        self.unparseable.push(Diagnostic {
            source,
            reason: reason.into(),
        });
    }

    /// Classify a snapshot. For a recorded start time, look up the live process's
    /// start ticks directly so a reused PID is never mistaken for the old holder.
    /// Report lease-range listeners independently of the claim's import category.
    pub fn classify<'a>(
        self,
        registry: &'a Registry,
        lease_range: &RangeInclusive<u16>,
        listeners: &dyn ListenerCheck,
        processes: &dyn ProcessCheck,
        start_ticks: impl Fn(u32) -> Result<Option<u64>, ProbeError>,
    ) -> Report<'a> {
        let mut report = Report {
            unparseable: self.unparseable,
            skipped: self.skipped,
            ..Report::default()
        };
        let mut candidates: BTreeMap<u16, Vec<Candidate>> = BTreeMap::new();
        let mut invalid_by_port: BTreeMap<u16, Vec<Diagnostic>> = BTreeMap::new();
        let mut listener_checks = BTreeMap::new();
        let mut report_invalid = |error: Diagnostic, port: Option<u16>| {
            if let Some(port) = port {
                invalid_by_port.entry(port).or_default().push(error.clone());
            }
            report.unparseable.push(error);
        };
        for (source, record) in self.records {
            let port = record.port;
            let classified = record.classify(source, processes, &start_ticks);
            if lease_range.contains(&port)
                && let Ok(claim) = &classified
            {
                let check = listener_checks
                    .entry(port)
                    .or_insert_with(|| listeners.is_listening(port));
                match check {
                    Ok(true) => report
                        .live_lease_range_claims
                        .push(claim.lease_range_claim()),
                    Ok(false) => {}
                    Err(error) => report
                        .unknown_lease_range_claims
                        .push(UnknownLeaseRangeClaim {
                            claim: claim.lease_range_claim(),
                            listener_check_error: error.to_string(),
                        }),
                }
            }
            match classified {
                Ok(Classified::Candidate(candidate)) => {
                    candidates
                        .entry(candidate.port)
                        .or_default()
                        .push(candidate);
                }
                Ok(Classified::Dead(claim)) => report.dead_claims.push(claim),
                Err(error) => {
                    report_invalid(error, (1..EPHEMERAL_START).contains(&port).then_some(port))
                }
            }
        }
        for (error, identity) in self.invalid_claims {
            report_invalid(error, identity.disputed_port(processes, &start_ticks));
        }
        report.unparseable.sort_by(|a, b| {
            (
                &a.source.file,
                a.source.line,
                &a.source.section,
                a.source.entry,
            )
                .cmp(&(
                    &b.source.file,
                    b.source.line,
                    &b.source.section,
                    b.source.entry,
                ))
        });

        for (&port, claimants) in &invalid_by_port {
            if claimants.len() >= 2 {
                candidates.entry(port).or_default();
            }
        }
        for (port, mut candidates) in candidates {
            let invalid_claimants = invalid_by_port.remove(&port).unwrap_or_default();
            let registered: Vec<Registered<'_>> = registry
                .permanent
                .iter()
                .filter(|entry| entry.port == port)
                .map(|entry| Registered {
                    project: &entry.project,
                    bind: entry.bind,
                    service: Some(&entry.service),
                })
                .chain(
                    registry
                        .lease
                        .iter()
                        .filter(|entry| entry.port == port)
                        .map(|entry| Registered {
                            project: &entry.project,
                            bind: entry.bind,
                            service: None,
                        }),
                )
                .collect();
            let reason = match (
                invalid_claimants.is_empty(),
                candidates.as_slice(),
                registered.as_slice(),
            ) {
                (false, _, _) => {
                    "multiple legacy claims for the same port number include an invalid claimant"
                }
                (_, [_, _, ..], _) => "multiple legacy candidates claim the same port number",
                (_, _, []) => {
                    report.permanent_candidates.append(&mut candidates);
                    continue;
                }
                (_, [candidate], [entry])
                    if entry.project == candidate.project
                        && entry.service == Some(candidate.service.as_str()) =>
                {
                    report.already_registered.append(&mut candidates);
                    continue;
                }
                _ => "port already registered to a different or ambiguous allocation",
            };
            report.conflicts.push(Conflict {
                port,
                reason,
                candidates,
                invalid_claimants,
                registry: registered,
            });
        }

        report
    }
}

enum Classified {
    Candidate(Candidate),
    Dead(DeadClaim),
}

impl Classified {
    fn lease_range_claim(&self) -> LeaseRangeClaim {
        let (source, port, project) = match self {
            Self::Candidate(claim) => (&claim.source, claim.port, &claim.project),
            Self::Dead(claim) => (&claim.source, claim.port, &claim.project),
        };
        LeaseRangeClaim {
            source: source.clone(),
            port,
            project: project.clone(),
        }
    }
}

impl Record {
    fn classify(
        self,
        source: Source,
        processes: &dyn ProcessCheck,
        start_ticks: &impl Fn(u32) -> Result<Option<u64>, ProbeError>,
    ) -> Result<Classified, Diagnostic> {
        let legacy_project = self.project.unwrap_or_else(|| {
            Path::new(&source.file)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or(&source.file)
                .to_owned()
        });
        let project_path = legacy_project
            .contains('/')
            .then_some(legacy_project.as_str());
        let classify = || -> Result<Classified, String> {
            let port = self.port;
            if port == 0 {
                return Err("port must be in 1–65535".into());
            }
            let mut source_text = [
                &self.service,
                &self.name,
                &self.purpose,
                &self.note,
                &self.notes,
                &self.role,
                &self.container,
                &self.runtime,
            ]
            .into_iter()
            .filter_map(Option::as_deref)
            .collect::<Vec<_>>()
            .join(" ");
            let process = ProcessIdentity::from_fields(&self.pid, &self.start_ticks);
            let mut process_check_error = process_field_note(&self.pid, &self.start_ticks);
            match dead_reason(
                port,
                [self.status.as_deref(), self.state.as_deref()],
                process,
                processes,
                start_ticks,
            ) {
                Ok(Some(mut reason)) => {
                    if let Some(note) = process_check_error {
                        reason = format!("{reason} · {note}");
                    }
                    return Ok(Classified::Dead(DeadClaim {
                        source: source.clone(),
                        port,
                        project: legacy_project.clone(),
                        source_text,
                        process,
                        reason,
                    }));
                }
                Ok(None) => {}
                Err(error) => {
                    let note = match process_check_error {
                        Some(note) => format!("{note} · {error}"),
                        None => error.to_string(),
                    };
                    process_check_error = Some(note);
                }
            }
            if matches!(self.pid, Decimal::Absent) && self.start_ticks.value().is_some() {
                return Err("process start ticks require a PID".into());
            }
            if process.is_some_and(|identity| identity.pid == 0) {
                return Err("PID must be positive".into());
            }

            let role = match self.role.as_deref() {
                Some(role) if role.eq_ignore_ascii_case("app") => Role::App,
                Some(role) if role.eq_ignore_ascii_case("service") => Role::Service,
                _ if explicitly_shared(&source_text) => Role::Service,
                _ => Role::App,
            };
            let project = if let Some(path) = project_path {
                if !source_text.is_empty() {
                    source_text.push(' ');
                }
                source_text.push_str(&format!("project = {path:?}"));
                path.rsplit('/')
                    .find(|part| !matches!(*part, "" | "."))
                    .unwrap_or_default()
            } else {
                &legacy_project
            };
            let service = [self.service, self.name, self.purpose, self.note, self.notes]
                .into_iter()
                .flatten()
                .find(|value| !value.trim().is_empty())
                .ok_or_else(|| "claim has no service, name, purpose, or note".to_owned())?;
            validate_permanent_fields(
                Entry {
                    tier: Tier::Permanent,
                    index: 0,
                    port: port.into(),
                },
                project,
                &service,
                "legacy import",
                role,
                self.container.as_deref().filter(|_| role == Role::Service),
                None,
            )
            .map_err(|error| format!("{error:#}"))?;
            let bind = match self.bind.as_deref().or(self.host.as_deref()) {
                None => DEFAULT_BIND,
                Some(value) if value.trim().eq_ignore_ascii_case("localhost") => DEFAULT_BIND,
                Some(value) => value
                    .trim()
                    .parse()
                    .map_err(|_| format!("invalid bind address {value:?}"))?,
            };
            let claimed = self
                .claimed
                .or(self.claimed_on)
                .or(self.claimed_at)
                .as_deref()
                .map(parse_date)
                .transpose()?;
            Ok(Classified::Candidate(Candidate {
                source: source.clone(),
                port,
                project: project.to_owned(),
                service,
                bind,
                role,
                container: self.container,
                claimed,
                source_text,
                process,
                process_check_error,
            }))
        };
        classify().map_err(|reason| Diagnostic {
            source,
            reason: match project_path {
                Some(path) => format!("{reason} (legacy project {path:?})"),
                None => reason,
            },
        })
    }
}

impl ClaimIdentity {
    fn recovered_port_only(port: u16) -> Self {
        Self {
            port: Decimal::Valid(port),
            ..Self::default()
        }
    }

    /// Recover a port and explicit release evidence without a process identity.
    pub fn recovered_from_port<'a>(port: u16, statuses: impl IntoIterator<Item = &'a str>) -> Self {
        Self {
            status: release_marker(statuses).map(|status| IdentityStatus::Text(status.to_owned())),
            ..Self::recovered_port_only(port)
        }
    }

    fn disputed_port(
        &self,
        processes: &dyn ProcessCheck,
        start_ticks: &impl Fn(u32) -> Result<Option<u64>, ProbeError>,
    ) -> Option<u16> {
        let port = self
            .port
            .value()
            .filter(|port| (1..EPHEMERAL_START).contains(port))?;
        let status = [self.status.as_ref(), self.state.as_ref()]
            .map(|field| field.and_then(IdentityStatus::text));
        let process = ProcessIdentity::from_fields(&self.pid, &self.start_ticks);
        match dead_reason(port, status, process, processes, start_ticks) {
            Ok(Some(_)) => None,
            Ok(None) | Err(_) => Some(port),
        }
    }
}

fn process_field_note(pid: &Decimal<u32>, start_ticks: &Decimal<u64>) -> Option<String> {
    let fields = match (
        matches!(pid, Decimal::Invalid),
        matches!(start_ticks, Decimal::Invalid),
    ) {
        (false, false) => return None,
        (true, false) => "pid",
        (false, true) => "processStartTicks",
        (true, true) => "pid and processStartTicks",
    };
    Some(format!(
        "ignored {fields} (expected a decimal integer within range)"
    ))
}

fn dead_reason(
    port: u16,
    status: [Option<&str>; 2],
    process: Option<ProcessIdentity>,
    processes: &dyn ProcessCheck,
    start_ticks: &impl Fn(u32) -> Result<Option<u64>, ProbeError>,
) -> Result<Option<String>, ProbeError> {
    if let Some(status) = release_marker(status.into_iter().flatten()) {
        Ok(Some(format!("marked released ({status})")))
    } else if port >= EPHEMERAL_START {
        Ok(Some(format!("port is at or above {EPHEMERAL_START}")))
    } else if let Some(identity) = process.filter(|identity| identity.pid != 0) {
        identity.dead_reason(processes, start_ticks)
    } else {
        Ok(None)
    }
}

fn release_marker<'a>(statuses: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    statuses.into_iter().map(str::trim_start).find(|status| {
        status
            .split_at_checked(RELEASED.len())
            .is_some_and(|(word, tail)| {
                word.eq_ignore_ascii_case(RELEASED)
                    && (!tail.starts_with(char::is_alphanumeric)
                        || (tail.len() == 10
                            && tail.as_bytes()[4] == b'-'
                            && tail.as_bytes()[7] == b'-'
                            && parse_date(tail).is_ok()))
            })
    })
}

impl ProcessIdentity {
    fn from_fields(pid: &Decimal<u32>, start_ticks: &Decimal<u64>) -> Option<Self> {
        pid.value().map(|pid| Self {
            pid,
            start_ticks: start_ticks.value(),
        })
    }

    fn dead_reason(
        self,
        processes: &dyn ProcessCheck,
        start_ticks: &impl Fn(u32) -> Result<Option<u64>, ProbeError>,
    ) -> Result<Option<String>, ProbeError> {
        let pid = self.pid;
        if let Some(recorded) = self.start_ticks {
            return Ok(match start_ticks(pid)? {
                Some(actual) if actual == recorded => None,
                Some(actual) => Some(format!(
                    "PID {pid} was reused (recorded start ticks {recorded}, live start ticks {actual})"
                )),
                None => Some(format!("PID {pid} is no longer live")),
            });
        }
        Ok((!processes.is_alive(pid)?).then(|| format!("PID {pid} is no longer live")))
    }
}

fn unclosed_markdown_port(bullet: &str) -> Option<u16> {
    let bullet = bullet.trim_start();
    let digits = bullet.bytes().take_while(u8::is_ascii_digit).count();
    markdown_description(&bullet[digits..])?;
    bullet[..digits].parse().ok()
}

fn markdown_description(tail: &str) -> Option<&str> {
    tail.trim_start()
        .strip_prefix(['—', '–', '-'])
        .map(str::trim)
}

fn markdown_record(port: u16, tail: &str) -> Result<Record, &'static str> {
    let description = markdown_description(tail).ok_or("expected a dash after the port number")?;
    let name = description
        .split_once('`')
        .and_then(|(_, tail)| tail.split_once('`'))
        .map(|(name, _)| name)
        .filter(|name| !name.trim().is_empty())
        .ok_or("missing service name in backticks")?;
    Ok(Record {
        port,
        name: Some(name.to_owned()),
        notes: Some(description.to_owned()),
        ..Record::default()
    })
}

fn explicitly_shared(text: &str) -> bool {
    let mut words = text
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty());
    while let Some(word) = words.next() {
        if word.eq_ignore_ascii_case("shared")
            && let Some(next) = words.clone().next()
            && [
                "service",
                "database",
                "cache",
                "container",
                "daemon",
                "broker",
            ]
            .iter()
            .any(|kind| next.eq_ignore_ascii_case(kind))
        {
            return true;
        }
    }
    false
}

fn parse_date(value: &str) -> Result<Date, String> {
    let text = value.trim();
    Date::parse(text, &Iso8601::DATE)
        .ok()
        .filter(|date| date.to_string() == text)
        .or_else(|| {
            OffsetDateTime::parse(text, &Rfc3339)
                .ok()
                .map(OffsetDateTime::date)
        })
        .or_else(|| {
            PrimitiveDateTime::parse(text, &Iso8601::DEFAULT)
                .ok()
                .map(PrimitiveDateTime::date)
        })
        .filter(|date| REGISTRY_YEARS.contains(&date.year()))
        .ok_or_else(|| format!("invalid claimed date {value:?}"))
}

fn serialize_date<S: Serializer>(date: &Option<Date>, serializer: S) -> Result<S::Ok, S::Error> {
    date.map(|date| date.to_string()).serialize(serializer)
}

#[cfg(test)]
mod tests {
    use super::release_marker;

    #[test]
    fn release_marker_requires_a_word_boundary() {
        for status in [
            "released",
            "Released 2026-11-01",
            "released2026-11-01",
            "released:",
            "\t RELEASED",
        ] {
            assert_eq!(
                release_marker([status]),
                Some(status.trim_start()),
                "{status:?}"
            );
        }
        for status in [
            "releasedBuilds",
            "ReleasedBuilds",
            "released2",
            "released2026-02-31",
            "released2026-11-01x",
            "releasedé",
            "pending release",
            "",
        ] {
            assert_eq!(release_marker([status]), None, "{status:?}");
        }
    }
}
