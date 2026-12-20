//! Read-only OS service observations and operator-reviewed lifecycle instructions.
//!
//! In particular, none of these handlers starts, stops, signals or reconfigures
//! a process. Stopping the server that serves the console must happen outside it.

use std::{
    io::{self, Read},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use axum::{
    Extension, Json, Router,
    extract::{State, rejection::JsonRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use tokio::task::spawn_blocking;

use super::api::{ApiError, json_body};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use crate::platform;
use crate::{commands::Context, json_object::JsonObject, output::SCHEMA, setup::management};

const QUERY_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_QUERY_BYTES: u64 = 256 * 1024;
const LOG_LINES: usize = 80;

struct Runtime {
    started: Instant,
    querying: AtomicBool,
}

pub(super) fn routes() -> Router<Arc<Context>> {
    Router::new()
        .route("/api/v1/service", get(status))
        .route("/api/v1/service/plan", post(plan))
        .layer(Extension(Arc::new(Runtime {
            started: Instant::now(),
            querying: AtomicBool::new(false),
        })))
}

#[derive(Serialize)]
struct Snapshot {
    schema: u32,
    platform: &'static str,
    console: Console,
    services: Vec<Service>,
}

#[derive(Serialize)]
struct Console {
    pid: u32,
    uptime_seconds: u64,
    registry_home: String,
    configured_port: Option<u16>,
}

#[derive(Default, Serialize)]
struct Service {
    manager: &'static str,
    name: &'static str,
    supported: bool,
    installed: Option<bool>,
    running: Option<bool>,
    auto_start: Option<bool>,
    state: String,
    pid: Option<u32>,
    uptime_seconds: Option<u64>,
    runs_as: Option<String>,
    hosts_this_console: bool,
    definition: Option<String>,
    diagnostics: Vec<String>,
    log_source: String,
    logs: Vec<String>,
}

impl Service {
    fn new(manager: &'static str, name: &'static str) -> Self {
        Self {
            manager,
            name,
            supported: true,
            state: "unknown".into(),
            ..Self::default()
        }
    }
}

struct QueryGuard(Arc<Runtime>);

impl Drop for QueryGuard {
    fn drop(&mut self) {
        self.0.querying.store(false, Ordering::Release);
    }
}

async fn status(
    State(context): State<Arc<Context>>,
    Extension(runtime): Extension<Arc<Runtime>>,
) -> Response {
    // A timed-out OS query is allowed to finish without killing it. Retaining
    // this guard in that worker prevents repeated requests piling up children.
    if runtime
        .querying
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return error(
            StatusCode::SERVICE_UNAVAILABLE,
            "a service manager observation is still pending",
        );
    }
    let guard = QueryGuard(runtime.clone());
    let query = spawn_blocking(move || {
        let _guard = guard;
        observe()
    });
    match tokio::time::timeout(QUERY_TIMEOUT, query).await {
        Ok(Ok(services)) => Json(Snapshot {
            schema: SCHEMA,
            platform: std::env::consts::OS,
            console: Console {
                pid: std::process::id(),
                uptime_seconds: runtime.started.elapsed().as_secs(),
                registry_home: context.config.registry_home.to_string_lossy().into_owned(),
                configured_port: context.config.service_port,
            },
            services,
        })
        .into_response(),
        Ok(Err(_)) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "service observation worker failed",
        ),
        Err(_) => error(
            StatusCode::GATEWAY_TIMEOUT,
            "the service manager has not answered within five seconds; the read-only query is still pending",
        ),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanRequest {
    action: management::Action,
    manager: Option<management::Manager>,
}

async fn plan(
    body: Result<Json<JsonObject<PlanRequest>>, JsonRejection>,
) -> Result<Json<management::Plan>, ApiError> {
    let request = json_body(body)?;
    management::plan(request.action, request.manager)
        .map(Json)
        .map_err(ApiError::bad_request)
}

fn error(status: StatusCode, message: &str) -> Response {
    ApiError::new(
        status,
        "ServiceManagement",
        message,
        if status.is_server_error() { 1 } else { 2 },
    )
    .into_response()
}

/// Only fixed, read-only executables and arguments are passed here. No shell is
/// involved on Unix. PowerShell on Windows receives only constant query scripts.
fn query(program: &str, args: &[&str]) -> io::Result<String> {
    let mut child = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut bytes = Vec::new();
    let result = child
        .stdout
        .take()
        .expect("piped stdout")
        .take(MAX_QUERY_BYTES + 1)
        .read_to_end(&mut bytes);
    let status = child.wait()?;
    result?;
    if bytes.len() as u64 > MAX_QUERY_BYTES {
        return Err(io::Error::other(
            "service manager output exceeded the observation limit",
        ));
    }
    let text = String::from_utf8(bytes).map_err(io::Error::other)?;
    // systemctl show reports LoadState=not-found even with an unsuccessful exit.
    if !status.success() && !text.lines().any(|line| line == "LoadState=not-found") {
        return Err(io::Error::other(format!(
            "{program} query failed ({status}); inspect the manager in a terminal"
        )));
    }
    Ok(text)
}

#[cfg(any(test, target_os = "linux"))]
fn pairs(text: &str) -> std::collections::BTreeMap<&str, &str> {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .collect()
}

#[cfg(target_os = "linux")]
fn observe() -> Vec<Service> {
    let mut service = Service::new("systemd", "troll.service");
    match query(
        "systemctl",
        &[
            "--user",
            "show",
            "troll.service",
            "--no-pager",
            "--property=LoadState,ActiveState,SubState,UnitFileState,MainPID,User,FragmentPath",
        ],
    ) {
        Ok(text) => apply_systemd(&mut service, &text),
        Err(error) => service.diagnostics.push(error.to_string()),
    }
    if let Some(pid) = service.pid
        && let Ok(text) = query("ps", &["-p", &pid.to_string(), "-o", "etimes="])
    {
        service.uptime_seconds = text.trim().parse().ok();
    }
    service.log_source = "journalctl --user -u troll.service".into();
    match query(
        "journalctl",
        &[
            "--user",
            "--unit=troll.service",
            "--no-pager",
            "--output=short-iso",
            "--lines=80",
            "--quiet",
        ],
    ) {
        Ok(text) => {
            service.logs = text
                .lines()
                .rev()
                .take(LOG_LINES)
                .map(str::to_owned)
                .collect()
        }
        Err(error) => service
            .diagnostics
            .push(format!("Service journal unavailable: {error}")),
    }
    vec![service]
}

#[cfg(any(test, target_os = "linux"))]
fn apply_systemd(service: &mut Service, text: &str) {
    let values = pairs(text);
    service.installed = match values.get("LoadState").copied() {
        Some("not-found") => Some(false),
        Some("loaded" | "masked" | "error" | "bad-setting" | "merged" | "stub") => Some(true),
        _ => None,
    };
    service.running = values
        .get("ActiveState")
        .map(|state| *state == "active" || *state == "reloading");
    service.auto_start = match values.get("UnitFileState").copied() {
        Some("enabled" | "enabled-runtime") => Some(true),
        Some("disabled" | "masked" | "masked-runtime" | "linked" | "linked-runtime") => Some(false),
        _ => None,
    };
    service.state = values
        .get("ActiveState")
        .copied()
        .unwrap_or("unknown")
        .to_owned();
    service.pid = values
        .get("MainPID")
        .and_then(|pid| pid.parse::<u32>().ok())
        .filter(|pid| *pid != 0);
    service.hosts_this_console = service.pid == Some(std::process::id());
    service.runs_as = values
        .get("User")
        .filter(|user| !user.is_empty())
        .map(|user| (*user).to_owned());
    if service.runs_as.is_none() {
        service.runs_as = Some("Current user (systemd user manager)".into());
    }
    service.definition = values
        .get("FragmentPath")
        .filter(|path| !path.is_empty())
        .map(|path| (*path).to_owned());
    if service.installed.is_none() {
        service
            .diagnostics
            .push("The manager did not report a recognizable unit load state.".into());
    }
}

#[cfg(target_os = "macos")]
fn observe() -> Vec<Service> {
    let mut service = Service::new("launchd", "io.troll.serve");
    let uid = troll_probe::SystemProbe::new().current_uid();
    if let Ok(uid) = uid {
        let domain = format!("gui/{uid}");
        match query("launchctl", &["print", &format!("{domain}/io.troll.serve")]) {
            Ok(text) => {
                service.installed = Some(true);
                service.running = Some(text.lines().any(|line| line.trim() == "state = running"));
                service.state = if service.running == Some(true) {
                    "running"
                } else {
                    "loaded"
                }
                .into();
                service.pid = text
                    .lines()
                    .find_map(|line| line.trim().strip_prefix("pid = ")?.parse::<u32>().ok());
            }
            Err(error) => service.diagnostics.push(error.to_string()),
        }
        match query("launchctl", &["print-disabled", &domain]) {
            Ok(text) => service.auto_start = launchd_enabled(&text),
            Err(error) => service.diagnostics.push(error.to_string()),
        }
        service.runs_as = Some(format!("User {uid}"));
    } else {
        service
            .diagnostics
            .push("Could not identify the launchd user domain.".into());
    }
    if let (Ok(config), Ok(state)) = (platform::config_home(), platform::state_home()) {
        match crate::setup::Unit::for_homes(&config, &state) {
            Ok(unit) => {
                service.definition = Some(unit.path.to_string_lossy().into_owned());
                match unit.path.symlink_metadata() {
                    Ok(meta) if meta.is_file() || meta.is_symlink() => {
                        service.installed = Some(true)
                    }
                    Err(error)
                        if error.kind() == io::ErrorKind::NotFound
                            && service.installed != Some(true) =>
                    {
                        service.installed = Some(false)
                    }
                    Err(error) => service
                        .diagnostics
                        .push(format!("LaunchAgent definition unavailable: {error}")),
                    _ => service
                        .diagnostics
                        .push("LaunchAgent definition is not a regular file or link.".into()),
                }
                if service.auto_start.is_none() && service.installed == Some(true) {
                    if let Some(path) = unit.path.to_str() {
                        if let Ok(value) =
                            query("plutil", &["-extract", "RunAtLoad", "raw", "-o", "-", path])
                        {
                            service.auto_start = match value.trim() {
                                "true" => Some(true),
                                "false" => Some(false),
                                _ => None,
                            };
                        }
                    }
                }
            }
            Err(error) => service.diagnostics.push(error.to_string()),
        }
    }
    if let Some(pid) = service.pid {
        if let Ok(text) = query("ps", &["-p", &pid.to_string(), "-o", "etime="]) {
            service.uptime_seconds = elapsed_time(text.trim());
        }
    }
    service.hosts_this_console = service.pid == Some(std::process::id());
    if let Ok(home) = platform::state_home() {
        let path = home.join("serve.log");
        service.log_source = path.to_string_lossy().into_owned();
        match tail_file(&path) {
            Ok(logs) => service.logs = logs,
            Err(error) => service
                .diagnostics
                .push(format!("Service log unavailable: {error}")),
        }
    }
    vec![service]
}

#[cfg(any(test, target_os = "macos"))]
fn launchd_enabled(text: &str) -> Option<bool> {
    text.lines().find_map(|line| {
        let line = line.trim();
        line.strip_prefix("\"io.troll.serve\" => ")
            .and_then(|value| match value {
                "true" => Some(false),
                "false" => Some(true),
                _ => None,
            })
    })
}

#[cfg(any(test, target_os = "macos"))]
fn elapsed_time(text: &str) -> Option<u64> {
    let (days, clock) = match text.split_once('-') {
        Some((days, clock)) => (days.parse::<u64>().ok()?, clock),
        None => (0, text),
    };
    let parts: Vec<u64> = clock
        .split(':')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let seconds = match parts.as_slice() {
        [h, m, s] if *m < 60 && *s < 60 => {
            h.checked_mul(3600)?.checked_add(m * 60)?.checked_add(*s)?
        }
        [m, s] if *s < 60 => m.checked_mul(60)?.checked_add(*s)?,
        _ => return None,
    };
    days.checked_mul(86400)?.checked_add(seconds)
}

#[cfg(target_os = "windows")]
fn observe() -> Vec<Service> {
    const SCRIPT: &str = r#"
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new()
$task=@{installed=$null;running=$null;auto_start=$null;runs_as=$null;uptime_seconds=$null;diagnostics=@();logs=@()}
try {
  $t=Get-ScheduledTask -TaskPath '\' | Where-Object TaskName -eq 'TrollServe'
  $task.installed=($null -ne $t)
  if($t){
    $task.running=($t.State -eq 'Running')
    $task.auto_start=($t.Settings.Enabled -and @($t.Triggers | Where-Object Enabled).Count -gt 0)
    $task.runs_as=$t.Principal.UserId
    if($task.running){$info=$t | Get-ScheduledTaskInfo; $task.uptime_seconds=[long]([DateTime]::Now-$info.LastRunTime).TotalSeconds}
  }
} catch {$task.diagnostics+=('Task query unavailable: '+$_.Exception.Message)}
try {
  $events=Get-WinEvent -LogName 'Microsoft-Windows-TaskScheduler/Operational' -FilterXPath "*[EventData[Data[@Name='TaskName']='\TrollServe']]" -MaxEvents 80
  $task.logs=@($events | ForEach-Object {$_.TimeCreated.ToString('o')+' '+$_.Message})
} catch {$task.diagnostics+=('Task event log unavailable: '+$_.Exception.Message)}
$service=@{installed=$null;running=$null;auto_start=$null;runs_as=$null;pid=$null;uptime_seconds=$null;diagnostics=@()}
try {
  $s=Get-CimInstance Win32_Service -Filter "Name='Troll'"
  $service.installed=($null -ne $s)
  if($s){
    $service.running=($s.State -eq 'Running'); $service.auto_start=($s.StartMode -eq 'Auto')
    $service.runs_as=$s.StartName; $service.pid=$s.ProcessId; $service.definition=$s.PathName
    if($s.ProcessId -gt 0){$p=Get-Process -Id $s.ProcessId; $service.uptime_seconds=[long]([DateTime]::Now-$p.StartTime).TotalSeconds}
  }
} catch {$service.diagnostics+=('Windows service query unavailable: '+$_.Exception.Message)}
@{task=$task;service=$service} | ConvertTo-Json -Depth 5 -Compress
"#;
    let mut services = vec![
        Service::new("windows-task", "TrollServe"),
        Service::new("windows-service", "Troll"),
    ];
    match query(
        "powershell.exe",
        &[
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            SCRIPT,
        ],
    ) {
        Ok(text) => match serde_json::from_str::<serde_json::Value>(
            text.trim_start_matches('\u{feff}').trim(),
        ) {
            Ok(value) => {
                for (index, key) in ["task", "service"].iter().enumerate() {
                    let item = &value[key];
                    let service = &mut services[index];
                    service.installed = item["installed"].as_bool();
                    service.running = item["running"].as_bool();
                    service.auto_start = item["auto_start"].as_bool();
                    service.runs_as = item["runs_as"].as_str().map(str::to_owned);
                    service.pid = item["pid"]
                        .as_u64()
                        .and_then(|pid| u32::try_from(pid).ok())
                        .filter(|pid| *pid != 0);
                    service.uptime_seconds = item["uptime_seconds"].as_u64();
                    service.definition = item["definition"].as_str().map(str::to_owned);
                    if let Some(logs) = item["logs"].as_array() {
                        service.logs = logs
                            .iter()
                            .filter_map(|line| line.as_str().map(str::to_owned))
                            .take(LOG_LINES)
                            .collect();
                    }
                    if let Some(diagnostics) = item["diagnostics"].as_array() {
                        service.diagnostics = diagnostics
                            .iter()
                            .filter_map(|line| line.as_str().map(str::to_owned))
                            .collect();
                    }
                    // WinSW's service PID is the host, rather than the Troll child.
                    service.state = if service.installed == Some(false) {
                        "not-installed"
                    } else if service.running == Some(true) {
                        "running"
                    } else if service.running == Some(false) {
                        "stopped"
                    } else {
                        "unknown"
                    }
                    .into();
                }
            }
            Err(error) => services.iter_mut().for_each(|service| {
                service
                    .diagnostics
                    .push(format!("Invalid service query response: {error}"))
            }),
        },
        Err(error) => services
            .iter_mut()
            .for_each(|service| service.diagnostics.push(error.to_string())),
    }
    if let Ok(home) = platform::state_home() {
        let path = home.join("TrollService.err.log");
        services[1].log_source = path.to_string_lossy().into_owned();
        match tail_file(&path) {
            Ok(logs) => services[1].logs = logs,
            Err(error) => services[1]
                .diagnostics
                .push(format!("WinSW stderr log unavailable: {error}")),
        }
    }
    services[0].log_source = "Task Scheduler / Microsoft-Windows-TaskScheduler/Operational".into();
    services[0].diagnostics.push("Task logs show scheduler lifecycle events; Task Scheduler does not capture console stderr. Task uptime measures the scheduler's current run.".into());
    services
}

#[cfg(any(test, target_os = "macos", target_os = "windows"))]
fn tail_file(path: &std::path::Path) -> io::Result<Vec<String>> {
    use std::io::{Seek, SeekFrom};
    if !path.symlink_metadata()?.is_file() {
        return Err(io::Error::other("expected a regular log file"));
    }
    let mut file = std::fs::File::open(path)?;
    let length = file.metadata()?.len();
    let start = length.saturating_sub(MAX_QUERY_BYTES);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(MAX_QUERY_BYTES).read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    // If seeking into the middle of a record, omit its incomplete first line.
    let text = if start > 0 {
        text.split_once('\n').map_or("", |(_, rest)| rest)
    } else {
        &text
    };
    Ok(text
        .lines()
        .rev()
        .take(LOG_LINES)
        .map(str::to_owned)
        .collect())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn observe() -> Vec<Service> {
    let mut service = Service::new("unsupported", "Troll");
    service.supported = false;
    service
        .diagnostics
        .push("OS service management is unavailable on this platform.".into());
    vec![service]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn systemd_reports_absence_separately_from_observation_failure() {
        let mut missing = Service::new("systemd", "troll.service");
        apply_systemd(
            &mut missing,
            "LoadState=not-found\nActiveState=inactive\nMainPID=0\nUnitFileState=\n",
        );
        assert_eq!(missing.installed, Some(false));
        assert_eq!(missing.pid, None);
        assert_eq!(missing.auto_start, None);
        let mut unknown = Service::new("systemd", "troll.service");
        apply_systemd(&mut unknown, "");
        assert_eq!(unknown.installed, None);
        assert!(!unknown.diagnostics.is_empty());
    }

    #[test]
    fn systemd_distinguishes_running_unit_from_console_process() {
        let mut service = Service::new("systemd", "troll.service");
        apply_systemd(
            &mut service,
            &format!(
                "LoadState=loaded\nActiveState=active\nUnitFileState=enabled\nMainPID={}\nFragmentPath=/config/systemd/user/troll.service\n",
                std::process::id()
            ),
        );
        assert_eq!(service.running, Some(true));
        assert_eq!(service.auto_start, Some(true));
        assert!(service.hosts_this_console);
        assert_eq!(
            service.definition.as_deref(),
            Some("/config/systemd/user/troll.service")
        );
    }

    #[test]
    fn systemd_linked_units_are_not_enabled_and_aliases_are_unknown() {
        for (state, expected) in [
            ("linked", Some(false)),
            ("linked-runtime", Some(false)),
            ("alias", None),
            ("static", None),
            ("indirect", None),
        ] {
            let mut service = Service::new("systemd", "troll.service");
            apply_systemd(
                &mut service,
                &format!("LoadState=loaded\nUnitFileState={state}\n"),
            );
            assert_eq!(service.auto_start, expected, "{state}");
        }
    }

    #[tokio::test]
    async fn malformed_plan_bodies_use_the_api_error_envelope() {
        use axum::{
            body::{Body, to_bytes},
            extract::{FromRequest, Request},
        };
        for body in [
            "{",
            "[]",
            "[\"start\"]",
            "{\"action\":\"start\",\"extra\":true}",
            "{\"action\":\"stop\",\"action\":\"start\"}",
        ] {
            let request = Request::builder()
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap();
            let decoded = Json::<JsonObject<PlanRequest>>::from_request(request, &()).await;
            let response = match plan(decoded).await {
                Err(error) => error.into_response(),
                Ok(_) => panic!("malformed body accepted"),
            };
            assert_eq!(response.status(), StatusCode::BAD_REQUEST);
            let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
            let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(value["schema"], SCHEMA);
            assert_eq!(value["error"]["kind"], "InvalidRequest");
            assert_eq!(value["error"]["message"], "invalid JSON request body");
        }
    }

    #[test]
    fn parses_macos_elapsed_and_disabled_service_states_without_guessing() {
        assert_eq!(elapsed_time("2-03:04:05"), Some(183845));
        assert_eq!(elapsed_time("04:05"), Some(245));
        assert_eq!(elapsed_time("3:99:00"), None);
        assert_eq!(elapsed_time("18446744073709551615-00:00:00"), None);
        assert_eq!(
            launchd_enabled("  \"io.troll.serve\" => true\n"),
            Some(false)
        );
        assert_eq!(
            launchd_enabled("  \"io.troll.serve\" => false\n"),
            Some(true)
        );
        assert_eq!(launchd_enabled("{}"), None);
    }

    #[test]
    fn log_tail_is_bounded_and_preserves_source_contents() {
        let dir = crate::test_support::TempDir::new();
        let path = dir.path().join("serve.log");
        let text = (0..100)
            .map(|index| format!("event {index}\n"))
            .collect::<String>();
        std::fs::write(&path, &text).unwrap();
        let logs = tail_file(&path).unwrap();
        assert_eq!(logs.len(), LOG_LINES);
        assert_eq!(logs.first().map(String::as_str), Some("event 99"));
        assert_eq!(logs.last().map(String::as_str), Some("event 20"));
        assert_eq!(std::fs::read_to_string(path).unwrap(), text);
    }
}
