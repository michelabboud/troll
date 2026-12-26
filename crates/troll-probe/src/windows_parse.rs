//! Pure parsers for Windows `netstat`, `netsh`, and PowerShell/CIM outputs.
//!
//! Compiled and unit-tested on every platform so Windows parsing logic is
//! continuously verified even on Linux CI.

use std::{
    collections::{BTreeMap, HashMap},
    net::{IpAddr, Ipv6Addr},
    ops::RangeInclusive,
    path::PathBuf,
};

use troll_core::{ProbeError, Protocol};

use crate::{Listener, Owner, ProbeReport};

#[derive(Clone, Debug, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) struct WindowsProcessInfo {
    pub name: Option<String>,
    pub exe: Option<PathBuf>,
    pub start_token: Option<u64>,
}

/// Read every address family needed for a listener snapshot. A failed family
/// cannot be treated as an empty socket table.
#[allow(dead_code)]
pub(crate) fn scan_netstat_listeners(
    mut read: impl FnMut(&str) -> Result<String, ProbeError>,
    protocol: Option<Protocol>,
) -> Result<ProbeReport, ProbeError> {
    let protos: &[&str] = match protocol {
        Some(Protocol::Tcp) => &["TCP", "TCPv6"],
        Some(Protocol::Udp) => &["UDP", "UDPv6"],
        None => &["TCP", "TCPv6", "UDP", "UDPv6"],
    };
    let mut combined = String::new();
    for proto in protos {
        let text = read(proto).map_err(|error| {
            ProbeError::new(format!("netstat {proto} listener scan failed: {error}"))
        })?;
        if text.trim().is_empty() {
            return Err(ProbeError::new(format!(
                "netstat returned no output for {proto}"
            )));
        }
        combined.push_str(&text);
        combined.push('\n');
    }
    Ok(parse_netstat_listeners(&combined))
}

/// Parse `netstat -ano -p TCP`/`TCPv6`/`UDP`/`UDPv6` output into a [`ProbeReport`].
#[allow(dead_code)]
pub(crate) fn parse_netstat_listeners(text: &str) -> ProbeReport {
    let mut sockets: BTreeMap<(u16, Protocol, IpAddr), Vec<Owner>> = BTreeMap::new();
    let mut skipped_rows = 0usize;
    let mut unreadable_rows = 0usize;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split_whitespace().collect();
        let (protocol, local_col, pid_col) = if cols.len() >= 5
            && cols[0].eq_ignore_ascii_case("TCP")
            && cols[3].eq_ignore_ascii_case("LISTENING")
        {
            (Protocol::Tcp, cols[1], cols[4])
        } else if cols.len() >= 4 && cols[0].eq_ignore_ascii_case("UDP") && cols[2] == "*:*" {
            (Protocol::Udp, cols[1], cols[3])
        } else {
            continue;
        };
        let Some((addr, port)) = parse_windows_endpoint(local_col) else {
            skipped_rows += 1;
            unreadable_rows += 1;
            continue;
        };
        if port == 0 {
            continue;
        }
        let pid = pid_col.parse::<u32>().ok();
        let entry = sockets.entry((port, protocol, addr)).or_default();
        if let Some(pid) = pid
            && pid != 0
            && !entry.iter().any(|o| o.pid == pid)
        {
            entry.push(Owner {
                pid,
                name: None,
                exe: None,
                cwd: None,
                uid: Some(0),
            });
        }
    }

    let mut listeners: Vec<Listener> = sockets
        .into_iter()
        .map(|((port, protocol, addr), mut owners)| {
            owners.sort_by_key(|o| o.pid);
            Listener {
                port,
                protocol,
                addr,
                inode: synthetic_socket_id(addr, port, protocol),
                uid: 0,
                owners,
                container: None,
            }
        })
        .collect();
    listeners.sort_by_key(|l| (l.port, l.protocol, l.addr, l.inode));

    ProbeReport {
        listeners,
        skipped_rows,
        unreadable_rows,
        unparsed_listening_ports: Vec::new(),
        unparsed_udp_listening_ports: Vec::new(),
    }
}

/// Parse `netsh int ipv4/ipv6 show excludedportrange protocol=tcp` output.
#[allow(dead_code)]
pub(crate) fn parse_netsh_excluded_ranges(text: &str) -> Vec<RangeInclusive<u16>> {
    let mut ranges: Vec<RangeInclusive<u16>> = Vec::new();
    for raw_line in text.lines() {
        let cols: Vec<&str> = raw_line.split_whitespace().collect();
        if cols.len() < 2 {
            continue;
        }
        // Match `<start> <end>` optionally followed by `*` (administered exclusion).
        let (Ok(start), Ok(end)) = (cols[0].parse::<u16>(), cols[1].parse::<u16>()) else {
            continue;
        };
        if start == 0 || start > end {
            continue;
        }
        if cols.len() == 2 || (cols.len() == 3 && cols[2] == "*") {
            ranges.push(start..=end);
        }
    }
    ranges.sort_by_key(|r| (*r.start(), *r.end()));
    ranges.dedup();
    ranges
}

