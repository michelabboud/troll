use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    io::Write,
    net::IpAddr,
};

use time::OffsetDateTime;
use troll_core::{
    Clock, ListenerCheck, ProbeError, Registry, Role, SystemClock, binds_overlap, lease_state,
};
use troll_probe::{Kind, LinuxProbe, Listener, ListenerProbe};

use crate::{
    error::CliError,
    output::{
        self, CheckOutput, LeaseRow, ListOutput, ListenerOutput, PermanentRow, SCHEMA, TaggedLease,
        TaggedPermanent,
    },
};

use super::Context;

/// Capture the occupied TCP ports once. An incomplete scan cannot prove a port is free.
pub(super) fn allocation_snapshot(probe: &LinuxProbe) -> Result<HashSet<u16>, ProbeError> {
    probe.listening_ports()
}

pub(super) fn observe(
    context: &Context,
    probe: &LinuxProbe,
    mut listeners: Vec<Listener>,
    port: Option<u16>,
) -> Result<Vec<ListenerOutput>, CliError> {
    listeners.retain(|listener| port.is_none_or(|port| listener.port == port));
    if listeners.is_empty() {
        return Ok(Vec::new());
    }
    listeners.sort_by_key(|listener| (listener.port, listener.addr, listener.inode));
    let classifier = context.classifier(probe)?;
    Ok(listeners
        .into_iter()
        .map(|listener| {
            let classification = classifier.classify(&listener);
            ListenerOutput::new(listener, classification)
        })
        .collect())
}

fn build_check(context: &Context, port: u16) -> Result<CheckOutput, CliError> {
    let probe = context.probe()?;
    let mut registry = context.store.load()?;
    registry.permanent.retain(|entry| entry.port == port);
    registry.lease.retain(|entry| entry.port == port);
    registry.permanent.sort_by_key(|entry| entry.bind);
    registry.lease.sort_by_key(|entry| entry.bind);

    let scan = probe.report()?;
    let listeners = observe(context, probe, scan.listeners, Some(port))?;
    let verdict = if !listeners.is_empty()
        || scan.unparsed_listening_ports.contains(&port)
        || (scan.skipped_rows != 0 && probe.is_listening(port)?)
    {
        "in use"
    } else if !registry.permanent.is_empty() || !registry.lease.is_empty() {
        "claimed"
    } else {
        "free"
    };
    Ok(CheckOutput {
        schema: SCHEMA,
        port,
        verdict,
        permanent: registry.permanent,
        lease: registry.lease,
        listeners,
    })
}

pub(super) fn check(context: &Context, port: u16, json: bool) -> Result<(), CliError> {
    let result = build_tagged_check(context, port)?;
    let verdict = result.verdict;
    output::write(json, &result, |out| {
        writeln!(out, "Port {port} is {verdict}.")?;
        for claim in &result.permanent {
            let entry = &claim.entry;
            writeln!(
                out,
                "  Claim on {} for {} ({})  tag {}",
                entry.bind, entry.project, entry.service, claim.tag
            )?;
            if let Some(link) = &claim.link {
                writeln!(out, "    {link}")?;
            }
        }
        for lease in &result.lease {
            let entry = &lease.entry;
            let expiry = output::timestamp(entry.expires_at)?;
            writeln!(
                out,
                "  Lease on {} for {} until {expiry}  tag {}",
                entry.bind, entry.project, lease.tag
            )?;
        }
        if !result.listeners.is_empty() {
            writeln!(out, "Listeners\n{HEADINGS}")?;
        }
        for listener in &result.listeners {
            write_row(
                out,
                listener.port,
                listener.bind,
                listener.project.as_deref(),
                std::slice::from_ref(listener),
                "listening",
                None,
            )?;
        }
        Ok(())
    })
}

pub(crate) fn build_tagged_check(
    context: &Context,
    port: u16,
) -> Result<CheckOutput<TaggedPermanent, TaggedLease>, CliError> {
    let result = build_check(context, port)?;
    Ok(CheckOutput {
        schema: result.schema,
        port: result.port,
        verdict: result.verdict,
        permanent: result.permanent.into_iter().map(Into::into).collect(),
        lease: result.lease.into_iter().map(Into::into).collect(),
        listeners: result.listeners,
    })
}

