//! One operator-requested HTTP check against an owned local reservation.
//! No caller-supplied URLs, redirects, cookies, credentials or body collection.
use super::api::{ApiError, blocking, json_body, reply, require_json};
use crate::{
    commands::{Context, inspect},
    json_object::JsonObject,
    output::SCHEMA,
};
use axum::{
    Json, Router,
    extract::{State, rejection::JsonRejection},
    http::StatusCode,
    middleware,
    response::Response,
    routing::post,
};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream},
    sync::Arc,
    time::{Duration, Instant},
};
use troll_core::Protocol;

pub(super) fn routes() -> Router<Arc<Context>> {
    Router::new().route(
        "/api/v1/web-check",
        post(check).route_layer(middleware::from_fn(require_json)),
    )
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    port: u16,
    tag: String,
}
#[derive(Serialize, Debug, PartialEq)]
struct Report {
    schema: u32,
    status: Option<u16>,
    html: bool,
}
async fn check(
    State(context): State<Arc<Context>>,
    body: Result<Json<JsonObject<Selection>>, JsonRejection>,
) -> Result<Response, ApiError> {
    let selected = json_body(body)?;
    let result = blocking(context, move |ctx| inspect_local(ctx, selected)).await?
        .ok_or_else(|| ApiError::bad_request(
          "Check requires a current HTTP reservation with one local listener owned by this account."
        ))?;
    reply(StatusCode::OK, result)
}

fn inspect_local(
    context: &Context,
    selected: Selection,
) -> Result<Option<Report>, crate::error::CliError> {
    #[cfg(not(windows))]
    let uid = context.probe()?.current_uid()?;
    let rows = inspect::build_tagged_check(context, selected.port, Protocol::Tcp)?;
    let [listener] = rows.listeners.as_slice() else {
        return Ok(None);
    };
    if listener.owners.is_empty()
        || listener.owners.iter().any(|owner| {
            #[cfg(not(windows))]
            {
                owner.uid != Some(uid)
            }
            #[cfg(windows)]
            {
                !crate::platform::owns_process(owner.pid)
            }
        })
    {
        return Ok(None);
    }
    let (bind, path) = if let Some(claim) = rows.permanent.iter().find(|c| c.tag == selected.tag) {
        if claim.entry.web.as_ref().is_some_and(|w| w.scheme != "http") {
            return Ok(None);
        }
        (
            claim.entry.bind,
            claim.entry.web.as_ref().map_or("/", |w| w.path.as_str()),
        )
    } else if let Some(lease) = rows.lease.iter().find(|l| l.tag == selected.tag) {
        (lease.entry.bind, "/")
    } else {
        return Ok(None);
    };
    if listener.bind != bind
        && !(listener.bind.is_unspecified() && listener.bind.is_ipv4() == bind.is_ipv4())
    {
        return Ok(None);
    }
    let host = match bind {
        IpAddr::V4(Ipv4Addr::LOCALHOST | Ipv4Addr::UNSPECIFIED) => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(Ipv6Addr::LOCALHOST | Ipv6Addr::UNSPECIFIED) => IpAddr::V6(Ipv6Addr::LOCALHOST),
        _ => return Ok(None),
    };
    Ok(Some(
        head(SocketAddr::new(host, selected.port), path).unwrap_or(Report {
            schema: SCHEMA,
            status: None,
            html: false,
        }),
    ))
}

fn head(addr: SocketAddr, path: &str) -> io::Result<Report> {
    const LIMIT: Duration = Duration::from_secs(2);
    let end = Instant::now() + LIMIT;
    let mut socket = TcpStream::connect_timeout(&addr, LIMIT)?;
    socket.set_write_timeout(Some(LIMIT))?;
    write!(
        socket,
        "HEAD {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
    )?;
    let mut buf = [0; 8192];
    let mut n = 0;
    while n < buf.len() && Instant::now() < end {
        socket.set_read_timeout(Some(end.saturating_duration_since(Instant::now())))?;
        let read = socket.read(&mut buf[n..])?;
        if read == 0 {
            break;
        }
        n += read;
        if let Some(stop) = buf[..n].windows(4).position(|s| s == b"\r\n\r\n") {
            let text = String::from_utf8_lossy(&buf[..stop]);
            let mut lines = text.lines();
            let status = lines
                .next()
                .and_then(|line| line.strip_prefix("HTTP/1."))
                .and_then(|s| s.split_whitespace().nth(1))
                .and_then(|s| s.parse::<u16>().ok());
            let html = status.is_some_and(|s| (200..300).contains(&s))
                && lines.any(|line| {
                    line.split_once(':').is_some_and(|(name, val)| {
                        name.eq_ignore_ascii_case("content-type")
                            && val
                                .split(';')
                                .next()
                                .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("text/html"))
                    })
                });
            return Ok(Report {
                schema: SCHEMA,
                status,
                html,
            });
        }
    }
    Err(io::ErrorKind::InvalidData.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_headers_only_and_never_follows_redirects() {
        for (status, html) in [(200, true), (302, false), (404, false)] {
            let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let addr = listener.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                let expected =
                    format!("HEAD /admin HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
                let mut request = vec![0; expected.len()];
                socket.read_exact(&mut request).unwrap();
                assert_eq!(request, expected.as_bytes());
                write!(socket,"HTTP/1.1 {status} test\r\nContent-Type: text/html; charset=utf-8\r\nLocation: /next\r\n\r\n").unwrap();
            });
            assert_eq!(
                head(addr, "/admin").unwrap(),
                Report {
                    schema: SCHEMA,
                    status: Some(status),
                    html
                }
            );
            server.join().unwrap();
        }
    }
}
