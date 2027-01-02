use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, ErrorKind, Read};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::ops::RangeInclusive;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use troll_core::{ListenerCheck, ProbeError, ProcessCheck, Protocol};

use crate::{Listener, ListenerProbe, Owner, ProbeReport};

const PROC_ROOT: &str = "/proc";
const TCP_LISTEN: u8 = 0x0a;
const UDP_UNCONNECTED: u8 = 0x07;
const EPHEMERAL_RANGE_PATH: &str = "sys/net/ipv4/ip_local_port_range";
const MAX_CGROUP_BYTES: u64 = 16 * 1024;

pub(crate) const DEFAULT_THIRD_PARTY: &[&str] = &[
    "docker-proxy",
    "com.docker.*",
    "wslrelay",
    "qemu-system-*",
    "adb",
];

pub(crate) fn service_unit(pid: u32) -> Option<String> {
    let path = PathBuf::from(format!("/proc/{pid}/cgroup"));
    let mut bytes = Vec::new();
    let file = fs::File::open(path).ok()?;
    file.take(MAX_CGROUP_BYTES).read_to_end(&mut bytes).ok()?;
    let text = std::str::from_utf8(&bytes).ok()?;
    crate::service::parse_cgroup_unit(text)
}

fn ephemeral_range(proc_root: &Path) -> Result<RangeInclusive<u16>, ProbeError> {
    let path = proc_root.join(EPHEMERAL_RANGE_PATH);
    let text = fs::read_to_string(&path).map_err(|err| read_error(&path, err))?;
    parse_ephemeral_range(&text).ok_or_else(|| {
        ProbeError::new(format!(
            "invalid ephemeral port range in {}",
            path.display()
        ))
    })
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
    #[cfg(test)]
    on_missing_pid: Option<fn(&Path)>,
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
            #[cfg(test)]
            on_missing_pid: None,
        }
    }

    /// Read the kernel's inclusive ephemeral port range from this procfs root.
    pub fn ephemeral_range(&self) -> Result<Option<RangeInclusive<u16>>, ProbeError> {
        ephemeral_range(&self.proc_root).map(Some)
    }

    /// Linux does not maintain separate OS excluded TCP ranges outside the ephemeral range.
    pub fn excluded_ranges(&self) -> Result<Vec<RangeInclusive<u16>>, ProbeError> {
        Ok(Vec::new())
    }

    /// Linux does not maintain separate OS excluded UDP ranges outside the ephemeral range.
    pub fn excluded_udp_ranges(&self) -> Result<Vec<RangeInclusive<u16>>, ProbeError> {
        Ok(Vec::new())
    }

    /// Snapshot the listening TCP ports with one pass over the socket tables.
    ///
    /// Process owners are never enumerated. Rows with a readable listening
    /// state and local port count even when other fields are malformed.
    /// Returns an error if the scan cannot establish that every other port is silent.
    pub fn listening_ports(&self) -> Result<HashSet<u16>, ProbeError> {
        self.listening_ports_proto(Protocol::Tcp)
    }

    /// Snapshot listening TCP or bound unconnected UDP ports for `protocol`.
    pub fn listening_ports_proto(&self, protocol: Protocol) -> Result<HashSet<u16>, ProbeError> {
        let mut ports = HashSet::new();
        let diagnostics =
            self.scan_protocol_tables(protocol, protocol == Protocol::Udp, |listener| {
                ports.insert(listener.port);
            })?;
        diagnostics.require_complete()?;
        match protocol {
            Protocol::Tcp => ports.extend(diagnostics.unparsed_listening_ports),
            Protocol::Udp => ports.extend(diagnostics.unparsed_udp_listening_ports),
        }
        Ok(ports)
    }

    /// Identify this process using the same procfs metadata as socket owners.
    pub fn current_uid(&self) -> Result<u32, ProbeError> {
        let path = self.proc_root.join("self");
        fs::metadata(&path)
            .map(|metadata| metadata.uid())
            .map_err(|err| read_error(&path, err))
    }

    /// Read the kernel's boot ID from this procfs root, trimming whitespace.
    pub fn boot_id(&self) -> Result<String, ProbeError> {
        let path = self.proc_root.join("sys/kernel/random/boot_id");
        let text = fs::read_to_string(&path).map_err(|err| read_error(&path, err))?;
        let id = text.trim();
        if id.len() != 36
            || !id.bytes().enumerate().all(|(index, byte)| match index {
                8 | 13 | 18 | 23 => byte == b'-',
                _ => byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte),
            })
        {
            return Err(ProbeError::new(format!(
                "invalid boot ID in {}",
                path.display()
            )));
        }
        Ok(id.to_owned())
    }

    /// Read this process's start time in ticks since boot from `self/stat`.
    pub fn current_process_start_time(&self) -> Result<u64, ProbeError> {
        let stat = self.proc_root.join("self/stat");
        read_process_identity(&stat)?
            .map(|(_, start_time)| start_time)
            .ok_or_else(|| ProbeError::new(format!("missing process stat at {}", stat.display())))
    }

    /// Read field 22 of the live process's stat record, in ticks since boot.
    /// Returns `None` for a dead process and an error if the probe cannot tell.
    pub fn process_start_time(&self, pid: u32) -> Result<Option<u64>, ProbeError> {
        let stat = self.proc_root.join(pid.to_string()).join("stat");
        let Some((state, start_time)) = read_process_identity(&stat)? else {
            self.check_pid_visibility(pid)?;
            return Ok(None);
        };
        if !matches!(state, b'Z' | b'X') {
            return Ok(Some(start_time));
        }
        // An exited leader can still have live threads. Recheck its identity
        // after probing the group so a reused PID cannot confirm liveness.
        if !self.is_alive(pid)? {
            return Ok(None);
        }
        Ok(read_process_identity(&stat)?
            .map(|(_, current)| current)
            .filter(|&current| current == start_time))
    }

    fn evaluate_liveness(&self, pid: u32) -> Result<bool, ProbeError> {
        let process = self.proc_root.join(pid.to_string());
        let stat = process.join("stat");
        match read_leader_state(|| read_process_state(&stat))? {
            Some(b'Z' | b'X') => group_is_alive(&process),
            Some(_) => Ok(true),
            None => {
                self.check_pid_visibility(pid)?;
                #[cfg(test)]
                if let Some(on_missing_pid) = self.on_missing_pid {
                    on_missing_pid(&stat);
                }
                Ok(false)
            }
        }
    }

    fn check_pid_visibility(&self, pid: u32) -> Result<(), ProbeError> {
        match self.hides_pids() {
            PidVisibility::Unfiltered => Ok(()),
            PidVisibility::Filtered => Err(ProbeError::new(format!(
                "process not visible under hidepid (PID {pid})"
            ))),
            PidVisibility::Unknown => Err(ProbeError::new(format!(
                "cannot establish visibility of PID {pid} from {}",
                self.proc_root.join("self/mountinfo").display()
            ))),
        }
    }

    fn scan_protocol_tables(
        &self,
        protocol: Protocol,
        allow_missing_v4: bool,
        mut visit: impl FnMut(Listener),
    ) -> Result<ScanDiagnostics, ProbeError> {
        let mut diagnostics = ScanDiagnostics::default();
        let tables = match protocol {
            Protocol::Tcp => [("net/tcp", Family::V4), ("net/tcp6", Family::V6)],
            Protocol::Udp => [("net/udp", Family::V4), ("net/udp6", Family::V6)],
        };
        for (table, family) in tables {
            let path = self.proc_root.join(table);
            let bytes = match fs::read(&path) {
                Ok(bytes) => bytes,
                Err(err)
                    if (family == Family::V6 || allow_missing_v4)
                        && err.kind() == ErrorKind::NotFound =>
                {
                    continue;
                }
                Err(err) => return Err(read_error(&path, err)),
            };

            let mut lines = bytes.split_inclusive(|&byte| byte == b'\n');
            if !lines
                .next()
                .is_some_and(|line| is_socket_header(line, family, protocol))
            {
                let kind = match protocol {
                    Protocol::Tcp => "TCP",
                    Protocol::Udp => "UDP",
                };
                return Err(ProbeError::new(format!(
                    "missing or invalid {kind} table header in {}",
                    path.display()
                )));
            }
            for line in lines {
                let line = line.strip_suffix(b"\n").unwrap_or(line);
                match parse_row(line, family, protocol) {
                    Some((state, rem_unconnected, listener)) => match protocol {
                        Protocol::Tcp if state == TCP_LISTEN => visit(listener),
                        Protocol::Udp
                            if state == UDP_UNCONNECTED
                                && rem_unconnected
                                && listener.port != 0 =>
                        {
                            visit(listener)
                        }
                        _ => {}
                    },
                    None => {
                        diagnostics.skipped_rows += 1;
                        match parse_port_remote_and_state(line) {
                            Some((port, _rem_zero, TCP_LISTEN)) if protocol == Protocol::Tcp => {
                                diagnostics.unparsed_listening_ports.push(port)
                            }
                            Some((port, true, UDP_UNCONNECTED))
                                if protocol == Protocol::Udp && port != 0 =>
                            {
                                diagnostics.unparsed_udp_listening_ports.push(port)
                            }
                            Some(_) => {}
                            None => diagnostics.unreadable_rows += 1,
                        }
                    }
                }
            }
        }
        Ok(diagnostics)
    }

    fn socket_owners(
        &self,
        inodes: impl Iterator<Item = u64>,
    ) -> Result<HashMap<u64, Vec<Owner>>, ProbeError> {
        let mut owners: HashMap<_, Vec<Owner>> = inodes.map(|inode| (inode, Vec::new())).collect();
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
            let start_time = read_start_time(&path);
            if start_time.is_none() {
                continue;
            }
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

            if let Some(owner) = read_owner(&path, pid, start_time) {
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

    fn hides_pids(&self) -> PidVisibility {
        let Ok(mountinfo) = fs::read(self.proc_root.join("self/mountinfo")) else {
            return PidVisibility::Unknown;
        };
        let Ok(root) = self.proc_root.canonicalize() else {
            return PidVisibility::Unknown;
        };
        let mount_point = mountinfo_path(&root);
        let mut visibility = PidVisibility::Unknown;
        for line in mountinfo.split(|&byte| byte == b'\n') {
            // Only spaces separate fields. Path bytes such as CR are literal.
            let mut fields = line
                .split(|&byte| byte == b' ')
                .filter(|field| !field.is_empty());
            if fields.nth(4) != Some(mount_point.as_slice())
                || !fields.next().is_some_and(|options| options != b"-")
                || !fields.any(|field| field == b"-")
                || fields.next() != Some(b"proc")
            {
                continue;
            }
            // The mount source precedes the super options.
            let Some(options) = fields.nth(1) else {
                continue;
            };
            if options.split(|&byte| byte == b',').any(|option| {
                option == b"hidepid"
                    || option
                        .strip_prefix(b"hidepid=")
                        .is_some_and(|value| !matches!(value, b"0" | b"off"))
            }) {
                return PidVisibility::Filtered;
            }
            visibility = PidVisibility::Unfiltered;
        }
        visibility
    }
}

enum PidVisibility {
    Unfiltered,
    Filtered,
    Unknown,
}

fn is_socket_header(line: &[u8], family: Family, protocol: Protocol) -> bool {
    let remote_address: &[u8] = match family {
        Family::V4 => b"rem_address",
        Family::V6 => b"remote_address",
    };
    let base: [&[u8]; 12] = [
        b"sl",
        b"local_address",
        remote_address,
        b"st",
        b"tx_queue",
        b"rx_queue",
        b"tr",
        b"tm->when",
        b"retrnsmt",
        b"uid",
        b"timeout",
        b"inode",
    ];
    if !line.ends_with(b"\n") {
        return false;
    }
    let fields = line
        .split(u8::is_ascii_whitespace)
        .filter(|field| !field.is_empty());
    match protocol {
        Protocol::Tcp => fields.eq(base),
        Protocol::Udp => fields.eq(base.into_iter().chain([
            b"ref".as_slice(),
            b"pointer".as_slice(),
            b"drops".as_slice(),
        ])),
    }
}

impl ListenerProbe for LinuxProbe {
    fn report(&self) -> Result<ProbeReport, ProbeError> {
        let mut report = self.read_tables()?;
        self.attach_owners(std::iter::once(&mut report))?;
        Ok(report)
    }
}

/// A best-effort snapshot of visible Linux network namespaces other than ours.
#[derive(Debug, Default)]
pub struct NamespaceReport {
    pub namespaces: Vec<NamespaceListeners>,
    /// PIDs whose namespace identity was inaccessible or disappeared.
    pub unreadable_processes: usize,
    /// Identified namespaces without a successful socket table read.
    pub unreadable_namespaces: usize,
}

#[derive(Debug)]
pub struct NamespaceListeners {
    /// Namespace inode at observation time. This is not a durable identity.
    pub id: u64,
    pub report: ProbeReport,
}

impl LinuxProbe {
    /// Inspect other visible network namespaces via per-process procfs tables.
    /// Never enter them or include their listeners in host allocation checks.
    pub fn network_namespaces(&self) -> Result<NamespaceReport, ProbeError> {
        let self_ns = self.proc_root.join("self/ns/net");
        let local = fs::metadata(&self_ns)
            .map_err(|err| read_error(&self_ns, err))?
            .ino();
        let mut result = NamespaceReport::default();
        let mut scanned = HashSet::new();
        let mut failed = HashSet::new();
        let processes =
            fs::read_dir(&self.proc_root).map_err(|err| read_error(&self.proc_root, err))?;
        for entry in processes {
            let entry = entry.map_err(|err| read_error(&self.proc_root, err))?;
            if entry
                .file_name()
                .to_str()
                .and_then(parse_decimal::<u32>)
                .is_none()
            {
                continue;
            }
            let root = entry.path();
            let ns = root.join("ns/net");
            let Ok(metadata) = fs::metadata(&ns) else {
                result.unreadable_processes += 1;
                continue;
            };
            let id = metadata.ino();
            if id == local || scanned.contains(&id) {
                continue;
            }
            // A different process can still provide a consistent snapshot if
            // the first representative exits or changes namespaces mid-scan.
            let before = read_start_time(&root);
            let tables = Self::with_proc_root(&root).read_tables();
            if let Ok(report) = tables
                && same_process(before, read_start_time(&root))
                && fs::metadata(&ns).is_ok_and(|after| after.ino() == id)
            {
                result.namespaces.push(NamespaceListeners { id, report });
                scanned.insert(id);
                failed.remove(&id);
            } else {
                failed.insert(id);
            }
        }
        result.unreadable_namespaces = failed.len();
        result.namespaces.sort_unstable_by_key(|ns| ns.id);
        self.attach_owners(result.namespaces.iter_mut().map(|ns| &mut ns.report))?;
        Ok(result)
    }

    // Socket inodes identify open descriptors even if the owner subsequently
    // moved to a different namespace. Walk the PID tree once across all tables.
    fn attach_owners<'a>(
        &self,
        reports: impl Iterator<Item = &'a mut ProbeReport>,
    ) -> Result<(), ProbeError> {
        let listeners: Vec<_> = reports.flat_map(|report| &mut report.listeners).collect();
        if listeners.is_empty() {
            return Ok(());
        }
        let owners = self.socket_owners(listeners.iter().map(|listener| listener.inode))?;
        for listener in listeners {
            if let Some(processes) = owners.get(&listener.inode) {
                listener.owners.clone_from(processes);
            }
        }
        Ok(())
    }

    fn read_tables(&self) -> Result<ProbeReport, ProbeError> {
        let mut listeners = Vec::new();
        let mut diagnostics =
            self.scan_protocol_tables(Protocol::Tcp, false, |listener| listeners.push(listener))?;
        let udp_diagnostics =
            self.scan_protocol_tables(Protocol::Udp, true, |listener| listeners.push(listener))?;
        diagnostics.skipped_rows += udp_diagnostics.skipped_rows;
        diagnostics.unreadable_rows += udp_diagnostics.unreadable_rows;
        diagnostics
            .unparsed_udp_listening_ports
            .extend(udp_diagnostics.unparsed_udp_listening_ports);
        diagnostics.unparsed_listening_ports.sort_unstable();
        diagnostics.unparsed_listening_ports.dedup();
        diagnostics.unparsed_udp_listening_ports.sort_unstable();
        diagnostics.unparsed_udp_listening_ports.dedup();
        Ok(ProbeReport {
            listeners,
            skipped_rows: diagnostics.skipped_rows,
            unreadable_rows: diagnostics.unreadable_rows,
            unparsed_listening_ports: diagnostics.unparsed_listening_ports,
            unparsed_udp_listening_ports: diagnostics.unparsed_udp_listening_ports,
        })
    }
}

