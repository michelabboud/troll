//! Platform-independent registry, allocation, and lease management for troll.

mod app;
mod config;
mod drift;
mod duration;
mod edit;
mod error;
mod history;
mod lease;
pub mod legacy;
mod model;
mod ops;
mod probe;
mod store;
mod sweep;
mod validate;
mod zone;

pub use app::{
    AppEnv, AppRequest, AppReservation, ComponentSpec, add_components, component_env_name,
    parse_component_spec, release_app, remove_component, reserve_app,
};
pub use config::{Config, ConfigError};
pub use drift::{DRIFT_EXPIRY_WINDOW, DriftCounts, DriftReport, SilentEntry, drift};
pub use duration::{ParseDurationError, parse_duration};
pub use edit::{PermanentChanges, edit_lease, edit_permanent};
pub use error::{OperationError, Refused, StoreError, UpdateError};
pub use history::{
    HISTORY_RETENTION, HISTORY_RETENTION_DAYS, HISTORY_SCHEMA_VERSION, HistoryEntry, HistoryKind,
    HistoryReason, Restored, list_history, restore_history, show_history,
};
pub use lease::{
    DEFAULT_APP_RANGE, DEFAULT_LEASE_DURATION, DEFAULT_LEASE_MAX, DEFAULT_LEASE_RANGE, LeaseGroup,
    LeaseGroupRequest, LeaseRequest, LeaseState, Policy, PolicyError, lease, lease_group,
    lease_state, release_group, release_group_with_tag, renew, renew_group,
};
pub use model::{DEFAULT_BIND, Lease, Permanent, Registry, Role, SCHEMA_VERSION, Web, Zone};
pub use ops::{
    ClaimRequest, Released, claim, claim_batch, duplicate_ports, release, release_claim,
    release_lease,
};
pub use probe::{Clock, ListenerCheck, ProbeError, ProcessCheck, SystemClock};
pub use store::{DEFAULT_LOCK_TIMEOUT, Store};
pub use sweep::{SweepReport, list_leases, sweep};
pub use validate::{Entry, TextField, Tier, ValidationError, binds_overlap, validate};
pub use zone::{
    ZoneChanges, ZoneConflict, ZoneResult, add_zone, edit_zone, edit_zone_if_match, remove_zone,
    set_zone_enabled,
};
