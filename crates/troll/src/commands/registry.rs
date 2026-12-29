use std::{
    env,
    io::{self, Write},
    net::IpAddr,
};

use time::{OffsetDateTime, SignedDuration};
use troll_core::{
    ClaimRequest, Lease, LeaseGroupRequest, LeaseRequest, Protocol, Registry, Released,
    SystemClock, component_env_name,
};

use crate::{
    cli::{ClaimArgs, LeaseArgs, LeaseTargetArgs, ReleaseTargetArgs},
    error::CliError,
    output::{
        self, ClaimOutput, LeaseGroupChangeOutput, LeaseGroupOutput, LeaseIdentity, LeaseOutput,
        ReleaseOutput, ReleasedEntry, SCHEMA, SweepOutput, TaggedLease, format_port,
    },
};

use super::{Context, inspect::allocation_snapshot_proto};

pub(super) fn holder() -> String {
    env::var("TROLL_HOLDER")
        .ok()
        .filter(|value| !value.is_empty())
        .or_else(|| env::var("USER").ok().filter(|value| !value.is_empty()))
        .or_else(|| env::var("USERNAME").ok().filter(|value| !value.is_empty()))
        .unwrap_or_else(|| "unknown".into())
}

pub(crate) fn build_claim(context: &Context, args: ClaimArgs) -> Result<ClaimOutput, CliError> {
    let request = ClaimRequest {
        port: args.port,
        protocol: args.proto.into(),
        bind: args.bind,
        project: args.project,
        service: args.service,
        claimed_by: holder(),
        role: args.role.into(),
        container: args.container,
        used_by: args.used_by,
        web: args.web.apply(None),
        component: args.component,
    };
    context.ensure_registry_home()?;
    let entry = troll_core::claim(&context.store, &SystemClock, request)?;
    Ok(ClaimOutput {
        schema: SCHEMA,
        tag: entry.entry_tag(),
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
            format_port(entry.port, entry.protocol),
            entry.bind,
            entry.project
        )?;
        Ok(())
    })
}

fn lease_request(args: LeaseArgs) -> LeaseRequest {
    LeaseRequest {
        protocol: args.proto.into(),
        project: args.project,
        purpose: args.purpose,
        holder: holder(),
        holder_pid: args.pid,
        duration: args.duration,
        bind: args.bind,
    }
}

pub(crate) fn build_lease(context: &Context, args: LeaseArgs) -> Result<LeaseOutput, CliError> {
    context.require_ephemeral_range()?;
    let policy = context.config.policy_for_pool(args.pool.as_deref())?;
    let probe = context.probe()?;
    context.ensure_registry_home()?;
    let id = args.request_id.clone();
    let pool = args.pool.clone();
    let entry = troll_core::lease_with_request_id(
        &context.store,
        &policy,
        probe,
        &SystemClock,
        lease_request(args),
        id.as_deref(),
        pool.as_deref(),
    )?;
    Ok(LeaseOutput {
        schema: SCHEMA,
        lease: entry.into(),
    })
}

pub(crate) fn build_lease_group(
    context: &Context,
    args: LeaseArgs,
    components: Vec<String>,
) -> Result<LeaseGroupOutput, CliError> {
    context.require_ephemeral_range()?;
    let policy = context.config.policy_for_pool(args.pool.as_deref())?;
    let probe = context.probe()?;
    context.ensure_registry_home()?;
    let protocol: Protocol = args.proto.into();
    let id = args.request_id.clone();
    let pool = args.pool.clone();
    let result = troll_core::lease_group_with_request_id(
        &context.store,
        &policy,
        &|| allocation_snapshot_proto(probe, protocol),
        &SystemClock,
        LeaseGroupRequest {
            lease: lease_request(args),
            components,
        },
        id.as_deref(),
        pool.as_deref(),
    )?;
    let leases: Vec<TaggedLease> = result.leases.into_iter().map(Into::into).collect();
    Ok(LeaseGroupOutput {
        schema: SCHEMA,
        group: result.group,
        group_tag: Registry::group_tag(leases.iter().map(|lease| lease.tag.as_str())),
        contiguous: result.contiguous,
        leases,
    })
}

