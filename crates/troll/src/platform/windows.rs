use std::{
    env,
    ffi::OsStr,
    fs::{self, File, OpenOptions},
    future::Future,
    io::{self, Write},
    ops::RangeInclusive,
    path::{Path, PathBuf},
};

use troll_core::{ProbeError, Store};
use troll_probe::{ListenerProbe, SystemProbe};

use crate::error::CliError;

const SETUP_LOCK_FILE: &str = ".troll-setup.lock";

fn windows_home(override_var: Option<&OsStr>, primary: Option<&OsStr>) -> Option<PathBuf> {
    override_var
        .map(Path::new)
        .filter(|path| path.is_absolute())
        .map(Path::to_path_buf)
        .or_else(|| {
            primary
                .map(Path::new)
                .filter(|path| path.is_absolute())
                .map(Path::to_path_buf)
        })
        .map(|base| base.join("troll"))
}

pub fn config_home() -> Result<PathBuf, CliError> {
    windows_home(
        env::var_os("XDG_CONFIG_HOME").as_deref(),
        env::var_os("APPDATA").as_deref(),
    )
    .ok_or(CliError::MissingConfigHome)
}

pub fn data_home() -> Result<PathBuf, CliError> {
    windows_home(
        env::var_os("XDG_DATA_HOME").as_deref(),
        env::var_os("APPDATA").as_deref(),
    )
    .ok_or(CliError::MissingDataHome)
}

pub fn state_home() -> Result<PathBuf, CliError> {
    windows_home(
        env::var_os("XDG_STATE_HOME").as_deref(),
        env::var_os("LOCALAPPDATA")
            .or_else(|| env::var_os("APPDATA"))
            .as_deref(),
    )
    .ok_or(CliError::MissingStateHome)
}

pub fn open_store(home: impl Into<PathBuf>) -> Store {
    // Win32 cannot open or flush directory handles for unprivileged users;
    // individual staged files are still synced via FlushFileBuffers before rename.
    Store::new(home).without_dir_sync()
}

pub fn private_state_dir(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "expected a directory for troll state",
        ));
    }
    Ok(())
}

pub(super) fn create_private_file(path: &Path) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

pub(super) fn set_private_file_permissions(_file: &File) -> io::Result<()> {
    Ok(())
}

/// Lock a coordination file inside `dir` because Windows cannot lock directory handles.
pub fn lock_setup_dir(dir: &Path) -> io::Result<File> {
    fs::create_dir_all(dir)?;
    let lock_path = dir.join(SETUP_LOCK_FILE);
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)?;
    file.lock()?;
    Ok(file)
}

pub fn service_log_writer() -> io::Result<Box<dyn Write + Send>> {
    Ok(Box::new(io::stderr()))
}

pub fn service_shutdown() -> io::Result<impl Future<Output = ()>> {
    Ok(async {
        let _ = tokio::signal::ctrl_c().await;
    })
}

pub fn require_listener_probe(probe: &SystemProbe) -> Result<(), ProbeError> {
    let _ = probe.report()?;
    Ok(())
}

pub fn setup_ephemeral_range() -> Result<Option<RangeInclusive<u16>>, ProbeError> {
    troll_probe::ephemeral_range()
}

pub fn proc_probe() -> SystemProbe {
    SystemProbe::new()
}
