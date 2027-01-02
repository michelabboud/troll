//! Restart only the named registration that owned this installation at preflight.
//! The OS manager owns process lifecycle. No application PID receives a signal.
use crate::{
    commands::Context,
    platform,
    serve::status::{FILE_NAME, ServiceStatus},
};
use std::{
    cell::Cell,
    fs,
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use troll_core::Protocol;
use troll_probe::ListenerProbe;

#[derive(Debug, PartialEq)]
struct Registration {
    manager: String,
    program: PathBuf,
    identity: String,
    pid: Option<u32>,
}
impl Registration {
    fn matches(&self, other: &Self) -> bool {
        self.manager == other.manager
            && self.program == other.program
            && self.identity == other.identity
    }
}

pub(super) struct Service {
    initial: Registration,
    state: PathBuf,
    registry: PathBuf,
    port: u16,
    attempted: Cell<bool>,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn status(state: &Path) -> Result<Option<ServiceStatus>, String> {
    ServiceStatus::read(&state.join(FILE_NAME)).map_err(err)
}

// An unverified lock owner may be starting up or may have lost its metadata.
// Never assume such a service is stopped or request a manager action for it.
fn inactive(state: &Path) -> Result<Option<Service>, String> {
    let path = state.join("serve.lock");
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() => {}
        _ => return Err("Cannot verify Troll's service lock".into()),
    }
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(err)?;
    file.try_lock()
        .map_err(|_| "Troll service is busy but its identity is unknown")?;
    Ok(None)
}

pub(super) fn detect(exe: &Path) -> Result<Option<Service>, String> {
    let state = platform::state_home().map_err(err)?;
    let Some(info) = status(&state)? else {
        return inactive(&state);
    };
    let probe = platform::proc_probe();
    let Some(port) = info.live_port(&probe).map_err(err)? else {
        return inactive(&state);
    };
    let context = Context::load().map_err(err)?;
    let registry = context.config.registry_home;
    if info.matches_registry(&registry) != Some(true) || context.config.service_port != Some(port) {
        return Err(
            "The running server has a different or unknown registry or configured port".into(),
        );
    }
    let initial = registration(Some(info.pid()), exe)?;
    if initial
        .program
        .components()
        .any(|part| part.as_os_str() == "Cellar")
    {
        return Err("The service pins a Homebrew keg. Register it through the stable opt/troll/bin/troll path before upgrading".into());
    }
    if initial.pid != Some(info.pid())
        || initial.program.canonicalize().map_err(err)? != exe.canonicalize().map_err(err)?
    {
        return Err("Running Troll is not the managed installation selected for upgrade".into());
    }
    verify_listener(info.pid(), port, exe)?;
    let service = Service {
        initial,
        state,
        registry,
        port,
        attempted: Cell::new(false),
    };
    service.healthy(env!("CARGO_PKG_VERSION"))?;
    Ok(Some(service))
}

fn verify_listener(pid: u32, port: u16, exe: &Path) -> Result<(), String> {
    let listeners = platform::proc_probe().report().map_err(err)?.listeners;
    let mut local = listeners
        .iter()
        .filter(|l| l.port == port && l.protocol == Protocol::Tcp && l.addr == Ipv4Addr::LOCALHOST);
    let listener = local.next().ok_or("Missing Troll loopback listener")?;
    if local.next().is_some() || listener.owners.len() != 1 || listener.owners[0].pid != pid {
        return Err("Troll listener ownership is ambiguous".into());
    }
    let owner = listener.owners[0]
        .exe
        .as_ref()
        .ok_or("Unknown listener executable")?;
    if owner.canonicalize().map_err(err)? != exe.canonicalize().map_err(err)? {
        return Err("Troll listener belongs to another executable".into());
    }
    Ok(())
}

impl Service {
    pub(super) fn restart(&self, expected_version: &str) -> Result<(), String> {
        let old = status(&self.state)?;
        let live = match old {
            Some(s) if s.live_port(&platform::proc_probe()).map_err(err)?.is_some() => {
                if s.matches_registry(&self.registry) != Some(true) {
                    return Err("Service registry changed during upgrade".into());
                }
                Some(s.pid())
            }
            _ => None,
        };
        let now = registration(live, &self.initial.program)?;
        if !self.initial.matches(&now)
            || live != now.pid
            || (!self.attempted.get() && live != self.initial.pid)
        {
            return Err("Service identity changed during upgrade. Refusing to restart".into());
        }
        self.attempted.set(true);
        restart_manager(&now)?;
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            match self.healthy(expected_version) {
                Ok(pid) if Some(pid) != live => return Ok(()),
                Ok(_) if Instant::now() >= deadline => {
                    return Err("Manager did not replace the previous process".into());
                }
                Err(e) if Instant::now() >= deadline => {
                    return Err(format!("Troll failed its restart health check: {e}"));
                }
                _ => thread::sleep(Duration::from_millis(250)),
            }
        }
    }

    fn healthy(&self, expected: &str) -> Result<u32, String> {
        let info = status(&self.state)?.ok_or("Missing service status")?;
        if info.live_port(&platform::proc_probe()).map_err(err)? != Some(self.port)
            || info.matches_registry(&self.registry) != Some(true)
        {
            return Err("Unexpected registry, process or listener port".into());
        }
        let now = registration(Some(info.pid()), &self.initial.program)?;
        if !now.matches(&self.initial) || now.pid != Some(info.pid()) {
            return Err("Manager does not own this process".into());
        }
        verify_listener(info.pid(), self.port, &now.program)?;
        let json: serde_json::Value =
            serde_json::from_str(&get(self.port, "/healthz")?).map_err(err)?;
        if json["schema"] != 1 || json["status"] != "ok" {
            return Err("Bad health response".into());
        }
        if !get(self.port, "/")?.contains(&format!(">v{}</span>", expected.trim_start_matches('v')))
        {
            return Err(format!("Dashboard did not advertise Troll {expected}"));
        }
        Ok(info.pid())
    }
}