pub(super) fn lease(
    context: &Context,
    args: LeaseArgs,
    group: Option<Vec<String>>,
    json: bool,
) -> Result<(), CliError> {
    if let Some(components) = group {
        let result = build_lease_group(context, args, components)?;
        return output::write(json, &result, |out| {
            writeln!(io::stderr().lock(), "Leased group {}.", result.group)?;
            for tagged in &result.leases {
                let lease = &tagged.entry;
                let component = lease
                    .component
                    .as_deref()
                    .expect("group leases have components");
                writeln!(out, "{}={}", component_env_name(component), lease.port)?;
            }
            Ok(())
        })
        .inspect_err(|_| {
            let _ = writeln!(
                io::stderr().lock(),
                "Stack {} is registered. Check troll list --json before retrying.",
                result.group
            );
        });
    }
    let result = build_lease(context, args)?;
    output::write(json, &result, |out| {
        writeln!(out, "{}", result.lease.entry.port)?;
        Ok(())
    })
    .inspect_err(|_| {
        let _ = writeln!(
            io::stderr().lock(),
            "Lease on {} is registered. Check troll list --json before retrying.",
            format_port(result.lease.entry.port, result.lease.entry.protocol)
        );
    })
}

pub(crate) fn build_renew(
    context: &Context,
    port: u16,
    protocol: Protocol,
    duration: Option<SignedDuration>,
    expected_leased_at: Option<OffsetDateTime>,
    expected_tag: Option<&str>,
) -> Result<LeaseOutput, CliError> {
    context.ensure_registry_home()?;
    let entry = if let Some(tag) = expected_tag {
        troll_core::renew_proto_with_tag(
            &context.store,
            &context.config.policy,
            &SystemClock,
            port,
            protocol,
            None,
            duration,
            expected_leased_at,
            tag,
        )
    } else {
        troll_core::renew_proto(
            &context.store,
            &context.config.policy,
            &SystemClock,
            port,
            protocol,
            None,
            duration,
            expected_leased_at,
        )
    }?;
    Ok(LeaseOutput {
        schema: SCHEMA,
        lease: entry.into(),
    })
}

pub(crate) fn build_renew_group(
    context: &Context,
    group: String,
    duration: Option<SignedDuration>,
    expected_tag: Option<&str>,
) -> Result<LeaseGroupChangeOutput<TaggedLease>, CliError> {
    context.ensure_registry_home()?;
    let leases = if let Some(expected_tag) = expected_tag {
        troll_core::renew_group_with_tag(
            &context.store,
            &context.config.policy,
            &SystemClock,
            &group,
            &holder(),
            duration,
            expected_tag,
        )
    } else {
        troll_core::renew_group(
            &context.store,
            &context.config.policy,
            &SystemClock,
            &group,
            &holder(),
            duration,
        )
    }?;
    let leases: Vec<TaggedLease> = leases.into_iter().map(Into::into).collect();
    Ok(LeaseGroupChangeOutput {
        schema: SCHEMA,
        group,
        group_tag: Some(Registry::group_tag(
            leases.iter().map(|lease| lease.tag.as_str()),
        )),
        leases,
    })
}

pub(super) fn renew(
    context: &Context,
    target: LeaseTargetArgs,
    duration: Option<SignedDuration>,
    expected_tag: Option<&str>,
    json: bool,
) -> Result<(), CliError> {
    if let Some(group) = target.group {
        let result = build_renew_group(context, group, duration, expected_tag)?;
        let expiry = output::timestamp(result.leases[0].entry.expires_at)?;
        return output::write(json, &result, |out| {
            writeln!(
                out,
                "Renewed {} leases in group {} until {expiry}.",
                result.leases.len(),
                result.group
            )?;
            Ok(())
        });
    }
    let port = target.port.expect("clap requires a port or group");
    let protocol: Protocol = target.proto.unwrap_or_default().into();
    let result = build_renew(context, port, protocol, duration, target.leased_at, None)?;
    output::write(json, &result, |out| {
        let expiry = output::timestamp(result.lease.entry.expires_at)?;
        writeln!(
            out,
            "Renewed lease on port {} until {expiry}.",
            format_port(port, protocol)
        )?;
        Ok(())
    })
}

pub(crate) fn build_release(
    context: &Context,
    port: u16,
    protocol: Protocol,
    force_shared: bool,
) -> Result<ReleaseOutput, CliError> {
    context.ensure_registry_home()?;
    let entry = match troll_core::release_proto(&context.store, port, protocol, None, force_shared)?
    {
        Released::Permanent(entry) => ReleasedEntry::Permanent(entry),
        Released::Lease(entry) => ReleasedEntry::Lease(entry),
    };
    Ok(ReleaseOutput {
        schema: SCHEMA,
        entry,
    })
}

pub(crate) fn build_release_claim(
    context: &Context,
    port: u16,
    protocol: Protocol,
    force_shared: bool,
    expected_tag: Option<&str>,
) -> Result<ReleaseOutput, CliError> {
    context.ensure_registry_home()?;
    let entry = troll_core::release_claim_proto(
        &context.store,
        port,
        protocol,
        force_shared,
        expected_tag,
    )?;
    Ok(ReleaseOutput {
        schema: SCHEMA,
        entry: ReleasedEntry::Permanent(entry),
    })
}

