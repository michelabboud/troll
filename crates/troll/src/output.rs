use std::{
    io::{self, Write},
    net::IpAddr,
};

use serde::{Serialize, Serializer};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use troll_core::{Lease, LeaseState, Permanent};
use troll_probe::{Classification, Kind, Listener};

use crate::error::CliError;

pub const SCHEMA: u32 = 1;

#[derive(Serialize)]
pub struct ClaimOutput {
    pub schema: u32,
    #[serde(flatten)]
    pub entry: Permanent,
}

#[derive(Serialize)]
pub struct LeaseOutput {
    pub schema: u32,
    #[serde(flatten)]
    pub entry: Lease,
}

#[derive(Serialize)]
pub struct RenewOutput {
    pub schema: u32,
    #[serde(flatten)]
    pub entry: Lease,
}

#[derive(Serialize)]
pub struct ReleaseOutput {
    pub schema: u32,
    #[serde(flatten)]
    pub entry: ReleasedEntry,
}

#[derive(Serialize)]
#[serde(tag = "tier", rename_all = "lowercase")]
pub enum ReleasedEntry {
    Permanent(Permanent),
    Lease(Lease),
}

#[derive(Serialize)]
pub struct CheckOutput {
    pub schema: u32,
    pub port: u16,
    pub verdict: &'static str,
    pub permanent: Vec<Permanent>,
    pub lease: Vec<Lease>,
    pub listeners: Vec<ListenerOutput>,
}

#[derive(Serialize)]
pub struct ListOutput {
    pub schema: u32,
    pub complete: bool,
    pub skipped_rows: usize,
    pub services: Vec<PermanentRow>,
    pub apps: Vec<PermanentRow>,
    pub leases: Vec<LeaseRow>,
    pub unregistered: Vec<ListenerOutput>,
}

#[derive(Serialize)]
pub struct PermanentRow {
    #[serde(flatten)]
    pub entry: Permanent,
    pub status: &'static str,
    pub listeners: Vec<ListenerOutput>,
}

#[derive(Serialize)]
pub struct LeaseRow {
    #[serde(flatten)]
    pub entry: Lease,
    pub status: &'static str,
    pub state: &'static str,
    pub listeners: Vec<ListenerOutput>,
}

#[derive(Clone, Serialize)]
pub struct ListenerOutput {
    pub port: u16,
    pub bind: IpAddr,
    pub project: Option<String>,
    #[serde(serialize_with = "serialize_kind")]
    pub kind: Kind,
    pub owners: Vec<OwnerOutput>,
}

impl ListenerOutput {
    pub fn new(listener: Listener, classification: Classification) -> Self {
        Self {
            port: listener.port,
            bind: listener.addr,
            project: classification.project,
            kind: classification.kind,
            owners: listener
                .owners
                .into_iter()
                .map(|owner| OwnerOutput {
                    pid: owner.pid,
                    name: owner.name,
                })
                .collect(),
        }
    }
}

#[derive(Clone, Serialize)]
pub struct OwnerOutput {
    pub pid: u32,
    pub name: Option<String>,
}

#[derive(Serialize)]
pub struct SweepOutput {
    pub schema: u32,
    pub dry_run: bool,
    pub removed: Vec<Lease>,
    pub kept_overdue: Vec<Lease>,
    pub kept_unknown: Vec<Lease>,
}

pub fn write<T: Serialize>(
    json: bool,
    value: &T,
    human: impl FnOnce(&mut dyn Write) -> Result<(), CliError>,
) -> Result<(), CliError> {
    let mut out = io::stdout().lock();
    if json {
        // Encode before writing so a serialization error can still return one
        // valid JSON error object.
        let line = serde_json::to_vec(value).map_err(CliError::Json)?;
        out.write_all(&line)?;
        writeln!(out)?;
    } else {
        human(&mut out)?;
    }
    out.flush()?;
    Ok(())
}

pub fn write_listener_scan_warning(out: &mut dyn Write, skipped_rows: usize) -> io::Result<()> {
    if skipped_rows != 0 {
        writeln!(
            out,
            "Warning: listener scan skipped {skipped_rows} malformed rows. Results are incomplete."
        )?;
    }
    Ok(())
}

// Diagnostics must not interrupt child waiting or lease release if stderr closes.
pub fn stderr_json(value: &impl Serialize) {
    if let Ok(mut line) = serde_json::to_vec(value) {
        line.push(b'\n');
        let _ = io::stderr().lock().write_all(&line);
    }
}

pub fn timestamp(time: OffsetDateTime) -> Result<String, CliError> {
    Ok(time.format(&Rfc3339)?)
}

pub fn lease_state_name(state: LeaseState) -> &'static str {
    match state {
        LeaseState::Active => "active",
        LeaseState::Overdue => "overdue",
        LeaseState::Reclaimable => "reclaimable",
        LeaseState::Unknown => "unknown",
    }
}

pub fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Ours => "ours",
        Kind::System => "system",
        Kind::ThirdParty => "third-party",
        Kind::Unknown => "unknown",
    }
}

fn serialize_kind<S: Serializer>(kind: &Kind, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(kind_name(*kind))
}
