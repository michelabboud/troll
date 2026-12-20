//! macOS `launchd` user agent (`~/Library/LaunchAgents/io.troll.serve.plist`)
//! rendering and installation.

#[cfg(target_os = "macos")]
use std::{
    env, fs,
    path::PathBuf,
    process::{Command, ExitStatus, Stdio},
};
use std::{io, path::Path};

use crate::error::CliError;
#[cfg(target_os = "macos")]
use crate::platform;

#[cfg(target_os = "macos")]
use super::{CommandResult, ServiceResult, Systemctl};

#[cfg(target_os = "macos")]
const PLIST_FILE: &str = "io.troll.serve.plist";
const LABEL: &str = "io.troll.serve";
#[cfg(target_os = "macos")]
const LAUNCHCTL: &str = "launchctl";

#[cfg(target_os = "macos")]
enum PlistChange {
    Unchanged,
    Create,
    Replace,
}

#[cfg(target_os = "macos")]
pub(crate) struct LaunchdAgent {
    pub(crate) path: PathBuf,
    contents: String,
    state_home: PathBuf,
}

#[cfg(target_os = "macos")]
impl LaunchdAgent {
    pub(crate) fn for_homes(config_home: &Path, state_home: &Path) -> Result<Self, CliError> {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or(CliError::MissingConfigHome)?;
        let path = home.join("Library/LaunchAgents").join(PLIST_FILE);
        let executable = crate::upgrade::service_executable()
            .map_err(|error| CliError::SetupIo("locate the executable for", path.clone(), error))?;
        // Preserve the resolved homes, even when the invoking shell has no
        // XDG overrides. launchd may inherit a different manager environment.
        let xdg_config = config_home.parent();
        let xdg_state = state_home.parent();
        let contents = plist_contents(
            &executable,
            xdg_config,
            xdg_state,
            &state_home.join("serve.log"),
        )?;
        Ok(Self {
            path,
            contents,
            state_home: state_home.to_owned(),
        })
    }

    pub(crate) fn check(&self) -> Result<(), CliError> {
        self.change(false).map(|_| ())
    }

    pub(crate) fn install(&self, force: bool) -> Result<ServiceResult, CliError> {
        let dir = self
            .path
            .parent()
            .expect("launchd plist has a parent directory");
        let _lock = platform::lock_setup_dir(dir).map_err(|error| {
            CliError::SetupIo("lock the LaunchAgents directory", dir.to_owned(), error)
        })?;
        let status = match self.change(force)? {
            PlistChange::Unchanged => "unchanged",
            change => {
                let replace = matches!(change, PlistChange::Replace);
                platform::write_setup_file(dir, PLIST_FILE, self.contents.as_bytes(), replace)
                    .map_err(|error| {
                        if error.kind() == io::ErrorKind::AlreadyExists && !replace {
                            CliError::UnitExists(self.path.clone())
                        } else {
                            CliError::SetupIo("write the launchd plist", self.path.clone(), error)
                        }
                    })?;
                "written"
            }
        };
        // launchd opens stdout/stderr before exec; the state directory must
        // already exist, with the same private permissions as runtime state.
        platform::private_state_dir(&self.state_home).map_err(|error| {
            CliError::SetupIo(
                "prepare the service log directory",
                self.state_home.clone(),
                error,
            )
        })?;
        let path_str = self.path.to_string_lossy().into_owned();
        Ok(ServiceResult {
            kind_label: "macOS launchd user agent",
            path: path_str.clone(),
            status,
            next_commands: vec![format!(
                "launchctl bootstrap gui/$(id -u) {}",
                super::management::sh_quote(&path_str)
            )],
            activation: Vec::new(),
            note: None,
        })
    }

    fn change(&self, force: bool) -> Result<PlistChange, CliError> {
        let inspect_error =
            |error| CliError::SetupIo("inspect the launchd plist", self.path.clone(), error);
        let entry = match self.path.symlink_metadata() {
            Ok(entry) => entry,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(PlistChange::Create);
            }
            Err(error) => return Err(inspect_error(error)),
        };
        let is_file = if entry.is_symlink() {
            match self.path.metadata() {
                Ok(target) => target.is_file(),
                Err(error) if error.kind() == io::ErrorKind::NotFound => false,
                Err(error) => return Err(inspect_error(error)),
            }
        } else {
            entry.is_file()
        };
        if is_file {
            let existing = fs::read(&self.path).map_err(|error| {
                CliError::SetupIo("read the launchd plist", self.path.clone(), error)
            })?;
            if existing == self.contents.as_bytes() {
                return Ok(PlistChange::Unchanged);
            }
        }
        if force {
            Ok(PlistChange::Replace)
        } else {
            Err(CliError::UnitExists(self.path.clone()))
        }
    }
}

