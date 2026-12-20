//! Windows Task Scheduler per-user logon task XML rendering and installation.

use std::path::Path;
#[cfg(target_os = "windows")]
use std::{
    env, fs, io,
    path::PathBuf,
    process::{Command, ExitStatus, Stdio},
};

use crate::error::CliError;
#[cfg(target_os = "windows")]
use crate::platform;

#[cfg(target_os = "windows")]
use super::{CommandResult, ServiceResult, Systemctl};

#[cfg(target_os = "windows")]
const TASK_XML_FILE: &str = "troll-serve-task.xml";
const TASK_NAME: &str = "TrollServe";
#[cfg(target_os = "windows")]
const SCHTASKS: &str = "schtasks";

#[cfg(target_os = "windows")]
enum TaskChange {
    Unchanged,
    Create,
    Replace,
}

#[cfg(target_os = "windows")]
pub(crate) struct ScheduledTask {
    pub(crate) path: PathBuf,
    contents: String,
}

#[cfg(target_os = "windows")]
impl ScheduledTask {
    pub(crate) fn for_homes(config_home: &Path, state_home: &Path) -> Result<Self, CliError> {
        let path = config_home.join(TASK_XML_FILE);
        let executable = env::current_exe()
            .map_err(|error| CliError::SetupIo("locate the executable for", path.clone(), error))?;
        let powershell = env::var_os("SystemRoot")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .ok_or_else(|| {
                CliError::SetupIo(
                    "locate PowerShell for",
                    path.clone(),
                    io::Error::other("SystemRoot must be an absolute path"),
                )
            })?
            .join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let contents = task_xml_with_homes(&executable, &powershell, config_home, state_home)?;
        Ok(Self { path, contents })
    }

    pub(crate) fn check(&self) -> Result<(), CliError> {
        self.change(false).map(|_| ())
    }

    pub(crate) fn install(&self, force: bool) -> Result<ServiceResult, CliError> {
        let dir = self
            .path
            .parent()
            .expect("task XML file has a parent directory");
        let _lock = platform::lock_setup_dir(dir).map_err(|error| {
            CliError::SetupIo("lock the config directory", dir.to_owned(), error)
        })?;
        let status = match self.change(force)? {
            TaskChange::Unchanged => "unchanged",
            change => {
                let replace = matches!(change, TaskChange::Replace);
                platform::write_setup_file(dir, TASK_XML_FILE, self.contents.as_bytes(), replace)
                    .map_err(|error| {
                    if error.kind() == io::ErrorKind::AlreadyExists && !replace {
                        CliError::UnitExists(self.path.clone())
                    } else {
                        CliError::SetupIo("write the scheduled task XML", self.path.clone(), error)
                    }
                })?;
                "written"
            }
        };
        let path_str = self.path.to_string_lossy().into_owned();
        Ok(ServiceResult {
            kind_label: "Windows Task Scheduler definition",
            path: path_str.clone(),
            status,
            next_commands: vec![
                format!(
                    "schtasks /Create /TN \"{TASK_NAME}\" /XML {}",
                    super::management::ps_quote(&path_str)
                ),
                format!("schtasks /Run /TN \"{TASK_NAME}\""),
            ],
            activation: Vec::new(),
            note: Some(
                "Run the displayed commands in PowerShell as the registry-owning user. Existing task registrations are not overwritten.",
            ),
        })
    }

    fn change(&self, force: bool) -> Result<TaskChange, CliError> {
        let inspect_error =
            |error| CliError::SetupIo("inspect the scheduled task XML", self.path.clone(), error);
        let entry = match self.path.symlink_metadata() {
            Ok(entry) => entry,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(TaskChange::Create),
            Err(error) => return Err(inspect_error(error)),
        };
        if entry.is_file() {
            let existing = fs::read(&self.path).map_err(|error| {
                CliError::SetupIo("read the scheduled task XML", self.path.clone(), error)
            })?;
            if existing == self.contents.as_bytes() {
                return Ok(TaskChange::Unchanged);
            }
        }
        if force {
            Ok(TaskChange::Replace)
        } else {
            Err(CliError::UnitExists(self.path.clone()))
        }
    }
}

#[cfg(target_os = "windows")]
pub(super) fn run_schtasks(args: &[&str]) -> io::Result<ExitStatus> {
    Command::new(SCHTASKS)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .status()
}

#[cfg(target_os = "windows")]
pub(super) fn activate(result: &mut ServiceResult, runner: &mut dyn Systemctl) {
    let create_args = ["/Create", "/TN", TASK_NAME, "/XML", result.path.as_str()];
    let run_args = ["/Run", "/TN", TASK_NAME];
    for args in [&create_args[..], &run_args[..]] {
        let (success, exit_code, status) = match runner.run(args) {
            Ok(status) => (status.success(), status.code(), status.to_string()),
            Err(error) => (false, None, format!("could not run: {error}")),
        };
        result.activation.push(CommandResult {
            command: format!("{SCHTASKS} {}", args.join(" ")),
            success,
            exit_code,
            status,
        });
        if !success {
            return;
        }
    }
    result.next_commands.clear();
}

