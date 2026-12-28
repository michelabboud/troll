use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    io::Write,
    net::IpAddr,
    ops::RangeInclusive,
};

use serde::Serialize;
use time::OffsetDateTime;
use troll_core::{
    Clock, HistoryEntry, ListenerCheck, ProbeError, Protocol, Registry, Role, SystemClock, Zone,
    binds_overlap, lease_state, list_history,
};
use troll_probe::{
    Kind, Listener, ListenerProbe, Owner, OwnerDetails, SystemProbe, enrich_container_listeners,
    identify_service,
};

use crate::{
    error::CliError,
    output::{
        self, AppEntries, AppListOutput, CheckOutput, DriftOutput, LeaseRow, ListOutput,
        ListenerOutput, PermanentRow, SCHEMA, ServiceInfoOutput, TaggedLease, TaggedPermanent,
        ZoneListOutput, format_port,
    },
    style::{Cell, Style, Table},
};

use super::Context;

/// Capture occupied ports for `protocol` once. An incomplete scan cannot prove a port is free.
pub(super) fn allocation_snapshot_proto(
    probe: &SystemProbe,
    protocol: Protocol,
) -> Result<HashSet<u16>, ProbeError> {
    probe.listening_ports_proto(protocol)
}

pub(super) fn hide_ephemeral_udp(
    port: u16,
    protocol: Protocol,
    ephemeral_range: Option<&RangeInclusive<u16>>,
    include_ephemeral_udp: bool,
) -> bool {
    protocol == Protocol::Udp
        && !include_ephemeral_udp
        && ephemeral_range.is_some_and(|range| range.contains(&port))
}

pub(super) fn observe(
    context: &Context,
    probe: &SystemProbe,
    mut listeners: Vec<Listener>,
    port: Option<u16>,
    protocol: Option<Protocol>,
) -> Result<Vec<ListenerOutput>, CliError> {
    listeners.retain(|listener| {
        port.is_none_or(|port| listener.port == port)
            && protocol.is_none_or(|proto| listener.protocol == proto)
    });
    if listeners.is_empty() {
        return Ok(Vec::new());
    }
    enrich_container_listeners(&mut listeners);
    listeners.sort_by_key(|listener| {
        (
            listener.port,
            listener.protocol,
            listener.addr,
            listener.inode,
        )
    });
    let classifier = context.classifier(probe)?;
    let labels = troll_probe::LaunchdLabels::snapshot();
    let live_service_pid = live_troll_service_pid(probe);
    Ok(listeners
        .into_iter()
        .map(|listener| {
            let mut classification = classifier.classify(&listener);
            if classification.kind == Kind::Unknown
                && live_service_pid
                    .is_some_and(|pid| listener.owners.iter().any(|owner| owner.pid == pid))
            {
                classification.kind = Kind::Ours;
                classification.project = Some("troll".into());
            }
            ListenerOutput::new(listener, classification, &labels)
        })
        .collect())
}

fn live_troll_service_pid(probe: &SystemProbe) -> Option<u32> {
    let state_dir = crate::platform::state_home().ok()?;
    let status =
        crate::serve::status::ServiceStatus::read(&state_dir.join(crate::serve::status::FILE_NAME))
            .ok()
            .flatten()?;
    status.live_port(probe).ok().flatten().map(|_| status.pid())
}

/// An active HTTP request needs the complete owner set from the very same scan.
fn ownership_report(probe: &impl ListenerProbe) -> Result<troll_probe::ProbeReport, ProbeError> {
    let report = probe.report()?;
    if report.skipped_rows != 0 {
        return Err(ProbeError::new(
            "incomplete listener scan, cannot verify ownership",
        ));
    }
    Ok(report)
}

pub(crate) fn build_ownership_check(
    context: &Context,
    port: u16,
) -> Result<CheckOutput<TaggedPermanent, TaggedLease>, CliError> {
    let report = ownership_report(context.probe()?)?;
    check_from_report(context, port, Protocol::Tcp, report, vec![])
}

fn check_from_report(
    context: &Context,
    port: u16,
    protocol: Protocol,
    scan: troll_probe::ProbeReport,
    incomplete: Vec<Protocol>,
) -> Result<CheckOutput<TaggedPermanent, TaggedLease>, CliError> {
    let probe = context.probe()?;
    let mut registry = context.store.load()?;
    registry
        .permanent
        .retain(|entry| entry.port == port && entry.protocol == protocol);
    registry
        .lease
        .retain(|entry| entry.port == port && entry.protocol == protocol);
    registry.permanent.sort_by_key(|entry| entry.bind);
    registry.lease.sort_by_key(|entry| entry.bind);

    let listeners = observe(context, probe, scan.listeners, Some(port), Some(protocol))?;
    let unparsed = match protocol {
        Protocol::Tcp => &scan.unparsed_listening_ports,
        Protocol::Udp => &scan.unparsed_udp_listening_ports,
    };
    if listeners.is_empty() && incomplete.contains(&protocol) {
        return Err(ProbeError::new(format!(
            "incomplete {protocol} listener scan, cannot confirm absence"
        ))
        .into());
    }
    let verdict = if !listeners.is_empty()
        || unparsed.contains(&port)
        || (scan.skipped_rows != 0 && probe.is_listening_proto(port, protocol)?)
    {
        "in use"
    } else if !registry.permanent.is_empty() || !registry.lease.is_empty() {
        "claimed"
    } else {
        require_available_port(context, port, protocol)?;
        "free"
    };
    Ok(CheckOutput {
        schema: SCHEMA,
        port,
        protocol,
        verdict,
        permanent: registry.permanent.into_iter().map(Into::into).collect(),
        lease: registry.lease.into_iter().map(Into::into).collect(),
        listeners,
    })
}

