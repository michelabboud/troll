use std::{env, path::PathBuf};

use troll_core::ProbeError;
use troll_probe::LinuxProbe;

use crate::error::CliError;

pub fn config_home() -> Result<PathBuf, CliError> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".config"))
        })
        .ok_or(CliError::MissingConfigHome)?;
    Ok(base.join("troll"))
}

// Allocation and sweep treat indeterminate probe results conservatively.
// Fail explicitly on unsupported platforms before running either operation.
pub fn probe() -> Result<LinuxProbe, ProbeError> {
    let probe = LinuxProbe::new();
    #[cfg(not(target_os = "linux"))]
    probe.report()?;
    Ok(probe)
}
