use std::{
    fs::{self, File, Metadata, OpenOptions, Permissions, TryLockError},
    io::{self, Write},
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

use crate::{
    Registry, SAVED_SCHEMA_VERSION, SCHEMA_VERSION, StoreError, UpdateError, ValidationError,
    history::{HISTORY_SCHEMA_VERSION, HistoryFile, PendingHistory, prune_expired},
    validate,
    validate::{validate_toml_integers, validate_toml_legacy_schema},
};

pub const DEFAULT_LOCK_TIMEOUT: Duration = Duration::from_secs(10);
const LOCK_RETRY_INTERVAL: Duration = Duration::from_millis(10);
const REGISTRY_FILE: &str = "registry.toml";
const BACKUP_FILE: &str = "registry.toml.bak";
const HISTORY_FILE: &str = "history.toml";
const LOCK_FILE: &str = "registry.lock";
const HISTORY_HEADER: &str = "# history.toml — 30-day removal history managed by troll.\n\n";
const HEADER: &str = "# registry.toml — managed by troll. Use `troll` to make changes.\n\
# If a port is held twice, troll refuses to choose which entry moves.\n\
# The maintainer decides and repairs this file with other troll writers stopped.\n\
# Agents report the duplicate and stop. See `troll doctor`.\n\n";
static TEMP_FILE_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

/// Reads and updates the registry at a caller-supplied directory.
#[derive(Debug)]
pub struct Store {
    home: PathBuf,
    lock_timeout: Duration,
    sync_directories: bool,
    #[cfg(test)]
    write_fault: Option<WriteFault>,
    #[cfg(test)]
    test_hook: Option<TestHook>,
}

pub(crate) trait Receipt<T, E> {
    fn filename(&self) -> String;
    fn recover(&self, registry: &Registry, bytes: &[u8]) -> Result<T, E>;
    fn describe(&self, result: &T) -> String;
}

struct RegistryFile {
    text: String,
    permissions: Permissions,
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum WriteFault {
    BeforeBackup,
    BeforeRegistryRename,
    FinalDirectorySync,
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum TestPoint {
    MissingRegistryRead,
    AfterChange,
    AfterRegistryStaged,
    BeforeFirstInstall,
    BeforeDirectorySync,
}

#[cfg(test)]
struct TestHook(Box<dyn Fn(TestPoint) + Send + Sync>);

#[cfg(test)]
impl std::fmt::Debug for TestHook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestHook").finish_non_exhaustive()
    }
}

impl Store {
    pub fn new(home: impl Into<PathBuf>) -> Self {
        Self {
            home: home.into(),
            lock_timeout: DEFAULT_LOCK_TIMEOUT,
            sync_directories: true,
            #[cfg(test)]
            write_fault: None,
            #[cfg(test)]
            test_hook: None,
        }
    }

    /// Disable directory-handle fsync for filesystems where opening or flushing
    /// a directory handle is unsupported for unprivileged users (such as Windows).
    /// Individual staged files are still synced before rename/hard-link.
    pub fn without_dir_sync(mut self) -> Self {
        self.sync_directories = false;
        self
    }

    /// Set how long to wait for the registry lock. Zero makes a single attempt.
    pub fn with_lock_timeout(mut self, timeout: Duration) -> Self {
        self.lock_timeout = timeout;
        self
    }

    /// Read an absent home as empty without creating it. In an existing home,
    /// read and validate under the lock, treating a missing registry as empty
    /// only when there is no backup. The first call may create the lock file.
    pub fn load(&self) -> Result<Registry, StoreError> {
        let home = match fs::canonicalize(&self.home) {
            Ok(home) => home,
            Err(mut source) => {
                if source.kind() == io::ErrorKind::NotFound {
                    // Strip trailing separators before inspecting the final entry itself.
                    match self.home.components().as_path().symlink_metadata() {
                        Ok(_) => {}
                        Err(error) if error.kind() == io::ErrorKind::NotFound => {
                            return Ok(Registry::default());
                        }
                        Err(error) => source = error,
                    }
                }
                return Err(io_error(&self.home, "inspect registry home", source));
            }
        };
        let _lock = self.acquire_lock(&home)?;
        let (registry, _) =
            self.read_current(&home.join(REGISTRY_FILE), &home.join(BACKUP_FILE))?;
        Ok(registry)
    }

    /// Run a change against the current registry under the lock and commit it on success.
    /// The registry home must exist.
    ///
    /// A closure error or invalid registry leaves the registry and backup intact.
    /// Validation failures after the closure return [`StoreError::InvalidChange`].
    /// A successful update of a schema-1 file writes the current schema.
    /// An identical serialized body leaves both files intact. The closure must not
    /// re-enter the store for the same home. If the final directory sync fails,
    /// [`StoreError::CommittedNotDurable`] reports that the new registry is in
    /// place and its durability is uncertain.
    pub fn update<T, E>(
        &self,
        change: impl FnOnce(&mut Registry) -> Result<T, E>,
    ) -> Result<T, UpdateError<E>> {
        self.update_with_receipt(None, change)
    }

    /// The caller constructs a single safe filename from a validated request ID.
    /// A receipt hit returns directly, without normalizing or rewriting either file.
    pub(crate) fn update_with_receipt<T, E>(
        &self,
        receipt: Option<&dyn Receipt<T, E>>,
        change: impl FnOnce(&mut Registry) -> Result<T, E>,
    ) -> Result<T, UpdateError<E>> {
        let home = fs::canonicalize(&self.home)
            .map_err(|source| io_error(&self.home, "inspect registry home", source))?;
        let _lock = self.acquire_lock(&home)?;
        let path = home.join(REGISTRY_FILE);
        let backup = home.join(BACKUP_FILE);
        let (mut registry, previous) = self.read_current(&path, &backup)?;
        let receipt = receipt.map(|key| (home.join(key.filename()), key));
        if let Some((path, key)) = &receipt
            && let Some(metadata) = regular_file_metadata(path)?
        {
            // Only two fixed-width tags and a format marker are expected.
            const MAX_RECEIPT_BYTES: u64 = 64;
            if metadata.len() > MAX_RECEIPT_BYTES {
                return Err(io_error(
                    path,
                    "read lease receipt",
                    io::Error::new(io::ErrorKind::InvalidData, "oversized lease receipt"),
                )
                .into());
            }
            let bytes =
                fs::read(path).map_err(|source| io_error(path, "read lease receipt", source))?;
            return key
                .recover(&registry, &bytes)
                .map_err(UpdateError::Operation);
        }
        let result = change(&mut registry).map_err(UpdateError::Operation)?;
        #[cfg(test)]
        self.at_test_point(TestPoint::AfterChange);
        if registry.schema < SCHEMA_VERSION {
            registry.schema = SCHEMA_VERSION;
        }
        if !registry.saved.is_empty() {
            registry.schema = registry.schema.max(SAVED_SCHEMA_VERSION);
        }
        validate(&registry).map_err(|source| StoreError::InvalidChange { source })?;
        if let Some((path, key)) = receipt {
            // Publish before the registry. Failure after this point may leave a
            // receipt without an allocation, so every replay must verify both.
            write_temp(&home, key.describe(&result).as_bytes(), None)?.install(&path)?;
            if self.sync_directories {
                File::open(&home)
                    .and_then(|dir| dir.sync_all())
                    .map_err(|source| {
                        io_error(&home, "sync registry home after lease receipt", source)
                    })?;
            }
        }
        self.write(&home, &path, &backup, &registry, previous.as_ref())?;
        Ok(result)
    }

    pub(crate) fn load_history(&self) -> Result<HistoryFile, StoreError> {
        let home = match fs::canonicalize(&self.home) {
            Ok(home) => home,
            Err(mut source) => {
                if source.kind() == io::ErrorKind::NotFound {
                    match self.home.components().as_path().symlink_metadata() {
                        Ok(_) => {}
                        Err(error) if error.kind() == io::ErrorKind::NotFound => {
                            return Ok(HistoryFile::default());
                        }
                        Err(error) => source = error,
                    }
                }
                return Err(io_error(&self.home, "inspect registry home", source));
            }
        };
        let _lock = self.acquire_lock(&home)?;
        read_history_file(&home.join(HISTORY_FILE))
    }

    pub(crate) fn update_and_record_history<T, E>(
        &self,
        now: time::OffsetDateTime,
        change: impl FnOnce(&mut Registry) -> Result<(T, Vec<PendingHistory>), E>,
    ) -> Result<T, UpdateError<E>> {
        let home = fs::canonicalize(&self.home)
            .map_err(|source| io_error(&self.home, "inspect registry home", source))?;
        let _lock = self.acquire_lock(&home)?;
        let path = home.join(REGISTRY_FILE);
        let backup = home.join(BACKUP_FILE);
        let (mut registry, previous) = self.read_current(&path, &backup)?;
        let (result, pending) = change(&mut registry).map_err(UpdateError::Operation)?;
        if registry.schema < SCHEMA_VERSION {
            registry.schema = SCHEMA_VERSION;
        }
        if !registry.saved.is_empty() {
            registry.schema = registry.schema.max(SAVED_SCHEMA_VERSION);
        }
        validate(&registry).map_err(|source| StoreError::InvalidChange { source })?;
        // Persist recovery records first. If the registry replacement fails,
        // history can have an extra entry, but a removal never loses its backup.
        if !pending.is_empty() {
            let history_path = home.join(HISTORY_FILE);
            let mut history = read_history_file(&history_path)?;
            prune_expired(&mut history, now);
            for item in pending {
                let entry = item.into_entry(&history.entry, now).ok_or_else(|| {
                    io_error(
                        &history_path,
                        "calculate history expiry",
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            "history timestamp out of range",
                        ),
                    )
                })?;
                history.entry.push(entry);
            }
            write_history_file(&home, &history_path, &history, self.sync_directories)?;
        }
        self.write(&home, &path, &backup, &registry, previous.as_ref())?;
        Ok(result)
    }

    pub(crate) fn update_with_history<T, E>(
        &self,
        now: time::OffsetDateTime,
        change: impl FnOnce(&mut Registry, &mut HistoryFile) -> Result<T, E>,
    ) -> Result<T, UpdateError<E>> {
        let home = fs::canonicalize(&self.home)
            .map_err(|source| io_error(&self.home, "inspect registry home", source))?;
        let _lock = self.acquire_lock(&home)?;
        let path = home.join(REGISTRY_FILE);
        let backup = home.join(BACKUP_FILE);
        let history_path = home.join(HISTORY_FILE);
        let (mut registry, previous) = self.read_current(&path, &backup)?;
        let mut history = read_history_file(&history_path)?;
        let result = change(&mut registry, &mut history).map_err(UpdateError::Operation)?;
        if registry.schema < SCHEMA_VERSION {
            registry.schema = SCHEMA_VERSION;
        }
        if !registry.saved.is_empty() {
            registry.schema = registry.schema.max(SAVED_SCHEMA_VERSION);
        }
        validate(&registry).map_err(|source| StoreError::InvalidChange { source })?;
        self.write(&home, &path, &backup, &registry, previous.as_ref())?;
        prune_expired(&mut history, now);
        write_history_file(&home, &history_path, &history, self.sync_directories)?;
        Ok(result)
    }

    fn acquire_lock(&self, home: &Path) -> Result<File, StoreError> {
        let metadata =
            fs::metadata(home).map_err(|source| io_error(home, "inspect registry home", source))?;
        if !metadata.is_dir() {
            return Err(io_error(
                home,
                "use registry home",
                io::Error::new(io::ErrorKind::NotADirectory, "expected a directory"),
            ));
        }

        // Keep this inode across updates. File releases the lock on drop.
        let path = home.join(LOCK_FILE);
        regular_file_metadata(&path)?;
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

    fn read_current(
        &self,
        path: &Path,
        backup: &Path,
    ) -> Result<(Registry, Option<RegistryFile>), StoreError> {
        let Some(metadata) = self.registry_metadata(path, backup)? else {
            return Ok((Registry::default(), None));
        };
        regular_file_metadata(backup)?;
        let text =
            fs::read_to_string(path).map_err(|source| io_error(path, "read registry", source))?;
        let registry = parse(path, &text)?;
        validate(&registry).map_err(|source| validation_error(path, source))?;
        Ok((
            registry,
            Some(RegistryFile {
                text,
                permissions: metadata.permissions(),
            }),
        ))
    }

    fn registry_metadata(
        &self,
        path: &Path,
        backup: &Path,
    ) -> Result<Option<Metadata>, StoreError> {
        let metadata = regular_file_metadata(path)?;
        if metadata.is_none() {
            #[cfg(test)]
            self.at_test_point(TestPoint::MissingRegistryRead);
            if entry_metadata(backup)?.is_some() {
                return Err(StoreError::RegistryMissingBackupPresent {
                    registry: path.to_owned(),
                    backup: backup.to_owned(),
                });
            }
        }
        Ok(metadata)
    }

    fn write(
        &self,
        home: &Path,
        path: &Path,
        backup: &Path,
        registry: &Registry,
        previous: Option<&RegistryFile>,
    ) -> Result<(), StoreError> {
        let body = toml::to_string(registry).map_err(|source| StoreError::Serialize {
            path: path.to_owned(),
            source: Box::new(source),
        })?;
        if previous.is_some_and(|previous| registry_body(&previous.text) == body) {
            return Ok(());
        }

        let text = format!("{HEADER}{body}");
        check_update_state(path, backup, previous.is_some())?;
        let directory = if self.sync_directories {
            Some(
                File::open(home)
                    .map_err(|source| io_error(home, "open registry home for sync", source))?,
            )
        } else {
            None
        };
        let permissions = previous.map(|previous| &previous.permissions);
        let next = write_temp(home, text.as_bytes(), permissions)?;

        #[cfg(test)]
        self.at_test_point(TestPoint::AfterRegistryStaged);
        #[cfg(test)]
        self.check_interruption(WriteFault::BeforeBackup, &next.path)?;

        let staged_backup = previous
            .map(|previous| write_temp(home, previous.text.as_bytes(), permissions))
            .transpose()?;
        // Recheck before publishing either file. Recovery uses this same lock.
        check_update_state(path, backup, previous.is_some())?;

        if let Some(staged_backup) = staged_backup {
            staged_backup.replace(backup, "replace registry backup")?;
            // Persist the backup's directory entry before replacing the primary.
            if let Some(directory) = &directory {
                directory.sync_all().map_err(|source| {
                    io_error(home, "sync registry home after replacing backup", source)
                })?;
            }
        }

        #[cfg(test)]
        self.check_interruption(WriteFault::BeforeRegistryRename, &next.path)?;

        if previous.is_some() {
            next.replace(path, "replace registry")?;
        } else {
            #[cfg(test)]
            self.at_test_point(TestPoint::BeforeFirstInstall);
            next.install(path)?;
        }
        self.sync_after_replace(directory.as_ref())
            .map_err(|source| StoreError::CommittedNotDurable {
                path: path.to_owned(),
                source,
            })
    }

    #[cfg(test)]
    fn at_test_point(&self, point: TestPoint) {
        if let Some(hook) = &self.test_hook {
            (hook.0)(point);
        }
    }

    #[cfg(test)]
    fn check_interruption(&self, point: WriteFault, staged: &Path) -> Result<(), StoreError> {
        if self.write_fault == Some(point) {
            return Err(io_error(
                staged,
                "replace registry",
                io::Error::other("simulated interruption before replacing registry"),
            ));
        }
        Ok(())
    }

    fn sync_after_replace(&self, directory: Option<&File>) -> io::Result<()> {
        #[cfg(test)]
        self.at_test_point(TestPoint::BeforeDirectorySync);
        #[cfg(test)]
        if self.write_fault == Some(WriteFault::FinalDirectorySync) {
            return Err(io::Error::other("simulated final directory sync failure"));
        }
        if let Some(directory) = directory {
            directory.sync_all()?;
        }
        Ok(())
    }
}

fn registry_body(text: &str) -> &str {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let content = line.trim_ascii_start();
        if !content.is_empty() && !content.starts_with('#') {
            break;
        }
        offset += line.len();
    }
    &text[offset..]
}

