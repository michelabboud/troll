use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    net::IpAddr,
};

use time::OffsetDateTime;
use troll_core::{Clock, ListenerCheck, ProbeError, Role, SystemClock, binds_overlap, lease_state};
use troll_probe::{Kind, LinuxProbe, ListenerProbe};

use crate::{
    error::CliError,
    output::{self, CheckOutput, LeaseRow, ListOutput, ListenerOutput, PermanentRow, SCHEMA},
    platform,
};

use super::Context;

pub(super) fn observe(
    context: &Context,
    probe: &LinuxProbe,
    port: Option<u16>,
) -> Result<Vec<ListenerOutput>, CliError> {
    let mut listeners = probe.listeners()?;
    listeners.retain(|listener| port.is_none_or(|port| listener.port == port));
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

pub(super) fn check(context: &Context, port: u16, json: bool) -> Result<(), CliError> {
    let probe = platform::probe()?;
    let mut registry = context.store.load()?;
    registry.permanent.retain(|entry| entry.port == port);
    registry.lease.retain(|entry| entry.port == port);
    registry.permanent.sort_by_key(|entry| entry.bind);
    registry.lease.sort_by_key(|entry| entry.bind);

    let listeners = observe(context, &probe, Some(port))?;
    let verdict = if !listeners.is_empty() {
        "in use"
    } else if !registry.permanent.is_empty() || !registry.lease.is_empty() {
        "claimed"
    } else {
        "free"
    };
    let result = CheckOutput {
        schema: SCHEMA,
        port,
        verdict,
        permanent: registry.permanent,
        lease: registry.lease,
        listeners,
    };

    output::write(json, &result, |out| {
        writeln!(out, "Port {port} is {verdict}.")?;
        for entry in &result.permanent {
            writeln!(
                out,
                "  Claim on {} for {} ({})",
                entry.bind, entry.project, entry.service
            )?;
        }
        for entry in &result.lease {
            let expiry = output::timestamp(entry.expires_at)?;
            writeln!(
                out,
                "  Lease on {} for {} until {expiry}",
                entry.bind, entry.project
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
                None,
            )?;
        }
        Ok(())
    })
}

pub(super) fn list(
    context: &Context,
    kind: Option<Kind>,
    role: Option<Role>,
    json: bool,
) -> Result<(), CliError> {
    let probe = platform::probe()?;
    let mut registry = context.store.load()?;
    let mut observed = ListenersByPort::new(observe(context, &probe, None)?);
    registry
        .permanent
        .sort_by_key(|entry| (entry.port, entry.bind));
    registry.lease.sort_by_key(|entry| (entry.port, entry.bind));

    let mut result = ListOutput {
        schema: SCHEMA,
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
            status: status(&listeners),
            entry,
            listeners,
        });
    }
    if role.is_none() {
        let now = SystemClock.now();
        for entry in registry.lease {
            let listeners = observed.attach(entry.port, entry.bind, kind);
            if kind.is_some() && listeners.is_empty() {
                continue;
            }
            result.leases.push(LeaseRow {
                state: output::lease_state_name(lease_state(&entry, &observed, &probe, now)),
                status: status(&listeners),
                entry,
                listeners,
            });
        }
        result.unregistered = observed.into_unregistered(kind);
    }
    output::write(json, &result, |out| write_list(out, &result))
}

struct Observation {
    socket: ListenerOutput,
    registered: bool,
}

struct ListenersByPort(BTreeMap<u16, Vec<Observation>>);

impl ListenersByPort {
    fn new(listeners: Vec<ListenerOutput>) -> Self {
        let mut ports = BTreeMap::<_, Vec<_>>::new();
        for socket in listeners {
            ports.entry(socket.port).or_default().push(Observation {
                socket,
                registered: false,
            });
        }
        Self(ports)
    }

    fn attach(&mut self, port: u16, bind: IpAddr, kind: Option<Kind>) -> Vec<ListenerOutput> {
        self.0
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

    fn into_unregistered(self, kind: Option<Kind>) -> Vec<ListenerOutput> {
        self.0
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
        Ok(self.0.contains_key(&port))
    }
}

fn status(listeners: &[ListenerOutput]) -> &'static str {
    if listeners.is_empty() {
        "silent"
    } else {
        "listening"
    }
}

const HEADINGS: &str = "PORT   BIND             STATUS     PROJECT           KIND          OWNER";

fn write_list(out: &mut dyn Write, result: &ListOutput) -> Result<(), CliError> {
    for (title, rows) in [("Services", &result.services), ("Apps", &result.apps)] {
        writeln!(out, "{title}\n{HEADINGS}")?;
        for row in rows {
            write_row(
                out,
                row.entry.port,
                row.entry.bind,
                Some(&row.entry.project),
                &row.listeners,
                None,
            )?;
        }
        writeln!(out)?;
    }

    writeln!(out, "Leases\n{HEADINGS}   STATE / EXPIRES AT")?;
    for row in &result.leases {
        write_row(
            out,
            row.entry.port,
            row.entry.bind,
            Some(&row.entry.project),
            &row.listeners,
            Some((row.state, row.entry.expires_at)),
        )?;
    }
    writeln!(out, "\nUnregistered\n{HEADINGS}")?;
    for listener in &result.unregistered {
        write_row(
            out,
            listener.port,
            listener.bind,
            listener.project.as_deref(),
            std::slice::from_ref(listener),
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
    let status = status(listeners);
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
    fn ipv6_wildcard_listener_joins_ipv4_claim_and_keeps_its_address() {
        let mut observed = ListenersByPort::new(vec![ListenerOutput {
            port: 8123,
            bind: "::".parse().unwrap(),
            project: Some("socket-project".into()),
            kind: Kind::Ours,
            owners: Vec::new(),
        }]);
        let rows = observed.attach(8123, "127.0.0.1".parse().unwrap(), None);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].bind.to_string(), "::");
        assert!(observed.into_unregistered(None).is_empty());
    }

    #[test]
    fn kind_filter_does_not_turn_a_registered_listener_into_an_unregistered_one() {
        let mut observed = ListenersByPort::new(vec![ListenerOutput {
            port: 8123,
            bind: "127.0.0.1".parse().unwrap(),
            project: None,
            kind: Kind::System,
            owners: Vec::new(),
        }]);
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