fn require_available_port(
    context: &Context,
    port: u16,
    protocol: Protocol,
) -> Result<(), CliError> {
    context.require_exclusions(protocol)?;
    if let Some(range) = context
        .config
        .policy
        .excluded_range_for_proto(port, protocol)
    {
        return Err(troll_core::Refused::OsExcluded {
            port,
            range: range.clone(),
        }
        .into());
    }
    Ok(())
}

pub(super) fn check(
    context: &Context,
    port: u16,
    protocol: Protocol,
    json: bool,
    style: Style,
) -> Result<(), CliError> {
    let result = build_tagged_check(context, port, protocol)?;
    let verdict = result.verdict;
    let label = format_port(port, protocol);
    output::write(json, &result, |out| {
        if style.is_human() {
            writeln!(
                out,
                "Port {} is {}.",
                style.accent(&label),
                style.status_text(verdict)
            )?;
        } else {
            writeln!(out, "Port {label} is {verdict}.")?;
        }
        for claim in &result.permanent {
            let entry = &claim.entry;
            writeln!(
                out,
                "  Claim on {} for {} ({})  {}",
                style.dim(&entry.bind.to_string()),
                style.accent(&visible_text(&entry.project)),
                visible_text(&entry.service),
                style.dim(&format!("tag {}", claim.tag))
            )?;
            if let Some(link) = &claim.link {
                writeln!(out, "    {}", style.accent(link))?;
            }
        }
        for lease in &result.lease {
            let entry = &lease.entry;
            let expiry = output::timestamp(entry.expires_at)?;
            writeln!(
                out,
                "  Lease on {} for {} until {}  {}",
                style.dim(&entry.bind.to_string()),
                style.accent(&visible_text(&entry.project)),
                expiry,
                style.dim(&format!("tag {}", lease.tag))
            )?;
        }
        if !result.listeners.is_empty() {
            if style.is_human() {
                writeln!(out, "{}", style.heading("Listeners"))?;
                let mut table = Table::new(&["PORT", "BIND", "STATUS", "PROJECT", "KIND", "OWNER"]);
                for listener in &result.listeners {
                    table.row(styled_row_cells(
                        style,
                        listener.port,
                        listener.protocol,
                        listener.bind,
                        listener.project.as_deref(),
                        std::slice::from_ref(listener),
                        "listening",
                        None,
                    )?);
                }
                write!(out, "{}", table.render(style, ""))?;
            } else {
                writeln!(out, "Listeners\n{HEADINGS}")?;
                for listener in &result.listeners {
                    write_row(
                        out,
                        listener.port,
                        listener.protocol,
                        listener.bind,
                        listener.project.as_deref(),
                        std::slice::from_ref(listener),
                        "listening",
                        None,
                    )?;
                }
            }
        }
        Ok(())
    })
}

pub(crate) fn build_tagged_check(
    context: &Context,
    port: u16,
    protocol: Protocol,
) -> Result<CheckOutput<TaggedPermanent, TaggedLease>, CliError> {
    let (scan, incomplete) = context.probe()?.discovery()?;
    check_from_report(context, port, protocol, scan, incomplete)
}

pub(super) fn list(
    context: &Context,
    kind: Option<Kind>,
    role: Option<Role>,
    protocol: Option<Protocol>,
    include_ephemeral_udp: bool,
    json: bool,
    style: Style,
) -> Result<(), CliError> {
    let result = build_list(context, kind, role, protocol, include_ephemeral_udp)?;
    output::write(json, &result, |out| write_list(out, &result, style))
}

#[derive(Serialize)]
pub(crate) struct SnapshotOutput {
    pub schema: u32,
    pub ports: ListOutput,
    pub drift: DriftOutput,
    pub apps: AppListOutput,
    pub zones: ZoneListOutput,
}

/// Capture ports, drift, apps, and zones from one registry load and one listener scan.
pub(crate) fn build_snapshot(
    context: &Context,
    kind: Option<Kind>,
    role: Option<Role>,
    protocol: Option<Protocol>,
    include_ephemeral_udp: bool,
) -> Result<SnapshotOutput, CliError> {
    let probe = context.probe()?;
    let registry = context.store.load()?;
    let (scan, incomplete) = probe.discovery()?;
    let observed_listeners = observe(context, probe, scan.listeners, None, protocol)?;
    let now = SystemClock.now();

    let drift_out = super::list::assemble_drift(
        context,
        &registry,
        &observed_listeners,
        scan.skipped_rows,
        &incomplete,
        now,
        kind,
        role,
        protocol,
        include_ephemeral_udp,
    );

    let apps_out = AppListOutput {
        schema: SCHEMA,
        apps: registry
            .apps()
            .into_iter()
            .map(|(app, entries)| {
                let tagged: Vec<TaggedPermanent> =
                    entries.into_iter().cloned().map(Into::into).collect();
                let tag = Some(Registry::app_tag(tagged.iter().map(|c| c.tag.as_str())));
                AppEntries {
                    app: app.to_owned(),
                    tag,
                    entries: tagged,
                }
            })
            .collect(),
    };

    let zone_conflicts_list = registry
        .zone
        .iter()
        .flat_map(|zone| zone.conflicts(&registry))
        .collect();
    let zones_out = ZoneListOutput {
        schema: SCHEMA,
        conflicts: zone_conflicts_list,
        conflict_count: registry.zone_conflicts().len(),
        zones: registry.zone.clone(),
    };

    let ports_out = assemble_list(
        registry,
        observed_listeners,
        scan.unparsed_listening_ports,
        scan.unparsed_udp_listening_ports,
        scan.unreadable_rows,
        scan.skipped_rows,
        incomplete,
        probe,
        now,
        kind,
        role,
        protocol,
        context.ephemeral_range.as_ref(),
        include_ephemeral_udp,
    );

    Ok(SnapshotOutput {
        schema: SCHEMA,
        ports: ports_out,
        drift: drift_out,
        apps: apps_out,
        zones: zones_out,
    })
}

