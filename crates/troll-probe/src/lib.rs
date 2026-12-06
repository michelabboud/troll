//! Finds what is listening on this machine and who owns it. Everything that
//! differs by operating system lives behind traits and per-OS modules here, so
//! `troll-core` never assumes one operating system (plan decision D13).

use std::{net::IpAddr, ops::RangeInclusive, path::PathBuf};

use troll_core::ProbeError;

mod classify;
#[cfg(target_os = "linux")]
mod linux;
mod service;
#[cfg(not(target_os = "linux"))]
mod unsupported;

pub use classify::{Classification, ClassifierConfig, Kind, is_git_top_level};
#[cfg(target_os = "linux")]
pub use linux::{LinuxProbe, LinuxProbe as SystemProbe};
pub use service::{
    OwnerDetails, ProjectFile, ServiceCategory, ServiceInfo, identify_service,
    inspect_owner_details,
};
#[cfg(not(target_os = "linux"))]
pub use unsupported::{UnsupportedProbe as LinuxProbe, UnsupportedProbe as SystemProbe};

/// Read the operating system's inclusive ephemeral port range.
/// Returns `Ok(None)` on unsupported platforms.
pub fn ephemeral_range() -> Result<Option<RangeInclusive<u16>>, ProbeError> {
    SystemProbe::new().ephemeral_range()
}

/// Read operating-system reserved/excluded TCP port blocks (such as Windows WinNAT ranges).
pub fn excluded_ranges() -> Result<Vec<RangeInclusive<u16>>, ProbeError> {
    SystemProbe::new().excluded_ranges()
}

pub(crate) fn default_third_party() -> &'static [&'static str] {
    #[cfg(target_os = "linux")]
    {
        linux::DEFAULT_THIRD_PARTY
    }
    #[cfg(not(target_os = "linux"))]
    {
        unsupported::DEFAULT_THIRD_PARTY
    }
}

pub(crate) fn read_service_unit(pid: u32) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        linux::service_unit(pid)
    }
    #[cfg(not(target_os = "linux"))]
    {
        unsupported::service_unit(pid)
    }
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

/// Discover listening TCP sockets and visible owners, with scan diagnostics.
pub trait ListenerProbe {
    fn report(&self) -> Result<ProbeReport, ProbeError>;
}

/// A listener scan with parse diagnostics from the TCP tables.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProbeReport {
    pub listeners: Vec<Listener>,
    /// All rows that failed full parsing.
    pub skipped_rows: usize,
    /// Skipped rows whose local port or TCP state could not be read.
    pub unreadable_rows: usize,
    /// Sorted, unique ports from skipped rows with a readable LISTEN state and local port.
    pub unparsed_listening_ports: Vec<u16>,
}
