use serde::Serialize;
use time::OffsetDateTime;
use troll_core::{DriftCounts, Lease, Role, SilentEntry, ZoneConflict, drift};
use troll_probe::{Kind, ListenerProbe};

use super::{Context, inspect};
use crate::{
    error::CliError,
    output::{self, ListenerOutput, SCHEMA},
};

#[derive(Serialize)]
pub(crate) struct DriftOutput {
    schema: u32,
    complete: bool,
    skipped_rows: usize,
    listening_unclaimed: Vec<ListenerOutput>,
    claimed_silent: Vec<SilentEntry>,
    leases_expiring: Vec<Lease>,
    zone_conflicts: Vec<ZoneConflict>,
    counts: DriftCounts,
}

pub(crate) fn build_drift(
    context: &Context,
    kind: Option<Kind>,
    role: Option<Role>,
) -> Result<DriftOutput, CliError> {
    let registry = context.store.load()?;
    let probe = context.probe()?;
    let scan = probe.report()?;
    let listeners = inspect::observe(context, probe, scan.listeners, None)?;
    let pairs: Vec<_> = listeners.iter().map(|s| (s.port, s.bind)).collect();
    let mut report = drift(&registry, &pairs, OffsetDateTime::now_utc());
    report.claimed_silent.retain(|entry| match entry {
        SilentEntry::Permanent(e) => role.is_none_or(|r| r == e.role),
        SilentEntry::Lease(_) => true,
    });
    let unclaimed = listeners
        .into_iter()
        .filter(|s| {
            report.listening_unclaimed.contains(&(s.port, s.bind))
                && kind.is_none_or(|k| k == s.kind)
        })
        .collect::<Vec<_>>();
    let mut counts = report.counts();
    counts.listening_unclaimed = unclaimed.len();
    Ok(DriftOutput {
        schema: SCHEMA,
        complete: scan.skipped_rows == 0,
        skipped_rows: scan.skipped_rows,
        listening_unclaimed: unclaimed,
        claimed_silent: report.claimed_silent,
        leases_expiring: report.leases_expiring,
        zone_conflicts: report.zone_conflicts,
        counts,
    })
}

pub(super) fn run(
    context: &Context,
    kind: Option<Kind>,
    role: Option<Role>,
    json: bool,
) -> Result<(), CliError> {
    let result = build_drift(context, kind, role)?;
    output::write(json, &result, |out| {
        output::write_listener_scan_warning(out, result.skipped_rows)?;
        writeln!(out, "Listening but unclaimed")?;
        for s in &result.listening_unclaimed {
            writeln!(
                out,
                "  {} {} ({})",
                s.port,
                s.bind,
                output::kind_name(s.kind)
            )?;
        }
        writeln!(out, "\nClaimed but silent")?;
        for e in &result.claimed_silent {
            match e {
                SilentEntry::Permanent(e) => {
                    writeln!(out, "  {} {} {} (permanent)", e.port, e.bind, e.project)?
                }
                SilentEntry::Lease(e) => {
                    writeln!(out, "  {} {} {} (lease)", e.port, e.bind, e.project)?
                }
            }
        }
        writeln!(out, "\nLeases expiring within 2 hours")?;
        for e in &result.leases_expiring {
            writeln!(
                out,
                "  {} {} {} until {}",
                e.port,
                e.bind,
                e.project,
                output::timestamp(e.expires_at)?
            )?;
        }
        writeln!(out, "\nZone conflicts")?;
        for conflict in &result.zone_conflicts {
            writeln!(out, "  {conflict}")?;
        }
        Ok(())
    })
}
