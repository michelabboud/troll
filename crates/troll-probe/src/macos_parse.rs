//! Pure parsers for macOS `lsof`, `sysctl`, and `ps` outputs.
//!
//! Compiled and unit-tested on every platform so macOS parsing logic is
//! continuously verified even on Linux CI.

use std::{
    collections::{BTreeMap, HashMap},
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    ops::RangeInclusive,
    path::PathBuf,
};

use troll_core::{ProbeError, Protocol};

use crate::{Listener, Owner, ProbeReport};

#[derive(Clone, Copy, Eq, PartialEq)]
enum AddrFamily {
    Ipv4,
    Ipv6,
    Unknown,
}

/// `lsof` exits 1 without output when no sockets match. Other failed exits,
/// including failures that produced partial output, cannot prove silence.
#[allow(dead_code)]
pub(crate) fn parse_lsof_output(
    code: Option<i32>,
    stdout: &[u8],
    stderr: &[u8],
    protocol: Protocol,
) -> Result<ProbeReport, ProbeError> {
    let diagnostic = String::from_utf8_lossy(stderr);
    let no_matches = code == Some(1) && stdout.is_empty() && diagnostic.trim().is_empty();
    if !no_matches && (code != Some(0) || !diagnostic.trim().is_empty()) {
        let status = code.map_or_else(|| "terminated".to_owned(), |code| format!("exit {code}"));
        return Err(ProbeError::new(format!(
            "lsof {protocol} listener scan failed ({status}): {}",
            diagnostic.trim()
        )));
    }
    let text = String::from_utf8_lossy(stdout);
    Ok(parse_lsof_listeners_with_proto(&text, protocol))
}

/// An aggregate report is complete only when both protocol scans succeed.
#[allow(dead_code)]
pub(crate) fn scan_lsof_listeners(
    mut read: impl FnMut(Protocol) -> Result<ProbeReport, ProbeError>,
) -> Result<ProbeReport, ProbeError> {
    Ok(combine(read(Protocol::Tcp)?, read(Protocol::Udp)?))
}

/// Keep only newline-terminated records from failed commands. A truncated
/// endpoint such as ":80" might actually have been ":8080".
#[cfg(any(target_os = "macos", test))]
pub(crate) fn discover_lsof(
    mut read: impl FnMut(Protocol) -> std::io::Result<(Option<i32>, Vec<u8>, Vec<u8>)>,
) -> (ProbeReport, Vec<Protocol>) {
    let mut failed = Vec::new();
    let mut scan = |protocol| {
        let output = read(protocol);
        if let Ok((code, stdout, stderr)) = &output
            && let Ok(report) = parse_lsof_output(*code, stdout, stderr, protocol)
        {
            if report.unreadable_rows != 0 {
                failed.push(protocol);
            }
            return report;
        }
        failed.push(protocol);
        let stdout = output.map(|(_, out, _)| out).unwrap_or_default();
        let end = stdout
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |i| i + 1);
        parse_lsof_listeners_with_proto(&String::from_utf8_lossy(&stdout[..end]), protocol)
    };
    (combine(scan(Protocol::Tcp), scan(Protocol::Udp)), failed)
}

fn combine(mut report: ProbeReport, udp: ProbeReport) -> ProbeReport {
    report.listeners.extend(udp.listeners);
    report.skipped_rows += udp.skipped_rows;
    report.unreadable_rows += udp.unreadable_rows;
    report
        .unparsed_udp_listening_ports
        .extend(udp.unparsed_udp_listening_ports);
    report
        .listeners
        .sort_by_key(|l| (l.port, l.protocol, l.addr, l.inode));
    report
}

/// Parse `lsof -nP -iTCP -sTCP:LISTEN -F pcuftn` output into a [`ProbeReport`].
#[allow(dead_code)]
pub(crate) fn parse_lsof_listeners(text: &str) -> ProbeReport {
    parse_lsof_listeners_with_proto(text, Protocol::Tcp)
}

