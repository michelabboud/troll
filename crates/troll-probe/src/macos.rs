//! macOS listener and process probe built on read-only OS utilities (`lsof`,
//! `sysctl`, `ps`, `id`) with zero `unsafe` code.

use std::{
    collections::HashSet,
    ops::RangeInclusive,
    process::{Command, Stdio},
};

use troll_core::{ListenerCheck, ProbeError, ProcessCheck, Protocol};

use crate::{
    ListenerProbe, ProbeReport,
    macos_parse::{
        parse_boot_session_uuid, parse_lsof_listeners_with_proto, parse_lsof_paths,
        parse_ps_start_time_token, parse_sysctl_ephemeral_range,
    },
};

pub(crate) const DEFAULT_THIRD_PARTY: &[&str] = &[
    "docker-proxy",
    "com.docker.*",
    "mDNSResponder",
    "rapportd",
    "ControlCenter",
    "AirPlayXPCHelper",
    "qemu-system-*",
    "adb",
];

pub(crate) fn service_unit(_pid: u32) -> Option<String> {
    None
}

/// Read-only macOS probe using `lsof`, `sysctl`, and `ps`.
#[derive(Clone, Debug, Default)]
pub struct MacosProbe;

impl MacosProbe {
    pub fn new() -> Self {
        Self
    }

    /// Read `net.inet.ip.portrange.first` and `.last` via `sysctl`.
    pub fn ephemeral_range(&self) -> Result<Option<RangeInclusive<u16>>, ProbeError> {
        let first = run_command("sysctl", &["-n", "net.inet.ip.portrange.first"])?;
        let last = run_command("sysctl", &["-n", "net.inet.ip.portrange.last"])?;
        let range = parse_sysctl_ephemeral_range(&first, &last).ok_or_else(|| {
            ProbeError::new(format!(
                "invalid macOS sysctl ephemeral port range ({}, {})",
                first.trim(),
                last.trim()
            ))
        })?;
        Ok(Some(range))
    }

    /// macOS does not maintain separate OS excluded TCP blocks outside the ephemeral range.
    pub fn excluded_ranges(&self) -> Result<Vec<RangeInclusive<u16>>, ProbeError> {
        Ok(Vec::new())
    }

    /// macOS does not maintain separate OS excluded UDP blocks outside the ephemeral range.
    pub fn excluded_udp_ranges(&self) -> Result<Vec<RangeInclusive<u16>>, ProbeError> {
        Ok(Vec::new())
    }

    /// Snapshot currently listening TCP ports.
    pub fn listening_ports(&self) -> Result<HashSet<u16>, ProbeError> {
        self.listening_ports_proto(Protocol::Tcp)
    }

    /// Snapshot currently listening TCP or bound unconnected UDP ports for `protocol`.
    pub fn listening_ports_proto(&self, protocol: Protocol) -> Result<HashSet<u16>, ProbeError> {
        let report = self.scan_lsof(protocol)?;
        if report.unreadable_rows != 0 {
            return Err(ProbeError::new(format!(
                "listener scan was incomplete ({} unreadable rows)",
                report.unreadable_rows
            )));
        }
        Ok(report.listeners.into_iter().map(|l| l.port).collect())
    }

    fn scan_lsof(&self, protocol: Protocol) -> Result<ProbeReport, ProbeError> {
        let args: &[&str] = match protocol {
            Protocol::Tcp => &["-nP", "-iTCP", "-sTCP:LISTEN", "-F", "pcuftn"],
            Protocol::Udp => &["-nP", "-iUDP", "-F", "pcuftn"],
        };
        let output = Command::new("lsof")
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map_err(|err| ProbeError::new(format!("could not run lsof: {err}")))?;

        // `lsof` exits 1 with empty output when no sockets match the filter.
        if !output.status.success() && output.stdout.is_empty() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stderr.trim().is_empty() {
                return Ok(ProbeReport {
                    listeners: Vec::new(),
                    skipped_rows: 0,
                    unreadable_rows: 0,
                    unparsed_listening_ports: Vec::new(),
                    unparsed_udp_listening_ports: Vec::new(),
                });
            }
            return Err(ProbeError::new(format!(
                "lsof listener scan failed: {}",
                stderr.trim()
            )));
        }