pub(super) fn list(
    context: &Context,
    kind: Option<Kind>,
    role: Option<Role>,
    json: bool,
) -> Result<(), CliError> {
    let result = build_list(context, kind, role)?;
    output::write(json, &result, |out| write_list(out, &result))
}

pub(crate) fn build_list(
    context: &Context,
    kind: Option<Kind>,
    role: Option<Role>,
) -> Result<ListOutput, CliError> {
    let probe = context.probe()?;
    let mut registry = context.store.load()?;
    let scan = probe.report()?;
    let mut observed = ListenersByPort::new(
        observe(context, probe, scan.listeners, None)?,
        scan.unparsed_listening_ports,
        scan.unreadable_rows,
    );
    registry
        .permanent
        .sort_by_key(|entry| (entry.port, entry.bind));
    registry.lease.sort_by_key(|entry| (entry.port, entry.bind));

    let mut result = ListOutput {
        schema: SCHEMA,
        complete: scan.skipped_rows == 0,
        skipped_rows: scan.skipped_rows,
        services: Vec::new(),
        apps: Vec::new(),
        leases: Vec::new(),
        unregistered: Vec::new(),
    };
    for entry in registry.permanent {
        let listeners = observed.attach(entry.port, entry.bind, kind);
        if role.is_some_and(|role| role != entry.role) || (kind.is_some() && listeners.is_empty()) {
            continue;
        }
        let section = match entry.role {
            Role::Service => &mut result.services,
            Role::App => &mut result.apps,
        };
        section.push(PermanentRow {
            status: observed.bind_status(entry.port, &listeners),
            claim: entry.into(),
            listeners,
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

        let now = SystemClock.now();
        for entry in registry.lease {
            let listeners = observed.attach(entry.port, entry.bind, kind);
            if kind.is_some() && listeners.is_empty() {
                continue;
            }
            let state = lease_state(&entry, &observed, probe, now);
            result.leases.push(LeaseRow {
                group_tag: entry
                    .group
                    .as_ref()
                    .and_then(|group| group_tags.get(group))
                    .cloned(),
                state: output::lease_state_name(state),
                status: observed.bind_status(entry.port, &listeners),
                lease: entry.into(),
                listeners,
            });
        }
        result.unregistered = observed.into_unregistered(kind);
    }
    Ok(result)
}

struct Observation {
    socket: ListenerOutput,
    registered: bool,
}

struct ListenersByPort {
    sockets: BTreeMap<u16, Vec<Observation>>,
    unparsed_ports: Vec<u16>,
    unreadable_rows: usize,
}

impl ListenersByPort {
    fn new(
        listeners: Vec<ListenerOutput>,
        unparsed_ports: Vec<u16>,
        unreadable_rows: usize,
    ) -> Self {
        let mut sockets = BTreeMap::<_, Vec<_>>::new();
        for socket in listeners {
            sockets.entry(socket.port).or_default().push(Observation {
                socket,
                registered: false,
            });
        }
        Self {
            sockets,
            unparsed_ports,
            unreadable_rows,
        }
    }

    fn attach(&mut self, port: u16, bind: IpAddr, kind: Option<Kind>) -> Vec<ListenerOutput> {
        self.sockets
            .get_mut(&port)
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

    fn bind_status(&self, port: u16, listeners: &[ListenerOutput]) -> &'static str {
        if !listeners.is_empty() {
            "listening"
        } else if self.unreadable_rows != 0 || self.unparsed_ports.contains(&port) {
            "unknown"
        } else {
            "silent"
        }
    }

    fn into_unregistered(self, kind: Option<Kind>) -> Vec<ListenerOutput> {
        self.sockets
            .into_values()
            .flatten()
            .filter(|observation| {
                !observation.registered && kind.is_none_or(|kind| observation.socket.kind == kind)
            })
            .map(|observation| observation.socket)
            .collect()
    }
}

// Lease state uses the core's port-wide listening check. Display status uses
// overlapping binds, so the two can differ when a distinct bind is listening.
impl ListenerCheck for ListenersByPort {
    fn is_listening(&self, port: u16) -> Result<bool, ProbeError> {
        if self.sockets.contains_key(&port) || self.unparsed_ports.contains(&port) {
            return Ok(true);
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

fn write_list(out: &mut dyn Write, result: &ListOutput) -> Result<(), CliError> {
    output::write_listener_scan_warning(out, result.skipped_rows)?;
    for (title, rows) in [("Services", &result.services), ("Apps", &result.apps)] {
        writeln!(out, "{title}\n{HEADINGS}")?;
        for row in rows {
            let entry = &row.claim.entry;
            write_row(
                out,
                entry.port,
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
            listener.bind,
            listener.project.as_deref(),
            std::slice::from_ref(listener),
            "listening",
            None,
        )?;
    }
    Ok(())
}

fn write_row(
    out: &mut dyn Write,
    port: u16,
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
    let owners: BTreeSet<_> = listeners
        .iter()
        .flat_map(|listener| listener.owners.iter())
        .map(|owner| (owner.pid, owner.name.as_deref()))
        .collect();
    let owner = if owners.is_empty() {
        "-".to_owned()
    } else {
        owners
            .into_iter()
            .map(|(pid, name)| format!("{pid} ({})", visible_text(name.unwrap_or("?"))))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let project = visible_text(project.unwrap_or("-"));
    let bind = bind.to_string();
    write!(
        out,
        "{port:<5}  {bind:<15}  {status:<9}  {project:<16}  {kind:<12}  {owner}"
    )?;
    if let Some((state, expires_at)) = lease {
        write!(out, "   {state} / {}", output::timestamp(expires_at)?)?;
    }
    writeln!(out)?;
    Ok(())
}

fn visible_text(text: &str) -> String {
    let mut visible = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_control() {
            visible.extend(character.escape_default());
        } else {
            visible.push(character);
        }
    }
    visible
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listener_json_uses_the_socket_inode_as_its_id() {
        let render = |inode| {
            let listener = Listener {
                port: 8123,
                addr: "127.0.0.1".parse().unwrap(),
                inode,
                uid: 0,
                owners: Vec::new(),
            };
            let classification = troll_probe::Classification {
                project: None,
                kind: Kind::System,
            };
            serde_json::to_value(ListenerOutput::new(listener, classification)).unwrap()
        };
        assert_eq!(render(u64::MAX)["id"], u64::MAX.to_string());
        assert_ne!(render(u64::MAX)["id"], render(u64::MAX - 1)["id"]);
    }

    #[test]
    fn ipv6_wildcard_listener_joins_ipv4_claim_and_keeps_its_address() {
        let mut observed = ListenersByPort::new(
            vec![ListenerOutput {
                id: "1".into(),
                port: 8123,
                bind: "::".parse().unwrap(),
                project: Some("socket-project".into()),
                kind: Kind::Ours,
                owners: Vec::new(),
            }],
            Vec::new(),
            0,
        );
        let rows = observed.attach(8123, "127.0.0.1".parse().unwrap(), None);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].bind.to_string(), "::");
        assert!(observed.into_unregistered(None).is_empty());
    }

    #[test]
    fn kind_filter_does_not_turn_a_registered_listener_into_an_unregistered_one() {
        let mut observed = ListenersByPort::new(
            vec![ListenerOutput {
                id: "1".into(),
                port: 8123,
                bind: "127.0.0.1".parse().unwrap(),
                project: None,
                kind: Kind::System,
                owners: Vec::new(),
            }],
            Vec::new(),
            0,
        );
        assert!(
            observed
                .attach(8123, "127.0.0.2".parse().unwrap(), None)
                .is_empty()
        );
        assert!(observed.is_listening(8123).unwrap());
        assert!(
            observed
                .attach(8123, "127.0.0.1".parse().unwrap(), Some(Kind::Ours))
                .is_empty()
        );
        assert!(observed.into_unregistered(Some(Kind::System)).is_empty());
    }
}
