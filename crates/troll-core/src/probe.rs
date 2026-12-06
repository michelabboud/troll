use std::fmt;

use time::OffsetDateTime;

/// An error returned by a listener or process check.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProbeError(String);

impl ProbeError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for ProbeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ProbeError {}

use crate::Protocol;

/// Is anything listening on this port on any address?
pub trait ListenerCheck {
    fn is_listening(&self, port: u16) -> Result<bool, ProbeError>;

    /// Is anything listening on this `(port, protocol)` on any address?
    /// Defaults to delegating TCP to `is_listening` and reporting UDP as silent
    /// for callers that only implement TCP probing.
    fn is_listening_proto(&self, port: u16, protocol: Protocol) -> Result<bool, ProbeError> {
        match protocol {
            Protocol::Tcp => self.is_listening(port),
            Protocol::Udp => Ok(false),
        }
    }
}

/// Is this process still alive?
pub trait ProcessCheck {
    fn is_alive(&self, pid: u32) -> Result<bool, ProbeError>;
}

/// Wall-clock time.
pub trait Clock {
    fn now(&self) -> OffsetDateTime;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }
}
