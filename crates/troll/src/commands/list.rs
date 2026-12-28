use time::OffsetDateTime;
use troll_core::{Protocol, Registry, Role, SilentEntry, drift_with_protocols};
use troll_probe::{Kind, ListenerProbe};

use super::{Context, inspect};
use crate::{
    error::CliError,
    output::{self, DriftOutput, ListenerOutput, SCHEMA, TaggedSilentEntry, format_port},
};

pub(crate) fn build_drift(
    context: &Context,
    kind: Option<Kind>,
    role: Option<Role>,
    protocol: Option<Protocol>,
    include_ephemeral_udp: bool,
) -> Result<DriftOutput, CliError> {
    let registry = context.store.load()?;
    let probe = context.probe()?;
    let (scan, incomplete) = probe.discovery()?;
    let listeners = inspect::observe(context, probe, scan.listeners, None, protocol)?;
    Ok(assemble_drift(
        context,
        &registry,
        &listeners,
        scan.skipped_rows,
        &incomplete,
        OffsetDateTime::now_utc(),
        kind,
        role,
        protocol,
        include_ephemeral_udp,
    ))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn assemble_drift(
    context: &Context,
    registry: &Registry,
    listeners: &[ListenerOutput],
    skipped_rows: usize,
    incomplete: &[Protocol],
    now: OffsetDateTime,
    kind: Option<Kind>,
    role: Option<Role>,
    protocol: Option<Protocol>,
    include_ephemeral_udp: bool,
) -> DriftOutput {
    let sockets: Vec<_> = listeners
        .iter()
        .map(|s| (s.port, s.protocol, s.bind))
        .collect();
    let mut report = drift_with_protocols(registry, &sockets, now);
    report.claimed_silent.retain(|entry| match entry {
        SilentEntry::Permanent(e) => {
            !incomplete.contains(&e.protocol)
                && protocol.is_none_or(|p| p == e.protocol)
                && role.is_none_or(|r| r == e.role)
        }
        SilentEntry::Lease(e) => {
            !incomplete.contains(&e.protocol) && protocol.is_none_or(|p| p == e.protocol)
        }
    });
    report
        .leases_expiring
        .retain(|e| protocol.is_none_or(|p| p == e.protocol));
    report
        .zone_conflicts
        .retain(|c| protocol.is_none_or(|p| p == c.protocol));
    let unclaimed = listeners
        .iter()
        .filter(|s| {
            report
                .listening_unclaimed_sockets
                .contains(&(s.port, s.protocol, s.bind))
                && kind.is_none_or(|k| k == s.kind)
                && !inspect::hide_ephemeral_udp(
                    s.port,
                    s.protocol,
                    context.ephemeral_range.as_ref(),
                    include_ephemeral_udp,
                )
        })
        .cloned()
        .collect::<Vec<_>>();
    let mut counts = report.counts();
    counts.listening_unclaimed = unclaimed.len();
    DriftOutput {
        schema: SCHEMA,
        complete: skipped_rows == 0 && incomplete.is_empty(),
        incomplete_protocols: incomplete.to_vec(),
        skipped_rows,
        listening_unclaimed: unclaimed,
        claimed_silent: report.claimed_silent.into_iter().map(Into::into).collect(),
        leases_expiring: report.leases_expiring.into_iter().map(Into::into).collect(),
        zone_conflicts: report.zone_conflicts,
        counts,
    }
}

pub(super) fn run(
    context: &Context,
    kind: Option<Kind>,
    role: Option<Role>,
    protocol: Option<Protocol>,
    include_ephemeral_udp: bool,
    json: bool,
    style: crate::style::Style,
) -> Result<(), CliError> {
    let result = build_drift(context, kind, role, protocol, include_ephemeral_udp)?;
    output::write(json, &result, |out| {
        output::write_listener_scan_warning(
            out,
            result.skipped_rows,
            &result.incomplete_protocols,
        )?;
        writeln!(out, "{}", style.heading("Listening but unclaimed"))?;
        for s in &result.listening_unclaimed {
            writeln!(
                out,
                "  {} {} ({})",
                style.accent(&format_port(s.port, s.protocol)),
                style.dim(&s.bind.to_string()),
                output::kind_name(s.kind)
            )?;
        }
        writeln!(out, "\n{}", style.heading("Claimed but silent"))?;
        for e in &result.claimed_silent {
            match e {
                TaggedSilentEntry::Permanent(claim) => {
                    let e = &claim.entry;
                    write!(
                        out,
                        "  {} {} {} (permanent)  {}",
                        style.accent(&format_port(e.port, e.protocol)),
                        style.dim(&e.bind.to_string()),
                        crate::style::display(&e.project),
                        style.dim(&format!("tag {}", claim.tag))
                    )?;
                    if let Some(link) = &claim.link {
                        write!(out, "  {}", style.accent(link))?;
                    }
                    writeln!(out)?;
                }
                TaggedSilentEntry::Lease(lease) => {
                    let e = &lease.entry;
                    writeln!(
                        out,
                        "  {} {} {} (lease)  {}",
                        style.accent(&format_port(e.port, e.protocol)),
                        style.dim(&e.bind.to_string()),
                        crate::style::display(&e.project),
                        style.dim(&format!("tag {}", lease.tag))
                    )?;
                }
            }
        }
        writeln!(out, "\n{}", style.heading("Leases expiring within 2 hours"))?;
        for lease in &result.leases_expiring {
            let e = &lease.entry;
            writeln!(
                out,
                "  {} {} {} until {}  {}",
                style.accent(&format_port(e.port, e.protocol)),
                style.dim(&e.bind.to_string()),
                crate::style::display(&e.project),
                output::timestamp(e.expires_at)?,
                style.dim(&format!("tag {}", lease.tag))
            )?;
        }
        writeln!(out, "\n{}", style.heading("Zone conflicts"))?;
        for conflict in &result.zone_conflicts {
            writeln!(out, "  {conflict}")?;
        }
        Ok(())
    })
}