/// Parse `netsh int ipv4 show dynamicport tcp` output into an inclusive range.
#[allow(dead_code)]
pub(crate) fn parse_netsh_dynamic_port_range(text: &str) -> Option<RangeInclusive<u16>> {
    let mut start: Option<u32> = None;
    let mut count: Option<u32> = None;
    for raw_line in text.lines() {
        let Some((key, value)) = raw_line.split_once(':') else {
            continue;
        };
        let key_lower = key.trim().to_ascii_lowercase();
        let val = value.trim().parse::<u32>().ok();
        if key_lower.contains("start port") {
            start = val;
        } else if key_lower.contains("number of ports") {
            count = val;
        }
    }
    let (Some(start), Some(count)) = (start, count) else {
        return None;
    };
    if start == 0 || count == 0 || start > u32::from(u16::MAX) {
        return None;
    }
    let end = start.saturating_add(count - 1).min(u32::from(u16::MAX));
    let start = u16::try_from(start).ok()?;
    let end = u16::try_from(end).ok()?;
    (start <= end).then_some(start..=end)
}

/// Parse tab-separated `ProcessId\tName\tExecutablePath\tCreationTicks` rows.
#[allow(dead_code)]
pub(crate) fn parse_windows_process_lines(text: &str) -> HashMap<u32, WindowsProcessInfo> {
    let mut map = HashMap::new();
    for raw_line in text.lines() {
        let line = raw_line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let mut parts = line.splitn(4, '\t');
        let Some(pid) = parts.next().and_then(|s| s.trim().parse::<u32>().ok()) else {
            continue;
        };
        let name = parts
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let exe = parts
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        let start_token = parts
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .and_then(|s| s.parse::<u64>().ok().or_else(|| Some(hash_str(s))));
        map.insert(
            pid,
            WindowsProcessInfo {
                name,
                exe,
                start_token,
            },
        );
    }
    map
}

/// Parse trimmed OS boot timestamp string into a boot ID.
#[allow(dead_code)]
pub(crate) fn parse_boot_id(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return None;
    }
    Some(trimmed.to_owned())
}

fn parse_windows_endpoint(raw: &str) -> Option<(IpAddr, u16)> {
    if let Some(rest) = raw.strip_prefix('[') {
        let (host, port_str) = rest.split_once("]:")?;
        let host = host.split('%').next()?;
        let addr = IpAddr::V6(host.parse::<Ipv6Addr>().ok()?);
        let port: u16 = port_str.parse().ok()?;
        return Some((addr, port));
    }
    let (host, port_str) = raw.rsplit_once(':')?;
    let addr = host.parse::<IpAddr>().ok()?;
    let port: u16 = port_str.parse().ok()?;
    Some((addr, port))
}

fn hash_str(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash.max(1)
}