fn check_update_state(path: &Path, backup: &Path, had_registry: bool) -> Result<(), StoreError> {
    let matches_read = if had_registry {
        regular_file_metadata(path)?.is_some()
    } else {
        entry_metadata(path)?.is_none() && entry_metadata(backup)?.is_none()
    };
    if !matches_read {
        return Err(StoreError::ChangedDuringUpdate {
            path: path.to_owned(),
        });
    }
    if had_registry {
        regular_file_metadata(backup)?;
    }
    Ok(())
}

fn regular_file_metadata(path: &Path) -> Result<Option<Metadata>, StoreError> {
    let metadata = entry_metadata(path)?;
    if metadata
        .as_ref()
        .is_some_and(|metadata| !metadata.is_file())
    {
        return Err(io_error(
            path,
            "use registry file",
            io::Error::new(io::ErrorKind::InvalidData, "expected a regular file"),
        ));
    }
    Ok(metadata)
}

fn entry_metadata(path: &Path) -> Result<Option<Metadata>, StoreError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(source) if source.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(io_error(path, "inspect registry file", source)),
    }
}

fn parse(path: &Path, text: &str) -> Result<Registry, StoreError> {
    let parsed = toml::from_str::<Registry>(text);
    let check_raw_keys = match &parsed {
        Ok(registry) => registry.schema < SCHEMA_VERSION,
        Err(_) => true,
    };
    if check_raw_keys && let Ok(document) = toml::from_str::<toml::Table>(text) {
        validate_toml_legacy_schema(&document).map_err(|source| validation_error(path, source))?;
        // Recover schema and integer diagnostics that strict decoding can mask.
        if parsed.is_err() {
            validate_toml_integers(&document).map_err(|source| validation_error(path, source))?;
        }
    }
    parsed.map_err(|source| StoreError::Parse {
        path: path.to_owned(),
        source: Box::new(source),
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

struct StagedFile {
    path: PathBuf,
    renamed: bool,
}

impl StagedFile {
    fn replace(mut self, destination: &Path, operation: &'static str) -> Result<(), StoreError> {
        fs::rename(&self.path, destination)
            .map_err(|source| io_error(destination, operation, source))?;
        self.renamed = true;
        Ok(())
    }

    fn install(self, destination: &Path) -> Result<(), StoreError> {
        // The guard removes the staging name before the caller syncs the directory.
        match fs::hard_link(&self.path, destination) {
            Ok(()) => Ok(()),
            Err(source) if source.kind() == io::ErrorKind::AlreadyExists => {
                Err(StoreError::ChangedDuringUpdate {
                    path: destination.to_owned(),
                })
            }
            Err(source) => Err(io_error(destination, "install registry", source)),
        }
    }
}

impl Drop for StagedFile {
    fn drop(&mut self) {
        if !self.renamed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn write_temp(
    home: &Path,
    contents: &[u8],
    permissions: Option<&Permissions>,
) -> Result<StagedFile, StoreError> {
    // The file handle is dropped before the staging guard on error.
    let (staged, mut file) = loop {
        let sequence = TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = home.join(format!(".troll-registry-{}-{sequence}.tmp", process::id()));
        match File::create_new(&path) {
            Ok(file) => {
                break (
                    StagedFile {
                        path,
                        renamed: false,
                    },
                    file,
                );
            }
            Err(source) if source.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(source) => return Err(io_error(&path, "create temporary registry file", source)),
        }
    };
    // Apply the current registry's permissions before writing bytes to either
    // staging file, including the one containing the previous registry.
    if let Some(permissions) = permissions {
        file.set_permissions(permissions.clone())
            .map_err(|source| {
                io_error(&staged.path, "set temporary registry permissions", source)
            })?;
    }
    file.write_all(contents)
        .map_err(|source| io_error(&staged.path, "write temporary registry file", source))?;
    file.sync_all()
        .map_err(|source| io_error(&staged.path, "sync temporary registry file", source))?;
    Ok(staged)
}

fn io_error(path: &Path, operation: &'static str, source: io::Error) -> StoreError {
    StoreError::Io {
        path: path.to_owned(),
        operation,
        source,
    }
}

fn read_history_file(path: &Path) -> Result<HistoryFile, StoreError> {
    if regular_file_metadata(path)?.is_none() {
        return Ok(HistoryFile::default());
    }
    let text = fs::read_to_string(path).map_err(|source| io_error(path, "read history", source))?;
    let history: HistoryFile = toml::from_str(&text).map_err(|source| StoreError::Parse {
        path: path.to_owned(),
        source: Box::new(source),
    })?;
    if history.schema > HISTORY_SCHEMA_VERSION {
        return Err(StoreError::NewerSchema {
            path: path.to_owned(),
            found: i64::from(history.schema),
        });
    }
    Ok(history)
}

fn write_history_file(
    home: &Path,
    path: &Path,
    history: &HistoryFile,
    sync_directories: bool,
) -> Result<(), StoreError> {
    let body = toml::to_string(history).map_err(|source| StoreError::Serialize {
        path: path.to_owned(),
        source: Box::new(source),
    })?;
    let text = format!("{HISTORY_HEADER}{body}");
    let permissions = regular_file_metadata(path)?.map(|meta| meta.permissions());
    let staged = write_temp(home, text.as_bytes(), permissions.as_ref())?;
    staged.replace(path, "replace history")?;
    if sync_directories {
        let directory = File::open(home)
            .map_err(|source| io_error(home, "open registry home for history sync", source))?;
        directory.sync_all().map_err(|source| {
            io_error(home, "sync registry home after replacing history", source)
        })?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