/// Parse `lsof -nP -iTCP -sTCP:LISTEN -F pcuftn` or `-iUDP -F pcuftn` output.
/// For UDP, connected sockets containing `->` and unbound `*:*` sockets are ignored.
#[allow(dead_code)]
pub(crate) fn parse_lsof_listeners_with_proto(text: &str, protocol: Protocol) -> ProbeReport {
    let mut sockets: BTreeMap<(u16, IpAddr), (u32, Vec<Owner>)> = BTreeMap::new();
    let mut skipped_rows = 0usize;
    let mut unreadable_rows = 0usize;

    let mut cur_pid: Option<u32> = None;
    let mut cur_name: Option<String> = None;
    let mut cur_uid: Option<u32> = None;
    let mut cur_family = AddrFamily::Unknown;

    for raw_line in text.lines() {
        let Some((tag, value)) = split_field(raw_line) else {
            continue;
        };
        match tag {
            'p' => {
                cur_pid = value.parse::<u32>().ok();
                cur_name = None;
                cur_uid = None;
                cur_family = AddrFamily::Unknown;
            }
            'c' => {
                if !value.is_empty() {
                    cur_name = Some(value.to_owned());
                }
            }
            'u' => {
                cur_uid = value.parse::<u32>().ok();
            }
            'f' => {
                cur_family = AddrFamily::Unknown;
            }
            't' => {
                cur_family = match value {
                    "IPv4" => AddrFamily::Ipv4,
                    "IPv6" => AddrFamily::Ipv6,
                    _ => AddrFamily::Unknown,
                };
            }
            'n' => {
                if protocol == Protocol::Udp && (value.contains("->") || value.trim() == "*:*") {
                    continue;
                }
                let Some((addr, port)) = parse_lsof_endpoint(value, cur_family) else {
                    skipped_rows += 1;
                    unreadable_rows += 1;
                    continue;
                };
                if port == 0 {
                    continue;
                }
                let entry = sockets
                    .entry((port, addr))
                    .or_insert_with(|| (cur_uid.unwrap_or(0), Vec::new()));
                if let Some(pid) = cur_pid
                    && !entry.1.iter().any(|o| o.pid == pid)
                {
                    entry.1.push(Owner {
                        pid,
                        name: cur_name.clone(),
                        exe: None,
                        cwd: None,
                        uid: cur_uid,
                    });
                }
            }
            _ => {}
        }
    }

    let mut listeners: Vec<Listener> = sockets
        .into_iter()
        .map(|((port, addr), (uid, mut owners))| {
            owners.sort_by_key(|owner| owner.pid);
            let owner_uid = owners.first().and_then(|o| o.uid).unwrap_or(uid);
            Listener {
                port,
                protocol,
                addr,
                inode: synthetic_socket_id(addr, port, protocol),
                uid: owner_uid,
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

/// Parse `lsof -nP -a -p <pids> -d cwd,txt -F pfn` output into `(cwd, exe)` per PID.
#[allow(dead_code)]
pub(crate) fn parse_lsof_paths(text: &str) -> HashMap<u32, (Option<PathBuf>, Option<PathBuf>)> {
    let mut map: HashMap<u32, (Option<PathBuf>, Option<PathBuf>)> = HashMap::new();
    let mut cur_pid: Option<u32> = None;
    let mut cur_fd: Option<&str> = None;

    for raw_line in text.lines() {
        let Some((tag, value)) = split_field(raw_line) else {
            continue;
        };
        match tag {
            'p' => {
                cur_pid = value.parse::<u32>().ok();
                cur_fd = None;
            }
            'f' => {
                cur_fd = Some(value);
            }
            'n' => {
                let (Some(pid), Some(fd)) = (cur_pid, cur_fd) else {
                    continue;
                };
                if value.is_empty() || !value.starts_with('/') {
                    continue;
                }
                let entry = map.entry(pid).or_insert((None, None));
                if fd == "cwd" && entry.0.is_none() {
                    entry.0 = Some(PathBuf::from(value));
                } else if fd == "txt" && entry.1.is_none() {
                    entry.1 = Some(PathBuf::from(value));
                }
            }
            _ => {}
        }
    }
    map
}

/// Parse `sysctl -n net.inet.ip.portrange.first` and `.last`.
#[allow(dead_code)]
pub(crate) fn parse_sysctl_ephemeral_range(first: &str, last: &str) -> Option<RangeInclusive<u16>> {
    let first: u16 = first.trim().parse().ok()?;
    let last: u16 = last.trim().parse().ok()?;
    (first != 0 && first <= last).then_some(first..=last)
}

/// Validate `sysctl -n kern.bootsessionuuid` output.
#[allow(dead_code)]
pub(crate) fn parse_boot_session_uuid(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return None;
    }
    Some(trimmed.to_owned())
}

/// Hash a `ps -p <pid> -o lstart=` line into a deterministic non-zero start token.
#[allow(dead_code)]
pub(crate) fn parse_ps_start_time_token(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in trimmed.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    Some(hash.max(1))
}

fn split_field(line: &str) -> Option<(char, &str)> {
    let mut chars = line.chars();
    let tag = chars.next()?;
    Some((tag, chars.as_str()))
}

fn parse_lsof_endpoint(raw: &str, family: AddrFamily) -> Option<(IpAddr, u16)> {
    // Strip any trailing peer/state suffix if present (e.g. " (LISTEN)").
    let endpoint = raw.split_whitespace().next()?;
    let endpoint = endpoint.split("->").next()?;

    if let Some(rest) = endpoint.strip_prefix('[') {
        let (host, port_str) = rest.split_once("]:")?;
        let port: u16 = port_str.parse().ok()?;
        let addr = if host == "*" {
            IpAddr::V6(Ipv6Addr::UNSPECIFIED)
        } else {
            // Strip IPv6 zone IDs such as `%en0` or `%lo0`.
            let host = host.split('%').next()?;
            IpAddr::V6(host.parse::<Ipv6Addr>().ok()?)
        };
        return Some((addr, port));
    }

    let (host, port_str) = endpoint.rsplit_once(':')?;
    let port: u16 = port_str.parse().ok()?;
    let addr = if host == "*" {
        match family {
            AddrFamily::Ipv6 => IpAddr::V6(Ipv6Addr::UNSPECIFIED),
            AddrFamily::Ipv4 | AddrFamily::Unknown => IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        }
    } else {
        host.parse::<IpAddr>().ok()?
    };
    Some((addr, port))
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
    use super::*;

    #[test]
    fn lsof_accepts_only_the_documented_empty_failure() {
        for protocol in [Protocol::Tcp, Protocol::Udp] {
            let empty = parse_lsof_output(Some(1), b"", b"", protocol).unwrap();
            assert!(empty.listeners.is_empty());
            assert_eq!(empty.unreadable_rows, 0);
            for (code, stdout, stderr) in [
                (Some(2), b"".as_slice(), b"".as_slice()),
                (None, b"".as_slice(), b"".as_slice()),
                (Some(1), b"", b"permission denied"),
                (Some(1), b"p42\ncnode\nf3\ntIPv4\nn127.0.0.1:8123\n", b""),
                (
                    Some(0),
                    b"p42\ncnode\nf3\ntIPv4\nn127.0.0.1:8123\n",
                    b"partial table",
                ),
            ] {
                let error = parse_lsof_output(code, stdout, stderr, protocol).unwrap_err();
                assert!(error.to_string().contains(&protocol.to_string()), "{error}");
            }
            let report = parse_lsof_output(
                Some(0),
                b"p42\ncnode\nf3\ntIPv4\nn127.0.0.1:8123\n",
                b"",
                protocol,
            )
            .unwrap();
            assert_eq!(report.listeners.len(), 1);
            assert_eq!(report.listeners[0].port, 8123);
            assert_eq!(report.listeners[0].protocol, protocol);
        }
    }

    #[test]
    fn discovery_keeps_complete_records_only_and_tracks_failed_protocols() {
        for bad in [Protocol::Udp, Protocol::Tcp] {
            let (report, failed) = discover_lsof(|proto| {
                if proto == bad {
                    Ok((
                        Some(0),
                        b"p42\ncnode\nf3\ntIPv4\nn127.0.0.1:8123\nf4\nn127.0.0.1:80".to_vec(),
                        b"warning".to_vec(),
                    ))
                } else {
                    Ok((
                        Some(0),
                        b"p12\ncother\nf3\ntIPv4\nn127.0.0.1:9000\n".to_vec(),
                        vec![],
                    ))
                }
            });
            assert_eq!(failed, [bad]);
            assert_eq!(report.listeners.len(), 2);
            assert_eq!(
                (report.listeners[0].port, report.listeners[0].protocol),
                (8123, bad)
            );
            assert_eq!(report.listeners[1].port, 9000);
            assert_eq!(report.skipped_rows, 0);
        }
        let (report, failed) = discover_lsof(|_| Err(std::io::ErrorKind::NotFound.into()));
        assert!(report.listeners.is_empty());
        assert_eq!(failed, [Protocol::Tcp, Protocol::Udp]);
    }

    #[test]
    fn discovery_marks_malformed_socket_rows_on_their_own_protocol() {
        for bad in [Protocol::Tcp, Protocol::Udp] {
            let (report, failed) = discover_lsof(|protocol| {
                let stdout = if protocol == bad {
                    b"p42\nf3\ntIPv4\nninvalid\n".to_vec()
                } else {
                    vec![]
                };
                Ok((Some(0), stdout, vec![]))
            });
            assert_eq!(failed, [bad]);
            assert_eq!(report.skipped_rows, 1);
            assert_eq!(report.unreadable_rows, 1);
        }
    }

    #[test]
    fn aggregate_lsof_report_requires_both_protocols() {
        for failed in [Protocol::Tcp, Protocol::Udp] {
            let error = scan_lsof_listeners(|protocol| {
                if protocol == failed {
                    Err(ProbeError::new(format!("fixture {protocol} scan failed")))
                } else {
                    parse_lsof_output(Some(0), b"", b"", protocol)
                }
            })
            .unwrap_err();
            assert!(error.to_string().contains(&failed.to_string()));
        }
    }

    #[test]
    fn parses_lsof_ipv4_ipv6_wildcards_shared_owners_and_malformed_rows() {
        let sample = "\
p420
cnode
u501
f22
tIPv4
n127.0.0.1:3000
f23
tIPv6
n*:8080
p105
cnode
u501
f18
tIPv4
n127.0.0.1:3000
p999
cnginx
u0
f6
tIPv6
n[::1]:8443
f7
tIPv4
nbad-endpoint
";
        let report = parse_lsof_listeners(sample);
        assert_eq!(report.skipped_rows, 1);
        assert_eq!(report.unreadable_rows, 1);
        assert_eq!(report.listeners.len(), 3);

        // Port 3000 shared by PIDs 105 and 420, sorted by PID.
        let l3000 = &report.listeners[0];
        assert_eq!(l3000.port, 3000);
        assert_eq!(l3000.addr, IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_eq!(l3000.owners.len(), 2);
        assert_eq!(l3000.owners[0].pid, 105);
        assert_eq!(l3000.owners[1].pid, 420);

        // IPv6 wildcard *:8080 -> ::
        let l8080 = &report.listeners[1];
        assert_eq!(l8080.port, 8080);
        assert_eq!(l8080.addr, IpAddr::V6(Ipv6Addr::UNSPECIFIED));

        // IPv6 loopback [::1]:8443
        let l8443 = &report.listeners[2];
        assert_eq!(l8443.port, 8443);
        assert_eq!(l8443.addr, IpAddr::V6(Ipv6Addr::LOCALHOST));
        assert_eq!(l8443.uid, 0);
    }

    #[test]
    fn parses_lsof_cwd_and_txt_executable_paths() {
        let sample = "\
p420
fcwd
n/Users/demo/projects/web
ftxt
n/opt/homebrew/bin/node
ftxt
n/usr/lib/dyld
";
        let paths = parse_lsof_paths(sample);
        assert_eq!(
            paths.get(&420),
            Some(&(
                Some(PathBuf::from("/Users/demo/projects/web")),
                Some(PathBuf::from("/opt/homebrew/bin/node")),
            ))
        );
    }

    #[test]
    fn parses_sysctl_range_boot_uuid_and_ps_start_token() {
        assert_eq!(
            parse_sysctl_ephemeral_range("49152\n", "65535\n"),
            Some(49152..=65535)
        );
        assert_eq!(parse_sysctl_ephemeral_range("65535", "49152"), None);
        assert_eq!(parse_sysctl_ephemeral_range("0", "65535"), None);

        assert_eq!(
            parse_boot_session_uuid("12345678-ABCD-1234-ABCD-1234567890AB\n"),
            Some("12345678-ABCD-1234-ABCD-1234567890AB".into())
        );
        assert_eq!(parse_boot_session_uuid("  \n"), None);

        let t1 = parse_ps_start_time_token("Sun Dec  6 09:30:00 2026\n").unwrap();
        let t2 = parse_ps_start_time_token("Sun Dec  6 09:30:01 2026\n").unwrap();
        assert_ne!(t1, t2);
        assert_eq!(parse_ps_start_time_token("   "), None);
    }

    #[test]
    fn parses_lsof_udp_unconnected_sockets_and_skips_connected_peers() {
        let sample = "\
p512
ccoredns
u501
f7
tIPv4
n127.0.0.1:5353
f8
tIPv4
n192.168.1.5:55123->8.8.8.8:53
f9
tIPv6
n[::1]:5353
f10
tIPv4
n*:*
";
        let report = parse_lsof_listeners_with_proto(sample, Protocol::Udp);
        assert_eq!(report.skipped_rows, 0);
        assert_eq!(report.unreadable_rows, 0);
        assert_eq!(report.listeners.len(), 2);
        assert!(report.listeners.iter().all(|l| l.protocol == Protocol::Udp));
        assert_eq!(report.listeners[0].port, 5353);
        assert_eq!(report.listeners[0].addr, IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_eq!(report.listeners[1].addr, IpAddr::V6(Ipv6Addr::LOCALHOST));
    }
}
