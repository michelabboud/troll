//! Registry types, validation, and transactional storage for troll.

mod error;
mod model;
mod store;
mod validate;

pub use error::{StoreError, UpdateError};
pub use model::{DEFAULT_BIND, Lease, Permanent, Registry, Role, SCHEMA_VERSION};
pub use store::{DEFAULT_LOCK_TIMEOUT, Store};
pub use validate::{Entry, TextField, Tier, ValidationError, validate};