#[cfg(target_os = "macos")]
pub(super) fn run_launchctl(args: &[&str]) -> io::Result<ExitStatus> {
    Command::new(LAUNCHCTL)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .status()
}

#[cfg(target_os = "macos")]
pub(super) fn activate(result: &mut ServiceResult, runner: &mut dyn Systemctl) {
    let uid = Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default();
    if uid.is_empty() {
        return;
    }
    let domain = format!("gui/{uid}");
    let args = ["bootstrap", domain.as_str(), result.path.as_str()];
    let (success, exit_code, status) = match runner.run(&args) {
        Ok(status) => (status.success(), status.code(), status.to_string()),
        Err(error) => (false, None, format!("could not run: {error}")),
    };
    result.activation.push(CommandResult {
        command: format!("{LAUNCHCTL} {}", args.join(" ")),
        success,
        exit_code,
        status,
    });
    if success {
        result.next_commands.clear();
    }
}

/// Render the `launchd` property list XML. Compiled on all platforms so unit
/// tests verify XML escaping and validation everywhere.
#[allow(dead_code)]
pub(crate) fn plist_contents(
    executable: &Path,
    xdg_config: Option<&Path>,
    xdg_state: Option<&Path>,
    log_path: &Path,
) -> Result<String, CliError> {
    let exe = executable
        .to_str()
        .filter(|p| p.starts_with('/') && !p.chars().any(char::is_control))
        .ok_or_else(|| CliError::InvalidExecutablePath(executable.to_owned()))?;
    let log = log_path
        .to_str()
        .filter(|p| !p.chars().any(char::is_control))
        .ok_or_else(|| {
            CliError::SetupIo(
                "render the launchd plist",
                log_path.to_owned(),
                io::Error::new(io::ErrorKind::InvalidInput, "invalid log path"),
            )
        })?;

    let mut env_block = String::new();
    let mut env_entries = Vec::new();
    for (key, value) in [
        ("XDG_CONFIG_HOME", xdg_config),
        ("XDG_STATE_HOME", xdg_state),
    ] {
        let Some(path) = value else { continue };
        let val = path
            .to_str()
            .filter(|v| !v.chars().any(char::is_control))
            .ok_or_else(|| {
                CliError::SetupIo(
                    "render the launchd plist",
                    path.to_owned(),
                    io::Error::new(io::ErrorKind::InvalidInput, format!("invalid {key}")),
                )
            })?;
        env_entries.push((key, val));
    }
    if !env_entries.is_empty() {
        env_block.push_str("  <key>EnvironmentVariables</key>\n  <dict>\n");
        for (key, val) in env_entries {
            env_block.push_str(&format!(
                "    <key>{}</key>\n    <string>{}</string>\n",
                xml_escape(key),
                xml_escape(val)
            ));
        }
        env_block.push_str("  </dict>\n");
    }

    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{exe}</string>
    <string>serve</string>
  </array>
{env_block}  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <dict>
    <key>SuccessfulExit</key>
    <false/>
  </dict>
  <key>StandardErrorPath</key>
  <string>{log}</string>
</dict>
</plist>
"#,
        exe = xml_escape(exe),
        log = xml_escape(log),
    ))
}

fn xml_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            ch => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launchd_plist_renders_and_escapes_xml_characters() {
        let plist = plist_contents(
            Path::new("/opt/troll & tools/bin/troll"),
            Some(Path::new("/Users/demo/.config")),
            None,
            Path::new("/Users/demo/Library/Application Support/troll/serve.log"),
        )
        .unwrap();
        assert!(plist.contains("<string>io.troll.serve</string>"));
        assert!(plist.contains("<string>/opt/troll &amp; tools/bin/troll</string>"));
        assert!(plist.contains("<string>serve</string>"));
        assert!(plist.contains("<key>XDG_CONFIG_HOME</key>"));
        assert!(!plist.contains("<key>XDG_STATE_HOME</key>"));
        assert!(plist.contains("<key>SuccessfulExit</key>\n    <false/>"));
    }

    #[test]
    fn launchd_plist_rejects_control_characters_and_relative_paths() {
        for bad in ["relative/troll", "/opt/troll\nbad"] {
            assert!(matches!(
                plist_contents(Path::new(bad), None, None, Path::new("/tmp/serve.log")),
                Err(CliError::InvalidExecutablePath(_))
            ));
        }
    }
}
