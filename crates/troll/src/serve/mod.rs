use std::{
    future::IntoFuture,
    io,
    net::{IpAddr, Ipv4Addr, SocketAddrV4},
    path::Path,
    sync::Arc,
    time::Duration,
};

use clap::error::ErrorKind;
use serde::Serialize;
use tokio::{
    net::TcpListener,
    sync::oneshot,
    task::spawn_blocking,
    time::{Instant, MissedTickBehavior, interval, timeout_at},
};

use crate::{
    commands::{Context, registry::build_sweep},
    error::CliError,
    output::SCHEMA,
    platform,
};

mod api;
pub(crate) mod log;
mod parking;
pub(crate) mod policy;
mod service;
pub(crate) mod status;
mod token;
mod web;
mod web_check;

use log::{LogDrain, Logger};
use status::PublishedStatus;
use token::SessionToken;

const DRAIN_DEADLINE: Duration = Duration::from_secs(10);

pub(crate) fn run(
    port: Option<u16>,
    bind: IpAddr,
    json: bool,
    private: bool,
) -> Result<(), CliError> {
    let bind = validate_bind(bind)?;
    let mut context = Context::load()?;
    // Resolve the configured alias once for the status file and all requests,
    // including the scheduler. A later symlink switch must not redirect writes.
    let pinned =
        status::canonical_registry_home(&context.config.registry_home).ok_or_else(|| {
            CliError::Serve(
                "resolve the service registry",
                io::Error::other("ambiguous registry path"),
            )
        })?;
    context.store = platform::open_store(&pinned);
    context.config.registry_home = pinned;
    let port = resolve_port(port, context.config.service_port)?;
    let addr = SocketAddrV4::new(bind, port);
    let state_dir = platform::state_home()?;
    let _service_lock = platform::acquire_service_lock(&state_dir)
        .map_err(|error| CliError::Serve("acquire the service lock", error))?
        .ok_or_else(|| {
            CliError::Serve(
                "acquire the service lock",
                io::Error::new(
                    io::ErrorKind::WouldBlock,
                    format!(
                        "another troll serve is already running for state directory '{}'",
                        state_dir.display()
                    ),
                ),
            )
        })?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| CliError::Serve("start the service runtime", error))?;
    let stopped = runtime.block_on(listen(addr, Arc::new(context), &state_dir, json, private))?;
    // Tokio's default shutdown waits indefinitely for any remaining blocking jobs.
    runtime.shutdown_timeout(stopped.deadline.saturating_duration_since(Instant::now()));
    stopped.logs.wait();
    stopped.result
}

fn validate_bind(bind: IpAddr) -> Result<Ipv4Addr, CliError> {
    if bind != Ipv4Addr::LOCALHOST {
        return Err(CliError::Usage(clap::Error::raw(
            ErrorKind::InvalidValue,
            format!("troll serve only supports --bind 127.0.0.1 (got {bind})"),
        )));
    }
    Ok(Ipv4Addr::LOCALHOST)
}

fn resolve_port(flag: Option<u16>, config: Option<u16>) -> Result<u16, CliError> {
    flag.or(config).ok_or_else(|| {
        CliError::Usage(clap::Error::raw(
            ErrorKind::MissingRequiredArgument,
            "troll serve requires --port N or service_port in config.toml",
        ))
    })
}

struct Stopped {
    deadline: Instant,
    logs: LogDrain,
    result: Result<(), CliError>,
}

