use std::{
    collections::BTreeMap,
    fmt,
    ops::RangeInclusive,
    path::{Path, PathBuf},
    time::Duration,
};

use serde::Deserialize;
use time::SignedDuration;

use crate::{DEFAULT_APP_RANGE, ParseDurationError, Policy, PolicyError, Refused, parse_duration};

pub const DEFAULT_SWEEP_INTERVAL: Duration = Duration::from_hours(1);
const MAX_SWEEP_INTERVAL: SignedDuration = SignedDuration::days(7);
const MIN_IMPLICIT_APP_PORTS: usize = 1000;
// The first unprivileged port on Linux by default.
const FIRST_UNPRIVILEGED_PORT: u16 = 1024;

/// Configuration decoded from the optional config file. The binary resolves
/// the config directory and obtains the operating system's ephemeral range.
#[derive(Debug)]
pub struct Config {
    pub registry_home: PathBuf,
    pub policy: Policy,
    app_range_explicit: bool,
    /// `None` uses the classifier's default roots. An empty list disables them.
    pub project_roots: Option<Vec<PathBuf>>,
    /// `None` uses the classifier's default patterns.
    pub third_party: Option<Vec<String>>,
    pub service_port: Option<u16>,
    pub sweep_interval: Duration,
    /// Optional named sub-ranges inside `policy.lease_range` (for example `db`, `cache`).
    pub pools: BTreeMap<String, RangeInclusive<u16>>,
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
    NoImplicitAppRange {
        lease: RangeInclusive<u16>,
        ephemeral: Option<RangeInclusive<u16>>,
        suggestion: Option<RangeInclusive<u16>>,
    },
    InvalidPool {
        pool: String,
        reason: &'static str,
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
            Self::NoImplicitAppRange {
                lease,
                ephemeral,
                suggestion,
            } => {
                write!(
                    f,
                    "default app range {}-{} overlaps lease range {}-{}. The automatic search found no span of at least {MIN_IMPLICIT_APP_PORTS} ports above the host’s privileged ports outside the lease range",
                    DEFAULT_APP_RANGE.start(),
                    DEFAULT_APP_RANGE.end(),
                    lease.start(),
                    lease.end()
                )?;
                if let Some(range) = ephemeral {
                    write!(f, " and ephemeral range {}-{}", range.start(), range.end())?;
                }
                if let Some(range) = suggestion {
                    write!(
                        f,
                        ". Add `app_range = [{}, {}]` to config.toml or run `troll init`",
                        range.start(),
                        range.end()
                    )
                } else {
                    let port = lease.start();
                    write!(
                        f,
                        ". Set a disjoint `app_range` in config.toml. If necessary, adjust the lease or ephemeral range to make room. For example, free port {port} from the lease range and add `app_range = [{port}, {port}]` to config.toml"
                    )
                }
            }
            Self::InvalidPool { pool, reason } => {
                write!(f, "invalid pool {pool:?}: {reason}")
            }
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
            | Self::AppEphemeralOverlap { .. }
            | Self::NoImplicitAppRange { .. }
            | Self::InvalidPool { .. } => None,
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
    #[serde(default)]
    pools: BTreeMap<String, [u16; 2]>,
}

impl Config {
    /// Decode the supplied config file text. Use empty text for a missing file.
    /// Relative configured paths are interpreted against `config_home`.
    pub fn parse(
        config_home: &Path,
        text: &str,
        os_ephemeral: Option<RangeInclusive<u16>>,
    ) -> Result<Self, ConfigError> {
        Self::parse_with_floor(config_home, text, os_ephemeral, FIRST_UNPRIVILEGED_PORT)
    }

    /// Apply a host-supplied lower bound only to derived compatibility ranges.
    pub fn parse_with_floor(
        config_home: &Path,
        text: &str,
        os_ephemeral: Option<RangeInclusive<u16>>,
        floor: u16,
    ) -> Result<Self, ConfigError> {
        let mut config = Self::decode(config_home, text)?;
        config.resolve_app_range_with_floor(os_ephemeral, floor)?;
        Ok(config)
    }

    /// Read settings for interactive repair. An implicit app range that
    /// overlaps the lease range must be resolved before using this policy.
    pub fn parse_for_init(config_home: &Path, text: &str) -> Result<Self, ConfigError> {
        let config = Self::decode(config_home, text)?;
        match config.policy.validate(None) {
            Ok(()) => Ok(config),
            Err(PolicyError::AppLeaseOverlap) if !config.app_range_explicit => Ok(config),
            Err(error) => Err(ConfigError::Policy(error)),
        }
    }

    pub fn app_range_is_explicit(&self) -> bool {
        self.app_range_explicit
    }

    pub fn set_app_range(&mut self, range: RangeInclusive<u16>) {
        self.policy.app_range = range;
        self.app_range_explicit = true;
    }