#[derive(Serialize)]
pub(crate) struct ExplainLeaseOutput {
    #[serde(flatten)]
    pub lease: TaggedLease,
    pub state: &'static str,
}

#[derive(Serialize)]
pub(crate) struct ExplainOutput {
    pub schema: u32,
    pub port: u16,
    #[serde(skip_serializing_if = "Protocol::is_tcp")]
    pub protocol: Protocol,
    pub verdict: &'static str,
    pub permanent: Vec<TaggedPermanent>,
    pub lease: Vec<ExplainLeaseOutput>,
    pub listeners: Vec<ListenerOutput>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zone: Option<Zone>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub os_excluded_range: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_info: Option<ServiceInfoOutput>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_history: Vec<HistoryEntry>,
    pub next_step: String,
}

pub(crate) fn build_explain(
    context: &Context,
    port: u16,
    protocol: Protocol,
) -> Result<ExplainOutput, CliError> {
    let probe = context.probe()?;
    let registry = context.store.load()?;
    let (scan, incomplete) = probe.discovery()?;
    let listeners = observe(context, probe, scan.listeners, Some(port), Some(protocol))?;
    let now = SystemClock.now();
    let observed = ListenersByPort::new(
        listeners.clone(),
        scan.unparsed_listening_ports.clone(),
        scan.unparsed_udp_listening_ports.clone(),
        scan.unreadable_rows,
        &incomplete,
    );

    let mut permanent: Vec<_> = registry
        .permanent
        .iter()
        .filter(|e| e.port == port && e.protocol == protocol)
        .cloned()
        .collect();
    permanent.sort_by_key(|e| e.bind);
    let mut leases: Vec<_> = registry
        .lease
        .iter()
        .filter(|e| e.port == port && e.protocol == protocol)
        .cloned()
        .collect();
    leases.sort_by_key(|e| e.bind);

    let unparsed = match protocol {
        Protocol::Tcp => &scan.unparsed_listening_ports,
        Protocol::Udp => &scan.unparsed_udp_listening_ports,
    };
    if listeners.is_empty() && incomplete.contains(&protocol) {
        return Err(ProbeError::new(format!(
            "incomplete {protocol} listener scan, cannot confirm absence"
        ))
        .into());
    }
    let verdict = if !listeners.is_empty()
        || unparsed.contains(&port)
        || (scan.skipped_rows != 0 && probe.is_listening_proto(port, protocol)?)
    {
        "in use"
    } else if !permanent.is_empty() || !leases.is_empty() {
        "claimed"
    } else if context
        .config
        .policy
        .excluded_range_for_proto(port, protocol)
        .is_some()
    {
        "excluded"
    } else {
        context.require_exclusions(protocol)?;
        "free"
    };

    let zone = registry
        .zone
        .iter()
        .find(|zone| zone.contains_proto(port, protocol))
        .cloned();

    let service_info = if let Some(first) = permanent.first() {
        identify_row_service(
            port,
            &listeners,
            Some(first.service.as_str()),
            first.component.as_deref(),
            first.container.as_deref(),
            first.web.is_some(),
        )
    } else if let Some(first) = leases.first() {
        identify_row_service(
            port,
            &listeners,
            Some(first.purpose.as_str()),
            first.component.as_deref(),
            None,
            false,
        )
    } else {
        listeners
            .iter()
            .find_map(|listener| listener.service_info.clone())
    };

    let recent_history: Vec<HistoryEntry> = list_history(&context.store, &SystemClock)
        .unwrap_or_default()
        .into_iter()
        .filter(|entry| {
            entry
                .permanent
                .iter()
                .any(|p| p.port == port && p.protocol == protocol)
                || entry
                    .lease
                    .iter()
                    .any(|l| l.port == port && l.protocol == protocol)
        })
        .collect();

    let tagged_leases: Vec<ExplainLeaseOutput> = leases
        .into_iter()
        .map(|entry| {
            let state = output::lease_state_name(lease_state(&entry, &observed, probe, now));
            ExplainLeaseOutput {
                lease: entry.into(),
                state,
            }
        })
        .collect();

    let os_excluded_range = context
        .config
        .policy
        .excluded_range_for_proto(port, protocol)
        .map(|r| format!("{}-{}", r.start(), r.end()));

    let proto_flag = if protocol == Protocol::Udp {
        " --proto udp"
    } else {
        ""
    };
    let label = format_port(port, protocol);
    let next_step = if let Some(zone) = zone.as_ref().filter(|zone| zone.enabled) {
        format!(
            "Port {label} is blocked by enabled red zone {:?}; choose another port or disable the zone.",
            zone.label
        )
    } else if let Some(range) = &os_excluded_range {
        format!(
            "Port {label} is reserved by the operating system (excluded range {range}); choose another port."
        )
    } else if verdict == "in use" && permanent.is_empty() && tagged_leases.is_empty() {
        format!(
            "Port {label} is listening without a claim; register it with `troll claim {port}{proto_flag} --project <P> --service <S>` or choose another port."
        )
    } else if let Some(lease) = tagged_leases.first() {
        match lease.state {
            "reclaimable" => {
                "Lease is reclaimable and silent; run `troll sweep --dry-run` before sweeping.".into()
            }
            "overdue" => {
                "Lease is overdue while a process still listens; leave the process running or coordinate with its owner before releasing.".into()
            }
            _ => format!(
                "Port {label} is actively leased by {:?} until {}; pick a different port or renew with its leased_at.",
                lease.lease.entry.holder,
                output::timestamp(lease.lease.entry.expires_at)?
            ),
        }
    } else if let Some(claim) = permanent.first() {
        if verdict == "claimed" {
            format!(
                "Port {label} is permanently claimed by {:?} and currently silent; edit in place with `troll edit {port}{proto_flag}` if needed.",
                claim.project
            )
        } else {
            format!(
                "Port {label} is permanently claimed by {:?} and listening.",
                claim.project
            )
        }
    } else if let Some(prev) = recent_history.first() {
        format!(
            "Port {label} is free (previously used by {:?}); restore with `troll history restore {}` or claim fresh.",
            prev.project, prev.id
        )
    } else {
        format!(
            "Port {label} is free; claim it with `troll claim {port}{proto_flag} --project <P> --service <S>` or let `troll lease{proto_flag}` pick from the lease range."
        )
    };

    Ok(ExplainOutput {
        schema: SCHEMA,
        port,
        protocol,
        verdict,
        permanent: permanent.into_iter().map(Into::into).collect(),
        lease: tagged_leases,
        listeners,
        zone,
        os_excluded_range,
        service_info,
        recent_history,
        next_step,
    })
}

