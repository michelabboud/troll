use std::{
    env,
    ffi::{OsStr, OsString},
    future::ready,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{self, Child, Command, ExitStatus},
    time::Duration,
};

use serde::Serialize;
use troll_core::{Lease, LeaseRequest, Store, SystemClock};

use crate::{
    error::CliError,
    output::{SCHEMA, stderr_json, timestamp},
    platform::{self, StopSignal},
};

use super::{Context, registry::holder};

// Defaults must fit the persisted registry's project and purpose fields.
const MAX_PROJECT_CHARS: usize = 64;
const MAX_PURPOSE_CHARS: usize = 120;
const UNKNOWN_NAME: &str = "unknown";
const SPAWN_FAILURE: i32 = 127;
const SIGNAL_EXIT_OFFSET: i32 = 128;
#[cfg(unix)]
const CHILD_POLL_INTERVAL: Duration = Duration::from_secs(1);
#[cfg(not(unix))]
const CHILD_POLL_INTERVAL: Duration = Duration::from_millis(50);

pub(super) fn run(
    context: &Context,
    project: Option<String>,
    purpose: Option<String>,
    arguments: &[OsString],
    json: bool,
) -> Result<i32, CliError> {
    let (program, args) = arguments.split_first().expect("clap requires a command");
    let project = match project {
        Some(project) => project,
        None => {
            let cwd = env::current_dir()
                .map_err(|error| CliError::WithSetup("read the working directory", error))?;
            default_project(&cwd, env::var_os("GIT_CEILING_DIRECTORIES").as_deref())
        }
    };
    let purpose = purpose.unwrap_or_else(|| default_purpose(Path::new(program)));
    let probe = platform::probe()?;
    context.ensure_registry_home()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| CliError::WithSetup("start the child supervisor", error))?;

    runtime.block_on(async {
        // Catch startup cancellation while acquiring the lease.
        let mut signals = Signals::install()
            .map_err(|error| CliError::WithSetup("install child supervision handlers", error))?;
        let lease = troll_core::lease(
            &context.store,
            &context.config.policy,
            &probe,
            &SystemClock,
            LeaseRequest {
                project,
                purpose,
                holder: holder(),
                holder_pid: Some(process::id()),
                duration: None,
                bind: None,
            },
        );
        let cancelled = signals.pending_stop().await;
        let lease = match lease {
            Ok(lease) => lease,
            Err(error) => {
                let Some(received) = cancelled else {
                    return Err(error.into());
                };
                let signal = received.name();
                let exit_code = SIGNAL_EXIT_OFFSET + received.number();
                let error = CliError::from(error).to_string();
                report(
                    json,
                    Event::StartupCancelled {
                        signal,
                        exit_code,
                        error: &error,
                    },
                    format_args!(
                        "Startup cancelled by {signal}. Lease allocation reported: {error}"
                    ),
                );
                return Ok(exit_code);
            }
        };

        let port = lease.port.to_string();
        // Keep the std child handle from spawn onwards. Inherited stdio needs
        // no async driver setup that could fail after starting the process.
        let mut command = Command::new(program);
        command
            .args(args)
            .env("PORT", &port)
            .env("TROLL_PORT", &port);
        let cancelled = match cancelled {
            Some(received) => Some(received),
            None => signals.pending_stop().await,
        };
        let (status, mut exit_code, error) = if let Some(received) = cancelled {
            (
                None,
                SIGNAL_EXIT_OFFSET + received.number(),
                Some(format!("Startup cancelled by {}.", received.name())),
            )
        } else {
            match command.spawn() {
                Ok(mut child) => {
                    report(
                        json,
                        Event::Started { lease: &lease },
                        format_args!("Leased port {} for {}.", lease.port, lease.project),
                    );
                    match wait_for_child(&mut child, async || signals.next().await, json).await {
                        Ok(status) => {
                            let status = ChildStatus::from(status);
                            (Some(status), status.shell_code(), None)
                        }
                        Err(error) => (
                            None,
                            1,
                            Some(format!("could not wait for {program:?}: {error}")),
                        ),
                    }
                }
                Err(error) => (
                    None,
                    SPAWN_FAILURE,
                    Some(format!("could not start {program:?}: {error}")),
                ),
            }
        };

        let release = match release_lease(&context.store, &lease) {
            Ok(true) => Release::Released,
            Ok(false) => Release::AlreadyAbsent,
            Err(error) => {
                if exit_code == 0 {
                    exit_code = 1;
                }
                Release::Failed {
                    message: error.to_string(),
                    lease: &lease,
                }
            }
        };
        report_finished(
            json,
            lease.port,
            status,
            exit_code,
            error.as_deref(),
            release,
        );
        Ok(exit_code)
    })
}

