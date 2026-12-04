use std::collections::HashSet;

use troll_core::{ListenerCheck, ProbeError, ProcessCheck};

use crate::{ListenerProbe, ProbeReport};

const LISTENER_UNSUPPORTED: &str = "listener probing is not supported on this platform yet";
const PROCESS_UNSUPPORTED: &str = "process probing is not supported on this platform yet";

/// The Linux probe is unavailable on other operating systems.
#[derive(Clone, Debug, Default)]
pub struct LinuxProbe;

impl LinuxProbe {
    pub fn new() -> Self {
        Self
    }

    /// This probe cannot read an ephemeral port range on this platform.
    pub fn ephemeral_range(&self) -> Result<Option<std::ops::RangeInclusive<u16>>, ProbeError> {
        Ok(None)
    }

    /// This probe cannot read a listening port snapshot on this platform.
    pub fn listening_ports(&self) -> Result<HashSet<u16>, ProbeError> {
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

impl ListenerProbe for LinuxProbe {
    fn report(&self) -> Result<ProbeReport, ProbeError> {
        Err(ProbeError::new(LISTENER_UNSUPPORTED))
    }
}

impl ListenerCheck for LinuxProbe {
    fn is_listening(&self, _port: u16) -> Result<bool, ProbeError> {
        Err(ProbeError::new(LISTENER_UNSUPPORTED))
    }
}

impl ProcessCheck for LinuxProbe {
    fn is_alive(&self, _pid: u32) -> Result<bool, ProbeError> {
        Err(ProbeError::new(PROCESS_UNSUPPORTED))
    }
}