// Read only the local service, never follow redirects or log dashboard bytes.
fn get(port: u16, path: &str) -> Result<String, String> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let timeout = Duration::from_secs(2);
    let mut socket = TcpStream::connect_timeout(&addr, timeout).map_err(err)?;
    socket.set_write_timeout(Some(timeout)).map_err(err)?;
    write!(
        socket,
        "GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
    )
    .map_err(err)?;
    let end = Instant::now() + timeout;
    let mut bytes = Vec::new();
    let mut buf = [0; 4096];
    loop {
        socket
            .set_read_timeout(Some(end.saturating_duration_since(Instant::now())))
            .map_err(err)?;
        let n = socket.read(&mut buf).map_err(err)?;
        if n == 0 {
            break;
        }
        if bytes.len() + n > 256 * 1024 {
            return Err("Unexpectedly large health response".into());
        }
        bytes.extend_from_slice(&buf[..n]);
    }
    let text = String::from_utf8(bytes).map_err(err)?;
    let (headers, body) = text
        .split_once("\r\n\r\n")
        .ok_or("Malformed HTTP response")?;
    if !headers.starts_with("HTTP/1.1 200 ") {
        return Err("Service check did not return HTTP 200".into());
    }
    Ok(body.to_owned())
}

fn run(cmd: &mut Command) -> Result<String, String> {
    let output = cmd.stdin(Stdio::null()).output().map_err(err)?;
    if !output.status.success() {
        return Err(format!(
            "Troll service manager operation failed ({})",
            output.status
        ));
    }
    String::from_utf8(output.stdout).map_err(err)
}

#[cfg(target_os = "linux")]
fn systemctl() -> Result<Command, String> {
    let mut cmd = Command::new("/usr/bin/systemctl");
    cmd.arg("--user");
    if std::env::var_os("XDG_RUNTIME_DIR").is_none() {
        let uid = platform::proc_probe().current_uid().map_err(err)?;
        cmd.env("XDG_RUNTIME_DIR", format!("/run/user/{uid}"));
    }
    Ok(cmd)
}