fn default_project(cwd: &Path, ceiling_directories: Option<&OsStr>) -> String {
    let root = git_project_root(cwd, ceiling_directories).unwrap_or(cwd);
    let Some(name) = root.file_name() else {
        return UNKNOWN_NAME.into();
    };
    name.to_string_lossy()
        .chars()
        .take(MAX_PROJECT_CHARS)
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-') {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

fn git_project_root<'a>(cwd: &'a Path, ceiling_directories: Option<&OsStr>) -> Option<&'a Path> {
    if troll_probe::is_git_top_level(cwd) {
        return Some(cwd);
    }
    let ceilings = git_ceilings(ceiling_directories);
    // A ceiling only stops discovery when it is a strict ancestor.
    // Compare the written paths literally; Path equality normalizes `.`.
    cwd.ancestors()
        .skip(1)
        .take_while(|path| {
            !ceilings
                .iter()
                .any(|ceiling| ceiling.as_os_str() == path.as_os_str())
        })
        .find(|path| troll_probe::is_git_top_level(path))
}

fn git_ceilings(value: Option<&OsStr>) -> Vec<PathBuf> {
    let mut resolve = true;
    value
        .into_iter()
        .flat_map(env::split_paths)
        .filter_map(|path| {
            if path.as_os_str().is_empty() {
                // Git uses an empty path list entry to mark the rest as resolved.
                resolve = false;
                return None;
            }
            if !path.is_absolute() {
                return None;
            }
            if resolve {
                path.canonicalize().ok()
            } else {
                Some(path)
            }
        })
        .collect()
}

fn default_purpose(program: &Path) -> String {
    program
        .file_name()
        .filter(|name| !name.is_empty())
        .map_or_else(
            || UNKNOWN_NAME.into(),
            |name| {
                name.to_string_lossy()
                    .chars()
                    .take(MAX_PURPOSE_CHARS)
                    .map(|ch| if ch.is_control() { ' ' } else { ch })
                    .collect()
            },
        )
}

fn release_lease(store: &Store, lease: &Lease) -> Result<bool, CliError> {
    Ok(store.update::<_, troll_core::OperationError>(|registry| {
        // Keep renewals of this lease eligible for cleanup. A manual release
        // and reallocation can put a different entry on the very same port.
        let Some(index) = registry.lease.iter().position(|entry| {
            entry.port == lease.port
                && entry.bind == lease.bind
                && entry.holder == lease.holder
                && entry.holder_pid == lease.holder_pid
                && entry.leased_at == lease.leased_at
        }) else {
            return Ok(false);
        };
        registry.lease.remove(index);
        Ok(true)
    })?)
}

async fn wait_for_child(
    child: &mut Child,
    mut next_signal: impl AsyncFnMut() -> Option<StopSignal>,
    json: bool,
) -> io::Result<ExitStatus> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        let received = tokio::select! {
            signal = next_signal() => signal,
            // SIGCHLD can be missed or blocked by the launcher.
            () = tokio::time::sleep(CHILD_POLL_INTERVAL) => None,
        };
        if let Some(received) = received
            && let Err(error) = platform::forward_stop_signal_to_own_child(child, received)
            && error.kind() != io::ErrorKind::Unsupported
        {
            let signal = received.name();
            let message = error.to_string();
            report(
                json,
                Event::SignalForwardFailed {
                    signal,
                    message: &message,
                },
                format_args!("Could not forward {signal} to the child: {message}"),
            );
        }
    }
}

struct Signals {
    #[cfg(unix)]
    child: tokio::signal::unix::Signal,
    #[cfg(windows)]
    ctrl_break: tokio::signal::windows::CtrlBreak,
    stop: StopSignals,
}

