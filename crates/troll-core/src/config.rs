use std::{
    fmt,
    ops::RangeInclusive,
    path::{Path, PathBuf},
    time::Duration,
};

use serde::Deserialize;
use time::SignedDuration;

use crate::{ParseDurationError, Policy, PolicyError, parse_duration};

pub const DEFAULT_SWEEP_INTERVAL: Duration = Duration::from_hours(1);
const MAX_SWEEP_INTERVAL: SignedDuration = SignedDuration::days(7);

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
    pub service_port: Option<u16>,
    pub sweep_interval: Duration,
}

#[derive(Debug)]
pub enum ConfigError {
    Toml(toml::de::Error),
    Duration {
        field: &'static str,
        source: ParseDurationError,
    },
    ZeroServicePort,
    SweepIntervalTooLong,
    Policy(PolicyError),
    EphemeralOverlap {
        lease: RangeInclusive<u16>,
        ephemeral: RangeInclusive<u16>,
    },
    AppEphemeralOverlap {
        app: RangeInclusive<u16>,
        ephemeral: RangeInclusive<u16>,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Toml(error) => error.fmt(f),
            Self::Duration { field, source } => write!(f, "invalid {field}: {source}"),
            Self::ZeroServicePort => f.write_str("service_port must be between 1 and 65535"),
            Self::SweepIntervalTooLong => write!(
                f,
                "sweep_interval must be at most {} days",
                MAX_SWEEP_INTERVAL.whole_days(),
            ),
            Self::Policy(
                error @ (PolicyError::EmptyAppRange
                | PolicyError::ZeroAppPort
                | PolicyError::AppLeaseOverlap
                | PolicyError::AppEphemeralOverlap),
            ) => {
                write!(f, "invalid app policy: {error}")
            }
            Self::Policy(error) => write!(f, "invalid lease policy: {error}"),
            Self::EphemeralOverlap { lease, ephemeral } => write!(
                f,
                "lease range {}-{} overlaps the operating system's ephemeral range {}-{}",
                lease.start(),
                lease.end(),
                ephemeral.start(),
                ephemeral.end()
            ),
            Self::AppEphemeralOverlap { app, ephemeral } => write!(
                f,
                "app range {}-{} overlaps the operating system's ephemeral range {}-{}",
                app.start(),
                app.end(),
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
            Self::ZeroServicePort
            | Self::SweepIntervalTooLong
            | Self::EphemeralOverlap { .. }
            | Self::AppEphemeralOverlap { .. } => None,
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
    app_range: Option<[u16; 2]>,
    project_roots: Option<Vec<PathBuf>>,
    third_party: Option<Vec<String>>,
    service_port: Option<u16>,
    sweep_interval: Option<String>,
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
        if let Some([first, last]) = fields.app_range {
            policy.app_range = first..=last;
        }
        policy
            .validate(os_ephemeral.clone())
            .map_err(|error| match (error, os_ephemeral) {
                (PolicyError::EphemeralOverlap, Some(ephemeral)) => ConfigError::EphemeralOverlap {
                    lease: policy.lease_range.clone(),
                    ephemeral,
                },
                (PolicyError::AppEphemeralOverlap, Some(ephemeral)) => {
                    ConfigError::AppEphemeralOverlap {
                        app: policy.app_range.clone(),
                        ephemeral,
                    }
                }
                (error, _) => ConfigError::Policy(error),
            })?;

        if fields.service_port == Some(0) {
            return Err(ConfigError::ZeroServicePort);
        }
        let sweep_interval = match fields.sweep_interval {
            Some(duration) => {
                let duration =
                    parse_duration(&duration).map_err(|source| ConfigError::Duration {
                        field: "sweep_interval",
                        source,
                    })?;
                if duration > MAX_SWEEP_INTERVAL {
                    return Err(ConfigError::SweepIntervalTooLong);
                }
                duration.unsigned_abs()
            }
            None => DEFAULT_SWEEP_INTERVAL,
        };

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
            service_port: fields.service_port,
            sweep_interval,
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
        assert_eq!(config.policy.app_range, 10000..=19999);
        assert_eq!(config.project_roots, None);
        assert_eq!(config.third_party, None);
        assert_eq!(config.service_port, None);
        assert_eq!(config.sweep_interval, Duration::from_secs(3600));
    }

    #[test]
    fn parses_custom_app_range() {
        let config =
            Config::parse(Path::new("config"), "app_range = [30000, 31000]", None).unwrap();
        assert_eq!(config.policy.app_range, 30000..=31000);
    }

    #[test]
    fn refuses_invalid_app_ranges() {
        for (text, expected) in [
            ("app_range = [10001, 10000]", PolicyError::EmptyAppRange),
            ("app_range = [0, 10000]", PolicyError::ZeroAppPort),
            ("app_range = [10000, 20000]", PolicyError::AppLeaseOverlap),
            ("lease_range = [19000, 20000]", PolicyError::AppLeaseOverlap),
        ] {
            let error = Config::parse(Path::new("config"), text, None).unwrap_err();
            assert!(
                matches!(error, ConfigError::Policy(actual) if actual == expected),
                "{text}"
            );
        }
    }

    #[test]
    fn reports_both_ranges_for_ephemeral_app_overlap() {
        let error = Config::parse(
            Path::new("config"),
            "app_range = [29000, 30000]",
            Some(30000..=40000),
        )
        .unwrap_err();
        let message = error.to_string();
        assert!(matches!(error, ConfigError::AppEphemeralOverlap { .. }));
        assert!(message.contains("app range 29000-30000"));
        assert!(message.contains("ephemeral range 30000-40000"));
    }

    #[test]
    fn parses_service_settings() {
        for port in [1, 65535] {
            let text = format!("service_port = {port}\nsweep_interval = '15m'");
            let config = Config::parse(Path::new("config"), &text, None).unwrap();
            assert_eq!(config.service_port, Some(port));
            assert_eq!(config.sweep_interval, Duration::from_secs(900));
        }
    }

    #[test]
    fn rejects_invalid_service_settings() {
        for (field, value) in [
            ("service_port", "0"),
            ("service_port", "-1"),
            ("service_port", "65536"),
            ("service_port", "'8123'"),
            ("sweep_interval", "'0s'"),
            ("sweep_interval", "'-1h'"),
            ("sweep_interval", "'1w'"),
            ("sweep_interval", "60"),
        ] {
            let text = format!("{field} = {value}");
            let error = Config::parse(Path::new("config"), &text, None).unwrap_err();
            assert!(error.to_string().contains(field), "{text}: {error}");
        }
    }

    #[test]
    fn sweep_interval_accepts_seven_days_and_rejects_larger_values() {
        let home = Path::new("config");
        let config = Config::parse(home, "sweep_interval = '7d'", None).unwrap();
        assert_eq!(config.sweep_interval, Duration::from_secs(604_800));
        for value in ["604801s", "9223372036854775807s"] {
            let text = format!("sweep_interval = '{value}'");
            let error = Config::parse(home, &text, None).unwrap_err();
            assert!(matches!(error, ConfigError::SweepIntervalTooLong));
            assert!(error.to_string().contains("at most 7 days"));
        }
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
