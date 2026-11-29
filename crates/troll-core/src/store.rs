use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Write},
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

use crate::{
    Registry, StoreError, UpdateError, ValidationError, validate, validate::validate_toml_integers,
};

pub const DEFAULT_LOCK_TIMEOUT: Duration = Duration::from_secs(10);
const LOCK_RETRY_INTERVAL: Duration = Duration::from_millis(10);
const REGISTRY_FILE: &str = "registry.toml";
const BACKUP_FILE: &str = "registry.toml.bak";
const LOCK_FILE: &str = "registry.lock";
const HEADER: &str = "# registry.toml — managed by troll. Do not edit by hand; use `troll`.\n\n";
static TEMP_FILE_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

/// Reads and updates the registry in a caller-supplied, existing directory.
#[derive(Debug)]
pub struct Store {
    home: PathBuf,
    lock_timeout: Duration,
    #[cfg(test)]
    fail_before_replace: bool,
}

impl Store {
    pub fn new(home: impl Into<PathBuf>) -> Self {
        Self {
            home: home.into(),
            lock_timeout: DEFAULT_LOCK_TIMEOUT,
            #[cfg(test)]
            fail_before_replace: false,
        }
    }

    /// Set how long to wait for the registry lock. Zero makes a single attempt.
    pub fn with_lock_timeout(mut self, timeout: Duration) -> Self {
        self.lock_timeout = timeout;
        self
    }

    /// Read and validate the registry under the lock. A missing file is an empty registry.
    /// The first call may create the lock file in the existing home.
    pub fn load(&self) -> Result<Registry, StoreError> {
        let _lock = self.acquire_lock()?;
        let (registry, _) = Self::read_current(&self.home.join(REGISTRY_FILE))?;
        Ok(registry)
    }

    /// Run a change against the current registry under the lock and commit it on success.
    ///
    /// A closure error or invalid registry leaves the registry and backup intact.
    /// The closure must not re-enter the store for the same home. If the final
    /// directory sync fails, the new registry is visible but its durability is uncertain.
    pub fn update<T, E>(
        &self,
        change: impl FnOnce(&mut Registry) -> Result<T, E>,
    ) -> Result<T, UpdateError<E>> {
        let _lock = self.acquire_lock()?;
        let path = self.home.join(REGISTRY_FILE);
        let (mut registry, previous) = Self::read_current(&path)?;
        let result = change(&mut registry).map_err(UpdateError::Operation)?;
        validate(&registry).map_err(|source| validation_error(&path, source))?;
        self.write(&path, &registry, previous.as_deref())?;
        Ok(result)
    }