/// Render a Windows Task Scheduler 1.2 XML definition for `troll serve`.
/// Compiled on all platforms so unit tests verify XML escaping everywhere.
#[allow(dead_code)]
pub(crate) fn task_xml_contents(executable: &Path) -> Result<String, CliError> {
    let exe = executable
        .to_str()
        .filter(|p| {
            let is_abs = executable.is_absolute()
                || (p.len() >= 3
                    && p.as_bytes()[0].is_ascii_alphabetic()
                    && p.as_bytes()[1] == b':'
                    && matches!(p.as_bytes()[2], b'\\' | b'/'));
            is_abs && !p.chars().any(char::is_control)
        })
        .ok_or_else(|| CliError::InvalidExecutablePath(executable.to_owned()))?;

    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Troll local port manager ({TASK_NAME})</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <RestartOnFailure>
      <Interval>PT1M</Interval>
      <Count>3</Count>
    </RestartOnFailure>
    <Enabled>true</Enabled>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>serve</Arguments>
    </Exec>
  </Actions>
</Task>
"#,
        exe = xml_escape(exe),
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

/// Task Scheduler has no per-action environment block. An encoded, fixed
/// PowerShell invocation preserves the same resolved registry configuration and
/// state homes instead of inheriting the task engine's unrelated environment.
#[allow(dead_code)]
fn task_xml_with_homes(
    executable: &Path,
    powershell: &Path,
    config: &Path,
    state: &Path,
) -> Result<String, CliError> {
    task_xml_contents(executable)?;
    let config = config.parent().ok_or(CliError::MissingConfigHome)?;
    let state = state.parent().ok_or(CliError::MissingStateHome)?;
    let words = [executable, config, state].map(|path| {
        path.to_str()
            .filter(|value| !value.chars().any(char::is_control))
    });
    let [Some(executable), Some(config), Some(state)] = words else {
        return Err(CliError::invalid_request(
            "task paths must be UTF-8 without control characters",
        ));
    };
    let script = format!(
        "$env:XDG_CONFIG_HOME={}; $env:XDG_STATE_HOME={}; & {} serve; exit $LASTEXITCODE",
        super::management::ps_quote(config),
        super::management::ps_quote(state),
        super::management::ps_quote(executable)
    );
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let encoded = base64(&bytes);
    Ok(task_xml_contents(powershell)?.replace(
        "<Arguments>serve</Arguments>",
        &format!(
            "<Arguments>-NoLogo -NoProfile -NonInteractive -EncodedCommand {encoded}</Arguments>"
        ),
    ))
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::new();
    for chunk in bytes.chunks(3) {
        let a = chunk[0];
        let b = chunk.get(1).copied().unwrap_or(0);
        let c = chunk.get(2).copied().unwrap_or(0);
        output.push(char::from(ALPHABET[usize::from(a >> 2)]));
        output.push(char::from(ALPHABET[usize::from(((a & 3) << 4) | (b >> 4))]));
        output.push(if chunk.len() > 1 {
            char::from(ALPHABET[usize::from(((b & 15) << 2) | (c >> 6))])
        } else {
            '='
        });
        output.push(if chunk.len() > 2 {
            char::from(ALPHABET[usize::from(c & 63)])
        } else {
            '='
        });
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_task_xml_renders_and_escapes_executable_path() {
        let xml = task_xml_contents(Path::new(r"C:\Users\Demo & Co\.cargo\bin\troll.exe")).unwrap();
        assert!(
            xml.contains("<Command>C:\\Users\\Demo &amp; Co\\.cargo\\bin\\troll.exe</Command>")
        );
        assert!(xml.contains("<Arguments>serve</Arguments>"));
        assert!(xml.contains("<RunLevel>LeastPrivilege</RunLevel>"));
        assert!(xml.contains("<LogonTrigger>"));
    }

    #[test]
    fn windows_task_xml_rejects_relative_and_control_paths() {
        for bad in ["relative\\troll.exe", "C:\\bad\npath\\troll.exe"] {
            assert!(matches!(
                task_xml_contents(Path::new(bad)),
                Err(CliError::InvalidExecutablePath(_))
            ));
        }
    }

    #[test]
    fn task_environment_and_quoted_paths_survive_encoded_command() {
        let exe = Path::new("C:/Users/O'Neil & Co/troll.exe");
        let xml = task_xml_with_homes(
            exe,
            Path::new("C:/Windows/powershell.exe"),
            Path::new("C:/config/troll"),
            Path::new("C:/state/troll"),
        )
        .unwrap();
        assert!(xml.contains("<Command>C:/Windows/powershell.exe</Command>"));
        let script = "$env:XDG_CONFIG_HOME='C:/config'; $env:XDG_STATE_HOME='C:/state'; & 'C:/Users/O''Neil & Co/troll.exe' serve; exit $LASTEXITCODE";
        let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert!(xml.contains(&format!("-EncodedCommand {}", base64(&bytes))));
        assert!(!xml.contains("O'Neil"));
    }

    #[test]
    fn powershell_encoding_uses_standard_base64_padding() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(&[b'A', 0]), "QQA=");
    }
}