pub(super) fn explain(
    context: &Context,
    port: u16,
    protocol: Protocol,
    json: bool,
    style: Style,
) -> Result<(), CliError> {
    let result = build_explain(context, port, protocol)?;
    let label = format_port(port, protocol);
    output::write(json, &result, |out| {
        if style.is_human() {
            writeln!(
                out,
                "Port {} is {}.",
                style.accent(&label),
                style.status_text(result.verdict)
            )?;
        } else {
            writeln!(out, "Port {label} is {}.", result.verdict)?;
        }
        if let Some(svc) = &result.service_info {
            let label = svc.name.as_deref().unwrap_or(svc.category);
            writeln!(
                out,
                "  Service: {} ({}, web: {}, via {})",
                visible_text(label),
                svc.category,
                if svc.is_web { "yes" } else { "no" },
                svc.detected_by
            )?;
        }
        if let Some(zone) = &result.zone {
            write!(out, "  Red zone: {}", visible_text(&zone.label))?;
            if let Some(reason) = &zone.reason {
                write!(out, " — {}", visible_text(reason))?;
            }
            writeln!(out)?;
        }
        if let Some(range) = &result.os_excluded_range {
            writeln!(out, "  OS excluded range: {range}")?;
        }
        for claim in &result.permanent {
            let entry = &claim.entry;
            writeln!(
                out,
                "  Claim: {} ({}) on {}  tag {}",
                visible_text(&entry.project),
                visible_text(&entry.service),
                entry.bind,
                claim.tag
            )?;
            if let Some(link) = &claim.link {
                writeln!(out, "    Link: {link}")?;
            }
        }
        for lease in &result.lease {
            let entry = &lease.lease.entry;
            writeln!(
                out,
                "  Lease: {} ({}) on {} [{}] until {}  tag {}",
                visible_text(&entry.project),
                visible_text(&entry.purpose),
                entry.bind,
                lease.state,
                output::timestamp(entry.expires_at)?,
                lease.lease.tag
            )?;
        }
        for listener in &result.listeners {
            writeln!(
                out,
                "  Listener: {}:{} ({})",
                listener.bind,
                format_port(listener.port, listener.protocol),
                output::kind_name(listener.kind)
            )?;
            if let Some(container) = &listener.container {
                writeln!(
                    out,
                    "    Container: {} ({}, via {})",
                    visible_text(&container.name),
                    visible_text(&container.image),
                    visible_text(&container.runtime)
                )?;
            }
            for owner in &listener.owners {
                writeln!(
                    out,
                    "    PID {} ({})",
                    owner.pid,
                    visible_text(owner.name.as_deref().unwrap_or("unknown"))
                )?;
                if let Some(exe) = &owner.exe {
                    writeln!(out, "      exe: {}", visible_text(exe))?;
                }
                if let Some(cwd) = &owner.cwd {
                    writeln!(out, "      cwd: {}", visible_text(cwd))?;
                }
                if let Some(unit) = &owner.unit {
                    writeln!(out, "      unit: {}", visible_text(unit))?;
                }
                if !owner.files.is_empty() {
                    let names: Vec<_> = owner.files.iter().map(|f| f.name.as_str()).collect();
                    writeln!(out, "      files: {}", names.join(", "))?;
                }
            }
        }
        if !result.recent_history.is_empty() {
            writeln!(out, "  Recent history (30d):")?;
            for entry in &result.recent_history {
                writeln!(
                    out,
                    "    {}  {}  removed {}",
                    style.accent(&entry.id),
                    visible_text(&entry.project),
                    output::timestamp(entry.removed_at)?
                )?;
            }
        }
        writeln!(out, "  Next: {}", result.next_step)?;
        Ok(())
    })
}

pub(crate) fn build_list(
    context: &Context,
    kind: Option<Kind>,
    role: Option<Role>,
    protocol: Option<Protocol>,
    include_ephemeral_udp: bool,
) -> Result<ListOutput, CliError> {
    let probe = context.probe()?;
    let registry = context.store.load()?;
    let (scan, incomplete) = probe.discovery()?;
    let observed = observe(context, probe, scan.listeners, None, protocol)?;
    Ok(assemble_list(
        registry,
        observed,
        scan.unparsed_listening_ports,
        scan.unparsed_udp_listening_ports,
        scan.unreadable_rows,
        scan.skipped_rows,
        incomplete,
        probe,
        SystemClock.now(),
        kind,
        role,
        protocol,
        context.ephemeral_range.as_ref(),
        include_ephemeral_udp,
    ))
}

