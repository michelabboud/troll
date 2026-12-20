//! Copyable OS-manager plans. Producing a plan never writes or runs it.

use std::{env, path::Path};

use serde::{Deserialize, Serialize};

use crate::{output::SCHEMA, platform};

const SIGNAL_BOUNDARY: &str = "Run these commands yourself in a terminal after reviewing the service identity. Troll does not execute lifecycle commands or signal processes.";
const RECONNECT: &str = "Stopping this service disconnects its dashboard and API. Start it from the operating system, then reopen the same console address.";
const WINSW_VERSION: &str = "2.15.0";

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Action {
    Install,
    Start,
    Stop,
    Restart,
    Uninstall,
    Enable,
    Disable,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Manager {
    Systemd,
    Launchd,
    WindowsTask,
    WindowsService,
}

impl Manager {
    fn host_default() -> Result<Self, String> {
        match env::consts::OS {
            "linux" => Ok(Self::Systemd),
            "macos" => Ok(Self::Launchd),
            "windows" => Ok(Self::WindowsTask),
            _ => Err("Service management is unavailable on this platform.".into()),
        }
    }

    fn compatible(self) -> bool {
        matches!(
            (env::consts::OS, self),
            ("linux", Self::Systemd)
                | ("macos", Self::Launchd)
                | ("windows", Self::WindowsTask | Self::WindowsService)
        )
    }
}

#[derive(Serialize)]
pub(crate) struct Plan {
    schema: u32,
    action: Action,
    manager: Manager,
    execution: &'static str,
    explanation: &'static str,
    reconnect: Option<&'static str>,
    prerequisites: Vec<String>,
    commands: Vec<String>,
    artifacts: Vec<Artifact>,
}

#[derive(Serialize)]
struct Artifact {
    path: String,
    contents: String,
    purpose: &'static str,
}

pub(crate) fn plan(action: Action, manager: Option<Manager>) -> Result<Plan, String> {
    let manager = manager.map_or_else(Manager::host_default, Ok)?;
    if !manager.compatible() {
        return Err("Choose the service manager for the machine hosting this console.".into());
    }
    let config = platform::config_home().map_err(|error| error.to_string())?;
    let state = platform::state_home().map_err(|error| error.to_string())?;
    let executable = env::current_exe().map_err(|error| error.to_string())?;
    let unit = super::Unit::for_homes(&config, &state).map_err(|error| error.to_string())?;
    build(action, manager, &executable, &config, &state, &unit.path)
}

fn build(
    action: Action,
    manager: Manager,
    executable: &Path,
    config: &Path,
    state: &Path,
    definition: &Path,
) -> Result<Plan, String> {
    for path in [executable, config, state, definition] {
        if path
            .to_str()
            .is_none_or(|value| value.chars().any(char::is_control))
        {
            return Err("Service paths must be UTF-8 and contain no control characters.".into());
        }
    }
    let mut plan = Plan {
        schema: SCHEMA, action, manager, execution: "operator", explanation: SIGNAL_BOUNDARY,
        reconnect: matches!(action, Action::Stop | Action::Restart | Action::Uninstall).then_some(RECONNECT),
        prerequisites: vec!["Confirm the registration belongs to this Troll binary and registry before changing it. The binary, registry, configuration and history are retained.".into()],
        commands: Vec::new(), artifacts: Vec::new(),
    };
    let config_base = config.parent().ok_or("config home has no parent")?;
    let state_base = state.parent().ok_or("state home has no parent")?;
    if matches!(action, Action::Install | Action::Start) {
        plan.prerequisites.push("If this console is hosted by a foreground Troll process, copy the instructions first and then exit that foreground process yourself before starting its OS service. Two hosts cannot use the same state directory at once.".into());
    }
    match manager {
        Manager::Systemd => {
            let setup = format!(
                "env XDG_CONFIG_HOME={} XDG_STATE_HOME={} {} setup service",
                sh_path(config_base),
                sh_path(state_base),
                sh_path(executable)
            );
            plan.prerequisites.push(format!("Expected unit: {}. Inspect `systemctl --user cat troll.service` and confirm its ExecStart and XDG paths before stop, restart or uninstall.", definition.display()));
            plan.commands = match action {
                Action::Install => vec![
                    setup,
                    "systemctl --user daemon-reload".into(),
                    "systemctl --user enable --now troll.service".into(),
                ],
                Action::Start => vec!["systemctl --user start troll.service".into()],
                Action::Stop => vec!["systemctl --user stop troll.service".into()],
                Action::Restart => vec!["systemctl --user restart troll.service".into()],
                Action::Enable => vec!["systemctl --user enable troll.service".into()],
                Action::Disable => vec!["systemctl --user disable troll.service".into()],
                Action::Uninstall => vec![
                    "systemctl --user disable --now troll.service".into(),
                    preserve_definition(definition),
                    "systemctl --user daemon-reload".into(),
                ],
            };
            plan.prerequisites.push("The systemd user manager must read the same config home. A nonstandard XDG_CONFIG_HOME may require linking the reviewed unit into its unit search path. User startup means login; boot without login requires a separate administrator decision about loginctl enable-linger.".into());
        }
        Manager::Launchd => {
            let domain = "gui/$(id -u)";
            let target = format!("{domain}/io.troll.serve");
            let bootstrap = format!("launchctl bootstrap {domain} {}", sh_path(definition));
            plan.prerequisites.push(format!("Use the registry owner's logged-in terminal. Inspect `launchctl print {target}` and {} first. This is a user LaunchAgent, not a system daemon.", definition.display()));
            plan.commands = match action {
                Action::Install => vec![
                    format!(
                        "env XDG_CONFIG_HOME={} XDG_STATE_HOME={} {} setup service",
                        sh_path(config_base),
                        sh_path(state_base),
                        sh_path(executable)
                    ),
                    format!("launchctl enable {target}"),
                    bootstrap,
                ],
                Action::Start => vec![bootstrap, format!("launchctl kickstart {target}")],
                Action::Stop => vec![format!("launchctl bootout {target}")],
                Action::Restart => vec![format!("launchctl kickstart -k {target}")],
                Action::Enable => vec![format!("launchctl enable {target}")],
                Action::Disable => vec![format!("launchctl disable {target}")],
                Action::Uninstall => vec![
                    format!("launchctl bootout {target}"),
                    preserve_definition(definition),
                ],
            };
            if matches!(action, Action::Start) {
                plan.prerequisites.push("If already loaded, bootstrap reports that fact; continue with kickstart. Enable a disabled agent first. KeepAlive restarts a process that exits, so Stop unloads it with bootout.".into());
            }
        }
        Manager::WindowsTask => {
            plan.prerequisites.push("Run PowerShell as the registry-owning user. Inspect `Get-ScheduledTask -TaskName TrollServe | Select-Object -ExpandProperty Actions` and its Principal before changing it. Ending a task may interrupt an in-flight request; registry writes are atomic.".into());
            plan.commands = match action {
                Action::Install => vec![
                    format!(
                        "$env:XDG_CONFIG_HOME={}; $env:XDG_STATE_HOME={}; & {} setup service",
                        ps_path(config_base),
                        ps_path(state_base),
                        ps_path(executable)
                    ),
                    format!(
                        "schtasks.exe /Create /TN TrollServe /XML {}",
                        ps_path(definition)
                    ),
                    "schtasks.exe /Run /TN TrollServe".into(),
                ],
                Action::Start => vec!["schtasks.exe /Run /TN TrollServe".into()],
                Action::Stop => vec!["schtasks.exe /End /TN TrollServe".into()],
                Action::Restart => vec![
                    "schtasks.exe /End /TN TrollServe".into(),
                    "schtasks.exe /Run /TN TrollServe".into(),
                ],
                Action::Enable => vec!["schtasks.exe /Change /TN TrollServe /ENABLE".into()],
                Action::Disable => vec!["schtasks.exe /Change /TN TrollServe /DISABLE".into()],
                Action::Uninstall => vec![
                    "schtasks.exe /End /TN TrollServe".into(),
                    "schtasks.exe /Delete /TN TrollServe".into(),
                ],
            };
        }
        Manager::WindowsService => native_plan(
            &mut plan,
            action,
            executable,
            config,
            config_base,
            state_base,
            state,
        )?,
    }
    Ok(plan)
}

fn native_plan(
    plan: &mut Plan,
    action: Action,
    executable: &Path,
    config: &Path,
    config_base: &Path,
    state_base: &Path,
    state: &Path,
) -> Result<(), String> {
    let wrapper_home = config.join("windows-service");
    let wrapper = wrapper_home.join("TrollService.exe");
    let xml_path = wrapper_home.join("TrollService.xml");
    plan.prerequisites.push(format!("Optional external service host: obtain and verify WinSW {WINSW_VERSION} from its official release, then place it at {}. Troll never downloads or executes it. See the service-management guide for checksums and account setup.", wrapper.display()));
    plan.prerequisites.push("Use Administrator PowerShell for registration. Inspect `Get-CimInstance Win32_Service -Filter \"Name='Troll'\" | Select-Object Name,PathName,StartName,StartMode` and verify PathName names the reviewed TrollService.exe before changing an existing service.".into());
    plan.prerequisites.push("The service must run as the registry-owning account with access to these exact config/state paths. XML initially selects Manual startup and LocalService. BEFORE first Start, use services.msc > Troll > Properties > Log On to select the registry-owning account; do not leave LocalService or LocalSystem. Stop/unregister TrollServe or a foreground server first to avoid competing for the same state lock.".into());
    plan.commands = match action {
        Action::Install => {
            let contents = winsw_xml(executable, config_base, state_base, state)?;
            plan.artifacts.push(Artifact { path: xml_path.to_string_lossy().into_owned(), contents: contents.clone(), purpose: "WinSW configuration; create this new file beside TrollService.exe after reviewing it." });
            vec![
                format!(
                    "New-Item -ItemType Directory -Force -Path {} | Out-Null",
                    ps_path(&wrapper_home)
                ),
                format!(
                    "$xml = {}; $stream = [IO.File]::Open({}, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write); try {{ $bytes = [Text.UTF8Encoding]::new($false).GetBytes($xml); $stream.Write($bytes, 0, $bytes.Length) }} finally {{ $stream.Dispose() }}",
                    ps_quote(&contents),
                    ps_path(&xml_path)
                ),
                format!("& {} install", ps_path(&wrapper)),
                "services.msc".into(),
            ]
        }
        Action::Start => vec!["Start-Service -Name Troll".into()],
        Action::Stop => vec!["Stop-Service -Name Troll".into()],
        Action::Restart => vec!["Restart-Service -Name Troll".into()],
        Action::Enable => vec!["Set-Service -Name Troll -StartupType Automatic".into()],
        Action::Disable => vec!["Set-Service -Name Troll -StartupType Manual".into()],
        Action::Uninstall => vec![
            "Stop-Service -Name Troll".into(),
            format!("& {} uninstall", ps_path(&wrapper)),
        ],
    };
    Ok(())
}

fn preserve_definition(path: &Path) -> String {
    let backup = format!(
        "{}.uninstalled-{}",
        path.to_string_lossy(),
        time::OffsetDateTime::now_utc().unix_timestamp_nanos()
    );
    format!("mv -n {} {}", sh_path(path), sh_quote(&backup))
}

fn sh_path(path: &Path) -> String {
    sh_quote(&path.to_string_lossy())
}
pub(super) fn sh_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}
fn ps_path(path: &Path) -> String {
    ps_quote(&path.to_string_lossy())
}
pub(super) fn ps_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn winsw_xml(executable: &Path, config: &Path, state: &Path, log: &Path) -> Result<String, String> {
    let values = [executable, config, state, log].map(|path| path.to_string_lossy().into_owned());
    if values
        .iter()
        .any(|value| value.contains('%') || value.chars().any(char::is_control))
    {
        return Err("WinSW paths must contain no percent expansion or control characters.".into());
    }
    let [executable, config, state, log] = values.map(|value| xml_escape(&value));
    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<service>\n  <id>Troll</id>\n  <name>Troll</name>\n  <description>Troll local port manager</description>\n  <executable>{executable}</executable>\n  <arguments>serve</arguments>\n  <env name=\"XDG_CONFIG_HOME\" value=\"{config}\"/>\n  <env name=\"XDG_STATE_HOME\" value=\"{state}\"/>\n  <startmode>Manual</startmode>\n  <serviceaccount><domain>NT AUTHORITY</domain><user>LocalService</user></serviceaccount>\n  <logpath>{log}</logpath>\n  <log mode=\"append\"/>\n  <stoptimeout>30 sec</stoptimeout>\n</service>\n"
    ))
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_plan(action: Action, manager: Manager) -> Plan {
        build(
            action,
            manager,
            Path::new("/bin/troll"),
            Path::new("/config/troll"),
            Path::new("/state/troll"),
            Path::new("/config/systemd/user/troll.service"),
        )
        .unwrap()
    }

    #[test]
    fn lifecycle_plans_are_operator_only_and_preserve_definition_and_data() {
        let plan = test_plan(Action::Uninstall, Manager::Systemd);
        assert_eq!(plan.execution, "operator");
        assert!(plan.reconnect.is_some());
        assert!(plan.commands[0].contains("disable --now troll.service"));
        assert!(plan.commands[1].starts_with("mv -n "));
        assert!(plan.commands[1].contains(".uninstalled-"));
        assert!(
            plan.commands
                .iter()
                .all(|command| !command.contains("rm ") && !command.contains("registry.toml"))
        );
    }

    #[test]
    fn setup_plan_pins_homes_and_quotes_shell_metacharacters() {
        let plan = build(
            Action::Install,
            Manager::Systemd,
            Path::new("/bin/it's $(no) troll"),
            Path::new("/config/troll"),
            Path::new("/state/troll"),
            Path::new("/config/unit"),
        )
        .unwrap();
        assert!(plan.commands[0].contains("XDG_CONFIG_HOME='/config'"));
        assert!(plan.commands[0].contains("XDG_STATE_HOME='/state'"));
        assert!(plan.commands[0].contains("'/bin/it'\"'\"'s $(no) troll'"));
        assert!(!plan.commands[0].contains("--force"));
    }

    #[test]
    fn startup_plans_do_not_stop_a_running_process() {
        for manager in [
            Manager::Systemd,
            Manager::Launchd,
            Manager::WindowsTask,
            Manager::WindowsService,
        ] {
            let plan = test_plan(Action::Disable, manager);
            assert!(plan.reconnect.is_none());
            assert!(
                plan.commands
                    .iter()
                    .all(|command| !command.contains("--now")
                        && !command.contains("Stop-Service")
                        && !command.contains("bootout"))
            );
        }
    }

    #[test]
    fn native_service_requires_account_review_before_start() {
        let plan = test_plan(Action::Install, Manager::WindowsService);
        assert_eq!(plan.artifacts.len(), 1);
        let xml = &plan.artifacts[0].contents;
        assert!(xml.contains("<startmode>Manual</startmode>"));
        assert!(xml.contains("<log mode=\"append\"/>"));
        assert!(xml.contains("name=\"XDG_CONFIG_HOME\" value=\"/config\""));
        assert!(!xml.contains("LocalSystem"));
        assert!(
            plan.commands
                .iter()
                .any(|command| command.contains("CreateNew"))
        );
        assert!(
            !plan
                .commands
                .iter()
                .any(|command| command.contains("Start-Service"))
        );
        assert!(
            plan.prerequisites
                .iter()
                .any(|text| text.contains("BEFORE first Start"))
        );
    }

    #[test]
    fn native_config_escapes_xml_and_refuses_environment_expansion() {
        let xml = winsw_xml(
            Path::new("C:/A&B/troll.exe"),
            Path::new("C:/config"),
            Path::new("C:/state"),
            Path::new("C:/logs"),
        )
        .unwrap();
        assert!(xml.contains("C:/A&amp;B/troll.exe"));
        assert!(
            winsw_xml(
                Path::new("C:/%PATH%/troll.exe"),
                Path::new("C:/config"),
                Path::new("C:/state"),
                Path::new("C:/logs")
            )
            .is_err()
        );
        assert_eq!(ps_quote("user's $path"), "'user''s $path'");
    }
}
