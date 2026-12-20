use std::{error::Error, fmt, io, ops::RangeInclusive, path::PathBuf, time::Duration};

use time::SignedDuration;

use crate::{MAX_SCHEMA_VERSION, PolicyError, ValidationError};

/// An allocation or mutation the caller may report as a refusal (exit 3).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Refused {
    PortTaken {
        port: u16,
        by: String,
    },
    RangeExhausted {
        range: RangeInclusive<u16>,
    },
    NotHolder {
        port: u16,
        holder: String,
    },
    SharedService {
        port: u16,
        used_by: Vec<String>,
    },
    ServiceHasDependents {
        port: u16,
    },
    NotFound {
        port: u16,
    },
    Changed {
        port: u16,
    },
    Stale {
        port: u16,
    },
    DurationTooLong {
        max: SignedDuration,
    },
    Ambiguous {
        port: u16,
    },
    AllocationExhausted {
        range: RangeInclusive<u16>,
        wanted: usize,
    },
    InZone {
        port: u16,
        label: String,
    },
    ZoneExists {
        label: String,
    },
    ZoneNotFound {
        label: String,
    },
    StaleZone {
        label: String,
    },
    AppAlreadyExists {
        app: String,
    },
    AppNotFound {
        app: String,
    },
    StaleApp {
        app: String,
    },
    ComponentNotFound {
        app: String,
        component: String,
    },
    ConfirmationMismatch {
        app: String,
    },
    AppHasDependents {
        app: String,
        port: u16,
        used_by: Vec<String>,
    },
    GroupNotFound {
        group: String,
    },
    StaleGroup {
        group: String,
    },
    HistoryNotFound {
        id: String,
    },
    PoolNotFound {
        pool: String,
    },
    OsExcluded {
        port: u16,
        range: RangeInclusive<u16>,
    },
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PortTaken { port, by } => write!(f, "port {port} is registered to '{by}'"),
            Self::RangeExhausted { range } => write!(
                f,
                "no free port in the lease range {}–{}",
                range.start(),
                range.end()
            ),
            Self::NotHolder { port, holder } => {
                write!(f, "{holder:?} does not hold the lease on port {port}")
            }
            Self::SharedService { port, used_by } => write!(
                f,
                "service on port {port} is used by {} (release requires --force-shared)",
                used_by.join(", ")
            ),
            Self::ServiceHasDependents { port } => write!(
                f,
                "cannot change service on port {port} to an app while used_by is not empty"
            ),
            Self::NotFound { port } => write!(f, "no matching entry for port {port}"),
            Self::Changed { port } => write!(f, "the lease on port {port} has changed"),
            Self::Stale { port } => write!(f, "entry tag for port {port} is stale"),
            Self::DurationTooLong { max } => write!(f, "lease duration exceeds {max}"),
            Self::Ambiguous { port } => write!(f, "more than one entry matches port {port}"),
            Self::AllocationExhausted { range, wanted } => write!(
                f,
                "could not allocate {wanted} free ports in range {}–{}",
                range.start(),
                range.end()
            ),
            Self::InZone { port, label } => write!(f, "port {port} is in enabled zone {label:?}"),
            Self::ZoneExists { label } => write!(f, "zone {label:?} already exists"),
            Self::ZoneNotFound { label } => write!(f, "no zone matches label {label:?}"),
            Self::StaleZone { label } => write!(f, "entry tag for zone {label:?} is stale"),
            Self::AppAlreadyExists { app } => {
                write!(f, "app {app:?} already exists (use `troll app add`)")
            }
            Self::AppNotFound { app } => write!(f, "app {app:?} has no permanent entries"),
            Self::StaleApp { app } => write!(f, "entry tag for app {app:?} is stale"),
            Self::ComponentNotFound { app, component } => {
                write!(f, "app {app:?} has no component {component:?}")
            }
            Self::ConfirmationMismatch { app } => write!(f, "confirmation must match app {app:?}"),
            Self::AppHasDependents { app, port, used_by } => write!(
                f,
                "cannot release app {app:?} because port {port} is used by {}",
                used_by.join(", ")
            ),
            Self::GroupNotFound { group } => write!(f, "no leases match group {group:?}"),
            Self::StaleGroup { group } => write!(f, "entry tag for lease group {group:?} is stale"),
            Self::HistoryNotFound { id } => {
                write!(
                    f,
                    "no active history entry matches {id:?} (entries expire after 30 days)"
                )
            }
            Self::PoolNotFound { pool } => {
                write!(f, "no configured lease pool matches {pool:?}")
            }
            Self::OsExcluded { port, range } => write!(
                f,
                "port {port} is inside an operating-system excluded port range {}–{}",
                range.start(),
                range.end()
            ),
        }
    }
}

impl Error for Refused {}

/// Errors from a mutation apart from store errors.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OperationError {
    Refused(Refused),
    Probe(String),
    InvalidRequest(String),
    InvalidPolicy(PolicyError),
    NonPositiveDuration,
    TimestampOutOfRange,
}

impl fmt::Display for OperationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(reason) => reason.fmt(f),
            Self::Probe(message) => f.write_str(message),
            Self::InvalidRequest(message) => write!(f, "invalid request: {message}"),
            Self::InvalidPolicy(error) => error.fmt(f),
            Self::NonPositiveDuration => f.write_str("lease duration must be positive"),
            Self::TimestampOutOfRange => {
                f.write_str("clock or lease expiry is outside the supported UTC range")
            }
        }
    }
}

impl Error for OperationError {}

impl From<Refused> for OperationError {
    fn from(reason: Refused) -> Self {
        Self::Refused(reason)
    }
}

#[derive(Debug)]
pub enum StoreError {
    Io {
        path: PathBuf,
        operation: &'static str,
        source: io::Error,
    },
    Parse {
        path: PathBuf,
        source: Box<toml::de::Error>,
    },
    Invalid {
        path: PathBuf,
        source: ValidationError,
    },
    /// A valid registry failed validation after the update closure changed it.
    InvalidChange {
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
        source: Box<toml::ser::Error>,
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
            Self::InvalidChange { .. } => f.write_str("invalid request"),
            Self::Locked { path, timeout } => {
                write!(
                    f,
                    "registry lock '{}' was unavailable after {timeout:?}",
                    path.display()
                )
            }
            Self::NewerSchema { path, found } => write!(
                f,
                "registry '{}' has schema {found}, written by a newer troll (this troll supports {MAX_SCHEMA_VERSION})",
                path.display()
            ),
            Self::Serialize { path, .. } => {
                write!(f, "could not serialize registry '{}'", path.display())
            }
            Self::RegistryMissingBackupPresent { registry, backup } => write!(
                f,
                "registry '{}' is missing but backup '{}' exists. Restore the backup or deliberately remove it while holding registry.lock or with all troll writers stopped throughout recovery",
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
            Self::Parse { source, .. } => Some(source.as_ref()),
            Self::Invalid { source, .. } | Self::InvalidChange { source } => Some(source),
            Self::Serialize { source, .. } => Some(source.as_ref()),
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

impl UpdateError<OperationError> {
    pub(crate) fn invalid_request(error: ValidationError) -> Self {
        Self::Operation(OperationError::InvalidRequest(format!("{error:#}")))
    }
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
