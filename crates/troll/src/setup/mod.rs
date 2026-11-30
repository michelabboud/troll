//! Installation and explicit activation of the Linux user service.

use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
};

use serde::Serialize;

pub(crate) mod plugins;

use crate::{error::CliError, output, platform};

const UNIT_FILE: &str = "troll.service";
const SYSTEMCTL: &str = "systemctl";
const RELOAD: &[&str] = &["--user", "daemon-reload"];
const ENABLE: &[&str] = &["--user", "enable", "--now", UNIT_FILE];

enum UnitChange {
    Unchanged,
    Create,
    Replace,
}

fn require_linux() -> Result<(), CliError> {
    if cfg!(target_os = "linux") {
        Ok(())
    } else {
        Err(CliError::Unsupported(
            "`troll setup service` requires Linux systemd. macOS is planned in task 6.2 and Windows in task 7.3.",
        ))
    }
}

pub(crate) struct Unit {
    pub(crate) path: PathBuf,
    contents: String,
}

impl Unit {
    pub(crate) fn for_config_home(config_home: &Path) -> Result<Self, CliError> {
        require_linux()?;
        let path = config_home
            .parent()
            .expect("troll config home has an XDG base directory")
            .join("systemd/user")
            .join(UNIT_FILE);
        let executable = env::current_exe()
            .map_err(|error| CliError::SetupIo("locate the executable for", path.clone(), error))?;
        let contents = unit_contents(&executable)
            .map_err(|error| CliError::SetupIo("render the unit", path.clone(), error))?;
        Ok(Self { path, contents })
    }

    /// Preview without creating a directory or altering an existing unit.
    pub(crate) fn check(&self) -> Result<(), CliError> {
        self.change(false).map(|_| ())
    }

    pub(crate) fn install(&self, force: bool) -> Result<ServiceResult, CliError> {
        let dir = self
            .path
            .parent()
            .expect("systemd unit has a parent directory");
        let _lock = platform::lock_setup_dir(dir)
            .map_err(|error| CliError::SetupIo("lock the unit directory", dir.to_owned(), error))?;
        let status = match self.change(force)? {
            UnitChange::Unchanged => "unchanged",
            change => {
                let replace = matches!(change, UnitChange::Replace);
                platform::write_setup_file(dir, UNIT_FILE, self.contents.as_bytes(), replace)
                    .map_err(|error| {
                        if error.kind() == io::ErrorKind::AlreadyExists && !replace {
                            CliError::UnitExists(self.path.clone())
                        } else {
                            CliError::SetupIo("write the unit", self.path.clone(), error)
                        }
                    })?;
                "written"
            }
        };
        Ok(ServiceResult {
            path: self.path.to_string_lossy().into_owned(),
            status,
            next_commands: [command_label(RELOAD), command_label(ENABLE)].into(),
            activation: Vec::new(),
        })
    }

    fn change(&self, force: bool) -> Result<UnitChange, CliError> {
        let inspect_error = |error| CliError::SetupIo("inspect the unit", self.path.clone(), error);
        let entry = match self.path.symlink_metadata() {
            Ok(entry) => entry,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(UnitChange::Create),
            Err(error) => return Err(inspect_error(error)),
        };
        let is_file = if entry.is_symlink() {
            // A user may have linked a unit stored outside systemd/user.
            // Compare the target contents, but replace only the link with --force.
            match self.path.metadata() {
                Ok(target) => target.is_file(),
                Err(error) if error.kind() == io::ErrorKind::NotFound => false,
                Err(error) => return Err(inspect_error(error)),
            }
        } else {
            entry.is_file()
        };
        if is_file
            && fs::read(&self.path)
                .map_err(|error| CliError::SetupIo("read the unit", self.path.clone(), error))?
                == self.contents.as_bytes()
        {
            Ok(UnitChange::Unchanged)
        } else if force {
            Ok(UnitChange::Replace)
        } else {
            Err(CliError::UnitExists(self.path.clone()))
        }
    }
}

