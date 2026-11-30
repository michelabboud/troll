use std::{env, io::Write};

use time::{OffsetDateTime, SignedDuration};
use troll_core::{ClaimRequest, Lease, LeaseRequest, Released, SystemClock};

use crate::{
    cli::{ClaimArgs, LeaseArgs},
    error::CliError,
    output::{
        self, ClaimOutput, LeaseOutput, ReleaseOutput, ReleasedEntry, RenewOutput, SCHEMA,
        SweepOutput,
    },
};

use super::Context;

pub(super) fn holder() -> String {
    env::var("TROLL_HOLDER")
        .ok()
        .filter(|value| !value.is_empty())
        .or_else(|| env::var("USER").ok().filter(|value| !value.is_empty()))
        .unwrap_or_else(|| "unknown".into())
}

pub(crate) fn build_claim(context: &Context, args: ClaimArgs) -> Result<ClaimOutput, CliError> {
    let request = ClaimRequest {
        port: args.port,
        bind: args.bind,
        project: args.project,
        service: args.service,
        claimed_by: holder(),
        role: args.role.into(),
        container: args.container,
        used_by: args.used_by,
    };
    context.ensure_registry_home()?;
    let entry = troll_core::claim(&context.store, &SystemClock, request)?;
    Ok(ClaimOutput {
        schema: SCHEMA,
        entry,
    })
}

pub(super) fn claim(context: &Context, args: ClaimArgs, json: bool) -> Result<(), CliError> {
    let result = build_claim(context, args)?;
    output::write(json, &result, |out| {
        let entry = &result.entry;
        writeln!(
            out,
            "Claimed port {} ({}) for {}.",
            entry.port, entry.bind, entry.project
        )?;
        Ok(())
    })
}

pub(crate) fn build_lease(context: &Context, args: LeaseArgs) -> Result<LeaseOutput, CliError> {
    context.require_ephemeral_range()?;
    let probe = context.probe()?;
    let request = LeaseRequest {
        project: args.project,
        purpose: args.purpose,
        holder: holder(),
        holder_pid: args.pid,
        duration: args.duration,
        bind: args.bind,
    };
    context.ensure_registry_home()?;
    let entry = troll_core::lease(
        &context.store,
        &context.config.policy,
        probe,
        &SystemClock,
        request,
    )?;
    Ok(LeaseOutput {
        schema: SCHEMA,
        entry,
    })
}

pub(super) fn lease(context: &Context, args: LeaseArgs, json: bool) -> Result<(), CliError> {
    let result = build_lease(context, args)?;
    output::write(json, &result, |out| {
        writeln!(out, "{}", result.entry.port)?;
        Ok(())
    })
}

pub(crate) fn build_renew(
    context: &Context,
    port: u16,
    duration: Option<SignedDuration>,
    expected_leased_at: Option<OffsetDateTime>,
) -> Result<RenewOutput, CliError> {
    context.ensure_registry_home()?;
    let entry = troll_core::renew(
        &context.store,
        &context.config.policy,
        &SystemClock,
        port,
        None,
        duration,
        expected_leased_at,
    )?;
    Ok(RenewOutput {
        schema: SCHEMA,
        entry,
    })
}

pub(super) fn renew(
    context: &Context,
    port: u16,
    duration: Option<SignedDuration>,
    expected_leased_at: Option<OffsetDateTime>,
    json: bool,
) -> Result<(), CliError> {
    let result = build_renew(context, port, duration, expected_leased_at)?;
    output::write(json, &result, |out| {
        let expiry = output::timestamp(result.entry.expires_at)?;
        writeln!(out, "Renewed lease on port {port} until {expiry}.")?;
        Ok(())
    })
}

fn build_release(
    context: &Context,
    port: u16,
    force_shared: bool,
) -> Result<ReleaseOutput, CliError> {
    context.ensure_registry_home()?;
    let entry = match troll_core::release(&context.store, port, None, force_shared)? {
        Released::Permanent(entry) => ReleasedEntry::Permanent(entry),
        Released::Lease(entry) => ReleasedEntry::Lease(entry),
    };
    Ok(ReleaseOutput {
        schema: SCHEMA,
        entry,
    })
}

pub(crate) fn build_release_lease(
    context: &Context,
    port: u16,
    expected_leased_at: Option<OffsetDateTime>,
) -> Result<ReleaseOutput, CliError> {
    context.ensure_registry_home()?;
    let entry = troll_core::release_lease(&context.store, port, None, expected_leased_at)?;
    Ok(ReleaseOutput {
        schema: SCHEMA,
        entry: ReleasedEntry::Lease(entry),
    })
}

pub(super) fn release(
    context: &Context,
    port: u16,
    force_shared: bool,
    expected_leased_at: Option<OffsetDateTime>,
    json: bool,
) -> Result<(), CliError> {
    let result = if let Some(leased_at) = expected_leased_at {
        build_release_lease(context, port, Some(leased_at))?
    } else {
        build_release(context, port, force_shared)?
    };
    output::write(json, &result, |out| {
        match &result.entry {
            ReleasedEntry::Permanent(entry) => writeln!(
                out,
                "Released claim on port {port} ({}) for {}.",
                entry.bind, entry.project
            )?,
            ReleasedEntry::Lease(entry) => writeln!(
                out,
                "Released lease on port {port} ({}) for {}.",
                entry.bind, entry.project
            )?,
        }
        Ok(())
    })
}

pub(crate) fn build_sweep(context: &Context, dry_run: bool) -> Result<SweepOutput, CliError> {
    let probe = context.probe()?;
    if !dry_run {
        context.ensure_registry_home()?;
    }
    let mut report = troll_core::sweep(&context.store, probe, probe, &SystemClock, dry_run)?;
    for leases in [
        &mut report.removed,
        &mut report.kept_overdue,
        &mut report.kept_unknown,
    ] {
        leases.sort_by_key(|entry| (entry.port, entry.bind));
    }
    Ok(SweepOutput {
        schema: SCHEMA,
        dry_run,
        removed: report.removed,
        kept_overdue: report.kept_overdue,
        kept_unknown: report.kept_unknown,
    })
}

pub(super) fn sweep(context: &Context, dry_run: bool, json: bool) -> Result<(), CliError> {
    let result = build_sweep(context, dry_run)?;
    output::write(json, &result, |out| {
        let removed = if dry_run { "Would remove" } else { "Removed" };
        report_ports(out, removed, &result.removed)?;
        report_ports(out, "Kept overdue", &result.kept_overdue)?;
        report_ports(out, "Kept unknown", &result.kept_unknown)?;
        Ok(())
    })
}

fn report_ports(out: &mut dyn Write, label: &str, leases: &[Lease]) -> Result<(), CliError> {
    writeln!(out, "{label} ({})", leases.len())?;
    for entry in leases {
        writeln!(out, "  {}  {}  {}", entry.port, entry.bind, entry.project)?;
    }
    Ok(())
}
