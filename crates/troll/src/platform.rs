use std::{
    env,
    ffi::OsStr,
    io::{self, IsTerminal},
    path::PathBuf,
    process::Child,
};

use troll_core::ProbeError;
use troll_probe::LinuxProbe;

use crate::{cli::Color, error::CliError};

pub fn use_color(choice: Color) -> bool {
    color_decision(
        choice,
        std::io::stdout().is_terminal(),
        env::var_os("NO_COLOR").as_deref(),
    )
}

// no-color.org specifies that an empty NO_COLOR does not disable colour.
fn color_decision(choice: Color, terminal: bool, no_color: Option<&OsStr>) -> bool {
    match choice {
        Color::Always => true,
        Color::Never => false,
        Color::Auto => terminal && no_color.is_none_or(OsStr::is_empty),
    }
}

pub fn config_home() -> Result<PathBuf, CliError> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .map(|home| home.join(".config"))
        })
        .ok_or(CliError::MissingConfigHome)?;
    Ok(base.join("troll"))
}

// Allocation and sweep treat indeterminate probe results conservatively.
// Fail explicitly on unsupported platforms before running either operation.
pub fn probe() -> Result<LinuxProbe, ProbeError> {
    let probe = proc_probe();
    #[cfg(not(target_os = "linux"))]
    troll_probe::ListenerProbe::report(&probe)?;
    Ok(probe)
}

pub fn proc_probe() -> LinuxProbe {
    // CLI integration tests use an isolated procfs fixture. Release builds
    // always read the real kernel tables and ephemeral port range.
    #[cfg(all(target_os = "linux", debug_assertions))]
    if let Some(path) = env::var_os("TROLL_TEST_PROC_ROOT") {
        return LinuxProbe::with_proc_root(PathBuf::from(path));
    }
    LinuxProbe::new()
}

#[derive(Clone, Copy)]
pub enum StopSignal {
    #[cfg(any(unix, windows))]
    Interrupt,
    #[cfg(unix)]
    Terminate,
    #[cfg(unix)]
    Hangup,
}

impl StopSignal {
    pub fn number(self) -> i32 {
        match self {
            #[cfg(any(unix, windows))]
            Self::Interrupt => 2,
            #[cfg(unix)]
            Self::Terminate => 15,
            #[cfg(unix)]
            Self::Hangup => 1,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            #[cfg(any(unix, windows))]
            Self::Interrupt => "SIGINT",
            #[cfg(unix)]
            Self::Terminate => "SIGTERM",
            #[cfg(unix)]
            Self::Hangup => "SIGHUP",
        }
    }
}

/// The sole signal send allowed by ADR 0004. The caller owns the wait handle.
pub fn forward_stop_signal_to_own_child(child: &mut Child, received: StopSignal) -> io::Result<()> {
    #[cfg(unix)]
    {
        use rustix::{
            io::Errno,
            process::{Pid, Signal, getpgrp},
            termios::tcgetpgrp,
        };

        let signal = match received {
            StopSignal::Interrupt => Signal::INT,
            StopSignal::Terminate => Signal::TERM,
            StopSignal::Hangup => Signal::HUP,
        };
        let stdin = io::stdin();
        if signal != Signal::TERM && stdin.is_terminal() {
            match tcgetpgrp(&stdin) {
                Ok(foreground) if foreground == getpgrp() => return Ok(()),
                // ENOTTY also covers a terminal that is not our controlling terminal.
                Ok(_) | Err(Errno::NOTTY) => {}
                Err(error) => return Err(error.into()),
            }
        }

        // Once try_wait reaps the child, its PID can be reused. If it exits
        // between this check and the send, it remains unreaped in this process.
        if child.try_wait()?.is_some() {
            return Ok(());
        }
        match rustix::process::kill_process(Pid::from_child(child), signal) {
            Ok(()) | Err(Errno::SRCH) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (child, received);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "forwarding stop signals is unsupported on this platform",
        ))
    }
}

#[cfg(test)]
mod color_tests {
    use super::*;
    #[test]
    fn all_color_choices_terminals_and_environment_values() {
        for terminal in [false, true] {
            for (no_color, auto_when_terminal) in [
                (None, true),
                (Some(OsStr::new("")), true),
                (Some(OsStr::new("1")), false),
            ] {
                assert!(color_decision(Color::Always, terminal, no_color));
                assert!(!color_decision(Color::Never, terminal, no_color));
                assert_eq!(
                    color_decision(Color::Auto, terminal, no_color),
                    terminal && auto_when_terminal
                );
            }
        }
    }
}
