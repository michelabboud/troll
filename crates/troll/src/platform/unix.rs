use std::{
    ffi::OsStr,
    fs::{self, DirBuilder, File, OpenOptions},
    future::Future,
    io::{self, Write},
    os::{
        fd::AsFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
};

use troll_core::Store;

pub(super) fn troll_home(
    xdg: Option<&OsStr>,
    home: Option<&OsStr>,
    fallback: &str,
) -> Option<PathBuf> {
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

pub fn open_store(home: impl Into<PathBuf>) -> Store {
    Store::new(home).with_file_policy(
        |options| {
            use rustix::fs::OFlags;
            options
                .mode(0o600)
                .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32);
        },
        |a, b| a.dev() == b.dev() && a.ino() == b.ino(),
    )
}

pub fn private_state_dir(path: &Path) -> io::Result<()> {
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

pub(super) fn create_private_file(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

pub(super) fn set_private_file_permissions(file: &File) -> io::Result<()> {
    file.set_permissions(fs::Permissions::from_mode(0o600))
}

/// Create missing user configuration directories privately, leaving existing
/// directory modes alone. Hold the directory lock across read and install.
pub fn lock_setup_dir(dir: &Path) -> io::Result<File> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let directory = File::open(dir)?;
    directory.lock()?;
    Ok(directory)
}

pub fn service_log_writer() -> io::Result<Box<dyn Write + Send>> {
    // Keep the writer off the process-wide Stderr mutex, even during a stalled write.
    let file = io::stderr().as_fd().try_clone_to_owned().map(File::from)?;
    Ok(Box::new(file))
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;
    use std::convert::Infallible;
    use troll_core::{StoreError, UpdateError};

    #[test]
    fn store_creates_private_files_and_refuses_a_replaced_lock() {
        let dir = TempDir::new();
        let home = dir.path().canonicalize().unwrap();
        let store = open_store(&home);
        store.update(|_| Ok::<_, Infallible>(())).unwrap();
        let lock = home.join("registry.lock");
        let registry = home.join("registry.toml");
        for path in [&lock, &registry] {
            assert_eq!(fs::metadata(path).unwrap().mode() & 0o077, 0);
        }
        let before = fs::read(&registry).unwrap();
        let result = store.update(|_| {
            fs::rename(&lock, home.join("old.lock")).unwrap();
            File::create_new(&lock).unwrap();
            Ok::<_, Infallible>(())
        });
        assert!(
            matches!(result, Err(UpdateError::Store(StoreError::ChangedDuringUpdate { path })) if path == lock)
        );
        assert_eq!(fs::read(registry).unwrap(), before);
        assert!(!home.join("registry.toml.bak").exists());
    }
}