#[cfg(target_os = "linux")]
fn registration(_: Option<u32>, _: &Path) -> Result<Registration, String> {
    #[cfg(test)]
    if let Some(record) = managed_fixture::record() {
        return Ok(record);
    }
    let text = run(systemctl()?.args([
        "show",
        "troll.service",
        "--no-pager",
        "-p",
        "MainPID,ExecStart,FragmentPath,DropInPaths,NeedDaemonReload",
    ]))?;
    parse_unit(&text)
}

#[cfg(any(test, target_os = "linux"))]
fn parse_unit(text: &str) -> Result<Registration, String> {
    let field = |key: &str| {
        text.lines()
            .find_map(|s| s.strip_prefix(key))
            .ok_or("Incomplete systemd unit identity")
    };
    let cmd = field("ExecStart=")?;
    let program = cmd
        .strip_prefix("{ path=")
        .and_then(|s| s.split_once(" ; argv[]="))
        .ok_or("Unrecognized systemd ExecStart")?;
    if program.0.is_empty()
        || !program.1.starts_with(&format!("{} serve ;", program.0))
        || cmd.matches("{ path=").count() != 1
        || field("NeedDaemonReload=")? != "no"
        || !field("DropInPaths=")?.is_empty()
    {
        return Err(
            "Troll user unit changed or has custom commands. Review it before upgrading".into(),
        );
    }
    let pid = field("MainPID=")?.parse::<u32>().map_err(err)?;
    Ok(Registration {
        manager: "systemd".into(),
        program: program.0.into(),
        identity: field("FragmentPath=")?.into(),
        pid: (pid != 0).then_some(pid),
    })
}

#[cfg(target_os = "linux")]
fn restart_manager(_: &Registration) -> Result<(), String> {
    #[cfg(test)]
    if managed_fixture::restart() {
        return Ok(());
    }
    run(systemctl()?.args(["restart", "troll.service"])).map(|_| ())
}

#[cfg(target_os = "macos")]
fn registration(_: Option<u32>, _: &Path) -> Result<Registration, String> {
    let uid = platform::proc_probe().current_uid().map_err(err)?;
    let manager = format!("gui/{uid}/io.troll.serve");
    let text = run(Command::new("/bin/launchctl").args(["print", &manager]))?;
    let field = |key: &str| text.lines().find_map(|s| s.trim().strip_prefix(key));
    let program = field("program = ").ok_or("Missing launchd executable")?;
    let pid = field("pid = ")
        .map(str::parse::<u32>)
        .transpose()
        .map_err(err)?;
    let identity = field("path = ")
        .ok_or("Missing LaunchAgent definition")?
        .to_owned();
    let mut args = text
        .lines()
        .map(str::trim)
        .skip_while(|s| *s != "arguments = {")
        .skip(1);
    if args.next() != Some(program) || args.next() != Some("serve") || args.next() != Some("}") {
        return Err("Unexpected Troll LaunchAgent arguments".into());
    }
    Ok(Registration {
        manager,
        program: program.into(),
        identity,
        pid,
    })
}

#[cfg(target_os = "macos")]
fn restart_manager(now: &Registration) -> Result<(), String> {
    run(Command::new("/bin/launchctl").args(["kickstart", "-k", &now.manager])).map(|_| ())
}

#[cfg(target_os = "windows")]
fn powershell() -> Result<Command, String> {
    let root = std::env::var_os("SystemRoot").ok_or("Missing SystemRoot")?;
    let mut cmd =
        Command::new(PathBuf::from(root).join("System32/WindowsPowerShell/v1.0/powershell.exe"));
    cmd.args(["-NoLogo", "-NonInteractive", "-NoProfile", "-Command"]);
    Ok(cmd)
}