pub(crate) fn build_release_lease(
    context: &Context,
    port: u16,
    protocol: Protocol,
    expected_leased_at: Option<OffsetDateTime>,
    expected_tag: Option<&str>,
) -> Result<ReleaseOutput, CliError> {
    context.ensure_registry_home()?;
    let entry = troll_core::release_lease_proto(
        &context.store,
        port,
        protocol,
        None,
        expected_leased_at,
        expected_tag,
    )?;
    Ok(ReleaseOutput {
        schema: SCHEMA,
        entry: ReleasedEntry::Lease(entry),
    })
}

pub(crate) fn build_release_group(
    context: &Context,
    group: String,
    expected_tag: Option<&str>,
) -> Result<LeaseGroupChangeOutput<Lease>, CliError> {
    context.ensure_registry_home()?;
    let holder = holder();
    let leases = match expected_tag {
        Some(tag) => troll_core::release_group_with_tag(&context.store, &group, &holder, tag)?,
        None => troll_core::release_group(&context.store, &group, &holder, None)?,
    };
    Ok(LeaseGroupChangeOutput {
        schema: SCHEMA,
        group,
        group_tag: None,
        leases,
    })
}

pub(super) fn release(
    context: &Context,
    target: ReleaseTargetArgs,
    force_shared: bool,
    json: bool,
) -> Result<(), CliError> {
    let ReleaseTargetArgs {
        lease: target,
        if_tag,
    } = target;
    if let Some(group) = target.group {
        let result = build_release_group(context, group, if_tag.as_deref())?;
        return output::write(json, &result, |out| {
            writeln!(
                out,
                "Released {} leases in group {}.",
                result.leases.len(),
                result.group
            )?;
            Ok(())
        });
    }
    let port = target.port.expect("clap requires a port or group");
    let protocol: Protocol = target.proto.unwrap_or_default().into();
    let result = if let Some(leased_at) = target.leased_at {
        build_release_lease(context, port, protocol, Some(leased_at), if_tag.as_deref())?
    } else if let Some(tag) = if_tag.as_deref() {
        build_release_claim(context, port, protocol, force_shared, Some(tag))?
    } else {
        build_release(context, port, protocol, force_shared)?
    };
    output::write(json, &result, |out| {
        match &result.entry {
            ReleasedEntry::Permanent(entry) => writeln!(
                out,
                "Released claim on port {} ({}) for {}.",
                format_port(port, protocol),
                entry.bind,
                entry.project
            )?,
            ReleasedEntry::Lease(entry) => writeln!(
                out,
                "Released lease on port {} ({}) for {}.",
                format_port(port, protocol),
                entry.bind,
                entry.project
            )?,
        }
        Ok(())
    })
}

pub(crate) fn build_sweep(
    context: &Context,
    dry_run: bool,
    approved: Option<&[(u16, Protocol, IpAddr, OffsetDateTime)]>,
) -> Result<SweepOutput, CliError> {
    let probe = context.probe()?;
    if !dry_run {
        context.ensure_registry_home()?;
    }
    let report = troll_core::sweep(
        &context.store,
        probe,
        probe,
        &SystemClock,
        dry_run,
        approved,
    )?;
    Ok(sweep_output(report, dry_run, approved.is_some()))
}

pub(crate) fn reviewed_sweep(
    context: &Context,
    tag: &str,
) -> Result<Option<SweepOutput>, CliError> {
    let probe = context.probe()?;
    context.ensure_registry_home()?;
    Ok(
        troll_core::sweep_reviewed(&context.store, probe, probe, &SystemClock, tag)?
            .map(|report| sweep_output(report, false, true)),
    )
}

fn sweep_output(mut report: troll_core::SweepReport, dry_run: bool, reviewed: bool) -> SweepOutput {
    for leases in [
        &mut report.removed,
        &mut report.kept_overdue,
        &mut report.kept_unknown,
    ] {
        leases.sort_by_key(|entry| (entry.port, entry.bind));
    }
    SweepOutput {
        review_tag: dry_run.then(|| report.review_tag()),
        schema: SCHEMA,
        dry_run,
        removed: report.removed,
        kept_overdue: report.kept_overdue,
        kept_unknown: report.kept_unknown,
        kept: reviewed.then(|| {
            report
                .kept
                .into_iter()
                .map(|(port, protocol, bind, leased_at)| LeaseIdentity {
                    port,
                    protocol,
                    bind,
                    leased_at,
                })
                .collect()
        }),
    }
}

pub(super) fn sweep(context: &Context, dry_run: bool, json: bool) -> Result<(), CliError> {
    let result = build_sweep(context, dry_run, None)?;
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
        writeln!(
            out,
            "  {}  {}  {}",
            format_port(entry.port, entry.protocol),
            entry.bind,
            entry.project
        )?;
    }
    Ok(())
}
