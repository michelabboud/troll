//! Access settings are independent of the CLI and the dashboard. They govern
//! the external HTTP API and MCP tool calls, including already-running MCP
//! processes. These are same-user application settings, not an OS sandbox: a
//! process running as the owner can read dashboard credentials or edit this file.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::platform;

const POLICY_FILE: &str = "access-policy.json";
const POLICY_SCHEMA: u32 = 1;
const MAX_POLICY_BYTES: u64 = 4096;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum AccessMode {
    Off,
    ReadOnly,
    #[default]
    ReadWrite,
}

impl AccessMode {
    pub(crate) fn allows(self, mutation: bool) -> bool {
        match self {
            Self::Off => false,
            Self::ReadOnly => !mutation,
            Self::ReadWrite => true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AccessPolicy {
    pub(crate) http_api: AccessMode,
    pub(crate) mcp: AccessMode,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct StoredPolicy {
    schema: u32,
    http_api: AccessMode,
    mcp: AccessMode,
}

#[derive(Clone)]
pub(crate) struct PolicyStore {
    state_dir: PathBuf,
}

impl PolicyStore {
    pub(crate) fn new(state_dir: &Path) -> Self {
        Self {
            state_dir: state_dir.to_owned(),
        }
    }

    /// Reload on every request so a dashboard change reaches MCP processes
    /// without requiring their clients to restart them. Invalid files fail closed.
    pub(crate) fn read(&self) -> io::Result<AccessPolicy> {
        let path = self.state_dir.join(POLICY_FILE);
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(AccessPolicy::default());
            }
            Err(error) => return Err(error),
        };
        if !metadata.is_file() || metadata.len() > MAX_POLICY_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "access policy must be a small regular file",
            ));
        }
        let stored: StoredPolicy = serde_json::from_slice(&fs::read(path)?)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        if stored.schema != POLICY_SCHEMA {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "unsupported access policy schema",
            ));
        }
        Ok(AccessPolicy {
            http_api: stored.http_api,
            mcp: stored.mcp,
        })
    }

    /// Full replacements are atomic; readers see either complete policy. Only
    /// the dashboard writes this file, and the two fields are updated together.
    pub(crate) fn write(&self, policy: AccessPolicy) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(&StoredPolicy {
            schema: POLICY_SCHEMA,
            http_api: policy.http_api,
            mcp: policy.mcp,
        })
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        platform::write_private_state_file(&self.state_dir, POLICY_FILE, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_modes_persist_and_are_reloaded_by_existing_readers() {
        let fixture = crate::test_support::TempDir::new();
        let state = fixture.path().join("state");
        let writer = PolicyStore::new(&state);
        let running_mcp = PolicyStore::new(&state);
        assert_eq!(running_mcp.read().unwrap(), AccessPolicy::default());
        let policy = AccessPolicy {
            http_api: AccessMode::Off,
            mcp: AccessMode::ReadOnly,
        };
        writer.write(policy).unwrap();
        assert_eq!(running_mcp.read().unwrap(), policy);
        assert!(!policy.http_api.allows(false));
        assert!(policy.mcp.allows(false));
        assert!(!policy.mcp.allows(true));
        let policy = AccessPolicy {
            http_api: AccessMode::ReadOnly,
            mcp: AccessMode::ReadWrite,
        };
        writer.write(policy).unwrap();
        assert_eq!(running_mcp.read().unwrap(), policy);
        assert!(!policy.http_api.allows(true));
        assert!(policy.mcp.allows(true));
    }

    #[test]
    fn malformed_missing_or_unknown_policy_fields_fail_closed() {
        let fixture = crate::test_support::TempDir::new();
        let store = PolicyStore::new(fixture.path());
        for invalid in [
            r#"{"schema":1,"http_api":"off"}"#,
            r#"{"schema":2,"http_api":"off","mcp":"off"}"#,
            r#"{"schema":1,"http_api":"off","mcp":"off","extra":true}"#,
            r#"{"schema":1,"http_api":"enabled","mcp":"off"}"#,
            "{",
        ] {
            fs::write(fixture.path().join(POLICY_FILE), invalid).unwrap();
            assert!(store.read().is_err(), "{invalid}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn persisted_policy_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let fixture = crate::test_support::TempDir::new();
        let dir = fixture.path().join("state");
        PolicyStore::new(&dir)
            .write(AccessPolicy::default())
            .unwrap();
        assert_eq!(
            fs::metadata(dir.join(POLICY_FILE))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
}
