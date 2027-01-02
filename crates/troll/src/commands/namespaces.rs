//! Linux diagnostic only. No registry load, host port lookup, or container
//! enrichment belongs here. These ports have no authority over the host.

use std::net::IpAddr;

use serde::Serialize;
use troll_core::Protocol;

use crate::{
    error::CliError,
    output::{self, SCHEMA},
    platform,
    style::{Cell, Style, Table, display},
};

#[derive(Serialize)]
struct Report {
    schema: u32,
    unreadable_processes: usize,
    unreadable_namespaces: usize,
    namespaces: Vec<Namespace>,
}

#[derive(Serialize)]
struct Namespace {
    id: u64,
    skipped_rows: usize,
    unreadable_rows: usize,
    listeners: Vec<Socket>,
}

#[derive(Serialize)]
struct Socket {
    port: u16,
    protocol: Protocol,
    bind: IpAddr,
    inode: u64,
    uid: u32,
    owners: Vec<Owner>,
}

#[derive(Serialize)]
struct Owner {
    pid: u32,
    name: Option<String>,
}

pub(super) fn run(json: bool, style: Style) -> Result<(), CliError> {
    let scan = platform::proc_probe().network_namespaces()?;
    let mut namespaces = Vec::new();
    for ns in scan.namespaces {
        let mut rows = ns.report.listeners;
        rows.sort_unstable_by_key(|s| (s.port, s.protocol, s.addr, s.inode));
        let listeners = rows
            .into_iter()
            .map(|s| Socket {
                port: s.port,
                protocol: s.protocol,
                bind: s.addr,
                inode: s.inode,
                uid: s.uid,
                owners: s
                    .owners
                    .into_iter()
                    .map(|owner| Owner {
                        pid: owner.pid,
                        name: owner.name,
                    })
                    .collect(),
            })
            .collect();
        namespaces.push(Namespace {
            id: ns.id,
            skipped_rows: ns.report.skipped_rows,
            unreadable_rows: ns.report.unreadable_rows,
            listeners,
        });
    }
    let report = Report {
        schema: SCHEMA,
        unreadable_processes: scan.unreadable_processes,
        unreadable_namespaces: scan.unreadable_namespaces,
        namespaces,
    };
    output::write(json, &report, |out| {
        if report.namespaces.is_empty() {
            if report.unreadable_namespaces > 0 {
                writeln!(out, "No other network namespaces could be read.")?;
            } else {
                writeln!(out, "No other network namespaces visible.")?;
            }
        }
        for ns in &report.namespaces {
            writeln!(
                out,
                "{}",
                style.heading(&format!("Network namespace {}", ns.id))
            )?;
            let mut table = Table::new(&["Protocol", "Port", "Bind", "Owners (PID and name)"]);
            for socket in &ns.listeners {
                let port = socket.port.to_string();
                let owners = socket
                    .owners
                    .iter()
                    .map(|owner| match &owner.name {
                        Some(name) => format!("{} {}", owner.pid, display(name)),
                        None => owner.pid.to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                table.row(vec![
                    Cell::plain(socket.protocol.to_string()),
                    Cell::styled(&port, style.accent(&port)),
                    Cell::plain(socket.bind.to_string()),
                    Cell::plain(if owners.is_empty() {
                        "unknown".to_owned()
                    } else {
                        owners
                    }),
                ]);
            }
            if ns.listeners.is_empty() {
                writeln!(out, "  No visible listeners.")?;
            } else {
                write!(out, "{}", table.render(style, "  "))?;
            }
            output::write_listener_scan_warning(out, ns.skipped_rows, &[])?;
        }
        if report.unreadable_processes != 0 || report.unreadable_namespaces != 0 {
            writeln!(
                out,
                "Partial view. Unreadable processes {}. Unreadable namespaces {}.",
                report.unreadable_processes, report.unreadable_namespaces
            )?;
        }
        Ok(())
    })
}
