use std::{env, ffi::OsStr, io::IsTerminal, path::PathBuf};

use troll_core::ProbeError;
use troll_probe::LinuxProbe;

use crate::{cli::Color, error::CliError};

pub fn use_color(choice: Color) -> bool {
    color_decision(
        choice,
        std::io::stdout().is_terminal(),
        env::var_os("NO_COLOR").as_deref(),
    )
}

// no-color.org specifies that an empty NO_COLOR does not disable colour.
fn color_decision(choice: Color, terminal: bool, no_color: Option<&OsStr>) -> bool {
    match choice {
        Color::Always => true,
        Color::Never => false,
        Color::Auto => terminal && no_color.is_none_or(OsStr::is_empty),
    }
}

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

#[cfg(test)]
mod color_tests {
    use super::*;
    #[test]
    fn all_color_choices_terminals_and_environment_values() {
        for terminal in [false, true] {
            for (no_color, auto_when_terminal) in [
                (None, true),
                (Some(OsStr::new("")), true),
                (Some(OsStr::new("1")), false),
            ] {
                assert!(color_decision(Color::Always, terminal, no_color));
                assert!(!color_decision(Color::Never, terminal, no_color));
                assert_eq!(
                    color_decision(Color::Auto, terminal, no_color),
                    terminal && auto_when_terminal
                );
            }
        }
    }
}
