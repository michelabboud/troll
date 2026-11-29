use std::{
    fmt,
    ops::RangeInclusive,
    path::{Path, PathBuf},
};

use serde::Deserialize;

use crate::{ParseDurationError, Policy, PolicyError, parse_duration};

/// Configuration decoded from the optional config file. The binary resolves
/// the config directory and obtains the operating system's ephemeral range.
#[derive(Debug)]
pub struct Config {
    pub registry_home: PathBuf,
    pub policy: Policy,
    /// `None` uses the classifier's default roots. An empty list disables them.
    pub project_roots: Option<Vec<PathBuf>>,
    /// `None` uses the classifier's default patterns.
    pub third_party: Option<Vec<String>>,
}

#[derive(Debug)]
pub enum ConfigError {
    Toml(toml::de::Error),
    Duration {
        field: &'static str,
        source: ParseDurationError,
    },
    Policy(PolicyError),
    EphemeralOverlap {
        lease: RangeInclusive<u16>,
        ephemeral: RangeInclusive<u16>,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Toml(error) => error.fmt(f),
            Self::Duration { field, source } => write!(f, "invalid {field}: {source}"),
            Self::Policy(error) => write!(f, "invalid lease policy: {error}"),
            Self::EphemeralOverlap { lease, ephemeral } => write!(
                f,
                "lease range {}-{} overlaps the operating system's ephemeral range {}-{}",
                lease.start(),
                lease.end(),
                ephemeral.start(),
                ephemeral.end()
            ),
        }
    }
}

impl std::error::Error for ConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Toml(error) => Some(error),
            Self::Duration { source, .. } => Some(source),
            Self::Policy(error) => Some(error),
            Self::EphemeralOverlap { .. } => None,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fields {
    registry_home: Option<PathBuf>,
    lease_default: Option<String>,
    lease_max: Option<String>,
    lease_range: Option<[u16; 2]>,
    project_roots: Option<Vec<PathBuf>>,
    third_party: Option<Vec<String>>,
}

impl Config {
    /// Decode the supplied config file text. Use empty text for a missing file.
    /// Relative configured paths are interpreted against `config_home`.
    pub fn parse(
        config_home: &Path,
        text: &str,
        os_ephemeral: Option<RangeInclusive<u16>>,
    ) -> Result<Self, ConfigError> {
        let fields: Fields = toml::from_str(text).map_err(ConfigError::Toml)?;
        let mut policy = Policy::default();
        if let Some(duration) = fields.lease_default {
            policy.lease_default =
                parse_duration(&duration).map_err(|source| ConfigError::Duration {
                    field: "lease_default",
                    source,
                })?;
        }
        if let Some(duration) = fields.lease_max {
            policy.lease_max =
                parse_duration(&duration).map_err(|source| ConfigError::Duration {
                    field: "lease_max",
                    source,
                })?;
        }
        if let Some([first, last]) = fields.lease_range {
            policy.lease_range = first..=last;
        }
        policy
            .validate(os_ephemeral.clone())
            .map_err(|error| match (error, os_ephemeral) {
                (PolicyError::EphemeralOverlap, Some(ephemeral)) => ConfigError::EphemeralOverlap {
                    lease: policy.lease_range.clone(),
                    ephemeral,
                },
                (error, _) => ConfigError::Policy(error),
            })?;

        Ok(Self {
            registry_home: fields
                .registry_home
                .map_or_else(|| config_home.to_path_buf(), |path| config_home.join(path)),
            policy,
            project_roots: fields.project_roots.map(|roots| {
                roots
                    .into_iter()
                    .map(|root| config_home.join(root))
                    .collect()
            }),
            third_party: fields.third_party,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_config_uses_the_registry_home_and_policy_defaults() {
        let home = Path::new("config");
        let config = Config::parse(home, "", None).unwrap();
        assert_eq!(config.registry_home, home);
        assert_eq!(config.policy, Policy::default());
        assert_eq!(config.project_roots, None);
        assert_eq!(config.third_party, None);
    }

    #[test]
    fn reports_both_ranges_when_they_touch() {
        let error = Config::parse(
            Path::new("config"),
            "lease_range = [20000, 21000]",
            Some(21000..=22000),
        )
        .unwrap_err();
        let message = error.to_string();
        assert!(matches!(error, ConfigError::EphemeralOverlap { .. }));
        assert!(message.contains("20000-21000"));
        assert!(message.contains("21000-22000"));
    }
}
