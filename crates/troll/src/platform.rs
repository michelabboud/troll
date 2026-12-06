use std::{
    env,
    ffi::OsStr,
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::{self, Child},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant},
};

use troll_core::ProbeError;
use troll_probe::LinuxProbe;

use crate::{cli::Color, error::CliError};

const SERVICE_LOCK_FILE: &str = "serve.lock";
const SERVICE_LOCK_RETRY_INTERVAL: Duration = Duration::from_millis(50);
const SERVICE_LOCK_STARTUP_WINDOW: Duration = Duration::from_secs(1);
static NEXT_STATE_TEMP: AtomicU64 = AtomicU64::new(0);

pub fn use_color(choice: Color) -> bool {
    crate::style::Style::detect(crate::style::Stream::Stdout, choice, false).has_color()
}

// no-color.org specifies that an empty NO_COLOR does not disable colour.
#[cfg(test)]
fn color_decision(choice: Color, terminal: bool, no_color: Option<&OsStr>) -> bool {
    crate::style::Style::decide(
        crate::style::TerminalFacts {
            is_terminal: terminal,
            no_color_env: no_color.is_some_and(|v| !v.is_empty()),
            ..crate::style::TerminalFacts::default()
        },
        choice,
        false,
    )
    .has_color()
}

pub fn config_home() -> Result<PathBuf, CliError> {
    troll_home(
        env::var_os("XDG_CONFIG_HOME").as_deref(),
        env::var_os("HOME").as_deref(),
        ".config",
    )
    .ok_or(CliError::MissingConfigHome)
}

pub fn data_home() -> Result<PathBuf, CliError> {
    troll_home(
        env::var_os("XDG_DATA_HOME").as_deref(),
        env::var_os("HOME").as_deref(),
        ".local/share",
    )
    .ok_or(CliError::MissingDataHome)
}

pub fn state_home() -> Result<PathBuf, CliError> {
    troll_home(
        env::var_os("XDG_STATE_HOME").as_deref(),
        env::var_os("HOME").as_deref(),
        ".local/state",
    )
    .ok_or(CliError::MissingStateHome)
}

fn troll_home(xdg: Option<&OsStr>, home: Option<&OsStr>, fallback: &str) -> Option<PathBuf> {
    xdg.map(Path::new)
        .filter(|path| path.is_absolute())
        .map(Path::to_path_buf)
        .or_else(|| {
            home.map(Path::new)
                .filter(|path| path.is_absolute())
                .map(|path| path.join(fallback))
        })
        .map(|base| base.join("troll"))
}

pub fn private_state_dir(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::{
            fs::{self, DirBuilder},
            os::unix::fs::{DirBuilderExt, PermissionsExt},
        };

        DirBuilder::new().recursive(true).mode(0o700).create(path)?;
        let metadata = fs::symlink_metadata(path)?;
        if !metadata.is_dir() || metadata.permissions().mode() & 0o077 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "expected a private state directory with no group or other access",
            ));
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "private state directory setup is unsupported on this platform",
        ))
    }
}

fn create_private_file(path: &Path) -> io::Result<File> {
    #[cfg(unix)]
    {
        use std::{fs::OpenOptions, os::unix::fs::OpenOptionsExt};

        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "private file creation is unsupported on this platform",
        ))
    }
}

pub fn write_private_state_file(dir: &Path, name: &str, contents: &[u8]) -> io::Result<()> {
    private_state_dir(dir)?;
    publish_private_file(dir, name, contents, true)
}

/// Create missing user configuration directories privately, leaving existing
/// directory modes alone. Hold the directory lock across read and install.
pub fn lock_setup_dir(dir: &Path) -> io::Result<File> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;

        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        let directory = File::open(dir)?;
        directory.lock()?;
        Ok(directory)
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "setup directory locking is unsupported on this platform",
        ))
    }
}

/// Use the same private staging as state files. A first install publishes
/// without replacing any destination that appeared since the caller's check.
pub fn write_setup_file(dir: &Path, name: &str, contents: &[u8], replace: bool) -> io::Result<()> {
    publish_private_file(dir, name, contents, replace)
}

fn publish_private_file(dir: &Path, name: &str, contents: &[u8], replace: bool) -> io::Result<()> {
    let (temp, mut file) = loop {
        let sequence = NEXT_STATE_TEMP.fetch_add(1, Ordering::Relaxed);
        let temp = dir.join(format!(".{name}-{}-{sequence}", process::id()));
        match create_private_file(&temp) {
            Ok(file) => break (temp, file),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };
    let result = (|| {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(0o600))?;
        }
        file.write_all(contents)?;
        file.sync_all()?;
        drop(file);
        let destination = dir.join(name);
        if replace {
            fs::rename(&temp, destination)
        } else {
            fs::hard_link(&temp, destination)
        }
    })();
    if !replace || result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Keep the returned file open to hold the service lock.
