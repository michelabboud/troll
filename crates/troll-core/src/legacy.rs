//! Parse and classify legacy claims without filesystem or platform access.

use std::{collections::BTreeMap, net::IpAddr, path::Path, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::IgnoredAny};
use time::{
    Date, OffsetDateTime, PrimitiveDateTime,
    format_description::well_known::{Iso8601, Rfc3339},
};
use toml::{Table, Value};

use crate::{
    DEFAULT_BIND, Entry, ProbeError, ProcessCheck, Registry, Role, Tier,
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
const MARKDOWN_TAB_WIDTH: usize = 4;
const MAX_FENCE_INDENT: usize = 3;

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
        let mut lines = text.lines().enumerate().peekable();
        let mut found = false;
        let mut block: Option<MarkdownBlock> = None;
        let mut list_indent = None;
        let mut after_blank = false;
        while let Some((index, line)) = lines.next() {
            let (indent, content) = markdown_indent(line, 0);
            if content.trim_end().is_empty() {
                after_blank = true;
                continue;
            }
            let follows_blank = std::mem::take(&mut after_blank);
            if let Some(open) = block {
                if open.closes(content, indent) {
                    block = None;
                    if indent == 0 && follows_blank {
                        list_indent = None;
                    }
                    continue;
                }
                if open.contains(indent) {
                    continue;
                }
                // Process the first line outside the block normally.
            }
            let list_marker = markdown_list_content(content, indent);
            if indent == 0 && (list_marker.is_some() || follows_blank) {
                list_indent = list_marker.map(|(content_indent, _)| content_indent);
            }
            let (fence_list_indent, fence_content) = match list_marker {
                Some((content_indent, item_content)) => (Some(content_indent), item_content),
                None => (list_indent.filter(|&start| indent >= start), content),
            };
            block = MarkdownBlock::open(fence_content, indent, fence_list_indent);
            if block.is_some() {
                continue;
            }
            let Some(bullet) = line.strip_prefix("- **") else {
                continue;
            };
            found = true;
            let source = Source::line(file, index + 1);
            let closed = bullet.split_once("**");
            let Some((port, tail)) =
                closed.and_then(|(port, tail)| port.trim().parse().ok().map(|port| (port, tail)))
            else {
                if let Some((port, description)) = unclosed_markdown_port(bullet) {
                    self.invalid_claim(
                        source,
                        "missing closing bold marker on port",
                        ClaimIdentity::recovered_from_port(port, [description]),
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
                Err(reason) => self.invalid_claim(
                    source,
                    reason,
                    ClaimIdentity {
                        port: Decimal::Valid(port),
                        ..ClaimIdentity::default()
                    },
                ),
            }
        }
        if !found {
            self.file_error(file, "no legacy port bullets found in Markdown");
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
    pub fn classify<'a>(
        self,
        registry: &'a Registry,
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
        let mut report_invalid = |error: Diagnostic, port: Option<u16>| {
            if let Some(port) = port {
                invalid_by_port.entry(port).or_default().push(error.clone());
            }
            report.unparseable.push(error);
        };
        for (source, record) in self.records {
            let port = record.port;
            match record.classify(source, processes, &start_ticks) {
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
    /// Recover a port and explicit release evidence without a process identity.
    pub fn recovered_from_port<'a>(port: u16, statuses: impl IntoIterator<Item = &'a str>) -> Self {
        Self {
            port: Decimal::Valid(port),
            status: release_marker(statuses).map(|status| IdentityStatus::Text(status.to_owned())),
            ..Self::default()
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
            .get(..RELEASED.len())
            .is_some_and(|word| word.eq_ignore_ascii_case(RELEASED))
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

#[derive(Clone, Copy)]
enum MarkdownBlockKind {
    TopLevelFence,
    ListFence { content_indent: usize },
    IndentedCode,
}

#[derive(Clone, Copy)]
struct MarkdownBlock {
    marker: u8,
    length: usize,
    max_closer_indent: usize,
    kind: MarkdownBlockKind,
}

impl MarkdownBlock {
    fn open(line: &str, indent: usize, list_indent: Option<usize>) -> Option<Self> {
        let (marker, length) = markdown_fence_marker(line)?;
        let (kind, max_closer_indent) = match list_indent {
            Some(content_indent) => (
                MarkdownBlockKind::ListFence { content_indent },
                indent + MAX_FENCE_INDENT,
            ),
            None if indent <= MAX_FENCE_INDENT => {
                (MarkdownBlockKind::TopLevelFence, MAX_FENCE_INDENT)
            }
            // Preserve marker handling for legacy examples inside indented code.
            None => (MarkdownBlockKind::IndentedCode, indent + MAX_FENCE_INDENT),
        };
        Some(Self {
            marker,
            length,
            max_closer_indent,
            kind,
        })
    }

    fn closes(self, line: &str, indent: usize) -> bool {
        indent <= self.max_closer_indent
            && markdown_fence_marker(line).is_some_and(|(marker, length)| {
                marker == self.marker && length >= self.length && line[length..].trim().is_empty()
            })
    }

    fn contains(self, indent: usize) -> bool {
        match self.kind {
            MarkdownBlockKind::TopLevelFence => true,
            MarkdownBlockKind::ListFence { content_indent } => indent >= content_indent,
            MarkdownBlockKind::IndentedCode => indent > MAX_FENCE_INDENT,
        }
    }
}

fn markdown_fence_marker(line: &str) -> Option<(u8, usize)> {
    const MIN_MARKER_LENGTH: usize = 3;

    let marker = *line.as_bytes().first()?;
    if !matches!(marker, b'`' | b'~') {
        return None;
    }
    let length = line.bytes().take_while(|&byte| byte == marker).count();
    (length >= MIN_MARKER_LENGTH).then_some((marker, length))
}

fn markdown_indent(line: &str, start: usize) -> (usize, &str) {
    let content = line.trim_start_matches([' ', '\t']);
    let indent = line[..line.len() - content.len()]
        .bytes()
        .fold(start, |indent, byte| {
            if byte == b'\t' {
                indent + MARKDOWN_TAB_WIDTH - indent % MARKDOWN_TAB_WIDTH
            } else {
                indent + 1
            }
        });
    (indent, content)
}

fn markdown_list_content(line: &str, indent: usize) -> Option<(usize, &str)> {
    const MAX_ORDERED_MARKER_DIGITS: usize = 9;

    let marker_len = match *line.as_bytes().first()? {
        b'-' | b'+' | b'*' => 1,
        b'0'..=b'9' => {
            let digits = line.bytes().take_while(u8::is_ascii_digit).count();
            if digits > MAX_ORDERED_MARKER_DIGITS
                || !matches!(line.as_bytes().get(digits), Some(b'.' | b')'))
            {
                return None;
            }
            digits + 1
        }
        _ => return None,
    };
    let marker_end = indent + marker_len;
    let (content_indent, content) = markdown_indent(&line[marker_len..], marker_end);
    (content_indent > marker_end).then_some((content_indent, content))
}

fn unclosed_markdown_port(bullet: &str) -> Option<(u16, &str)> {
    let bullet = bullet.trim_start();
    let digits = bullet.bytes().take_while(u8::is_ascii_digit).count();
    let port = bullet[..digits].parse().ok()?;
    Some((port, markdown_description(&bullet[digits..])?))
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
