//! Finds what is listening on this machine and who owns it. Everything that
//! differs by operating system lives behind traits here, so `troll-core`
//! never assumes Linux (plan decision D13).

use std::{net::IpAddr, ops::RangeInclusive, path::PathBuf};

use troll_core::ProbeError;

mod classify;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(not(target_os = "linux"))]
mod unsupported;

pub use classify::{Classification, ClassifierConfig, Kind, is_git_top_level};
#[cfg(target_os = "linux")]
pub use linux::LinuxProbe;
#[cfg(not(target_os = "linux"))]
pub use unsupported::LinuxProbe;

/// Read the operating system's inclusive ephemeral port range.
/// Returns `Ok(None)` on unsupported platforms.
pub fn ephemeral_range() -> Result<Option<RangeInclusive<u16>>, ProbeError> {
    LinuxProbe::new().ephemeral_range()
}

/// One listening TCP socket, with any visible process owners ordered by PID.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Listener {
    pub port: u16,
    pub addr: IpAddr,
    pub inode: u64,
    pub uid: u32,
    pub owners: Vec<Owner>,
}

/// A process holding a listener's socket, with metadata when readable.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Owner {
    pub pid: u32,
    pub name: Option<String>,
    pub exe: Option<PathBuf>,
    pub cwd: Option<PathBuf>,
    pub uid: Option<u32>,
}

/// Discover the machine's listening TCP sockets and visible owners.
pub trait ListenerProbe {
    fn listeners(&self) -> Result<Vec<Listener>, ProbeError>;
}

/// A listener scan with parse diagnostics from the TCP tables.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProbeReport {
    pub listeners: Vec<Listener>,
    /// All rows that failed full parsing.
    pub skipped_rows: usize,
    /// Sorted, unique ports from skipped rows with a readable LISTEN state and local port.
    pub unparsed_listening_ports: Vec<u16>,
}