pub fn acquire_service_lock(state_dir: &Path) -> io::Result<Option<File>> {
    private_state_dir(state_dir)?;
    let path = state_dir.join(SERVICE_LOCK_FILE);
    let file = match create_private_file(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => open_service_lock(&path)?,
        Err(error) => return Err(error),
    };
    // Integration tests can observe the first contention before releasing their lock.
    #[cfg(debug_assertions)]
    let mut report_contention = env::var_os("TROLL_TEST_SERVICE_LOCK_RETRY").is_some();
    let deadline = Instant::now() + SERVICE_LOCK_STARTUP_WINDOW;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(TryLockError::Error(error)) => return Err(error),
            Err(TryLockError::WouldBlock) => {}
        }
        #[cfg(debug_assertions)]
        if std::mem::take(&mut report_contention) {
            let _ = writeln!(io::stderr().lock(), "troll test: serve.lock is busy");
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Ok(None);
        }
        thread::sleep(SERVICE_LOCK_RETRY_INTERVAL.min(remaining));
    }
}

fn open_service_lock(path: &Path) -> io::Result<File> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "serve.lock is not a regular file",
        ));
    }
    OpenOptions::new().read(true).write(true).open(path)
}

pub fn service_log_writer() -> io::Result<File> {
    #[cfg(unix)]
    {
        use std::os::fd::AsFd;

        // Keep the writer off the process-wide Stderr mutex, even during a stalled write.
        io::stderr().as_fd().try_clone_to_owned().map(File::from)
    }
    #[cfg(not(unix))]
    {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "service logging is unsupported on this platform",
        ))
    }
}

#[cfg(unix)]
pub fn service_shutdown() -> io::Result<impl Future<Output = ()>> {
    use tokio::signal::unix::{SignalKind, signal};

    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
        }
    })
}

#[cfg(not(unix))]
pub fn service_shutdown() -> io::Result<impl Future<Output = ()>> {
    Err::<std::future::Pending<()>, _>(io::Error::new(
        io::ErrorKind::Unsupported,
        "service shutdown is unsupported on this platform",
    ))
}

pub fn probe() -> Result<LinuxProbe, ProbeError> {
    let probe = proc_probe();
    require_listener_probe(&probe)?;
    Ok(probe)
}

// Allocation and sweep treat indeterminate probe results conservatively.
// Fail explicitly on unsupported platforms before running either operation.
pub fn require_listener_probe(probe: &LinuxProbe) -> Result<(), ProbeError> {
    #[cfg(not(target_os = "linux"))]
    troll_probe::ListenerProbe::report(probe)?;
    #[cfg(target_os = "linux")]
    let _ = probe;
    Ok(())
}

pub fn setup_ephemeral_range() -> Result<Option<std::ops::RangeInclusive<u16>>, ProbeError> {
    #[cfg(all(target_os = "linux", debug_assertions))]
    if let Some(probe) = fixture_probe() {
        return probe.ephemeral_range();
    }
    troll_probe::ephemeral_range()
}

#[cfg(all(target_os = "linux", debug_assertions))]
fn fixture_probe() -> Option<LinuxProbe> {
    env::var_os("TROLL_TEST_PROC_ROOT").map(|path| LinuxProbe::with_proc_root(PathBuf::from(path)))
}

pub fn proc_probe() -> LinuxProbe {
    // CLI integration tests use an isolated procfs fixture. Release builds
    // always read the real kernel tables and ephemeral port range.
    #[cfg(all(target_os = "linux", debug_assertions))]
    if let Some(probe) = fixture_probe() {
        return probe;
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

#[cfg(all(test, unix))]
mod state_home_tests {
    use super::*;

    #[test]
    fn state_home_uses_absolute_xdg_or_falls_back_to_absolute_home() {
        let find = |xdg: Option<&str>, home: Option<&str>| {
            troll_home(xdg.map(OsStr::new), home.map(OsStr::new), ".local/state")
        };
        assert_eq!(
            find(Some("/custom/state"), None),
            Some(PathBuf::from("/custom/state/troll"))
        );
        for xdg in [None, Some("relative"), Some("")] {
            assert_eq!(
                find(xdg, Some("/my-home")),
                Some(PathBuf::from("/my-home/.local/state/troll"))
            );
        }
        assert_eq!(find(Some("relative"), Some("also-relative")), None);
    }
}
