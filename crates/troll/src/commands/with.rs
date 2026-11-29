use std::{
    env,
    ffi::OsString,
    io::{self, Write},
    path::Path,
    process::{self, Child, Command, ExitStatus},
};

use serde::Serialize;
use troll_core::{Lease, LeaseRequest, Store, SystemClock};

use crate::{
    error::CliError,
    output::{SCHEMA, stderr_json},
    platform::{self, StopSignal},
};

use super::{Context, registry::holder};

// Defaults must fit the persisted registry's project and purpose fields.
const MAX_PROJECT_CHARS: usize = 64;
const MAX_PURPOSE_CHARS: usize = 120;
const UNKNOWN_NAME: &str = "unknown";
const SPAWN_FAILURE: i32 = 127;
const SIGNAL_EXIT_OFFSET: i32 = 128;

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
            default_project(&cwd)
        }
    };
    let purpose = purpose.unwrap_or_else(|| default_purpose(Path::new(program)));
    let probe = platform::probe()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| CliError::WithSetup("start the child supervisor", error))?;

    runtime.block_on(async {
        // Install before acquiring the lease so an interrupt cannot leave an
        // unstarted child with a lease between registration and spawn.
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
        )?;

        let port = lease.port.to_string();
        // Keep the std child handle from spawn onwards. Inherited stdio needs
        // no async driver setup that could fail after starting the process.
        let (status, mut exit_code, error) = match Command::new(program)
            .args(args)
            .env("PORT", &port)
            .env("TROLL_PORT", &port)
            .spawn()
        {
            Ok(mut child) => {
                report(
                    json,
                    Event::Started { lease: &lease },
                    format_args!("Leased port {} for {}.", lease.port, lease.project),
                );
                match wait_for_child(&mut child, &mut signals, json).await {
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
                    hint: format!("troll release {}", lease.port),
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

fn default_project(cwd: &Path) -> String {
    let ceilings: Vec<_> = env::var_os("GIT_CEILING_DIRECTORIES")
        .map(|value| {
            env::split_paths(&value)
                .filter(|path| path.is_absolute())
                .collect()
        })
        .unwrap_or_default();
    let root = cwd
        .ancestors()
        .take_while(|path| !ceilings.iter().any(|ceiling| ceiling == path))
        .find(|path| troll_probe::is_git_top_level(path))
        .unwrap_or(cwd);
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
    signals: &mut Signals,
    json: bool,
) -> io::Result<ExitStatus> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if let Some(received) = signals.next().await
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

#[cfg(unix)]
struct Signals {
    child: tokio::signal::unix::Signal,
    interrupt: tokio::signal::unix::Signal,
    terminate: tokio::signal::unix::Signal,
    hangup: tokio::signal::unix::Signal,
}

#[cfg(unix)]
impl Signals {
    fn install() -> io::Result<Self> {
        use tokio::signal::unix::{SignalKind, signal};

        Ok(Self {
            child: signal(SignalKind::child())?,
            interrupt: signal(SignalKind::interrupt())?,
            terminate: signal(SignalKind::terminate())?,
            hangup: signal(SignalKind::hangup())?,
        })
    }

    async fn next(&mut self) -> Option<StopSignal> {
        tokio::select! {
            _ = self.child.recv() => None,
            Some(()) = self.interrupt.recv() => Some(StopSignal::Interrupt),
            Some(()) = self.terminate.recv() => Some(StopSignal::Terminate),
            Some(()) = self.hangup.recv() => Some(StopSignal::Hangup),
        }
    }
}

#[cfg(not(unix))]
struct Signals {
    #[cfg(windows)]
    interrupt: tokio::signal::windows::CtrlC,
    #[cfg(windows)]
    ctrl_break: tokio::signal::windows::CtrlBreak,
}

#[cfg(not(unix))]
impl Signals {
    fn install() -> io::Result<Self> {
        Ok(Self {
            #[cfg(windows)]
            interrupt: tokio::signal::windows::ctrl_c()?,
            #[cfg(windows)]
            ctrl_break: tokio::signal::windows::ctrl_break()?,
        })
    }

    async fn next(&mut self) -> Option<StopSignal> {
        const CHILD_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(50);
        let poll = tokio::time::sleep(CHILD_POLL_INTERVAL);
        #[cfg(windows)]
        tokio::select! {
            _ = poll => {}
            _ = self.interrupt.recv() => return Some(StopSignal::Interrupt),
            _ = self.ctrl_break.recv() => {}
        }
        #[cfg(not(windows))]
        poll.await;
        None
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
enum Release {
    Released,
    AlreadyAbsent,
    Failed { message: String, hint: String },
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
        release: Release,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<&'a str>,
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
    release: Release,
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
        Release::Failed { message, hint } => {
            let _ = writeln!(
                out,
                "Could not release port {port}: {message}. Run `{hint}`."
            );
        }
    }
}
