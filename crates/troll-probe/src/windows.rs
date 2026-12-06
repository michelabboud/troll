//! Windows listener, excluded-range, and process probe built on read-only OS
//! utilities (`netstat`, `netsh`, PowerShell CIM) with zero `unsafe` code.

use std::{
    collections::{HashMap, HashSet},
    ops::RangeInclusive,
    os::windows::process::CommandExt,
    process::{Command, Stdio},
};

use troll_core::{ListenerCheck, ProbeError, ProcessCheck, Protocol};

use crate::{
    ListenerProbe, ProbeReport,
    windows_parse::{
        WindowsProcessInfo, parse_boot_id, parse_netsh_dynamic_port_range,
        parse_netsh_excluded_ranges, parse_netstat_listeners, parse_windows_process_lines,
    },
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub(crate) const DEFAULT_THIRD_PARTY: &[&str] = &[
    "docker-proxy",
    "com.docker.*",
    "wslrelay.exe",
    "wslrelay",
    "vpnkit.exe",
    "qemu-system-*",
    "adb.exe",
    "adb",
    "System",
    "svchost.exe",
];

pub(crate) fn service_unit(_pid: u32) -> Option<String> {
    None
}

/// Read-only Windows probe using `netstat`, `netsh`, and PowerShell CIM queries.
#[derive(Clone, Debug, Default)]
pub struct WindowsProbe;

impl WindowsProbe {
    pub fn new() -> Self {
        Self
    }

    /// Read the dynamic/ephemeral TCP port range from `netsh int ipv4 show dynamicport tcp`.
    pub fn ephemeral_range(&self) -> Result<Option<RangeInclusive<u16>>, ProbeError> {
        let text = run_hidden("netsh", &["int", "ipv4", "show", "dynamicport", "tcp"])?;
        let range = parse_netsh_dynamic_port_range(&text).ok_or_else(|| {
            ProbeError::new("could not parse Windows dynamic TCP port range from netsh")
        })?;
        Ok(Some(range))
    }

    /// Read Windows Hyper-V / WinNAT excluded TCP port ranges (IPv4 and IPv6).
    pub fn excluded_ranges(&self) -> Result<Vec<RangeInclusive<u16>>, ProbeError> {
        self.excluded_ranges_for_proto("protocol=tcp")
    }

    /// Read Windows Hyper-V / WinNAT excluded UDP port ranges (IPv4 and IPv6).
    pub fn excluded_udp_ranges(&self) -> Result<Vec<RangeInclusive<u16>>, ProbeError> {
        self.excluded_ranges_for_proto("protocol=udp")
    }

    fn excluded_ranges_for_proto(
        &self,
        proto_arg: &str,
    ) -> Result<Vec<RangeInclusive<u16>>, ProbeError> {
        let mut ranges = Vec::new();
        for family in ["ipv4", "ipv6"] {
            if let Ok(text) = run_hidden(
                "netsh",
                &["int", family, "show", "excludedportrange", proto_arg],
            ) {
                ranges.extend(parse_netsh_excluded_ranges(&text));
            }
        }
        ranges.sort_by_key(|r| (*r.start(), *r.end()));
        ranges.dedup();
        Ok(ranges)
    }

    /// Snapshot currently listening TCP ports.
    pub fn listening_ports(&self) -> Result<HashSet<u16>, ProbeError> {
        self.listening_ports_proto(Protocol::Tcp)
    }

    /// Snapshot currently listening TCP or bound unconnected UDP ports for `protocol`.
    pub fn listening_ports_proto(&self, protocol: Protocol) -> Result<HashSet<u16>, ProbeError> {
        let protos: &[&str] = match protocol {
            Protocol::Tcp => &["TCP", "TCPv6"],
            Protocol::Udp => &["UDP", "UDPv6"],
        };
        let mut combined = String::new();
        for proto in protos {
            if let Ok(text) = run_hidden("netstat", &["-ano", "-p", proto]) {
                combined.push_str(&text);
                combined.push('\n');
            }
        }
        if combined.is_empty() {
            return Err(ProbeError::new(format!(
                "netstat returned no output for {protocol}"
            )));
        }
        let report = parse_netstat_listeners(&combined);
        if report.unreadable_rows != 0 {
            return Err(ProbeError::new(format!(
                "listener scan was incomplete ({} unreadable rows)",
                report.unreadable_rows
            )));
        }
        Ok(report
            .listeners
            .into_iter()
            .filter(|l| l.protocol == protocol)
            .map(|l| l.port)
            .collect())
    }

    /// Windows uses SIDs rather than numeric POSIX UIDs; return 0 to match owner entries.
    pub fn current_uid(&self) -> Result<u32, ProbeError> {
        Ok(0)
    }

    /// OS boot timestamp from `Win32_OperatingSystem.LastBootUpTime`.
    pub fn boot_id(&self) -> Result<String, ProbeError> {
        let text = run_powershell(
            "(Get-CimInstance Win32_OperatingSystem).LastBootUpTime.ToUniversalTime().ToString('o')",
        )?;
        parse_boot_id(&text).ok_or_else(|| {
            ProbeError::new("could not read Windows boot timestamp from Win32_OperatingSystem")
        })
    }

    /// Process creation timestamp token for the current process.
    pub fn current_process_start_time(&self) -> Result<u64, ProbeError> {
        let pid = std::process::id();
        self.process_start_time(pid)?.ok_or_else(|| {
            ProbeError::new(format!(
                "could not read start time for current process {pid}"
            ))
        })
    }

    /// Process creation timestamp token for `pid`, or `None` if no such process is running.
    pub fn process_start_time(&self, pid: u32) -> Result<Option<u64>, ProbeError> {
        if pid == 0 {
            return Ok(None);
        }
        let info = query_processes(&[pid])?;
        Ok(info.get(&pid).and_then(|p| p.start_token))
    }
}

impl ListenerProbe for WindowsProbe {
    fn report(&self) -> Result<ProbeReport, ProbeError> {
        let mut combined = String::new();
        for proto in ["TCP", "TCPv6", "UDP", "UDPv6"] {
            if let Ok(text) = run_hidden("netstat", &["-ano", "-p", proto]) {
                combined.push_str(&text);
                combined.push('\n');
            }
        }
        if combined.is_empty() {
            return Err(ProbeError::new(
                "netstat returned no output for TCP, TCPv6, UDP, or UDPv6",
            ));
        }

        let mut report = parse_netstat_listeners(&combined);
        let pids: Vec<u32> = report
            .listeners
            .iter()
            .flat_map(|l| l.owners.iter().map(|o| o.pid))
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        if !pids.is_empty()
            && let Ok(procs) = query_processes(&pids)
        {
            for listener in &mut report.listeners {
                for owner in &mut listener.owners {
                    if let Some(info) = procs.get(&owner.pid) {
                        owner.name = info.name.clone();
                        owner.exe = info.exe.clone();
                    }
                }
            }
        }
        Ok(report)
    }
}

impl ListenerCheck for WindowsProbe {
    fn is_listening(&self, port: u16) -> Result<bool, ProbeError> {
        self.is_listening_proto(port, Protocol::Tcp)
    }

    fn is_listening_proto(&self, port: u16, protocol: Protocol) -> Result<bool, ProbeError> {
        Ok(self.listening_ports_proto(protocol)?.contains(&port))
    }
}

impl ProcessCheck for WindowsProbe {
    fn is_alive(&self, pid: u32) -> Result<bool, ProbeError> {
        Ok(self.process_start_time(pid)?.is_some())
    }
}

fn query_processes(pids: &[u32]) -> Result<HashMap<u32, WindowsProcessInfo>, ProbeError> {
    if pids.is_empty() {
        return Ok(HashMap::new());
    }
    let filter = pids
        .iter()
        .map(|pid| format!("ProcessId={pid}"))
        .collect::<Vec<_>>()
        .join(" OR ");
    let script = format!(
        "Get-CimInstance Win32_Process -Filter \"{filter}\" | ForEach-Object {{ \
         $t = if ($_.CreationDate) {{ $_.CreationDate.ToUniversalTime().Ticks }} else {{ '' }}; \
         \"$($_.ProcessId)`t$($_.Name)`t$($_.ExecutablePath)`t$t\" }}"
    );
    let text = run_powershell(&script)?;
    Ok(parse_windows_process_lines(&text))
}

fn run_powershell(script: &str) -> Result<String, ProbeError> {
    run_hidden(
        "powershell",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            script,
        ],
    )
}

fn run_hidden(program: &str, args: &[&str]) -> Result<String, ProbeError> {
    let output = Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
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