#[allow(clippy::too_many_arguments)]
fn assemble_list(
    mut registry: Registry,
    listeners: Vec<ListenerOutput>,
    unparsed_listening_ports: Vec<u16>,
    unparsed_udp_listening_ports: Vec<u16>,
    unreadable_rows: usize,
    skipped_rows: usize,
    incomplete: Vec<Protocol>,
    probe: &SystemProbe,
    now: OffsetDateTime,
    kind: Option<Kind>,
    role: Option<Role>,
    protocol: Option<Protocol>,
    ephemeral_range: Option<&RangeInclusive<u16>>,
    include_ephemeral_udp: bool,
) -> ListOutput {
    let mut observed = ListenersByPort::new(
        listeners,
        unparsed_listening_ports,
        unparsed_udp_listening_ports,
        unreadable_rows,
        &incomplete,
    );
    registry
        .permanent
        .sort_by_key(|entry| (entry.port, entry.protocol, entry.bind));
    registry
        .lease
        .sort_by_key(|entry| (entry.port, entry.protocol, entry.bind));

    let mut result = ListOutput {
        schema: SCHEMA,
        complete: skipped_rows == 0 && incomplete.is_empty(),
        incomplete_protocols: incomplete,
        skipped_rows,
        services: Vec::new(),
        apps: Vec::new(),
        leases: Vec::new(),
        unregistered: Vec::new(),
    };
    for entry in registry.permanent {
        let listeners = observed.attach(entry.port, entry.protocol, entry.bind, kind);
        if protocol.is_some_and(|proto| proto != entry.protocol)
            || role.is_some_and(|role| role != entry.role)
            || (kind.is_some() && listeners.is_empty())
        {
            continue;
        }
        let section = match entry.role {
            Role::Service => &mut result.services,
            Role::App => &mut result.apps,
        };
        let service_info = identify_row_service(
            entry.port,
            &listeners,
            Some(entry.service.as_str()),
            entry.component.as_deref(),
            entry.container.as_deref(),
            entry.web.is_some(),
        );
        section.push(PermanentRow {
            status: observed.bind_status(entry.port, entry.protocol, &listeners),
            claim: entry.into(),
            listeners,
            service_info,
        });
    }
    if role.is_none() {
        // Hash the complete membership from this snapshot before filtering lease rows.
        let mut members = BTreeMap::<_, Vec<_>>::new();
        for entry in &registry.lease {
            if let Some(group) = &entry.group {
                members
                    .entry(group.clone())
                    .or_default()
                    .push(entry.entry_tag());
            }
        }
        let group_tags: BTreeMap<_, _> = members
            .into_iter()
            .map(|(group, tags)| (group, Registry::group_tag(tags.into_iter())))
            .collect();

        for entry in registry.lease {
            let listeners = observed.attach(entry.port, entry.protocol, entry.bind, kind);
            if protocol.is_some_and(|proto| proto != entry.protocol)
                || (kind.is_some() && listeners.is_empty())
            {
                continue;
            }
            let state = lease_state(&entry, &observed, probe, now);
            let service_info = identify_row_service(
                entry.port,
                &listeners,
                Some(entry.purpose.as_str()),
                entry.component.as_deref(),
                None,
                false,
            );
            result.leases.push(LeaseRow {
                group_tag: entry
                    .group
                    .as_ref()
                    .and_then(|group| group_tags.get(group))
                    .cloned(),
                state: output::lease_state_name(state),
                status: observed.bind_status(entry.port, entry.protocol, &listeners),
                lease: entry.into(),
                listeners,
                service_info,
            });
        }
        result.unregistered =
            observed.into_unregistered(kind, ephemeral_range, include_ephemeral_udp);
    }
    result
}

fn identify_row_service(
    port: u16,
    listeners: &[ListenerOutput],
    registry_service: Option<&str>,
    registry_component: Option<&str>,
    registry_container: Option<&str>,
    has_web: bool,
) -> Option<ServiceInfoOutput> {
    if !has_web
        && let Some(detected) = listeners.iter().find_map(|listener| {
            listener
                .service_info
                .clone()
                .filter(|info| info.detected_by != "launchd" || registry_service.is_none())
        })
    {
        return Some(detected);
    }
    let owners: Vec<Owner> = listeners
        .iter()
        .flat_map(|listener| listener.owners.iter())
        .map(|owner| Owner {
            pid: owner.pid,
            name: owner.name.clone(),
            exe: owner.exe.as_deref().map(std::path::PathBuf::from),
            cwd: owner.cwd.as_deref().map(std::path::PathBuf::from),
            uid: owner.uid,
        })
        .collect();
    let details: Vec<OwnerDetails> = listeners
        .iter()
        .flat_map(|listener| listener.owners.iter())
        .map(|owner| OwnerDetails {
            project_root: owner.project_root.as_deref().map(std::path::PathBuf::from),
            unit: owner.unit.clone(),
            package_name: owner.package_name.clone(),
            frameworks: Vec::new(),
            files: owner
                .files
                .iter()
                .map(|file| troll_probe::ProjectFile {
                    name: file.name.clone(),
                    path: std::path::PathBuf::from(&file.path),
                    kind: file.kind,
                })
                .collect(),
        })
        .collect();
    ServiceInfoOutput::from_info(identify_service(
        port,
        &owners,
        &details,
        registry_service,
        registry_component,
        registry_container,
        has_web,
    ))
}

struct Observation {
    socket: ListenerOutput,
    registered: bool,
}

struct ListenersByPort {
    sockets: BTreeMap<(u16, Protocol), Vec<Observation>>,
    unparsed_tcp_ports: Vec<u16>,
    unparsed_udp_ports: Vec<u16>,
    unreadable_rows: usize,
    incomplete: Vec<Protocol>,
}

impl ListenersByPort {
    fn new(
        listeners: Vec<ListenerOutput>,
        unparsed_tcp_ports: Vec<u16>,
        unparsed_udp_ports: Vec<u16>,
        unreadable_rows: usize,
        incomplete: &[Protocol],
    ) -> Self {
        let mut sockets = BTreeMap::<_, Vec<_>>::new();
        for socket in listeners {
            sockets
                .entry((socket.port, socket.protocol))
                .or_default()
                .push(Observation {
                    socket,
                    registered: false,
                });
        }
        Self {
            sockets,
            unparsed_tcp_ports,
            unparsed_udp_ports,
            // macOS identifies every affected protocol. Other probes only
            // supply an aggregate count and must conservatively cover both.
            unreadable_rows: if incomplete.is_empty() {
                unreadable_rows
            } else {
                0
            },
            incomplete: incomplete.to_vec(),
        }
    }

