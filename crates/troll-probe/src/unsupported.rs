use troll_core::{ListenerCheck, ProbeError, ProcessCheck};

use crate::{Listener, ListenerProbe, ProbeReport};

const LISTENER_UNSUPPORTED: &str = "listener probing is not supported on this platform yet";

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

    pub fn current_uid(&self) -> Result<u32, ProbeError> {
        Err(ProbeError::new(LISTENER_UNSUPPORTED))
    }

    pub fn report(&self) -> Result<ProbeReport, ProbeError> {
        Err(ProbeError::new(LISTENER_UNSUPPORTED))
    }
}

impl ListenerProbe for LinuxProbe {
    fn listeners(&self) -> Result<Vec<Listener>, ProbeError> {
        Ok(self.report()?.listeners)
    }
}

impl ListenerCheck for LinuxProbe {
    fn is_listening(&self, _port: u16) -> Result<bool, ProbeError> {
        Err(ProbeError::new(LISTENER_UNSUPPORTED))
    }
}

impl ProcessCheck for LinuxProbe {
    fn is_alive(&self, _pid: u32) -> Result<bool, ProbeError> {
        Err(ProbeError::new(
            "process probing is not supported on this platform yet",
        ))
    }
}
