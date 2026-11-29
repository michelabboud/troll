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

/// Is anything listening on this TCP port on any address?
pub trait ListenerCheck {
    fn is_listening(&self, port: u16) -> Result<bool, ProbeError>;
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