// The scheduled action can be the original direct command or the pinned
// PowerShell launcher generated by setup. Never evaluate task arguments.
#[cfg(target_os = "windows")]
fn registration(pid: Option<u32>, exe: &Path) -> Result<Registration, String> {
    let config = platform::config_home().map_err(err)?;
    let state = platform::state_home().map_err(err)?;
    let result=run(powershell()?
        .env("UPGRADE_TROLL_PID",pid.unwrap_or_default().to_string())
        .env("UPGRADE_TROLL_EXE",exe)
        .env("UPGRADE_TROLL_CONFIG",&config)
        .env("UPGRADE_TROLL_STATE",&state)
        .arg(r#"
$ErrorActionPreference='Stop'
$target=[int]$env:UPGRADE_TROLL_PID
$exe=$env:UPGRADE_TROLL_EXE -replace '^\\\\\?\\',''
$svc=Get-CimInstance Win32_Service -Filter "Name='Troll'"
$task=Get-ScheduledTask -TaskPath '\' -TaskName TrollServe -ErrorAction SilentlyContinue
if($target){$child=Get-CimInstance Win32_Process -Filter "ProcessId=$target";if(!$child){exit 1}}
if($svc -and $task){exit 1}
if($svc){
 $wrapper=Join-Path $env:UPGRADE_TROLL_CONFIG 'windows-service\TrollService.exe'
 if($svc.PathName.Trim('"') -ne $wrapper){exit 1}
 $xmlPath=[IO.Path]::ChangeExtension($wrapper,'xml')
 [xml]$xml=Get-Content -LiteralPath $xmlPath -Raw -Encoding UTF8
 if($xml.service.executable -ne $exe -or $xml.service.arguments -ne 'serve'){exit 1}
 if($target){if(!$svc.ProcessId -or $svc.ProcessId -ne $child.ParentProcessId){exit 1}}
 elseif($svc.State -ne 'Stopped'){exit 1}
 'service:'+(Get-FileHash -LiteralPath $xmlPath).Hash
}elseif($task){
 $a=$task.Actions[0]
 if($task.Actions.Count -ne 1){exit 1}
 $owner=$target
 if($a.Execute -eq $exe -and $a.Arguments -eq 'serve'){}
 elseif($a.Execute -eq (Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe') -and $a.Arguments -match '^-NoLogo -NoProfile -NonInteractive -EncodedCommand ([a-zA-Z0-9+/=]+)$'){
   $decoded=[Text.Encoding]::Unicode.GetString([Convert]::FromBase64String($Matches[1]))
   function quotePath($s){"'"+$s.Replace("'","''")+"'"}
   $expected='$env:XDG_CONFIG_HOME='+(quotePath (Split-Path $env:UPGRADE_TROLL_CONFIG))+'; $env:XDG_STATE_HOME='+(quotePath (Split-Path $env:UPGRADE_TROLL_STATE))+'; & '+(quotePath $exe)+' serve; exit $LASTEXITCODE'
   if($decoded -ne $expected){exit 1}
   if($target){$owner=$child.ParentProcessId}
 }else{exit 1}
 if($target){
   $scheduler=New-Object -ComObject Schedule.Service
   $scheduler.Connect()
   $instances=$scheduler.GetFolder('\').GetTask('TrollServe').GetInstances(0)
   if($instances.Count -ne 1 -or $instances.Item(1).EnginePID -ne $owner){exit 1}
 }elseif($task.State -ne 'Ready'){exit 1}
 'task:'+([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($a.Execute+'|'+$a.Arguments)))
}else{exit 1}
"#))?;
    let (manager, identity) = result
        .trim()
        .split_once(':')
        .ok_or("Invalid service registration")?;
    if !matches!(manager, "task" | "service") {
        return Err("Unknown Windows registration".into());
    }
    Ok(Registration {
        manager: manager.into(),
        identity: identity.into(),
        program: exe.into(),
        pid,
    })
}

#[cfg(target_os = "windows")]
fn restart_manager(now: &Registration) -> Result<(), String> {
    let script = match (now.manager.as_str(), now.pid.is_some()) {
        ("service", true) => "Restart-Service -Name Troll -ErrorAction Stop",
        ("service", false) => "Start-Service -Name Troll -ErrorAction Stop",
        ("task", true) => {
            r#"$ErrorActionPreference='Stop'; Stop-ScheduledTask -TaskPath '\' -TaskName TrollServe; for($i=0;$i -lt 50;$i++){if((Get-ScheduledTask -TaskPath '\' -TaskName TrollServe).State -eq 'Ready'){Start-ScheduledTask -TaskPath '\' -TaskName TrollServe; exit 0}; Start-Sleep -Milliseconds 200};exit 1"#
        }
        ("task", false) => {
            r#"Start-ScheduledTask -TaskPath '\' -TaskName TrollServe -ErrorAction Stop"#
        }
        _ => return Err("Unknown service manager".into()),
    };
    run(powershell()?.arg(script)).map(|_| ())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn registration(_: Option<u32>, _: &Path) -> Result<Registration, String> {
    Err("Unsupported manager".into())
}
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn restart_manager(_: &Registration) -> Result<(), String> {
    Err("Unsupported manager".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    const UNIT: &str = "ExecStart={ path=/opt/troll ; argv[]=/opt/troll serve ; ignore_errors=no ; }\nMainPID=129\nFragmentPath=/user/troll.service\nDropInPaths=\nNeedDaemonReload=no";
    #[test]
    fn restart_requires_same_manager_and_registration_but_new_pid() {
        let original = parse_unit(UNIT).unwrap();
        assert_eq!(original.pid, Some(129));
        let restarted = parse_unit(&UNIT.replace("129", "201")).unwrap();
        assert!(original.matches(&restarted));
        assert_ne!(original.pid, restarted.pid);
        assert!(!original.matches(&parse_unit(&UNIT.replace("/opt", "/tmp")).unwrap()));
        assert!(!original.matches(&parse_unit(&UNIT.replace("/user", "/else")).unwrap()));
    }
    #[test]
    fn refuse_uncertain_unit_or_custom_commands() {
        for text in [
            UNIT.replace("serve ;", "serve --port 0 ;"),
            UNIT.replace("DropInPaths=", "DropInPaths=/user/conf"),
            UNIT.replace("Reload=no", "Reload=yes"),
            UNIT.replace("129", "unknown"),
            UNIT.replace("argv[]=/opt", "argv[]=/else"),
        ] {
            assert!(parse_unit(&text).is_err())
        }
    }
    #[test]
    fn lock_without_live_status_cannot_be_assumed_stopped() {
        let fixture = crate::test_support::TempDir::new();
        let dir = fixture.path();
        assert!(inactive(dir).unwrap().is_none());
        let file = fs::File::create(dir.join("serve.lock")).unwrap();
        file.try_lock().unwrap();
        assert!(inactive(dir).is_err());
        // A concurrent fork may retain the open file description until
        // exec. End this fixture's lock explicitly before probing again.
        file.unlock().unwrap();
        drop(file);
        assert!(inactive(dir).unwrap().is_none());
    }
    #[test]
    fn health_read_uses_loopback_and_rejects_redirects() {
        for status in ["200 OK", "302 Found"] {
            let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let server = thread::spawn(move || {
                let (mut conn, _) = listener.accept().unwrap();
                let expected = format!(
                    "GET /healthz HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
                );
                let mut request = vec![0; expected.len()];
                conn.read_exact(&mut request).unwrap();
                assert_eq!(request, expected.as_bytes());
                write!(conn, "HTTP/1.1 {status}\r\nConnection: close\r\n\r\nok").unwrap()
            });
            assert_eq!(get(port, "/healthz").is_ok(), status == "200 OK");
            server.join().unwrap();
        }
    }
}

// The fixture uses the actual HTTP server, OS listener ownership, status and
// registry checks. Only the manager is substituted, in the test build.
#[cfg(all(test, target_os = "linux"))]
mod managed_fixture {
    use super::*;
    use std::{cell::RefCell, env, process::Child};
    const TEST: &str = "upgrade::service::managed_fixture::managed_upgrade";
    const ROLE: &str = "TROLL_UPGRADE_SUBTEST_ROLE";
    struct Manager(Child);
    impl Manager {
        fn start() -> Self {
            let mut cmd = harness("serve");
            let mut manager = Self(cmd.stdin(Stdio::piped()).spawn().unwrap());
            let deadline = Instant::now() + Duration::from_secs(15);
            loop {
                assert!(
                    manager.0.try_wait().unwrap().is_none(),
                    "test server exited"
                );
                let current = status(&platform::state_home().unwrap()).unwrap();
                if current.is_some_and(|s| s.pid() == manager.0.id()) {
                    break;
                }
                assert!(Instant::now() < deadline, "test server timed out");
                thread::sleep(Duration::from_millis(30));
            }
            manager
        }
    }
    impl Drop for Manager {
        fn drop(&mut self) {
            // This child is a filtered unit-test harness created by start().
            drop(self.0.stdin.take());
            let _ = self.0.wait();
        }
    }

    thread_local! {static MANAGER:RefCell<Option<Manager>>=const{RefCell::new(None)};}

    pub(super) fn record() -> Option<Registration> {
        MANAGER.with_borrow(|m| {
            m.as_ref().map(|m| Registration {
                manager: "fixture".into(),
                program: env::current_exe().unwrap(),
                identity: "fixture".into(),
                pid: Some(m.0.id()),
            })
        })
    }
    pub(super) fn restart() -> bool {
        MANAGER.with_borrow_mut(|m| {
            if m.is_none() {
                return false;
            }
            drop(m.take());
            *m = Some(Manager::start());
            true
        })
    }
    fn harness(role: &str) -> Command {
        let mut cmd = Command::new(env::current_exe().unwrap());
        cmd.args(["--exact", TEST, "--nocapture"])
            .env(ROLE, role)
            .env_remove("TROLL_TEST_PROC_ROOT")
            .env_remove("TROLL_TEST_SERVICE_LOCK_RETRY")
            .stdout(Stdio::null());
        cmd
    }
    #[test]
    fn managed_upgrade() {
        match env::var(ROLE).as_deref() {
            Ok("serve") => {
                // The test server exits when its fixture manager closes the pipe.
                thread::spawn(|| {
                    let _ = std::io::stdin().read_exact(&mut [0u8]);
                    std::process::exit(0);
                });
                crate::serve::run(None, Ipv4Addr::LOCALHOST.into(), true, false).unwrap()
            }
            Ok("coordinator") => {
                MANAGER.set(Some(Manager::start()));
                let original = record().unwrap().pid.unwrap();
                let service = detect(&env::current_exe().unwrap()).unwrap().unwrap();
                assert_eq!(service.initial.pid, Some(original));
                assert!(service.healthy("999.999.999").is_err());
                service.restart(env!("CARGO_PKG_VERSION")).unwrap();
                assert_ne!(record().unwrap().pid, Some(original));
                MANAGER.set(None);
            }
            _ => {
                let fixture = crate::test_support::TempDir::new();
                let config = fixture.path().join("config/troll");
                fs::create_dir_all(&config).unwrap();
                let socket = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                let port = socket.local_addr().unwrap().port();
                fs::write(
                    config.join("config.toml"),
                    format!("service_port = {port}\n"),
                )
                .unwrap();
                drop(socket);
                let result = harness("coordinator")
                    .env("HOME", fixture.path())
                    .env("XDG_CONFIG_HOME", fixture.path().join("config"))
                    .env("XDG_STATE_HOME", fixture.path().join("state"))
                    .status()
                    .unwrap();
                assert!(result.success(), "managed restart fixture failed");
            }
        }
    }
}
