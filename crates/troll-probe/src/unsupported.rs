use std::collections::HashSet;
use std::ops::RangeInclusive;

use troll_core::{ListenerCheck, ProbeError, ProcessCheck, Protocol};

use crate::{ListenerProbe, ProbeReport};

const LISTENER_UNSUPPORTED: &str = "listener probing is not supported on this platform yet";
const PROCESS_UNSUPPORTED: &str = "process probing is not supported on this platform yet";

pub(crate) const DEFAULT_THIRD_PARTY: &[&str] = &[
    "docker-proxy",
    "com.docker.*",
    "wslrelay",
    "qemu-system-*",
    "adb",
];

pub(crate) fn service_unit(_pid: u32) -> Option<String> {
    None
}

/// Fallback probe used on operating systems without a native implementation yet.
#[derive(Clone, Debug, Default)]
pub struct UnsupportedProbe;

impl UnsupportedProbe {
    pub fn new() -> Self {
        Self
    }

    /// This probe cannot read an ephemeral port range on this platform.
    pub fn ephemeral_range(&self) -> Result<Option<RangeInclusive<u16>>, ProbeError> {
        Ok(None)
    }

    /// No OS-excluded port ranges are known on an unsupported platform.
    pub fn excluded_ranges(&self) -> Result<Vec<RangeInclusive<u16>>, ProbeError> {
        Ok(Vec::new())
    }

    /// No OS-excluded UDP port ranges are known on an unsupported platform.
    pub fn excluded_udp_ranges(&self) -> Result<Vec<RangeInclusive<u16>>, ProbeError> {
        Ok(Vec::new())
    }

    /// This probe cannot read a listening port snapshot on this platform.
    pub fn listening_ports(&self) -> Result<HashSet<u16>, ProbeError> {
        Err(ProbeError::new(LISTENER_UNSUPPORTED))
    }

    /// This probe cannot read a listening port snapshot on this platform.
    pub fn listening_ports_proto(&self, _protocol: Protocol) -> Result<HashSet<u16>, ProbeError> {
        Err(ProbeError::new(LISTENER_UNSUPPORTED))
    }

    pub fn current_uid(&self) -> Result<u32, ProbeError> {
        Err(ProbeError::new(LISTENER_UNSUPPORTED))
    }

    /// This probe cannot read the boot ID on this platform.
    pub fn boot_id(&self) -> Result<String, ProbeError> {
        Err(ProbeError::new(
            "reading the boot ID is not supported on this platform yet",
        ))
    }

    /// This probe cannot read the current process start time on this platform.
    pub fn current_process_start_time(&self) -> Result<u64, ProbeError> {
        Err(ProbeError::new(PROCESS_UNSUPPORTED))
    }

    /// This probe cannot read a process start time on this platform.
    pub fn process_start_time(&self, _pid: u32) -> Result<Option<u64>, ProbeError> {
        Err(ProbeError::new(PROCESS_UNSUPPORTED))
    }
}

impl ListenerProbe for UnsupportedProbe {
    fn report(&self) -> Result<ProbeReport, ProbeError> {
        Err(ProbeError::new(LISTENER_UNSUPPORTED))
    }
}

impl ListenerCheck for UnsupportedProbe {
    fn is_listening(&self, _port: u16) -> Result<bool, ProbeError> {
        Err(ProbeError::new(LISTENER_UNSUPPORTED))
    }

    fn is_listening_proto(&self, _port: u16, _protocol: Protocol) -> Result<bool, ProbeError> {
        Err(ProbeError::new(LISTENER_UNSUPPORTED))
    }
}

impl ProcessCheck for UnsupportedProbe {
    fn is_alive(&self, _pid: u32) -> Result<bool, ProbeError> {
        Err(ProbeError::new(PROCESS_UNSUPPORTED))
    }
}
