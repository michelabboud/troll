//! Platform-independent registry, allocation, and lease management for troll.

mod config;
mod drift;
mod duration;
mod edit;
mod error;
mod lease;
pub mod legacy;
mod model;
mod ops;
mod probe;
mod store;
mod sweep;
mod validate;

pub use config::{Config, ConfigError};
pub use drift::{DRIFT_EXPIRY_WINDOW, DriftCounts, DriftReport, SilentEntry, drift};
pub use duration::{ParseDurationError, parse_duration};
pub use edit::{PermanentChanges, edit_lease, edit_permanent};
pub use error::{OperationError, Refused, StoreError, UpdateError};
pub use lease::{
    DEFAULT_LEASE_DURATION, DEFAULT_LEASE_MAX, DEFAULT_LEASE_RANGE, LeaseRequest, LeaseState,
    Policy, PolicyError, lease, lease_state, renew,
};
pub use model::{DEFAULT_BIND, Lease, Permanent, Registry, Role, SCHEMA_VERSION, Web, Zone};
pub use ops::{
    ClaimRequest, Released, claim, claim_batch, duplicate_ports, release, release_lease,
};
pub use probe::{Clock, ListenerCheck, ProbeError, ProcessCheck, SystemClock};
pub use store::{DEFAULT_LOCK_TIMEOUT, Store};
pub use sweep::{SweepReport, list_leases, sweep};
pub use validate::{Entry, TextField, Tier, ValidationError, binds_overlap, validate};