impl ListenerCheck for LinuxProbe {
    fn is_listening(&self, port: u16) -> Result<bool, ProbeError> {
        self.is_listening_proto(port, Protocol::Tcp)
    }

    fn is_listening_proto(&self, port: u16, protocol: Protocol) -> Result<bool, ProbeError> {
        let mut found = false;
        let diagnostics =
            self.scan_protocol_tables(protocol, protocol == Protocol::Udp, |listener| {
                found |= listener.port == port
            })?;
        let unparsed = match protocol {
            Protocol::Tcp => &diagnostics.unparsed_listening_ports,
            Protocol::Udp => &diagnostics.unparsed_udp_listening_ports,
        };
        if found || unparsed.contains(&port) {
            return Ok(true);
        }
        diagnostics.require_complete()?;
        Ok(false)
    }
}

impl ProcessCheck for LinuxProbe {
    fn is_alive(&self, pid: u32) -> Result<bool, ProbeError> {
        recheck_if_dead(|| self.evaluate_liveness(pid))
    }
}

fn recheck_if_dead(
    mut evaluate: impl FnMut() -> Result<bool, ProbeError>,
) -> Result<bool, ProbeError> {
    if evaluate()? {
        return Ok(true);
    }
    // A worker's execve can take over the PID during a stat lookup. Run the
    // full check again so a false death would require a second interleaving.
    evaluate()
}