async fn listen(
    addr: SocketAddrV4,
    context: Arc<Context>,
    state_dir: &Path,
    json: bool,
    private: bool,
) -> Result<Stopped, CliError> {
    // Install both receivers before announcing readiness.
    let shutdown = platform::service_shutdown()
        .map_err(|error| CliError::Serve("install service shutdown handlers", error))?;
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|error| CliError::Serve("bind the loopback listener", error))?;
    let addr = listener
        .local_addr()
        .map_err(|error| CliError::Serve("read the bound address", error))?;
    let token = SessionToken::generate()?;
    token
        .write(state_dir)
        .map_err(|error| CliError::Serve("store the session token", error))?;
    let writer = platform::service_log_writer()
        .map_err(|error| CliError::Serve("open the service log writer", error))?;
    let (log, logs) = Logger::start(writer)
        .map_err(|error| CliError::Serve("start the service logger", error))?;
    let _status = PublishedStatus::write(state_dir, addr.port(), &context.config.registry_home)
        .map_err(|error| CliError::Serve("store the service status", error))?;

    let password = if private {
        let password = SessionToken::generate()?;
        platform::write_private_state_file(
            state_dir,
            "serve.password",
            password.as_str().as_bytes(),
        )
        .map_err(|e| CliError::Serve("store private HTTP password", e))?;
        Some(password)
    } else {
        None
    };
    let app = api::router_with_policy(
        context.clone(),
        addr.port(),
        token,
        SessionToken::generate()?,
        log.clone(),
        policy::PolicyStore::new(state_dir),
        password,
    );
    let (stop_sweeping, sweep_shutdown) = oneshot::channel();
    let sweep_task = tokio::spawn(periodic_sweep(context, sweep_shutdown, log.clone()));
    if json {
        #[derive(Serialize)]
        struct Listening {
            schema: u32,
            event: &'static str,
            addr: std::net::SocketAddr,
        }
        let line = serde_json::to_string(&Listening {
            schema: SCHEMA,
            event: "listening",
            addr,
        })
        .map_err(CliError::Json)?;
        log.line(format_args!("{line}"));
    } else {
        log.line(format_args!("troll serve listening on {addr}"));
    }

    let (stop_accepting, start_draining) = oneshot::channel::<()>();
    let server = axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let _ = start_draining.await;
        })
        .into_future();
    tokio::pin!(server);
    let completed = tokio::select! {
        result = &mut server => Some(result),
        _ = shutdown => None,
    };

    let deadline = Instant::now() + DRAIN_DEADLINE;
    drop(stop_accepting);
    drop(stop_sweeping);
    let drain = async move {
        let result = match completed {
            Some(result) => result,
            None => server.await,
        };
        sweep_task.await.map_err(|error| {
            CliError::Serve("join the periodic sweep task", io::Error::other(error))
        })?;
        result.map_err(|error| CliError::Serve("run the HTTP service", error))
    };
    let result = match timeout_at(deadline, drain).await {
        Ok(result) => {
            if result.is_ok() {
                logs.set_closing(format_args!("troll serve stopped"));
            }
            result
        }
        Err(_) => {
            logs.set_closing(format_args!(
                "troll serve drain deadline reached after {}s\ntroll serve stopped",
                DRAIN_DEADLINE.as_secs()
            ));
            Ok(())
        }
    };
    Ok(Stopped {
        deadline,
        logs,
        result,
    })
}

async fn periodic_sweep(context: Arc<Context>, mut shutdown: oneshot::Receiver<()>, log: Logger) {
    let mut ticks = interval(context.config.sweep_interval);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
    ticks.tick().await; // The first real sweep waits for a full interval.
    loop {
        tokio::select! {
            biased;
            _ = &mut shutdown => return,
            _ = ticks.tick() => {}
        }
        let context = context.clone();
        match spawn_blocking(move || build_sweep(&context, false, None)).await {
            Ok(Ok(result)) => log.line(format_args!(
                "troll serve sweep removed={} kept_overdue={} kept_unknown={}",
                result.removed.len(),
                result.kept_overdue.len(),
                result.kept_unknown.len()
            )),
            Ok(Err(error)) => log.line(format_args!(
                "troll serve sweep failed ({})",
                error.kind_and_code().0
            )),
            Err(_) => log.line(format_args!("troll serve sweep worker failed")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_every_bind_except_ipv4_localhost() {
        assert_eq!(
            validate_bind("127.0.0.1".parse().unwrap()).unwrap(),
            Ipv4Addr::LOCALHOST
        );
        for bind in [
            "0.0.0.0",
            "192.0.2.1",
            "127.0.0.2",
            "::1",
            "::ffff:127.0.0.1",
        ] {
            let error = validate_bind(bind.parse().unwrap()).unwrap_err();
            assert_eq!(error.kind_and_code(), ("Usage", 2));
            assert!(error.to_string().contains("127.0.0.1"));
        }
    }

    #[test]
    fn service_port_prefers_flag_and_allows_explicit_zero() {
        assert_eq!(resolve_port(Some(0), Some(8123)).unwrap(), 0);
        assert_eq!(resolve_port(None, Some(8123)).unwrap(), 8123);
        let error = resolve_port(None, None).unwrap_err();
        assert_eq!(error.kind_and_code(), ("Usage", 2));
        let message = error.to_string();
        assert!(message.contains("--port") && message.contains("service_port"));
    }
}