    fn attach(
        &mut self,
        port: u16,
        protocol: Protocol,
        bind: IpAddr,
        kind: Option<Kind>,
    ) -> Vec<ListenerOutput> {
        self.sockets
            .get_mut(&(port, protocol))
            .into_iter()
            .flatten()
            .filter_map(|observation| {
                let socket = &observation.socket;
                if !binds_overlap(bind, socket.bind) {
                    return None;
                }
                // Apply the filter only after joining. A filtered listener still
                // belongs to this registry entry.
                observation.registered = true;
                kind.is_none_or(|kind| socket.kind == kind)
                    .then(|| socket.clone())
            })
            .collect()
    }

    fn bind_status(
        &self,
        port: u16,
        protocol: Protocol,
        listeners: &[ListenerOutput],
    ) -> &'static str {
        let unparsed = match protocol {
            Protocol::Tcp => &self.unparsed_tcp_ports,
            Protocol::Udp => &self.unparsed_udp_ports,
        };
        if !listeners.is_empty() {
            "listening"
        } else if self.incomplete.contains(&protocol)
            || self.unreadable_rows != 0
            || unparsed.contains(&port)
        {
            "unknown"
        } else {
            "silent"
        }
    }

    fn into_unregistered(
        self,
        kind: Option<Kind>,
        ephemeral_range: Option<&RangeInclusive<u16>>,
        include_ephemeral_udp: bool,
    ) -> Vec<ListenerOutput> {
        self.sockets
            .into_values()
            .flatten()
            .filter(|observation| {
                !observation.registered
                    && kind.is_none_or(|kind| observation.socket.kind == kind)
                    && !hide_ephemeral_udp(
                        observation.socket.port,
                        observation.socket.protocol,
                        ephemeral_range,
                        include_ephemeral_udp,
                    )
            })
            .map(|observation| observation.socket)
            .collect()
    }
}

// Lease state uses the core's port-wide listening check. Display status uses
// overlapping binds, so the two can differ when a distinct bind is listening.
impl ListenerCheck for ListenersByPort {
    fn is_listening(&self, port: u16) -> Result<bool, ProbeError> {
        self.is_listening_proto(port, Protocol::Tcp)
    }

    fn is_listening_proto(&self, port: u16, protocol: Protocol) -> Result<bool, ProbeError> {
        let unparsed = match protocol {
            Protocol::Tcp => &self.unparsed_tcp_ports,
            Protocol::Udp => &self.unparsed_udp_ports,
        };
        if self.sockets.contains_key(&(port, protocol)) || unparsed.contains(&port) {
            return Ok(true);
        }
        if self.incomplete.contains(&protocol) {
            return Err(ProbeError::new(format!(
                "incomplete {protocol} listener scan"
            )));
        }
        if self.unreadable_rows != 0 {
            return Err(ProbeError::new(format!(
                "listener scan was incomplete ({} unreadable rows)",
                self.unreadable_rows
            )));
        }
        Ok(false)
    }
}

const HEADINGS: &str = "PORT   BIND             STATUS     PROJECT           KIND          OWNER";

fn write_list(out: &mut dyn Write, result: &ListOutput, style: Style) -> Result<(), CliError> {
    output::write_listener_scan_warning(out, result.skipped_rows, &result.incomplete_protocols)?;
    if style.is_human() {
        return write_list_human(out, result, style);
    }
    for (title, rows) in [("Services", &result.services), ("Apps", &result.apps)] {
        writeln!(out, "{title}\n{HEADINGS}")?;
        for row in rows {
            let entry = &row.claim.entry;
            write_row(
                out,
                entry.port,
                entry.protocol,
                entry.bind,
                Some(&entry.project),
                &row.listeners,
                row.status,
                None,
            )?;
            write!(out, "       tag {}", row.claim.tag)?;
            if let Some(link) = &row.claim.link {
                write!(out, "  {link}")?;
            }
            writeln!(out)?;
        }
        writeln!(out)?;
    }

    writeln!(out, "Leases\n{HEADINGS}   STATE / EXPIRES AT")?;
    for row in &result.leases {
        let entry = &row.lease.entry;
        write_row(
            out,
            entry.port,
            entry.protocol,
            entry.bind,
            Some(&entry.project),
            &row.listeners,
            row.status,
            Some((row.state, entry.expires_at)),
        )?;
        writeln!(out, "       tag {}", row.lease.tag)?;
    }
    writeln!(out, "\nUnregistered\n{HEADINGS}")?;
    for listener in &result.unregistered {
        write_row(
            out,
            listener.port,
            listener.protocol,
            listener.bind,
            listener.project.as_deref(),
            std::slice::from_ref(listener),
            "listening",
            None,
        )?;
    }
    Ok(())
}