fn read_leader_state(
    mut read_state: impl FnMut() -> Result<Option<u8>, ProbeError>,
) -> Result<Option<u8>, ProbeError> {
    let state = read_state()?;
    // A worker's execve can take over the leader's PID while an in-flight
    // stat read still renders X for the old task. Sample the PID once more.
    if state == Some(b'X') {
        return read_state();
    }
    Ok(state)
}

fn read_process_state(path: &Path) -> Result<Option<u8>, ProbeError> {
    let stat = match fs::read(path) {
        Ok(stat) => stat,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(read_error(path, err)),
    };
    process_stat_fields(&stat)
        .map(|(state, _)| Some(state))
        .ok_or_else(|| ProbeError::new(format!("malformed process state in {}", path.display())))
}

fn group_is_alive(process: &Path) -> Result<bool, ProbeError> {
    let threads = read_thread_count(&process.join("status"));
    // The kernel counts unreleased tasks. A count above one is enough to
    // conservatively retain the group as alive.
    if matches!(threads, Ok(count) if count > 1) || has_live_task(process)? {
        return Ok(true);
    }
    threads?;
    // A dying leader can be replaced while the task directory is walked.
    // A transient X is not positive evidence of a stable zombie.
    match read_process_state(&process.join("stat"))? {
        Some(b'Z') => Ok(read_thread_count(&process.join("status"))? > 1),
        Some(b'X') | None => Err(ProbeError::new(format!(
            "unstable process identity in {}",
            process.display()
        ))),
        Some(_) => Ok(true),
    }
}

