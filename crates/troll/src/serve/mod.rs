use std::{
    fmt,
    io::{self, Write},
    net::{IpAddr, Ipv4Addr, SocketAddrV4},
    sync::Arc,
};

use clap::error::ErrorKind;
use serde::Serialize;
use tokio::{
    net::TcpListener,
    sync::oneshot,
    task::spawn_blocking,
    time::{MissedTickBehavior, interval},
};

use crate::{
    commands::{Context, registry::build_sweep},
    error::CliError,
    output::{SCHEMA, stderr_json},
    platform,
};

mod api;
mod token;

use token::SessionToken;

pub(crate) fn run(port: Option<u16>, bind: IpAddr, json: bool) -> Result<(), CliError> {
    let bind = validate_bind(bind)?;
    let context = Context::load()?;
    let port = resolve_port(port, context.config.service_port)?;
    let addr = SocketAddrV4::new(bind, port);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| CliError::Serve("start the service runtime", error))?;
    runtime.block_on(listen(addr, Arc::new(context), json))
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

async fn listen(addr: SocketAddrV4, context: Arc<Context>, json: bool) -> Result<(), CliError> {
    let state_dir = platform::state_home()?;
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
        .write(&state_dir)
        .map_err(|error| CliError::Serve("store the session token", error))?;

    let app = api::router(context.clone(), addr.port(), token);
    let (stop_sweeping, sweep_shutdown) = oneshot::channel();
    let sweep_task = tokio::spawn(periodic_sweep(context, sweep_shutdown));
    if json {
        #[derive(Serialize)]
        struct Listening {
            schema: u32,
            event: &'static str,
            addr: std::net::SocketAddr,
        }
        stderr_json(&Listening {
            schema: SCHEMA,
            event: "listening",
            addr,
        });
    } else {
        log(format_args!("troll serve listening on {addr}"));
    }

    let result = axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            shutdown.await;
            drop(stop_sweeping);
        })
        .await;
    sweep_task.await.map_err(|error| {
        CliError::Serve("join the periodic sweep task", io::Error::other(error))
    })?;
    result.map_err(|error| CliError::Serve("run the HTTP service", error))?;
    log(format_args!("troll serve stopped"));
    Ok(())
}

async fn periodic_sweep(context: Arc<Context>, mut shutdown: oneshot::Receiver<()>) {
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
        match spawn_blocking(move || build_sweep(&context, false)).await {
            Ok(Ok(result)) => log(format_args!(
                "troll serve sweep removed={} kept_overdue={} kept_unknown={}",
                result.removed.len(),
                result.kept_overdue.len(),
                result.kept_unknown.len()
            )),
            Ok(Err(error)) => log(format_args!(
                "troll serve sweep failed ({})",
                error.kind_and_code().0
            )),
            Err(_) => log(format_args!("troll serve sweep worker failed")),
        }
    }
}

fn log(args: fmt::Arguments<'_>) {
    let _ = writeln!(io::stderr().lock(), "{args}");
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