impl Signals {
    fn install() -> io::Result<Self> {
        Ok(Self {
            #[cfg(unix)]
            child: tokio::signal::unix::signal(tokio::signal::unix::SignalKind::child())?,
            #[cfg(windows)]
            ctrl_break: tokio::signal::windows::ctrl_break()?,
            stop: StopSignals::install()?,
        })
    }

    async fn pending_stop(&mut self) -> Option<StopSignal> {
        // On this current-thread runtime, a standalone yield lets the driver
        // publish OS signals queued during synchronous allocation or setup.
        tokio::task::yield_now().await;
        tokio::select! {
            biased;
            signal = self.stop.next() => Some(signal),
            () = ready(()) => None,
        }
    }

    async fn next(&mut self) -> Option<StopSignal> {
        #[cfg(unix)]
        let wake = self.child.recv();
        #[cfg(windows)]
        let wake = self.ctrl_break.recv();
        #[cfg(not(any(unix, windows)))]
        let wake = std::future::pending::<()>();

        tokio::select! {
            _ = wake => None,
            signal = self.stop.next() => Some(signal),
        }
    }
}

#[cfg(unix)]
struct StopSignals {
    interrupt: tokio::signal::unix::Signal,
    terminate: tokio::signal::unix::Signal,
    hangup: tokio::signal::unix::Signal,
}

#[cfg(unix)]
impl StopSignals {
    fn install() -> io::Result<Self> {
        use tokio::signal::unix::{SignalKind, signal};

        Ok(Self {
            interrupt: signal(SignalKind::interrupt())?,
            terminate: signal(SignalKind::terminate())?,
            hangup: signal(SignalKind::hangup())?,
        })
    }

    async fn next(&mut self) -> StopSignal {
        tokio::select! {
            Some(()) = self.interrupt.recv() => StopSignal::Interrupt,
            Some(()) = self.terminate.recv() => StopSignal::Terminate,
            Some(()) = self.hangup.recv() => StopSignal::Hangup,
        }
    }
}

#[cfg(not(unix))]
struct StopSignals {
    #[cfg(windows)]
    interrupt: tokio::signal::windows::CtrlC,
}

#[cfg(not(unix))]
impl StopSignals {
    fn install() -> io::Result<Self> {
        Ok(Self {
            #[cfg(windows)]
            interrupt: tokio::signal::windows::ctrl_c()?,
        })
    }

    async fn next(&mut self) -> StopSignal {
        #[cfg(windows)]
        {
            self.interrupt.recv().await;
            StopSignal::Interrupt
        }
        #[cfg(not(windows))]
        std::future::pending().await
    }
}

#[derive(Clone, Copy, Serialize)]
struct ChildStatus {
    exit_code: Option<i32>,
    signal: Option<i32>,
}

impl From<ExitStatus> for ChildStatus {
    fn from(status: ExitStatus) -> Self {
        #[cfg(unix)]
        use std::os::unix::process::ExitStatusExt;

        Self {
            exit_code: status.code(),
            #[cfg(unix)]
            signal: status.signal(),
            #[cfg(not(unix))]
            signal: None,
        }
    }
}

impl ChildStatus {
    fn shell_code(self) -> i32 {
        self.exit_code
            .or_else(|| self.signal.map(|signal| SIGNAL_EXIT_OFFSET + signal))
            .unwrap_or(1)
    }
}

#[derive(Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
enum Release<'a> {
    Released,
    AlreadyAbsent,
    Failed { message: String, lease: &'a Lease },
}

#[derive(Serialize)]
struct Diagnostic<'a> {
    schema: u32,
    #[serde(flatten)]
    event: Event<'a>,
}

#[derive(Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum Event<'a> {
    Started {
        lease: &'a Lease,
    },
    Finished {
        port: u16,
        status: Option<ChildStatus>,
        exit_code: i32,
        release: Release<'a>,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<&'a str>,
    },
    StartupCancelled {
        signal: &'a str,
        exit_code: i32,
        error: &'a str,
    },
    SignalForwardFailed {
        signal: &'a str,
        message: &'a str,
    },
}

fn report(json: bool, event: Event<'_>, human: std::fmt::Arguments<'_>) {
    if json {
        stderr_json(&Diagnostic {
            schema: SCHEMA,
            event,
        });
    } else {
        let _ = writeln!(io::stderr().lock(), "{human}");
    }
}

