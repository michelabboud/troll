use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::ops::RangeInclusive;
use std::os::unix::fs::{DirEntryExt, MetadataExt};
use std::path::{Path, PathBuf};

use troll_core::{ListenerCheck, ProbeError, ProcessCheck};

use crate::{Listener, ListenerProbe, Owner, ProbeReport};

const PROC_ROOT: &str = "/proc";
const TCP_LISTEN: u8 = 0x0a;
const EPHEMERAL_RANGE_PATH: &str = "/proc/sys/net/ipv4/ip_local_port_range";

/// The operating system's inclusive ephemeral port range, when readable.
pub fn ephemeral_range() -> Option<RangeInclusive<u16>> {
    parse_ephemeral_range(&fs::read_to_string(EPHEMERAL_RANGE_PATH).ok()?)
}

fn parse_ephemeral_range(text: &str) -> Option<RangeInclusive<u16>> {
    let mut words = text.split_whitespace();
    let first = parse_decimal::<u16>(words.next()?)?;
    let last = parse_decimal::<u16>(words.next()?)?;
    (first != 0 && first <= last && words.next().is_none()).then_some(first..=last)
}

/// A read-only Linux procfs probe.
#[derive(Clone, Debug)]
pub struct LinuxProbe {
    proc_root: PathBuf,
}

impl Default for LinuxProbe {
    fn default() -> Self {
        Self::with_proc_root(PROC_ROOT)
    }
}

impl LinuxProbe {
    pub fn new() -> Self {
        Self::default()
    }

    /// Use a procfs mount or a fixture directory other than `/proc`.
    pub fn with_proc_root(path: impl Into<PathBuf>) -> Self {
        Self {
            proc_root: path.into(),
        }
    }

    /// Identify this process using the same procfs metadata as socket owners.
    pub fn current_uid(&self) -> Result<u32, ProbeError> {
        let path = self.proc_root.join("self");
        fs::metadata(&path)
            .map(|metadata| metadata.uid())
            .map_err(|err| read_error(&path, err))
    }

    /// Read the listening sockets, their visible owners and parse diagnostics.
    pub fn report(&self) -> Result<ProbeReport, ProbeError> {
        let mut listeners = Vec::new();
        let skipped_rows = self.scan_tables(|listener| listeners.push(listener))?;
        if !listeners.is_empty() {
            let owners = self.socket_owners(&listeners)?;
            for listener in &mut listeners {
                if let Some(processes) = owners.get(&listener.inode) {
                    listener.owners.clone_from(processes);
                }
            }
        }
        Ok(ProbeReport {
            listeners,
            skipped_rows,
        })
    }

    fn scan_tables(&self, mut visit: impl FnMut(Listener)) -> Result<usize, ProbeError> {
        let mut skipped_rows = 0;
        for (table, family) in [("net/tcp", Family::V4), ("net/tcp6", Family::V6)] {
            let path = self.proc_root.join(table);
            let bytes = match fs::read(&path) {
                Ok(bytes) => bytes,
                Err(err) if family == Family::V6 && err.kind() == ErrorKind::NotFound => continue,
                Err(err) => return Err(read_error(&path, err)),
            };

            // Strip line terminators individually to count bad rows without
            // rejecting the rest of the table, even if a row is not UTF-8.
            let contents = bytes.strip_suffix(b"\n").unwrap_or(&bytes);
            for line in contents.split(|&byte| byte == b'\n').skip(1) {
                match parse_row(line, family) {
                    Some((TCP_LISTEN, listener)) => visit(listener),
                    Some(_) => {}
                    None => skipped_rows += 1,
                }
            }
        }
        Ok(skipped_rows)
    }

    fn socket_owners(
        &self,
        listeners: &[Listener],
    ) -> Result<HashMap<u64, Vec<Owner>>, ProbeError> {
        let mut owners: HashMap<_, Vec<Owner>> = listeners
            .iter()
            .map(|listener| (listener.inode, Vec::new()))
            .collect();
        let processes =
            fs::read_dir(&self.proc_root).map_err(|err| read_error(&self.proc_root, err))?;
        for process in processes {
            let process = match process {
                Ok(process) => process,
                Err(err) if err.kind() == ErrorKind::NotFound => continue,
                Err(err) => return Err(read_error(&self.proc_root, err)),
            };
            let Some(pid) = process.file_name().to_str().and_then(parse_decimal) else {
                continue;
            };
            let path = process.path();
            let Ok(fds) = fs::read_dir(path.join("fd")) else {
                continue;
            };
            let inodes: HashSet<_> = fds
                .flatten()
                .filter_map(|fd| socket_inode(&fs::read_link(fd.path()).ok()?))
                .filter(|inode| owners.contains_key(inode))
                .collect();
            if inodes.is_empty() {
                continue;
            }

            if let Some(owner) = read_owner(&path, pid, process.ino()) {
                for inode in inodes {
                    if let Some(processes) = owners.get_mut(&inode) {
                        processes.push(owner.clone());
                    }
                }
            }
        }

        for processes in owners.values_mut() {
            processes.sort_unstable_by_key(|owner| owner.pid);
        }
        Ok(owners)
    }
}