    fn acquire_lock(&self) -> Result<File, StoreError> {
        let metadata = fs::metadata(&self.home)
            .map_err(|source| io_error(&self.home, "inspect registry home", source))?;
        if !metadata.is_dir() {
            return Err(io_error(
                &self.home,
                "use registry home",
                io::Error::new(io::ErrorKind::NotADirectory, "expected a directory"),
            ));
        }

        // Keep this inode across updates. File releases the lock on drop.
        let path = self.home.join(LOCK_FILE);
        regular_file_exists(&path)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|source| io_error(&path, "open registry lock", source))?;
        let start = Instant::now();
        loop {
            match lock.try_lock() {
                Ok(()) => return Ok(lock),
                Err(TryLockError::Error(source)) => {
                    return Err(io_error(&path, "acquire registry lock", source));
                }
                Err(TryLockError::WouldBlock) => {}
            }
            let remaining = self.lock_timeout.saturating_sub(start.elapsed());
            if remaining.is_zero() {
                break;
            }
            thread::sleep(remaining.min(LOCK_RETRY_INTERVAL));
            if start.elapsed() >= self.lock_timeout {
                break;
            }
        }
        Err(StoreError::Locked {
            path,
            timeout: self.lock_timeout,
        })
    }

    fn read_current(path: &Path) -> Result<(Registry, Option<String>), StoreError> {
        if !regular_file_exists(path)? {
            return Ok((Registry::default(), None));
        }
        let text =
            fs::read_to_string(path).map_err(|source| io_error(path, "read registry", source))?;
        let registry = parse(path, &text)?;
        validate(&registry).map_err(|source| validation_error(path, source))?;
        Ok((registry, Some(text)))
    }

    fn write(
        &self,
        path: &Path,
        registry: &Registry,
        previous: Option<&str>,
    ) -> Result<(), StoreError> {
        let body = toml::to_string(registry).map_err(|source| StoreError::Serialize {
            path: path.to_owned(),
            source,
        })?;
        let text = format!("{HEADER}{body}");
        let directory = File::open(&self.home)
            .map_err(|source| io_error(&self.home, "open registry home for sync", source))?;
        let next = write_temp(&self.home, text.as_bytes())?;

        #[cfg(test)]
        if self.fail_before_replace {
            return Err(io_error(
                &next,
                "replace registry",
                io::Error::other("simulated interruption after syncing staged registry"),
            ));
        }

        if let Some(previous) = previous {
            let backup = self.home.join(BACKUP_FILE);
            regular_file_exists(&backup)?;
            let staged_backup = write_temp(&self.home, previous.as_bytes())?;
            fs::rename(staged_backup, &backup)
                .map_err(|source| io_error(&backup, "replace registry backup", source))?;
            // Persist the backup's directory entry before replacing the primary.
            directory.sync_all().map_err(|source| {
                io_error(
                    &self.home,
                    "sync registry home after replacing backup",
                    source,
                )
            })?;
        }

        fs::rename(next, path).map_err(|source| io_error(path, "replace registry", source))?;
        directory.sync_all().map_err(|source| {
            io_error(
                &self.home,
                "sync registry home after replacing registry",
                source,
            )
        })
    }
}

fn regular_file_exists(path: &Path) -> Result<bool, StoreError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(true),
        Ok(_) => Err(io_error(
            path,
            "use registry file",
            io::Error::new(io::ErrorKind::InvalidData, "expected a regular file"),
        )),
        Err(source) if source.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(source) => Err(io_error(path, "inspect registry file", source)),
    }
}

fn parse(path: &Path, text: &str) -> Result<Registry, StoreError> {
    toml::from_str(text).map_err(|source| {
        // The next schema may change fields, and invalid integers may be too
        // wide for the model. Recover those diagnostics without accepting the file.
        if let Ok(document) = toml::from_str::<toml::Table>(text)
            && let Err(error) = validate_toml_integers(&document)
        {
            return validation_error(path, error);
        }
        StoreError::Parse {
            path: path.to_owned(),
            source,
        }
    })
}

fn validation_error(path: &Path, source: ValidationError) -> StoreError {
    match source {
        ValidationError::NewerSchema { found } => StoreError::NewerSchema {
            path: path.to_owned(),
            found,
        },
        source => StoreError::Invalid {
            path: path.to_owned(),
            source,
        },
    }
}

fn write_temp(home: &Path, contents: &[u8]) -> Result<PathBuf, StoreError> {
    loop {
        let sequence = TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = home.join(format!(".troll-registry-{}-{sequence}.tmp", process::id()));
        let mut file = match File::create_new(&path) {
            Ok(file) => file,
            Err(source) if source.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(source) => return Err(io_error(&path, "create temporary registry file", source)),
        };
        file.write_all(contents)
            .map_err(|source| io_error(&path, "write temporary registry file", source))?;
        file.sync_all()
            .map_err(|source| io_error(&path, "sync temporary registry file", source))?;
        // Close before rename. Orphaned staging files are never read as registry data.
        return Ok(path);
    }
}

fn io_error(path: &Path, operation: &'static str, source: io::Error) -> StoreError {
    StoreError::Io {
        path: path.to_owned(),
        operation,
        source,
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
