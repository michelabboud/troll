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
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io {
                path,
                operation,
                source,
            } => {
                write!(f, "could not {operation} '{}': {source}", path.display())
            }
            Self::Parse { path, source } => {
                write!(f, "could not parse registry '{}': {source}", path.display())
            }
            Self::Invalid { path, source } => {
                write!(f, "invalid registry '{}': {source}", path.display())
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
            Self::Serialize { path, source } => {
                write!(
                    f,
                    "could not serialize registry '{}': {source}",
                    path.display()
                )
            }
        }
    }
}

impl Error for StoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Parse { source, .. } => Some(source),
            Self::Invalid { source, .. } => Some(source),
            Self::Serialize { source, .. } => Some(source),
            Self::Locked { .. } | Self::NewerSchema { .. } => None,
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
            Self::Store(error) => Some(error),
            Self::Operation(error) => Some(error),
        }
    }
}
