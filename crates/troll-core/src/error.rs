use std::{error::Error, fmt, io, path::PathBuf, time::Duration};

use crate::{SCHEMA_VERSION, ValidationError};

#[derive(Debug)]
pub enum StoreError {
    Io {
        path: PathBuf,
        operation: &'static str,
        source: io::Error,
    },
    Parse {
        path: PathBuf,
        source: toml::de::Error,
    },
    Invalid {
        path: PathBuf,
        source: ValidationError,
    },
    Locked {
        path: PathBuf,
        timeout: Duration,
    },
    NewerSchema {
        path: PathBuf,
        found: i64,
    },
    Serialize {
        path: PathBuf,
        source: toml::ser::Error,
    },
    RegistryMissingBackupPresent {
        registry: PathBuf,
        backup: PathBuf,
    },
    ChangedDuringUpdate {
        path: PathBuf,
    },
    /// The new registry is in place, and its durability is uncertain.
    CommittedNotDurable {
        path: PathBuf,
        source: io::Error,
    },
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io {
                path, operation, ..
            } => {
                write!(f, "could not {operation} '{}'", path.display())
            }
            Self::Parse { path, .. } => {
                write!(f, "could not parse registry '{}'", path.display())
            }
            Self::Invalid { path, .. } => {
                write!(f, "invalid registry '{}'", path.display())
            }
            Self::Locked { path, timeout } => {
                write!(
                    f,
                    "registry lock '{}' was unavailable after {timeout:?}",
                    path.display()
                )
            }
            Self::NewerSchema { path, found } => write!(
                f,
                "registry '{}' has schema {found}, written by a newer troll (this troll supports {SCHEMA_VERSION})",
                path.display()
            ),
            Self::Serialize { path, .. } => {
                write!(f, "could not serialize registry '{}'", path.display())
            }
            Self::RegistryMissingBackupPresent { registry, backup } => write!(
                f,
                "registry '{}' is missing but backup '{}' exists. Restore the backup or deliberately remove it",
                registry.display(),
                backup.display()
            ),
            Self::ChangedDuringUpdate { path } => write!(
                f,
                "registry '{}' or its backup changed during the update. No registry files were published",
                path.display()
            ),
            Self::CommittedNotDurable { path, .. } => write!(
                f,
                "new registry '{}' is in place, but its durability is uncertain",
                path.display()
            ),
        }
    }
}

impl Error for StoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } | Self::CommittedNotDurable { source, .. } => Some(source),
            Self::Parse { source, .. } => Some(source),
            Self::Invalid { source, .. } => Some(source),
            Self::Serialize { source, .. } => Some(source),
            Self::Locked { .. }
            | Self::NewerSchema { .. }
            | Self::RegistryMissingBackupPresent { .. }
            | Self::ChangedDuringUpdate { .. } => None,
        }
    }
}

/// The store's error or the value returned by an aborted update closure.
#[derive(Debug)]
pub enum UpdateError<E> {
    Store(StoreError),
    Operation(E),
}

impl<E> From<StoreError> for UpdateError<E> {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl<E: fmt::Display> fmt::Display for UpdateError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Store(error) => error.fmt(f),
            Self::Operation(error) => error.fmt(f),
        }
    }
}

impl<E: Error + 'static> Error for UpdateError<E> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Store(error) => error.source(),
            Self::Operation(error) => error.source(),
        }
    }
}
