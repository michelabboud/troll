use std::{env, io::Write};

use time::SignedDuration;
use troll_core::{ClaimRequest, Lease, LeaseRequest, Released, SystemClock};

use crate::{
    cli::{ClaimArgs, LeaseArgs},
    error::CliError,
    output::{
        self, ClaimOutput, LeaseOutput, ReleaseOutput, ReleasedEntry, RenewOutput, SCHEMA,
        SweepOutput,
    },
    platform,
};

use super::Context;

pub(super) fn holder() -> String {
    env::var("TROLL_HOLDER")
        .ok()
        .filter(|value| !value.is_empty())
        .or_else(|| env::var("USER").ok().filter(|value| !value.is_empty()))
        .unwrap_or_else(|| "unknown".into())
}

pub(super) fn claim(context: &Context, args: ClaimArgs, json: bool) -> Result<(), CliError> {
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
    let result = ClaimOutput {
        schema: SCHEMA,
        entry,
    };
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

pub(super) fn lease(context: &Context, args: LeaseArgs, json: bool) -> Result<(), CliError> {
    let probe = platform::probe()?;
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
        &probe,
        &SystemClock,
        request,
    )?;
    let result = LeaseOutput {
        schema: SCHEMA,
        entry,
    };
    output::write(json, &result, |out| {
        writeln!(out, "{}", result.entry.port)?;
        Ok(())
    })
}

pub(super) fn renew(
    context: &Context,
    port: u16,
    duration: Option<SignedDuration>,
    json: bool,
) -> Result<(), CliError> {
    context.ensure_registry_home()?;
    let entry = troll_core::renew(
        &context.store,
        &context.config.policy,
        &SystemClock,
        port,
        None,
        duration,
    )?;
    let result = RenewOutput {
        schema: SCHEMA,
        entry,
    };
    output::write(json, &result, |out| {
        let expiry = output::timestamp(result.entry.expires_at)?;
        writeln!(out, "Renewed lease on port {port} until {expiry}.")?;
        Ok(())
    })
}

pub(super) fn release(
    context: &Context,
    port: u16,
    force_shared: bool,
    json: bool,
) -> Result<(), CliError> {
    context.ensure_registry_home()?;
    let entry = match troll_core::release(&context.store, port, None, force_shared)? {
        Released::Permanent(entry) => ReleasedEntry::Permanent(entry),
        Released::Lease(entry) => ReleasedEntry::Lease(entry),
    };
    let result = ReleaseOutput {
        schema: SCHEMA,
        entry,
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

pub(super) fn sweep(context: &Context, dry_run: bool, json: bool) -> Result<(), CliError> {
    let probe = platform::probe()?;
    if !dry_run {
        context.ensure_registry_home()?;
    }
    let mut report = troll_core::sweep(&context.store, &probe, &probe, &SystemClock, dry_run)?;
    for leases in [
        &mut report.removed,
        &mut report.kept_overdue,
        &mut report.kept_unknown,
    ] {
        leases.sort_by_key(|entry| (entry.port, entry.bind));
    }
    let result = SweepOutput {
        schema: SCHEMA,
        dry_run,
        removed: report.removed,
        kept_overdue: report.kept_overdue,
        kept_unknown: report.kept_unknown,
    };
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