fn synthetic_socket_id(addr: IpAddr, port: u16, protocol: Protocol) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |bytes: &[u8]| {
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    mix(&[match protocol {
        Protocol::Tcp => 0,
        Protocol::Udp => 1,
    }]);
    match addr {
        IpAddr::V4(v4) => {
            mix(&[4]);
            mix(&v4.octets());
        }
        IpAddr::V6(v6) => {
            mix(&[6]);
            mix(&v6.octets());
        }
    }
    mix(&port.to_le_bytes());
    hash
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use super::*;
    #[test]
    fn snapshot_refuses_each_failed_or_empty_address_family() {
        for failed in ["TCP", "TCPv6", "UDP", "UDPv6"] {
            for empty in [false, true] {
                let error = scan_netstat_listeners(
                    |proto| {
                        if proto == failed {
                            if empty {
                                Ok(String::new())
                            } else {
                                Err(ProbeError::new("fixture command denied"))
                            }
                        } else {
                            Ok("  Proto Local Address Foreign Address State PID\n\
                                TCP 127.0.0.1:8123 0.0.0.0:0 LISTENING 42\n"
                                .into())
                        }
                    },
                    None,
                )
                .unwrap_err();
                assert!(error.to_string().contains(failed), "{error}");
            }
        }
    }

    #[test]
    fn protocol_snapshot_requires_both_matching_families() {
        for (protocol, expected) in [
            (Protocol::Tcp, ["TCP", "TCPv6"]),
            (Protocol::Udp, ["UDP", "UDPv6"]),
        ] {
            let mut read = Vec::new();
            let report = scan_netstat_listeners(
                |proto| {
                    read.push(proto.to_owned());
                    Ok("  Proto Local Address Foreign Address State PID\n".into())
                },
                Some(protocol),
            )
            .unwrap();
            assert_eq!(read, expected);
            assert!(report.listeners.is_empty());
            assert_eq!(report.skipped_rows, 0);
        }
    }
    #[test]
    fn parses_netstat_ipv4_and_ipv6_listening_rows_only() {
        let sample = "\r\n\
Active Connections\r\n\
\r\n\
  Proto  Local Address          Foreign Address        State           PID\r\n\
  TCP    0.0.0.0:135            0.0.0.0:0              LISTENING       1120\r\n\
  TCP    127.0.0.1:7201         0.0.0.0:0              LISTENING       8420\r\n\
  TCP    127.0.0.1:7201         127.0.0.1:52010        ESTABLISHED     8420\r\n\
  TCP    [::]:8080              [::]:0                 LISTENING       4100\r\n\
  TCP    [::1]:3000             [::]:0                 LISTENING       9001\r\n\
  TCP    [fe80::1%12]:9090      [::]:0                 LISTENING       9002\r\n\
  TCP    bad-endpoint           0.0.0.0:0              LISTENING       9999\r\n";

        let report = parse_netstat_listeners(sample);
        assert_eq!(report.skipped_rows, 1);
        assert_eq!(report.unreadable_rows, 1);
        assert_eq!(report.listeners.len(), 5);

        assert_eq!(report.listeners[0].port, 135);
        assert_eq!(report.listeners[0].addr, IpAddr::V4(Ipv4Addr::UNSPECIFIED));
        assert_eq!(report.listeners[0].owners[0].pid, 1120);

        assert_eq!(report.listeners[1].port, 3000);
        assert_eq!(report.listeners[1].addr, IpAddr::V6(Ipv6Addr::LOCALHOST));

        assert_eq!(report.listeners[2].port, 7201);
        assert_eq!(report.listeners[2].addr, IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_eq!(report.listeners[2].owners.len(), 1);

        assert_eq!(report.listeners[3].port, 8080);
        assert_eq!(report.listeners[3].addr, IpAddr::V6(Ipv6Addr::UNSPECIFIED));

        assert_eq!(report.listeners[4].port, 9090);
    }

    #[test]
    fn parses_netsh_excluded_port_ranges_and_dynamic_range() {
        let excluded = "\r\n\
Protocol tcp Port Exclusion Ranges\r\n\
\r\n\
Start Port    End Port\r\n\
----------    --------\r\n\
      5357        5357\r\n\
      5432        5531\r\n\
     50000       50059     *\r\n\
\r\n\
* - Administered port exclusions.\r\n";
        assert_eq!(
            parse_netsh_excluded_ranges(excluded),
            vec![5357..=5357, 5432..=5531, 50000..=50059]
        );

        let dynamic = "\r\n\
Protocol tcp Dynamic Port Range\r\n\
---------------------------------\r\n\
Start Port      : 49152\r\n\
Number of Ports : 16384\r\n";
        assert_eq!(parse_netsh_dynamic_port_range(dynamic), Some(49152..=65535));
    }

    #[test]
    fn parses_windows_process_lines_and_boot_id() {
        let procs = "8420\ttroll.exe\tC:\\Users\\demo\\.cargo\\bin\\troll.exe\t638690000000000000\r\n\
4100\tnode.exe\t\t638690000001000000\r\n";
        let map = parse_windows_process_lines(procs);
        let p = map.get(&8420).unwrap();
        assert_eq!(p.name.as_deref(), Some("troll.exe"));
        assert_eq!(
            p.exe,
            Some(PathBuf::from(r"C:\Users\demo\.cargo\bin\troll.exe"))
        );
        assert_eq!(p.start_token, Some(638_690_000_000_000_000));

        let node = map.get(&4100).unwrap();
        assert_eq!(node.name.as_deref(), Some("node.exe"));
        assert_eq!(node.exe, None);

        assert_eq!(
            parse_boot_id("2026-12-06T01:00:00Z\r\n"),
            Some("2026-12-06T01:00:00Z".into())
        );
    }

    #[test]
    fn parses_netstat_udp_unconnected_rows_alongside_tcp() {
        let sample = "\r\n\
  Proto  Local Address          Foreign Address        State           PID\r\n\
  TCP    127.0.0.1:5353         0.0.0.0:0              LISTENING       1001\r\n\
  UDP    0.0.0.0:5353           *:*                                    1002\r\n\
  UDP    [::1]:5353             *:*                                    1003\r\n\
  UDP    127.0.0.1:55555        8.8.8.8:53                             1004\r\n";

        let report = parse_netstat_listeners(sample);
        assert_eq!(report.skipped_rows, 0);
        assert_eq!(report.listeners.len(), 3);
        assert_eq!(report.listeners[0].protocol, Protocol::Tcp);
        assert_eq!(report.listeners[1].protocol, Protocol::Udp);
        assert_eq!(report.listeners[1].owners[0].pid, 1002);
        assert_eq!(report.listeners[2].protocol, Protocol::Udp);
        assert_eq!(report.listeners[2].owners[0].pid, 1003);
    }
}