fn write_list_human(
    out: &mut dyn Write,
    result: &ListOutput,
    style: Style,
) -> Result<(), CliError> {
    for (title, rows) in [("Services", &result.services), ("Apps", &result.apps)] {
        writeln!(out, "{}", style.heading(title))?;
        let mut table = Table::new(&[
            "PORT",
            "BIND",
            "STATUS",
            "PROJECT",
            "KIND",
            "OWNER",
            "TAG / LINK",
        ]);
        for row in rows {
            let entry = &row.claim.entry;
            let mut cells = styled_row_cells(
                style,
                entry.port,
                entry.protocol,
                entry.bind,
                Some(&entry.project),
                &row.listeners,
                row.status,
                None,
            )?;
            let meta = match &row.claim.link {
                Some(link) => format!("{}  {}", style.dim(&row.claim.tag), style.accent(link)),
                None => style.dim(&row.claim.tag),
            };
            cells.push(Cell::plain(meta));
            table.row(cells);
        }
        writeln!(out, "{}", table.render(style, ""))?;
    }

    writeln!(out, "{}", style.heading("Leases"))?;
    let mut leases = Table::new(&[
        "PORT",
        "BIND",
        "STATUS",
        "PROJECT",
        "KIND",
        "OWNER",
        "STATE / EXPIRES AT",
    ]);
    for row in &result.leases {
        let entry = &row.lease.entry;
        leases.row(styled_row_cells(
            style,
            entry.port,
            entry.protocol,
            entry.bind,
            Some(&entry.project),
            &row.listeners,
            row.status,
            Some((row.state, entry.expires_at)),
        )?);
    }
    writeln!(out, "{}", leases.render(style, ""))?;

    writeln!(out, "{}", style.heading("Unregistered"))?;
    let mut unreg = Table::new(&["PORT", "BIND", "STATUS", "PROJECT", "KIND", "OWNER"]);
    for listener in &result.unregistered {
        unreg.row(styled_row_cells(
            style,
            listener.port,
            listener.protocol,
            listener.bind,
            listener.project.as_deref(),
            std::slice::from_ref(listener),
            "listening",
            None,
        )?);
    }
    write!(out, "{}", unreg.render(style, ""))?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn styled_row_cells(
    style: Style,
    port: u16,
    protocol: Protocol,
    bind: IpAddr,
    project: Option<&str>,
    listeners: &[ListenerOutput],
    status: &str,
    lease: Option<(&str, OffsetDateTime)>,
) -> Result<Vec<Cell>, CliError> {
    let kinds: BTreeSet<_> = listeners
        .iter()
        .map(|listener| output::kind_name(listener.kind))
        .collect();
    let kind = if kinds.is_empty() {
        "unknown".to_owned()
    } else {
        kinds.into_iter().collect::<Vec<_>>().join(", ")
    };
    let owner = format_owners(listeners);
    let port_text = format_port(port, protocol);
    let bind_text = bind.to_string();
    let project_text = visible_text(project.unwrap_or("-"));
    let mut cells = vec![
        Cell::styled(&port_text, style.accent(&port_text)),
        Cell::styled(&bind_text, style.dim(&bind_text)),
        style.status_cell(status),
        Cell::plain(project_text),
        Cell::styled(&kind, style.dim(&kind)),
        Cell::plain(owner),
    ];
    if let Some((state, expires_at)) = lease {
        let expiry = output::timestamp(expires_at)?;
        let state_text = style.status_text(state);
        cells.push(Cell::plain(format!(
            "{state_text} / {}",
            style.dim(&expiry)
        )));
    }
    Ok(cells)
}

#[allow(clippy::too_many_arguments)]
fn write_row(
    out: &mut dyn Write,
    port: u16,
    protocol: Protocol,
    bind: IpAddr,
    project: Option<&str>,
    listeners: &[ListenerOutput],
    status: &str,
    lease: Option<(&str, OffsetDateTime)>,
) -> Result<(), CliError> {
    let kinds: BTreeSet<_> = listeners
        .iter()
        .map(|listener| output::kind_name(listener.kind))
        .collect();
    let kind = if kinds.is_empty() {
        "unknown".to_owned()
    } else {
        kinds.into_iter().collect::<Vec<_>>().join(", ")
    };
    let owner = format_owners(listeners);
    let port_text = format_port(port, protocol);
    let project = visible_text(project.unwrap_or("-"));
    let bind = bind.to_string();
    write!(
        out,
        "{port_text:<5}  {bind:<15}  {status:<9}  {project:<16}  {kind:<12}  {owner}"
    )?;
    if let Some((state, expires_at)) = lease {
        write!(out, "   {state} / {}", output::timestamp(expires_at)?)?;
    }
    writeln!(out)?;
    Ok(())
}

fn format_owners(listeners: &[ListenerOutput]) -> String {
    let containers: BTreeSet<_> = listeners
        .iter()
        .filter_map(|listener| listener.container.as_ref().map(|c| c.name.as_str()))
        .collect();
    let owners: BTreeSet<_> = listeners
        .iter()
        .flat_map(|listener| listener.owners.iter())
        .map(|owner| (owner.pid, owner.name.as_deref()))
        .collect();
    let mut parts: Vec<String> = containers
        .into_iter()
        .map(|name| format!("container:{}", visible_text(name)))
        .collect();
    parts.extend(
        owners
            .into_iter()
            .map(|(pid, name)| format!("{pid} ({})", visible_text(name.unwrap_or("?")))),
    );
    if parts.is_empty() {
        "-".to_owned()
    } else {
        parts.join(", ")
    }
}

fn visible_text(text: &str) -> String {
    crate::style::display(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    fn quiet_context(fixture: &crate::test_support::TempDir, error: Option<ProbeError>) -> Context {
        let proc_root = fixture.path().join("proc");
        std::fs::create_dir_all(proc_root.join("net")).unwrap();
        std::fs::write(
            proc_root.join("net/tcp"),
            "  sl  local_address rem_address st tx_queue rx_queue tr tm->when retrnsmt uid timeout inode\n",
        )
        .unwrap();
        let config = troll_core::Config::parse(fixture.path(), "", None).unwrap();
        Context::from_config(config, SystemProbe::with_proc_root(proc_root), error)
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn check_refuses_protocol_exclusions_and_explain_retains_range_details() {
        for protocol in [Protocol::Tcp, Protocol::Udp] {
            let fixture = crate::test_support::TempDir::new();
            let mut context = quiet_context(&fixture, None);
            let excluded = std::iter::once(8123..=8125).collect();
            match protocol {
                Protocol::Tcp => context.config.policy.excluded_ranges = excluded,
                Protocol::Udp => context.config.policy.excluded_udp_ranges = excluded,
            }
            let error = build_tagged_check(&context, 8123, protocol).err().unwrap();
            assert_eq!(error.kind_and_code(), ("OsExcluded", 3));
            assert!(error.to_string().contains("8123–8125"));
            let explanation = build_explain(&context, 8123, protocol).unwrap();
            assert_eq!(explanation.verdict, "excluded");
            assert_eq!(explanation.os_excluded_range.as_deref(), Some("8123-8125"));
            assert!(
                explanation
                    .next_step
                    .contains("reserved by the operating system")
            );

            let other = match protocol {
                Protocol::Tcp => Protocol::Udp,
                Protocol::Udp => Protocol::Tcp,
            };
            assert_eq!(
                build_tagged_check(&context, 8123, other).unwrap().verdict,
                "free"
            );
            assert_eq!(
                build_explain(&context, 8123, other).unwrap().verdict,
                "free"
            );
            assert!(!fixture.path().join("registry.toml").exists());
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn check_and_explain_refuse_free_verdicts_when_protocol_exclusions_are_unknown() {
        let fixture = crate::test_support::TempDir::new();
        for protocol in [Protocol::Tcp, Protocol::Udp] {
            let error = ProbeError::new("fixture range read failed");
            let mut context = quiet_context(&fixture, Some(error.clone()));
            context.exclusion_errors.push((protocol, error));
            let other = if protocol == Protocol::Tcp {
                Protocol::Udp
            } else {
                Protocol::Tcp
            };
            assert!(context.require_exclusions(other).is_ok());
            let check_error = build_tagged_check(&context, 8123, protocol).err().unwrap();
            let explain_error = build_explain(&context, 8123, protocol).err().unwrap();
            for error in [check_error, explain_error] {
                assert_eq!(error.kind_and_code(), ("EphemeralRange", 1));
                assert!(
                    error
                        .to_string()
                        .contains("ephemeral port range or operating-system exclusions")
                );
                assert!(error.to_string().contains("fixture range read failed"));
            }
        }
        assert!(!fixture.path().join("registry.toml").exists());
    }

    #[test]
    fn listener_json_uses_the_socket_inode_as_its_id() {
        let render = |inode| {
            let listener = Listener {
                port: 8123,
                protocol: Protocol::Tcp,
                addr: "127.0.0.1".parse().unwrap(),
                inode,
                uid: 0,
                owners: Vec::new(),
                container: None,
            };
            let classification = troll_probe::Classification {
                project: None,
                kind: Kind::System,
            };
            serde_json::to_value(ListenerOutput::new(
                listener,
                classification,
                &Default::default(),
            ))
            .unwrap()
        };
        assert_eq!(render(u64::MAX)["id"], u64::MAX.to_string());
        assert_ne!(render(u64::MAX)["id"], render(u64::MAX - 1)["id"]);
    }

    #[test]
    fn active_checks_reject_partial_ownership_evidence() {
        struct Partial;
        impl ListenerProbe for Partial {
            fn report(&self) -> Result<troll_probe::ProbeReport, ProbeError> {
                Err(ProbeError::new("fixture scan warning"))
            }
            fn discovery(&self) -> Result<(troll_probe::ProbeReport, Vec<Protocol>), ProbeError> {
                panic!("ownership must not use partial discovery")
            }
        }
        assert!(ownership_report(&Partial).is_err());
    }

    #[test]
    fn failed_protocol_cannot_prove_silence_or_reclaimability() {
        let observed = ListenersByPort::new(vec![], vec![], vec![], 1, &[Protocol::Udp]);
        assert_eq!(observed.bind_status(8123, Protocol::Udp, &[]), "unknown");
        assert!(observed.is_listening_proto(8123, Protocol::Udp).is_err());
        assert_eq!(observed.bind_status(8123, Protocol::Tcp, &[]), "silent");
        assert!(!observed.is_listening(8123).unwrap());
    }

    #[test]
    fn ipv6_wildcard_listener_joins_ipv4_claim_and_keeps_its_address() {
        let mut observed = ListenersByPort::new(
            vec![ListenerOutput {
                id: "1".into(),
                port: 8123,
                protocol: Protocol::Tcp,
                bind: "::".parse().unwrap(),
                project: Some("socket-project".into()),
                kind: Kind::Ours,
                owners: Vec::new(),
                service_info: None,
                container: None,
            }],
            Vec::new(),
            Vec::new(),
            0,
            &[],
        );
        let rows = observed.attach(8123, Protocol::Tcp, "127.0.0.1".parse().unwrap(), None);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].bind.to_string(), "::");
        assert!(observed.into_unregistered(None, None, false).is_empty());
    }

    #[test]
    fn kind_filter_does_not_turn_a_registered_listener_into_an_unregistered_one() {
        let mut observed = ListenersByPort::new(
            vec![ListenerOutput {
                id: "1".into(),
                port: 8123,
                protocol: Protocol::Tcp,
                bind: "127.0.0.1".parse().unwrap(),
                project: None,
                kind: Kind::System,
                owners: Vec::new(),
                service_info: None,
                container: None,
            }],
            Vec::new(),
            Vec::new(),
            0,
            &[],
        );
        assert!(
            observed
                .attach(8123, Protocol::Tcp, "127.0.0.2".parse().unwrap(), None)
                .is_empty()
        );
        assert!(observed.is_listening(8123).unwrap());
        assert!(
            observed
                .attach(
                    8123,
                    Protocol::Tcp,
                    "127.0.0.1".parse().unwrap(),
                    Some(Kind::Ours)
                )
                .is_empty()
        );
        assert!(
            observed
                .into_unregistered(Some(Kind::System), None, false)
                .is_empty()
        );
    }
}