fn report_finished(
    json: bool,
    port: u16,
    status: Option<ChildStatus>,
    exit_code: i32,
    error: Option<&str>,
    release: Release<'_>,
) {
    if json {
        stderr_json(&Diagnostic {
            schema: SCHEMA,
            event: Event::Finished {
                port,
                status,
                exit_code,
                release,
                error,
            },
        });
        return;
    }

    let mut out = io::stderr().lock();
    if let Some(error) = error {
        let _ = writeln!(out, "{error}");
    }
    match release {
        Release::Released => {
            let _ = writeln!(out, "Released port {port}.");
        }
        Release::AlreadyAbsent => {
            let _ = writeln!(out, "Lease on port {port} was already absent.");
        }
        Release::Failed { message, lease } => {
            let holder_pid = lease
                .holder_pid
                .map_or_else(|| "unknown".into(), |pid| pid.to_string());
            let leased_at =
                timestamp(lease.leased_at).unwrap_or_else(|_| lease.leased_at.to_string());
            let _ = writeln!(
                out,
                "Could not release port {port} (bind {}, holder {:?}, holder PID {holder_pid}, leased at {leased_at}): {message}",
                lease.bind, lease.holder,
            );
            let _ = writeln!(
                out,
                "Check with `troll check {port} --json` that this lease is still yours before releasing it."
            );
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::{fs, os::unix::fs::symlink, process::Stdio};

    use crate::test_support::TempDir;

    use super::*;

    #[test]
    fn child_poll_reaps_an_exit_without_sigchld() {
        let mut child = Command::new("/bin/sh")
            .args(["-c", "read -r line; exit 37"])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take();
        // Enable only the timer driver. This fake signal source lets the child
        // exit after the first try_wait and never produces a wake-up.
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let status = runtime.block_on(async {
            tokio::time::timeout(
                CHILD_POLL_INTERVAL * 3,
                wait_for_child(
                    &mut child,
                    async || {
                        if let Some(mut stdin) = stdin.take() {
                            stdin.write_all(b"exit\n").unwrap();
                        }
                        std::future::pending().await
                    },
                    false,
                ),
            )
            .await
        });
        // Reap the fixture even if the supervisor timed out.
        drop(stdin);
        let reaped = child.wait().unwrap();
        assert_eq!(status.expect("child polling timed out").unwrap(), reaped);
        assert_eq!(reaped.code(), Some(37));
    }

    fn mark_git_top_level(path: &Path) {
        fs::create_dir(path.join(".git")).unwrap();
        fs::write(path.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    }

    #[test]
    fn git_ceiling_resolves_symlinks_before_the_empty_entry() {
        let fixture = TempDir::new();
        let root = fixture.path().join("project");
        let cwd = root.join("src");
        fs::create_dir_all(&cwd).unwrap();
        mark_git_top_level(&root);
        let link = fixture.path().join("shortcut");
        symlink(&root, &link).unwrap();

        let resolving = env::join_paths([&link]).unwrap();
        let resolves_before_sentinel = env::join_paths([&link, Path::new("")]).unwrap();
        let literal = env::join_paths([Path::new(""), &link]).unwrap();
        let relative = OsStr::new("project");
        assert_eq!(default_project(&cwd, Some(&resolving)), "src");
        assert_eq!(
            default_project(&cwd, Some(&resolves_before_sentinel)),
            "src"
        );
        assert_eq!(default_project(&cwd, Some(&literal)), "project");
        let dotted = format!(":{}/./project", fixture.path().display());
        assert_eq!(default_project(&cwd, Some(OsStr::new(&dotted))), "project");
        assert_eq!(default_project(&cwd, Some(relative)), "project");
    }

    #[test]
    fn git_ceiling_at_start_does_not_stop_ancestor_discovery() {
        let fixture = TempDir::new();
        let root = fixture.path().join("project");
        let cwd = root.join("src");
        fs::create_dir_all(&cwd).unwrap();
        mark_git_top_level(&root);
        let ceiling = cwd.as_os_str();
        assert_eq!(git_project_root(&cwd, None), Some(root.as_path()));
        assert_eq!(git_project_root(&cwd, Some(ceiling)), Some(root.as_path()));

        mark_git_top_level(&cwd);
        assert_eq!(git_project_root(&cwd, Some(ceiling)), Some(cwd.as_path()));
    }
}