impl ListenerProbe for LinuxProbe {
    fn listeners(&self) -> Result<Vec<Listener>, ProbeError> {
        Ok(self.report()?.listeners)
    }
}

impl ListenerCheck for LinuxProbe {
    fn is_listening(&self, port: u16) -> Result<bool, ProbeError> {
        let mut found = false;
        self.scan_tables(|listener| found |= listener.port == port)?;
        Ok(found)
    }
}

impl ProcessCheck for LinuxProbe {
    fn is_alive(&self, pid: u32) -> Result<bool, ProbeError> {
        let path = self.proc_root.join(pid.to_string()).join("stat");
        let stat = match fs::read(&path) {
            Ok(stat) => stat,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(false),
            Err(err) => return Err(read_error(&path, err)),
        };

        // comm can contain whitespace, parentheses and non-UTF-8 bytes.
        // The fields after the last closing parenthesis are numeric except for state.
        let state = process_state(&stat).ok_or_else(|| {
            ProbeError::new(format!("malformed process state in {}", path.display()))
        })?;
        Ok(!matches!(state, b'Z' | b'X'))
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Family {
    V4,
    V6,
}

fn parse_row(line: &[u8], family: Family) -> Option<(u8, Listener)> {
    let mut fields = std::str::from_utf8(line).ok()?.split_ascii_whitespace();
    let (address, port) = fields.nth(1)?.split_once(':')?;
    let state = fields.nth(1)?;
    // The unused queue, timer and retransmit fields precede uid.
    let uid = parse_decimal(fields.nth(3)?)?;
    let inode = parse_decimal(fields.nth(1)?)?;

    if !is_hex(port, 4) || !is_hex(state, 2) {
        return None;
    }

    Some((
        u8::from_str_radix(state, 16).ok()?,
        Listener {
            addr: parse_address(address.as_bytes(), family)?,
            port: u16::from_str_radix(port, 16).ok()?,
            inode,
            uid,
            owners: Vec::new(),
        },
    ))
}

fn parse_address(address: &[u8], family: Family) -> Option<IpAddr> {
    match family {
        Family::V4 => Some(Ipv4Addr::from(parse_word(address)?).into()),
        Family::V6 => {
            let mut octets = [0; 16];
            let (words, remainder) = address.as_chunks::<8>();
            if words.len() != 4 || !remainder.is_empty() {
                return None;
            }
            // procfs renders each 32-bit word independently.
            for (bytes, word) in octets.as_chunks_mut::<4>().0.iter_mut().zip(words) {
                *bytes = parse_word(word)?;
            }
            Some(Ipv6Addr::from(octets).into())
        }
    }
}

fn parse_word(word: &[u8]) -> Option<[u8; 4]> {
    let hex = std::str::from_utf8(word).ok()?;
    if !is_hex(hex, 8) {
        return None;
    }
    Some(u32::from_str_radix(hex, 16).ok()?.to_le_bytes())
}

fn is_hex(value: &str, width: usize) -> bool {
    value.len() == width && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn parse_decimal<T: std::str::FromStr>(value: &str) -> Option<T> {
    if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) {
        value.parse().ok()
    } else {
        None
    }
}

fn socket_inode(target: &Path) -> Option<u64> {
    let value = target
        .to_str()?
        .strip_prefix("socket:[")?
        .strip_suffix(']')?;
    parse_decimal(value)
}

fn read_owner(path: &Path, pid: u32, observed_inode: u64) -> Option<Owner> {
    let name = fs::read_to_string(path.join("comm")).ok().map(|mut name| {
        if name.ends_with('\n') {
            name.pop();
        }
        name
    });
    let exe = fs::read_link(path.join("exe")).ok();
    let cwd = fs::read_link(path.join("cwd")).ok();
    let uid = match fs::metadata(path) {
        Ok(metadata) if metadata.ino() == observed_inode => Some(metadata.uid()),
        Ok(_) => return None, // The directory changed while scanning.
        Err(err) if err.kind() == ErrorKind::NotFound => return None,
        Err(_) => None,
    };
    Some(Owner {
        pid,
        name,
        exe,
        cwd,
        uid,
    })
}

fn process_state(stat: &[u8]) -> Option<u8> {
    let open = stat.iter().position(|&byte| byte == b'(')?;
    let close = stat.iter().rposition(|&byte| byte == b')')?;
    if open >= close {
        return None;
    }
    match stat.get(close + 1..)? {
        [b' ', state, b' ', ..] if state.is_ascii_alphabetic() => Some(*state),
        _ => None,
    }
}

fn read_error(path: &Path, error: io::Error) -> ProbeError {
    ProbeError::new(format!("could not read {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::parse_ephemeral_range;

    #[test]
    fn ephemeral_range_requires_two_ordered_nonzero_ports() {
        assert_eq!(
            parse_ephemeral_range(" 32768\t60999\n"),
            Some(32768..=60999)
        );
        for malformed in ["", "20", "10 20 30", "10 70000", "0 20", "20 10", "x 20"] {
            assert_eq!(parse_ephemeral_range(malformed), None, "{malformed:?}");
        }
    }
}