fn read_thread_count(path: &Path) -> Result<usize, ProbeError> {
    let status = fs::read(path).map_err(|err| read_error(path, err))?;
    let mut counts = status
        .split(|&byte| byte == b'\n')
        .filter_map(|line| line.strip_prefix(b"Threads:"));
    counts
        .next()
        .and_then(|value| std::str::from_utf8(value.trim_ascii()).ok())
        .and_then(parse_decimal)
        .filter(|&count| count != 0 && counts.next().is_none())
        .ok_or_else(|| {
            ProbeError::new(format!(
                "missing or invalid Threads count in {}",
                path.display()
            ))
        })
}

fn has_live_task(process: &Path) -> Result<bool, ProbeError> {
    let path = &process.join("task");
    let tasks = fs::read_dir(path).map_err(|err| read_error(path, err))?;
    let mut first_error = None;
    let mut saw_dead_task = false;
    let mut ambiguous = false;
    for task in tasks {
        let state = match task {
            Ok(task) => {
                if Some(task.file_name().as_os_str()) != process.file_name() {
                    ambiguous = true;
                }
                read_task_state(&task.path())
            }
            Err(err) => Err(read_error(path, err)),
        };
        match state {
            Ok(b'Z') => saw_dead_task = true,
            Ok(b'X') => ambiguous = true,
            Ok(_) => return Ok(true),
            Err(err) => {
                first_error.get_or_insert(err);
            }
        }
    }
    if let Some(err) = first_error {
        return Err(err);
    }
    if ambiguous {
        return Err(ProbeError::new(format!(
            "unstable task membership in {}",
            path.display()
        )));
    }
    if !saw_dead_task {
        return Err(ProbeError::new(format!(
            "no task states found in {}",
            path.display()
        )));
    }
    Ok(false)
}

