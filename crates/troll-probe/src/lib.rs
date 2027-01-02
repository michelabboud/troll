//! Finds what is listening on this machine and who owns it. Everything that
//! differs by operating system lives behind traits and per-OS modules here, so
//! `troll-core` never assumes one operating system (plan decision D13).

use std::{net::IpAddr, ops::RangeInclusive, path::PathBuf};

use troll_core::{ProbeError, Protocol};

mod classify;
mod launchd;
pub use launchd::LaunchdLabels;
mod container;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod macos_parse;
mod service;
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod unsupported;
#[cfg(target_os = "windows")]
mod windows;
mod windows_parse;

pub use classify::{Classification, ClassifierConfig, Kind, is_git_top_level};
pub use container::{
    ContainerInfo, container_ports_map, could_be_container_proxy, enrich_container_listeners,
    is_container_proxy_name, parse_container_ps_output,
};
#[cfg(target_os = "linux")]
pub use linux::{LinuxProbe, LinuxProbe as SystemProbe, NamespaceListeners, NamespaceReport};
#[cfg(target_os = "macos")]
pub use macos::{MacosProbe as LinuxProbe, MacosProbe as SystemProbe};
pub use service::{
    OwnerDetails, ProjectFile, ServiceCategory, ServiceInfo, identify_service,
    inspect_owner_details,
};
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub use unsupported::{UnsupportedProbe as LinuxProbe, UnsupportedProbe as SystemProbe};
#[cfg(target_os = "windows")]
pub use windows::{WindowsProbe as LinuxProbe, WindowsProbe as SystemProbe};

/// Read the operating system's inclusive ephemeral port range.
/// Returns `Ok(None)` on unsupported platforms.
pub fn ephemeral_range() -> Result<Option<RangeInclusive<u16>>, ProbeError> {
    SystemProbe::new().ephemeral_range()
}

/// Read operating-system reserved/excluded TCP port blocks (such as Windows WinNAT ranges).
pub fn excluded_ranges() -> Result<Vec<RangeInclusive<u16>>, ProbeError> {
    SystemProbe::new().excluded_ranges()
}

/// Read operating-system reserved/excluded UDP port blocks (such as Windows WinNAT ranges).
pub fn excluded_udp_ranges() -> Result<Vec<RangeInclusive<u16>>, ProbeError> {
    SystemProbe::new().excluded_udp_ranges()
}

pub(crate) fn default_third_party() -> &'static [&'static str] {
    #[cfg(target_os = "linux")]
    {
        linux::DEFAULT_THIRD_PARTY
    }
    #[cfg(target_os = "macos")]
    {
        macos::DEFAULT_THIRD_PARTY
    }
    #[cfg(target_os = "windows")]
    {
        windows::DEFAULT_THIRD_PARTY
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        unsupported::DEFAULT_THIRD_PARTY
    }
}

pub(crate) fn read_service_unit(pid: u32) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        linux::service_unit(pid)
    }
    #[cfg(target_os = "macos")]
    {
        macos::service_unit(pid)
    }
    #[cfg(target_os = "windows")]
    {
        windows::service_unit(pid)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        unsupported::service_unit(pid)
    }
}

/// One listening TCP or unconnected bound UDP socket, with visible process owners ordered by PID.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Listener {
    pub port: u16,
    pub protocol: Protocol,
    pub addr: IpAddr,
    pub inode: u64,
    pub uid: u32,
    pub owners: Vec<Owner>,
    pub container: Option<ContainerInfo>,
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

/// Discover listening TCP and bound unconnected UDP sockets and visible owners, with scan diagnostics.
pub trait ListenerProbe {
    fn report(&self) -> Result<ProbeReport, ProbeError>;

    /// For display only. Missing sockets on a failed protocol are unknown.
    /// Never use this instead of strict checks for allocation or service ownership.
    fn discovery(&self) -> Result<(ProbeReport, Vec<Protocol>), ProbeError> {
        Ok((self.report()?, Vec::new()))
    }
}

/// A listener scan with parse diagnostics from the OS socket tables.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProbeReport {
    pub listeners: Vec<Listener>,
    /// All rows that failed full parsing.
    pub skipped_rows: usize,
    /// Skipped rows whose local port or socket state could not be read.
    pub unreadable_rows: usize,
    /// Sorted, unique TCP ports from skipped rows with a readable LISTEN state and local port.
    pub unparsed_listening_ports: Vec<u16>,
    /// Sorted, unique UDP ports from skipped rows with a readable unconnected bound state and local port.
    pub unparsed_udp_listening_ports: Vec<u16>,
}