fn unit_contents(executable: &Path) -> io::Result<String> {
    let path = executable
        .to_str()
        .filter(|_| executable.is_absolute())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "systemd needs an absolute UTF-8 executable path",
            )
        })?;

    // A plain path needs no quotes. Systemd parses quotes and backslash escapes
    // itself and expands % specifiers. A colon prefix disables $ substitution.
    let quoted = path
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control() || matches!(ch, '"' | '\'' | '\\'));
    let mut command = String::new();
    if quoted {
        command.push('"');
    }
    if path.contains('$') {
        command.push(':');
    }
    for ch in path.chars() {
        match ch {
            '%' => command.push_str("%%"),
            '"' => command.push_str("\\\""),
            '\\' => command.push_str("\\\\"),
            ch if ch.is_control() => command.push_str(&format!("\\u{:04x}", u32::from(ch))),
            ch => command.push(ch),
        }
    }
    if quoted {
        command.push('"');
    }
    Ok(format!(
        "[Unit]\nDescription=Troll port manager\n\n[Service]\nExecStart={command} serve\nRestart=on-failure\n\n[Install]\nWantedBy=default.target\n"
    ))
}

pub(crate) fn run(force: bool, json: bool) -> Result<(), CliError> {
    require_linux()?;
    let result = Unit::for_config_home(&platform::config_home()?)?.install(force)?;
    #[derive(Serialize)]
    struct SetupOutput<'a> {
        schema: u32,
        #[serde(flatten)]
        service: &'a ServiceResult,
    }
    output::write(
        json,
        &SetupOutput {
            schema: output::SCHEMA,
            service: &result,
        },
        |out| result.write_human(out),
    )
}

pub(crate) trait Systemctl {
    fn run(&mut self, args: &[&str]) -> io::Result<ExitStatus>;
}

pub(crate) struct SystemctlProcess;

impl Systemctl for SystemctlProcess {
    fn run(&mut self, args: &[&str]) -> io::Result<ExitStatus> {
        Command::new(SYSTEMCTL)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .status()
    }
}

#[derive(Serialize)]
pub(crate) struct ServiceResult {
    path: String,
    pub(crate) status: &'static str,
    next_commands: Vec<String>,
    activation: Vec<CommandResult>,
}

#[derive(Serialize)]
struct CommandResult {
    command: String,
    success: bool,
    exit_code: Option<i32>,
    status: String,
}

impl ServiceResult {
    pub(crate) fn activate(&mut self, runner: &mut dyn Systemctl) {
        for args in [RELOAD, ENABLE] {
            let (success, exit_code, status) = match runner.run(args) {
                Ok(status) => (status.success(), status.code(), status.to_string()),
                Err(error) => (false, None, format!("could not run: {error}")),
            };
            self.activation.push(CommandResult {
                command: command_label(args),
                success,
                exit_code,
                status,
            });
            if !success {
                // Starting the service after a reload failure could start an older unit.
                return;
            }
        }
        self.next_commands.clear();
    }

    pub(crate) fn write_human(&self, out: &mut dyn Write) -> Result<(), CliError> {
        writeln!(out, "Systemd user unit {:?}: {}.", self.path, self.status)?;
        for command in &self.activation {
            writeln!(out, "{}: {}.", command.command, command.status)?;
        }
        if !self.next_commands.is_empty() {
            writeln!(out, "To start the service, run:")?;
            for command in &self.next_commands {
                writeln!(out, "  {command}")?;
            }
        }
        Ok(())
    }
}

fn command_label(args: &[&str]) -> String {
    format!("{SYSTEMCTL} {}", args.join(" "))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn unit_escapes_the_executable_as_one_systemd_word() {
        let path = Path::new("/opt/troll %disk/with \"quotes\" and a \\slash/\n$HOME");
        let unit = unit_contents(path).unwrap();
        let exec = unit
            .lines()
            .find(|line| line.starts_with("ExecStart="))
            .unwrap();
        assert_eq!(
            exec,
            r#"ExecStart=":/opt/troll %%disk/with \"quotes\" and a \\slash/\u000a$HOME" serve"#
        );
        assert_eq!(
            unit.lines()
                .filter(|line| line.starts_with("ExecStart="))
                .count(),
            1
        );
    }
}