    /// Return a policy narrowed to a named lease pool, or the full lease policy when omitted.
    pub fn policy_for_pool(&self, pool: Option<&str>) -> Result<Policy, Refused> {
        let Some(name) = pool else {
            return Ok(self.policy.clone());
        };
        let Some(range) = self.pools.get(name) else {
            return Err(Refused::PoolNotFound {
                pool: name.to_owned(),
            });
        };
        Ok(Policy {
            lease_range: range.clone(),
            ..self.policy.clone()
        })
    }

    pub fn app_range_notice(&self) -> Option<String> {
        (!self.app_range_explicit && self.policy.app_range != DEFAULT_APP_RANGE).then(|| {
            format!(
                "app_range not set; using {}–{} because lease_range overlaps the default",
                self.policy.app_range.start(),
                self.policy.app_range.end()
            )
        })
    }

    /// Validate the policy and resolve the app range for an older config that
    /// set a lease range before app ranges were introduced.
    pub fn resolve_app_range(
        &mut self,
        os_ephemeral: Option<RangeInclusive<u16>>,
    ) -> Result<(), ConfigError> {
        self.resolve_app_range_with_floor(os_ephemeral, FIRST_UNPRIVILEGED_PORT)
    }

    /// Resolve an implicit range without suggesting privileged host ports.
    pub fn resolve_app_range_with_floor(
        &mut self,
        os_ephemeral: Option<RangeInclusive<u16>>,
        floor: u16,
    ) -> Result<(), ConfigError> {
        let floor = floor.max(FIRST_UNPRIVILEGED_PORT);
        let policy = &mut self.policy;
        if !self.app_range_explicit {
            policy.app_range = DEFAULT_APP_RANGE;
        }
        match (policy.validate(os_ephemeral.clone()), os_ephemeral) {
            (Ok(()), _) => Ok(()),
            (Err(PolicyError::AppLeaseOverlap), ephemeral) if !self.app_range_explicit => {
                let suggestion = largest_free_span(&policy.lease_range, ephemeral.as_ref(), floor);
                if let Some(range) = suggestion.as_ref()
                    && range.len() >= MIN_IMPLICIT_APP_PORTS
                {
                    policy.app_range = range.clone();
                    Ok(())
                } else {
                    Err(ConfigError::NoImplicitAppRange {
                        lease: policy.lease_range.clone(),
                        ephemeral,
                        suggestion,
                    })
                }
            }
            (Err(PolicyError::EphemeralOverlap), Some(ephemeral)) => {
                Err(ConfigError::EphemeralOverlap {
                    lease: policy.lease_range.clone(),
                    ephemeral,
                })
            }
            (Err(PolicyError::AppEphemeralOverlap), Some(ephemeral)) => {
                Err(ConfigError::AppEphemeralOverlap {
                    app: policy.app_range.clone(),
                    ephemeral,
                })
            }
            (Err(error), _) => Err(ConfigError::Policy(error)),
        }
    }