fn read_task_state(path: &Path) -> Result<u8, ProbeError> {
    let stat = path.join("stat");
    read_process_state(&stat)?
        .ok_or_else(|| ProbeError::new(format!("missing task state in {}", stat.display())))
}

fn mountinfo_path(path: &Path) -> Vec<u8> {
    let mut encoded = Vec::new();
    // mountinfo represents these path bytes with octal escapes.
    for &byte in path.as_os_str().as_bytes() {
        match byte {
            b' ' => encoded.extend_from_slice(b"\\040"),
            b'\t' => encoded.extend_from_slice(b"\\011"),
            b'\n' => encoded.extend_from_slice(b"\\012"),
            b'\\' => encoded.extend_from_slice(b"\\134"),
            _ => encoded.push(byte),
        }
    }
    encoded
}

#[derive(Default)]
struct ScanDiagnostics {
    skipped_rows: usize,
    unreadable_rows: usize,
    unparsed_listening_ports: Vec<u16>,
    unparsed_udp_listening_ports: Vec<u16>,
}

impl ScanDiagnostics {
    fn require_complete(&self) -> Result<(), ProbeError> {
        if self.unreadable_rows == 0 {
            return Ok(());
        }
        Err(ProbeError::new(format!(
            "listener scan was incomplete ({} unreadable rows)",
            self.unreadable_rows
        )))
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Family {
    V4,
    V6,
}

fn parse_row(line: &[u8], family: Family, protocol: Protocol) -> Option<(u8, bool, Listener)> {
    let mut fields = std::str::from_utf8(line).ok()?.split_ascii_whitespace();
    let (address, port) = fields.nth(1)?.split_once(':')?;
    let remote = fields.next()?;
    let state = fields.next()?;
    // The unused queue, timer and retransmit fields precede uid.
    let uid = parse_decimal(fields.nth(3)?)?;
    let inode = parse_decimal(fields.nth(1)?)?;

    if !is_hex(port, 4) || !is_hex(state, 2) {
        return None;
    }

    let rem_unconnected = match protocol {
        Protocol::Tcp => true,
        Protocol::Udp => {
            let (rem_address, rem_port) = remote.split_once(':')?;
            if !is_hex(rem_port, 4) {
                return None;
            }
            let rem_addr =
                parse_address(rem_address.as_bytes(), family, cfg!(target_endian = "big"))?;
            let rem_port = u16::from_str_radix(rem_port, 16).ok()?;
            rem_port == 0 && rem_addr.is_unspecified()
        }
    };

    Some((
        u8::from_str_radix(state, 16).ok()?,
        rem_unconnected,
        Listener {
            addr: parse_address(address.as_bytes(), family, cfg!(target_endian = "big"))?,
            port: u16::from_str_radix(port, 16).ok()?,
            protocol,
            inode,
            uid,
            owners: Vec::new(),
            container: None,
        },
    ))
}

fn parse_port_remote_and_state(line: &[u8]) -> Option<(u16, bool, u8)> {
    // The fields can still be read even if other bytes in the row aren't UTF-8.
    let mut fields = line
        .split(u8::is_ascii_whitespace)
        .filter(|field| !field.is_empty());
    let local = fields.nth(1)?;
    let remote = fields.next()?;
    let colon = local.iter().rposition(|&byte| byte == b':')?;
    let port = std::str::from_utf8(&local[colon + 1..]).ok()?;
    let state = std::str::from_utf8(fields.next()?).ok()?;
    if !is_hex(port, 4) || !is_hex(state, 2) {
        return None;
    }
    let rem_zero = remote == b"00000000:0000" || remote == b"00000000000000000000000000000000:0000";
    Some((
        u16::from_str_radix(port, 16).ok()?,
        rem_zero,
        u8::from_str_radix(state, 16).ok()?,
    ))
}

fn parse_address(address: &[u8], family: Family, big_endian: bool) -> Option<IpAddr> {
    match family {
        Family::V4 => Some(Ipv4Addr::from(parse_word(address, big_endian)?).into()),
        Family::V6 => {
            let mut octets = [0; 16];
            let (words, remainder) = address.as_chunks::<8>();
            if words.len() != 4 || !remainder.is_empty() {
                return None;
            }
            // procfs renders each 32-bit word independently.
            for (bytes, word) in octets.as_chunks_mut::<4>().0.iter_mut().zip(words) {
                *bytes = parse_word(word, big_endian)?;
            }
            Some(Ipv6Addr::from(octets).into())
        }
    }
}

fn parse_word(word: &[u8], big_endian: bool) -> Option<[u8; 4]> {
    let hex = std::str::from_utf8(word).ok()?;
    if !is_hex(hex, 8) {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    // Native byte order is used for procfs. Swap only when decoding the other order.
    let value = if big_endian == cfg!(target_endian = "big") {
        value
    } else {
        value.swap_bytes()
    };
    Some(value.to_ne_bytes())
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

fn read_owner(path: &Path, pid: u32, start_time: Option<u64>) -> Option<Owner> {
    let name = fs::read_to_string(path.join("comm")).ok().map(|mut name| {
        if name.ends_with('\n') {
            name.pop();
        }
        name
    });
    let exe = fs::read_link(path.join("exe")).ok();
    let cwd = fs::read_link(path.join("cwd")).ok();
    let uid = match fs::metadata(path) {
        Ok(metadata) => Some(metadata.uid()),
        Err(err) if err.kind() == ErrorKind::NotFound => return None,
        Err(_) => None,
    };
    // The PID may have been reused while reading the descriptors or owner details.
    if !same_process(start_time, read_start_time(path)) {
        return None;
    }
    Some(Owner {
        pid,
        name,
        exe,
        cwd,
        uid,
    })
}

fn read_start_time(path: &Path) -> Option<u64> {
    read_process_identity(&path.join("stat"))
        .ok()
        .flatten()
        .map(|(_, start_time)| start_time)
}

fn read_process_identity(path: &Path) -> Result<Option<(u8, u64)>, ProbeError> {
    let stat = match fs::read(path) {
        Ok(stat) => stat,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(read_error(path, err)),
    };
    process_identity(&stat).map(Some).ok_or_else(|| {
        ProbeError::new(format!(
            "malformed process start time in {}",
            path.display()
        ))
    })
}

fn process_identity(stat: &[u8]) -> Option<(u8, u64)> {
    let (state, fields) = process_stat_fields(stat)?;
    // The numeric fields start at field 4. Start time is field 22.
    const START_TIME_INDEX: usize = 22 - 4;
    let field = fields
        .split(u8::is_ascii_whitespace)
        .filter(|field| !field.is_empty())
        .nth(START_TIME_INDEX)?;
    let start_time = parse_decimal(std::str::from_utf8(field).ok()?)?;
    Some((state, start_time))
}

fn same_process(before: Option<u64>, after: Option<u64>) -> bool {
    before.is_some() && before == after
}

fn process_stat_fields(stat: &[u8]) -> Option<(u8, &[u8])> {
    // comm can contain whitespace, parentheses and non-UTF-8 bytes.
    let open = stat.iter().position(|&byte| byte == b'(')?;
    let close = stat.iter().rposition(|&byte| byte == b')')?;
    if open >= close {
        return None;
    }
    match stat.get(close + 1..)? {
        [b' ', state, b' ', fields @ ..] if state.is_ascii_alphabetic() => Some((*state, fields)),
        _ => None,
    }
}

fn read_error(path: &Path, error: io::Error) -> ProbeError {
    ProbeError::new(format!("could not read {}: {error}", path.display()))
}

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod test_support;

#[cfg(test)]
mod tests {
    use super::*;
    use test_support::Fixture;

    fn missing_pid_fixture() -> Fixture {
        let fixture = Fixture::new();
        let mount_point = mountinfo_path(&fixture.path().canonicalize().unwrap());
        let mountinfo = [
            b"25 20 0:23 / ".as_slice(),
            &mount_point,
            b" rw - proc proc rw\n",
        ]
        .concat();
        fs::create_dir(fixture.path().join("self")).unwrap();
        fs::write(fixture.path().join("self/mountinfo"), mountinfo).unwrap();
        fs::create_dir(fixture.path().join("7")).unwrap();
        fixture
    }

    fn confirm_missing_pid(second_stat: Option<&str>) -> Result<bool, ProbeError> {
        let fixture = missing_pid_fixture();
        let probe = LinuxProbe::with_proc_root(fixture.path());
        let process = fixture.path().join("7");

        let mut samples = [None, second_stat].into_iter();
        let result = recheck_if_dead(|| {
            if let Some(stat) = samples.next().expect("unexpected liveness evaluation") {
                fs::write(process.join("stat"), stat).unwrap();
            }
            probe.evaluate_liveness(7)
        });
        assert_eq!(samples.len(), 0, "expected two liveness evaluations");
        result
    }

    #[test]
    fn dead_then_running_reports_alive() {
        assert!(confirm_missing_pid(Some("7 (worker) R 1 0\n")).unwrap());
    }

    #[test]
    fn process_check_rechecks_a_missing_pid() {
        let fixture = missing_pid_fixture();
        let mut probe = LinuxProbe::with_proc_root(fixture.path());
        probe.on_missing_pid = Some(|stat| {
            fs::write(stat, "7 (worker) R 1 0\n").unwrap();
        });

        assert!(ProcessCheck::is_alive(&probe, 7).unwrap());
        assert!(fixture.path().join("7/stat").is_file());
    }

    #[test]
    fn dead_then_error_reports_error() {
        let error = confirm_missing_pid(Some("malformed stat")).unwrap_err();
        assert!(error.to_string().contains("malformed process state"));
    }

    #[test]
    fn dead_then_dead_reports_dead() {
        assert!(!confirm_missing_pid(None).unwrap());
    }

    #[test]
    fn exited_leader_state_is_resampled_once() {
        for second_state in [Some(b'R'), Some(b'Z'), Some(b'X'), None] {
            let mut samples = [Some(b'X'), second_state].into_iter();
            let state = read_leader_state(|| Ok(samples.next().expect("unexpected stat read")));
            assert_eq!(state.unwrap(), second_state);
            assert_eq!(samples.next(), None);
        }
    }

    #[test]
    fn decodes_ipv4_proc_words_in_both_byte_orders() {
        let localhost = Some(Ipv4Addr::LOCALHOST.into());
        assert_eq!(parse_address(b"7F000001", Family::V4, true), localhost);
        assert_eq!(parse_address(b"0100007F", Family::V4, false), localhost);
    }

    #[test]
    fn decodes_ipv6_proc_words_in_both_byte_orders() {
        let expected = Some("2001:db8:1234:5678:9abc:def0:102:304".parse().unwrap());
        assert_eq!(
            parse_address(b"20010DB8123456789ABCDEF001020304", Family::V6, true),
            expected
        );
        assert_eq!(
            parse_address(b"B80D012078563412F0DEBC9A04030201", Family::V6, false),
            expected
        );
    }

    #[test]
    fn parses_field_22_as_process_start_time() {
        let stat = b"7 (worker ) (\xff name) S 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 4294967298 23\n";
        assert_eq!(process_identity(stat), Some((b'S', 4_294_967_298)));
    }

    #[test]
    fn requires_matching_start_times_to_keep_owner() {
        assert!(same_process(Some(100), Some(100)));
        assert!(!same_process(Some(100), Some(200)));
        assert!(!same_process(Some(100), None));
        assert!(!same_process(None, Some(100)));
        assert!(!same_process(None, None));
    }

    fn write_owner_stat(path: &Path, start_time: u64) {
        fs::write(
            path.join("stat"),
            format!(
                "7 (worker) S 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 {start_time} 23\n"
            ),
        )
        .unwrap();
    }

    #[test]
    fn rejects_owner_when_the_second_start_time_changes() {
        let fixture = Fixture::new();
        let path = fixture.path();
        write_owner_stat(path, 100);
        let before = read_start_time(path);
        assert_eq!(before, Some(100));
        write_owner_stat(path, 200);

        assert!(read_owner(path, 7, before).is_none());
    }

    #[test]
    fn rejects_owner_when_the_second_start_time_is_missing() {
        let fixture = Fixture::new();
        let path = fixture.path();
        write_owner_stat(path, 100);
        let before = read_start_time(path);
        assert_eq!(before, Some(100));
        fs::rename(path.join("stat"), path.join("old-stat")).unwrap();

        assert!(read_owner(path, 7, before).is_none());
    }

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

    #[test]
    fn parses_proc_net_udp_and_udp6_unconnected_sockets_only() {
        let fixture = Fixture::new();
        let net = fixture.path().join("net");
        fs::create_dir(&net).unwrap();
        fs::write(
            net.join("tcp"),
            "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n",
        )
        .unwrap();
        fs::write(
            net.join("udp"),
            concat!(
                "   sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode ref pointer drops\n",
                " 10: 0100007F:14E9 00000000:0000 07 00000000:00000000 00:00000000 00000000 1000 0 11111 2 0000000000000000 0\n",
                " 11: 0100007F:D903 08080808:0035 01 00000000:00000000 00:00000000 00000000 1000 0 22222 2 0000000000000000 0\n",
                " 12: 00000000:0000 00000000:0000 07 00000000:00000000 00:00000000 00000000 1000 0 33333 2 0000000000000000 0\n",
            ),
        )
        .unwrap();
        fs::write(
            net.join("udp6"),
            concat!(
                "  sl  local_address                         remote_address                        st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode ref pointer drops\n",
                " 20: 00000000000000000000000001000000:14E9 00000000000000000000000000000000:0000 07 00000000:00000000 00:00000000 00000000 1000 0 44444 2 0000000000000000 0\n",
            ),
        )
        .unwrap();

        let probe = LinuxProbe::with_proc_root(fixture.path());
        assert!(!probe.is_listening(5353).unwrap());
        assert!(probe.is_listening_proto(5353, Protocol::Udp).unwrap());
        assert!(!probe.is_listening_proto(55555, Protocol::Udp).unwrap());

        let report = probe.report().unwrap();
        assert_eq!(report.listeners.len(), 2);
        assert!(
            report
                .listeners
                .iter()
                .all(|l| l.protocol == Protocol::Udp && l.port == 5353)
        );
    }
}