        let text = String::from_utf8_lossy(&output.stdout);
        Ok(parse_lsof_listeners_with_proto(&text, protocol))
    }

    /// Current effective user ID via `id -u`.
    pub fn current_uid(&self) -> Result<u32, ProbeError> {
        let text = run_command("id", &["-u"])?;
        text.trim()
            .parse::<u32>()
            .map_err(|_| ProbeError::new(format!("could not parse uid from `id -u`: {text:?}")))
    }

    /// macOS boot session UUID from `sysctl -n kern.bootsessionuuid`.
    pub fn boot_id(&self) -> Result<String, ProbeError> {
        let text = run_command("sysctl", &["-n", "kern.bootsessionuuid"])?;
        parse_boot_session_uuid(&text)
            .ok_or_else(|| ProbeError::new("could not parse macOS boot session UUID from sysctl"))
    }

    /// Stable process start token for the current process.
    pub fn current_process_start_time(&self) -> Result<u64, ProbeError> {
        let pid = std::process::id();
        self.process_start_time(pid)?.ok_or_else(|| {
            ProbeError::new(format!(
                "could not read start time for current process {pid}"
            ))
        })
    }

    /// Stable process start token for `pid` from `ps -p <pid> -o lstart=`.
    pub fn process_start_time(&self, pid: u32) -> Result<Option<u64>, ProbeError> {
        if pid == 0 {
            return Ok(None);
        }
        let output = Command::new("ps")
            .env("LC_ALL", "C")
            .args(["-p", &pid.to_string(), "-o", "lstart="])
            .stdin(Stdio::null())
            .output()
            .map_err(|err| ProbeError::new(format!("could not run ps: {err}")))?;
        if !output.status.success() {
            return Ok(None);
        }
        let text = String::from_utf8_lossy(&output.stdout);
        Ok(parse_ps_start_time_token(&text))
    }
}

impl ListenerProbe for MacosProbe {
    fn report(&self) -> Result<ProbeReport, ProbeError> {
        let mut report = self.scan_lsof(Protocol::Tcp)?;
        if let Ok(udp) = self.scan_lsof(Protocol::Udp) {
            report.listeners.extend(udp.listeners);
            report.skipped_rows += udp.skipped_rows;
            report.unreadable_rows += udp.unreadable_rows;
            report
                .unparsed_udp_listening_ports
                .extend(udp.unparsed_udp_listening_ports);
        }
        report
            .listeners
            .sort_by_key(|l| (l.port, l.protocol, l.addr, l.inode));

        // Enrich owners with cwd and exe paths in one batched `lsof` call.
        let pids: Vec<String> = report
            .listeners
            .iter()
            .flat_map(|l| l.owners.iter().map(|o| o.pid))
            .collect::<HashSet<_>>()
            .into_iter()
            .map(|pid| pid.to_string())
            .collect();
        if !pids.is_empty() {
            let pid_list = pids.join(",");
            if let Ok(path_out) = Command::new("lsof")
                .args(["-nP", "-a", "-p", &pid_list, "-d", "cwd,txt", "-F", "pfn"])
                .stdin(Stdio::null())
                .output()
                && !path_out.stdout.is_empty()
            {
                let paths = parse_lsof_paths(&String::from_utf8_lossy(&path_out.stdout));
                for listener in &mut report.listeners {
                    for owner in &mut listener.owners {
                        if let Some((cwd, exe)) = paths.get(&owner.pid) {
                            owner.cwd = cwd.clone();
                            owner.exe = exe.clone();
                        }
                    }
                }
            }
        }
        Ok(report)
    }
}

impl ListenerCheck for MacosProbe {
    fn is_listening(&self, port: u16) -> Result<bool, ProbeError> {
        self.is_listening_proto(port, Protocol::Tcp)
    }

    fn is_listening_proto(&self, port: u16, protocol: Protocol) -> Result<bool, ProbeError> {
        Ok(self.listening_ports_proto(protocol)?.contains(&port))
    }
}

impl ProcessCheck for MacosProbe {
    fn is_alive(&self, pid: u32) -> Result<bool, ProbeError> {
        Ok(self.process_start_time(pid)?.is_some())
    }
}

fn run_command(program: &str, args: &[&str]) -> Result<String, ProbeError> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| ProbeError::new(format!("could not run {program}: {err}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(ProbeError::new(format!(
            "{program} {} failed: {}",
            args.join(" "),
            stderr.trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