    fn decode(config_home: &Path, text: &str) -> Result<Self, ConfigError> {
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

        let mut pools = BTreeMap::new();
        for (name, [first, last]) in fields.pools {
            if !(1..=32).contains(&name.len())
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
            {
                return Err(ConfigError::InvalidPool {
                    pool: name,
                    reason: "pool name must match [a-z0-9-]{1,32}",
                });
            }
            if first == 0 || first > last {
                return Err(ConfigError::InvalidPool {
                    pool: name,
                    reason: "pool range must be non-empty and exclude port 0",
                });
            }
            if first < *policy.lease_range.start() || last > *policy.lease_range.end() {
                return Err(ConfigError::InvalidPool {
                    pool: name,
                    reason: "pool range must sit inside lease_range",
                });
            }
            pools.insert(name, first..=last);
        }

        Ok(Self {
            registry_home: fields
                .registry_home
                .map_or_else(|| config_home.to_path_buf(), |path| config_home.join(path)),
            policy,
            app_range_explicit: fields.app_range.is_some(),
            project_roots: fields.project_roots.map(|roots| {
                roots
                    .into_iter()
                    .map(|root| config_home.join(root))
                    .collect()
            }),
            third_party: fields.third_party,
            service_port: fields.service_port,
            sweep_interval,
            pools,
        })
    }
}

fn largest_free_span(
    lease: &RangeInclusive<u16>,
    ephemeral: Option<&RangeInclusive<u16>>,
    floor: u16,
) -> Option<RangeInclusive<u16>> {
    let mut excluded = [Some(lease), ephemeral];
    excluded.sort_by_key(|range| range.map(RangeInclusive::start));
    // Widen the endpoints so the final gap can include port 65535.
    let end_of_ports = u32::from(u16::MAX) + 1;
    let boundaries = excluded
        .into_iter()
        .flatten()
        .filter(|range| !range.is_empty())
        .map(|range| (u32::from(*range.start()), u32::from(*range.end())))
        .chain([(end_of_ports, end_of_ports)]);
    let mut first = u32::from(floor);
    let mut largest: Option<RangeInclusive<u16>> = None;
    for (start, end) in boundaries {
        if first < start {
            let gap = first as u16..=(start - 1) as u16;
            // Keep the lower gap on ties.
            if largest.as_ref().is_none_or(|best| gap.len() > best.len()) {
                largest = Some(gap);
            }
        }
        first = first.max(end + 1);
    }
    largest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derived_ranges_respect_host_floor_but_keep_explicit_ranges() {
        let text = "lease_range = [15000, 65535]";
        let cfg = Config::parse_with_floor(Path::new("."), text, None, 12000).unwrap();
        assert_eq!(cfg.policy.app_range, 12000..=14999);
        let explicit = Config::parse_with_floor(
            Path::new("."),
            &format!("{text}\napp_range = [8080, 8081]"),
            None,
            12000,
        )
        .unwrap();
        assert_eq!(explicit.policy.app_range, 8080..=8081);
    }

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
            (
                "lease_range = [15000, 15999]\napp_range = [10000, 19999]",
                PolicyError::AppLeaseOverlap,
            ),
        ] {
            let error = Config::parse(Path::new("config"), text, None).unwrap_err();
            assert!(
                matches!(error, ConfigError::Policy(actual) if actual == expected),
                "{text}"
            );
        }
    }

    #[test]
    fn implicit_app_range_prefers_the_lowest_span_on_a_tie() {
        let config = Config::parse(
            Path::new("config"),
            "lease_range = [2024, 19500]",
            Some(20501..=65535),
        )
        .unwrap();
        assert_eq!(config.policy.app_range, 1024..=2023);
    }

    #[test]
    fn implicit_app_range_avoids_privileged_ports_when_lease_overlaps_default() {
        let config = Config::parse(
            Path::new("config"),
            "lease_range = [15000, 24999]",
            Some(32768..=60999),
        )
        .unwrap();
        assert_eq!(config.policy.app_range, 1024..=14999);
    }

    #[test]
    fn reports_an_explicit_fix_when_the_implicit_app_range_has_no_large_span() {
        let error = Config::parse(
            Path::new("config"),
            "lease_range = [1024, 65000]",
            Some(1..=1023),
        )
        .unwrap_err();
        let message = error.to_string();
        assert!(message.contains("10000-19999"), "{message}");
        assert!(message.contains("1024-65000"), "{message}");
        assert!(message.contains("1-1023"), "{message}");
        assert!(message.contains("privileged ports"), "{message}");
        assert!(message.contains("app_range = [65001, 65535]"), "{message}");
    }

    #[test]
    fn recommends_an_explicit_app_range_before_changing_excluded_ranges() {
        let error =
            Config::parse(Path::new("config"), "lease_range = [1024, 65535]", None).unwrap_err();
        let message = error.to_string();
        let explicit = message.find("Set a disjoint `app_range`").unwrap();
        let adjust = message.find("adjust the lease or ephemeral range").unwrap();
        assert!(explicit < adjust, "{message}");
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

    #[test]
    fn parses_valid_pools_and_selects_pool_policy() {
        let config = Config::parse(
            Path::new("config"),
            "lease_range = [20000, 20999]\n[pools]\nfrontend = [20100, 20199]\nbackend = [20200, 20299]\n",
            None,
        )
        .unwrap();
        assert_eq!(config.pools.len(), 2);
        let frontend = config.policy_for_pool(Some("frontend")).unwrap();
        assert_eq!(frontend.lease_range, 20100..=20199);
        let default_policy = config.policy_for_pool(None).unwrap();
        assert_eq!(default_policy.lease_range, 20000..=20999);
        let missing = config.policy_for_pool(Some("unknown")).unwrap_err();
        assert!(matches!(missing, Refused::PoolNotFound { .. }));
    }

    #[test]
    fn rejects_invalid_pools() {
        for text in [
            "[pools]\n\"Bad Name\" = [20100, 20199]\n",
            "[pools]\ninverted = [20200, 20100]\n",
            "[pools]\noutside = [19900, 20050]\n",
        ] {
            let error = Config::parse(Path::new("config"), text, None).unwrap_err();
            assert!(
                matches!(error, ConfigError::InvalidPool { .. }),
                "{text}: {error}"
            );
        }
        let parse_error =
            Config::parse(Path::new("config"), "[pools]\nscalar = 20100\n", None).unwrap_err();
        assert!(matches!(parse_error, ConfigError::Toml(_)));
    }
}
