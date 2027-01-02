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
mod parking;
mod probe;
mod recovery;
mod store;
mod sweep;
mod validate;
mod zone;

pub use app::{
    AppEnv, AppRequest, AppReservation, ComponentSpec, add_components, add_components_proto,
    component_env_name, parse_component_spec, release_app, remove_component, reserve_app,
    reserve_app_proto,
};
pub use config::{Config, ConfigError};
pub use drift::{
    DRIFT_EXPIRY_WINDOW, DriftCounts, DriftReport, SilentEntry, drift, drift_with_protocols,
};
pub use duration::{ParseDurationError, parse_duration};
pub use edit::{
    PermanentChanges, edit_lease, edit_lease_proto, edit_permanent, edit_permanent_proto,
};
pub use error::{OperationError, Refused, StoreError, UpdateError};
pub use history::{
    HISTORY_RETENTION, HISTORY_RETENTION_DAYS, HISTORY_SCHEMA_VERSION, HistoryEntry, HistoryKind,
    HistoryReason, Restored, list_history, restore_history, show_history,
};
pub use lease::{
    DEFAULT_APP_RANGE, DEFAULT_LEASE_DURATION, DEFAULT_LEASE_MAX, DEFAULT_LEASE_RANGE, LeaseGroup,
    LeaseGroupRequest, LeaseRequest, LeaseState, Policy, PolicyError, lease, lease_group,
    lease_group_supervised, lease_group_with_request_id, lease_state, lease_supervised,
    lease_with_request_id, release_group, release_group_with_tag, renew, renew_group,
    renew_group_with_tag, renew_proto, renew_proto_with_tag,
};
pub use model::{
    DEFAULT_BIND, Lease, MAX_SCHEMA_VERSION, Permanent, Protocol, Registry, Role,
    SAVED_SCHEMA_VERSION, SCHEMA_VERSION, Web, Zone,
};
pub use ops::{
    ClaimRequest, Released, claim, claim_batch, duplicate_ports, release, release_claim,
    release_claim_proto, release_lease, release_lease_proto, release_proto,
};
pub use probe::{Clock, ListenerCheck, ProbeError, ProcessCheck, SystemClock};
pub use store::{DEFAULT_LOCK_TIMEOUT, PublicationGate, Store};
pub use sweep::{SweepReport, list_leases, sweep, sweep_reviewed};
pub use validate::{Entry, TextField, Tier, ValidationError, binds_overlap, validate};
pub use zone::{
    ZoneChanges, ZoneConflict, ZoneResult, add_zone, edit_zone, edit_zone_if_match, remove_zone,
    set_zone_enabled,
};

/// Parse a TOML document into a strongly typed value using the workspace's
/// pinned TOML parser.
pub fn parse_toml<T: serde::de::DeserializeOwned>(input: &str) -> Result<T, String> {
    toml::from_str(input).map_err(|error| error.to_string())
}

pub use parking::{
    ParkingAction, ParkingEntry, ParkingPreview, ParkingScope, ParkingTarget, SavedComponent,
    SavedReservation, park_components, parking_preview, reactivate_components, release_components,
};
