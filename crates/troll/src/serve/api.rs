use std::{fmt, marker::PhantomData, net::IpAddr, sync::Arc, time::Instant};

use axum::{
    Json, Router,
    extract::{
        Path, Request, State,
        rejection::{JsonRejection, PathRejection},
    },
    http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use clap::ValueEnum;
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{MapAccess, Visitor, value::MapAccessDeserializer},
};
use time::{OffsetDateTime, SignedDuration, format_description::well_known::Rfc3339};
use tokio::task::spawn_blocking;
use troll_core::parse_duration;

use crate::{
    cli::{KindArg, LeaseArgs, RoleArg},
    commands::{Context, inspect, list, registry},
    error::{CliError, ErrorOutput},
    output::SCHEMA,
};

use super::{SessionToken, log::Logger, web};

const TOKEN_HEADER: &str = "x-troll-token";
const JSON_TYPE: &str = "application/json";
const DEFAULT_HTTP_PORT: u16 = 80;
const LOOPBACK_HOSTS: [&str; 2] = ["127.0.0.1", "localhost"];
const INVALID_LEASED_AT: &str = "leased_at must be an RFC 3339 timestamp";

pub(super) fn router(context: Arc<Context>, port: u16, token: SessionToken, log: Logger) -> Router {
    Router::new()
        .merge(web::routes(port, &token))
        .route("/healthz", get(health))
        .route("/api/v1/ports", get(ports))
        .route("/api/v1/ports/{port}", get(check))
        .route("/api/v1/drift", get(drift))
        .route(
            "/api/v1/leases",
            post(lease).route_layer(middleware::from_fn(require_json)),
        )
        .route(
            "/api/v1/leases/{port}/renew",
            post(renew).route_layer(middleware::from_fn(require_json)),
        )
        .route("/api/v1/leases/{port}", delete(release))
        .route(
            "/api/v1/sweep",
            post(sweep).route_layer(middleware::from_fn(require_json)),
        )
        .fallback(not_found)
        .method_not_allowed_fallback(not_found)
        .layer(middleware::from_fn_with_state(
            Arc::new((Access::new(port, token), log)),
            guard_request,
        ))
        .with_state(context)
}

struct Access {
    hosts: Vec<String>,
    token: SessionToken,
}

impl Access {
    fn new(port: u16, token: SessionToken) -> Self {
        let mut hosts = Vec::from(LOOPBACK_HOSTS.map(|host| format!("{host}:{port}")));
        if port == DEFAULT_HTTP_PORT {
            hosts.extend(LOOPBACK_HOSTS.map(str::to_owned));
        }
        Self { hosts, token }
    }

    fn allows_host(&self, host: &[u8]) -> bool {
        self.hosts.iter().any(|allowed| host == allowed.as_bytes())
    }

    fn check(&self, request: &Request) -> Result<(), ApiError> {
        let allowed_host = single_header(request.headers(), header::HOST)
            .is_some_and(|host| self.allows_host(host.as_bytes()));
        if !allowed_host {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "Forbidden",
                "Host is not allowed",
                3,
            ));
        }
        if request
            .uri()
            .authority()
            .is_some_and(|authority| !self.allows_host(authority.as_str().as_bytes()))
        {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "Forbidden",
                "request target authority is not allowed",
                3,
            ));
        }
        if matches!(*request.method(), Method::POST | Method::DELETE)
            && !single_header(request.headers(), TOKEN_HEADER)
                .is_some_and(|token| self.token.matches(token.as_bytes()))
        {
            return Err(ApiError::new(
                StatusCode::UNAUTHORIZED,
                "Unauthorized",
                "a valid X-Troll-Token is required",
                3,
            ));
        }
        Ok(())
    }
}

fn single_header(
    headers: &HeaderMap,
    name: impl axum::http::header::AsHeaderName,
) -> Option<&HeaderValue> {
    let values = headers.get_all(name);
    let mut values = values.iter();
    let value = values.next()?;
    values.next().is_none().then_some(value)
}

async fn guard_request(
    State(service): State<Arc<(Access, Logger)>>,
    request: Request,
    next: Next,
) -> Response {
    let (access, log) = service.as_ref();
    let started = Instant::now();
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let mut response = match access.check(&request) {
        Err(error) => error.into_response(),
        Ok(()) if method == Method::OPTIONS => ApiError::new(
            StatusCode::METHOD_NOT_ALLOWED,
            "MethodNotAllowed",
            "OPTIONS is not supported",
            2,
        )
        .into_response(),
        // Axum otherwise maps HEAD to GET automatically.
        Ok(()) if method == Method::HEAD => not_found().await.into_response(),
        Ok(()) => next.run(request).await,
    };
    web::apply_browser_headers(response.headers_mut());
    log.line(format_args!(
        "troll serve {} {} {} {}ms",
        access.token.redact(method.as_str()),
        access.token.redact(&path),
        response.status().as_u16(),
        started.elapsed().as_millis(),
    ));
    response
}

async fn require_json(request: Request, next: Next) -> Response {
    let valid_type = single_header(request.headers(), header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            let media_type = value.split(';').next().unwrap_or_default();
            media_type.trim().eq_ignore_ascii_case(JSON_TYPE)
        });
    if valid_type {
        next.run(request).await
    } else {
        ApiError::unsupported_media_type().into_response()
    }
}

async fn not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "NotFound", "route not found", 3)
}

async fn health() -> Json<HealthOutput> {
    Json(HealthOutput {
        schema: SCHEMA,
        status: "ok",
    })
}

#[derive(Serialize)]
struct HealthOutput {
    schema: u32,
    status: &'static str,
}

async fn ports(State(context): State<Arc<Context>>, uri: Uri) -> Result<Response, ApiError> {
    let (kind, role) = list_filters(uri.query())?;
    let result = blocking(context, move |context| {
        inspect::build_list(context, kind.map(Into::into), role.map(Into::into))
    })
    .await?;
    reply(StatusCode::OK, result)
}

async fn check(
    State(context): State<Arc<Context>>,
    port: Result<Path<u16>, PathRejection>,
) -> Result<Response, ApiError> {
    let port = path_port(port)?;
    let result = blocking(context, move |context| inspect::build_check(context, port)).await?;
    reply(StatusCode::OK, result)
}

async fn drift(State(context): State<Arc<Context>>) -> Result<Response, ApiError> {
    let result = blocking(context, |context| list::build_drift(context, None, None)).await?;
    reply(StatusCode::OK, result)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LeaseBody {
    project: String,
    purpose: String,
    duration: Option<String>,
    pid: Option<u32>,
    bind: Option<IpAddr>,
}

async fn lease(
    State(context): State<Arc<Context>>,
    body: Result<Json<JsonObject<LeaseBody>>, JsonRejection>,
) -> Result<Response, ApiError> {
    let body = json_body(body)?;
    let args = LeaseArgs {
        project: body.project,
        purpose: body.purpose,
        duration: duration(body.duration.as_deref())?,
        pid: body.pid,
        bind: body.bind,
    };
    let result = blocking(context, move |context| registry::build_lease(context, args)).await?;
    reply(StatusCode::CREATED, result)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RenewBody {
    duration: Option<String>,
    #[serde(default, deserialize_with = "deserialize_leased_at")]
    leased_at: Option<OffsetDateTime>,
}

fn deserialize_leased_at<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<OffsetDateTime>, D::Error> {
    parse_leased_at(&String::deserialize(deserializer)?)
        .map(Some)
        .map_err(serde::de::Error::custom)
}

fn parse_leased_at(value: &str) -> Result<OffsetDateTime, &'static str> {
    // The RFC 3339 parser accepts some spellings that would lose precision.
    if !valid_leased_at_format(value.as_bytes()) {
        return Err(INVALID_LEASED_AT);
    }
    OffsetDateTime::parse(value, &Rfc3339).map_err(|_| INVALID_LEASED_AT)
}

fn valid_leased_at_format(value: &[u8]) -> bool {
    let Some((date_time, suffix)) = value.split_at_checked("YYYY-MM-DDThh:mm:ss".len()) else {
        return false;
    };
    if !date_time
        .iter()
        .enumerate()
        .all(|(index, &byte)| match index {
            4 | 7 => byte == b'-',
            10 => matches!(byte, b'T' | b't'),
            13 | 16 => byte == b':',
            17 => matches!(byte, b'0'..=b'5'), // Tens digit of seconds.
            _ => byte.is_ascii_digit(),
        })
    {
        return false;
    }
    let offset = if let [b'.', fraction_and_offset @ ..] = suffix {
        let digits = fraction_and_offset
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if !(1..=9).contains(&digits) {
            return false;
        }
        &fraction_and_offset[digits..]
    } else {
        suffix
    };
    matches!(
        offset,
        [b'Z' | b'z']
            | [
                b'+' | b'-',
                b'0'..=b'9',
                b'0'..=b'9',
                b':',
                b'0'..=b'9',
                b'0'..=b'9'
            ]
    )
}

async fn renew(
    State(context): State<Arc<Context>>,
    port: Result<Path<u16>, PathRejection>,
    body: Result<Json<JsonObject<RenewBody>>, JsonRejection>,
) -> Result<Response, ApiError> {
    let port = path_port(port)?;
    let body = json_body(body)?;
    let duration = duration(body.duration.as_deref())?;
    let result = blocking(context, move |context| {
        registry::build_renew(context, port, duration, body.leased_at)
    })
    .await?;
    reply(StatusCode::OK, result)
}

async fn release(
    State(context): State<Arc<Context>>,
    port: Result<Path<u16>, PathRejection>,
    uri: Uri,
) -> Result<Response, ApiError> {
    let port = path_port(port)?;
    let leased_at = release_leased_at(uri.query())?;
    let result = blocking(context, move |context| {
        registry::build_release_lease(context, port, leased_at)
    })
    .await?;
    reply(StatusCode::OK, result)
}

fn release_leased_at(query: Option<&str>) -> Result<Option<OffsetDateTime>, ApiError> {
    let mut fields = query
        .unwrap_or_default()
        .split('&')
        .filter(|field| !field.is_empty());
    let Some(field) = fields.next() else {
        return Ok(None);
    };
    let (name, value) = field.split_once('=').unwrap_or((field, ""));
    if decode_query(name)? != "leased_at" || fields.next().is_some() {
        return Err(ApiError::bad_request(
            "unknown or repeated release query field",
        ));
    }
    parse_leased_at(&decode_query(value)?)
        .map(Some)
        .map_err(ApiError::bad_request)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SweepBody {
    #[serde(default)]
    dry_run: bool,
}

async fn sweep(
    State(context): State<Arc<Context>>,
    body: Result<Json<JsonObject<SweepBody>>, JsonRejection>,
) -> Result<Response, ApiError> {
    let body = json_body(body)?;
    let result = blocking(context, move |context| {
        registry::build_sweep(context, body.dry_run)
    })
    .await?;
    reply(StatusCode::OK, result)
}

async fn blocking<T: Send + 'static>(
    context: Arc<Context>,
    build: impl FnOnce(&Context) -> Result<T, CliError> + Send + 'static,
) -> Result<T, ApiError> {
    let result = spawn_blocking(move || build(&context)).await.map_err(|_| {
        ApiError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Serve",
            "request worker failed",
            1,
        )
    })?;
    Ok(result?)
}

fn reply(status: StatusCode, value: impl Serialize) -> Result<Response, ApiError> {
    // Axum's Json response uses plain text on a serialization error.
    let body = serde_json::to_vec(&value).map_err(CliError::Json)?;
    Ok((status, [(header::CONTENT_TYPE, JSON_TYPE)], body).into_response())
}

fn path_port(port: Result<Path<u16>, PathRejection>) -> Result<u16, ApiError> {
    match port {
        Ok(Path(port)) if port != 0 => Ok(port),
        _ => Err(ApiError::bad_request(
            "port must be an integer between 1 and 65535",
        )),
    }
}

// Serde structs can also deserialize from positional arrays. The HTTP
// contract only accepts objects, while retaining each struct's field checks.
struct JsonObject<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for JsonObject<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = JsonObject<T>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON object")
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(JsonObject)
            }
        }

        deserializer.deserialize_map(ObjectVisitor(PhantomData))
    }
}

fn json_body<T>(body: Result<Json<JsonObject<T>>, JsonRejection>) -> Result<T, ApiError> {
    match body {
        Ok(Json(JsonObject(body))) => Ok(body),
        Err(JsonRejection::MissingJsonContentType(_)) => Err(ApiError::unsupported_media_type()),
        // Rejection details can contain fragments of the submitted body.
        Err(_) => Err(ApiError::bad_request("invalid JSON request body")),
    }
}

fn duration(input: Option<&str>) -> Result<Option<SignedDuration>, ApiError> {
    input
        .map(parse_duration)
        .transpose()
        .map_err(|error| ApiError::bad_request(format!("invalid duration: {error}")))
}

fn list_filters(query: Option<&str>) -> Result<(Option<KindArg>, Option<RoleArg>), ApiError> {
    let mut kind = None;
    let mut role = None;
    for field in query
        .unwrap_or_default()
        .split('&')
        .filter(|field| !field.is_empty())
    {
        let (name, value) = field.split_once('=').unwrap_or((field, ""));
        match decode_query(name)?.as_str() {
            "kind" if kind.is_none() => {
                kind = Some(
                    KindArg::from_str(&decode_query(value)?, false).map_err(|_| {
                        ApiError::bad_request("kind must be ours, system or third-party")
                    })?,
                );
            }
            "role" if role.is_none() => {
                role = Some(
                    RoleArg::from_str(&decode_query(value)?, false)
                        .map_err(|_| ApiError::bad_request("role must be app or service"))?,
                );
            }
            _ => {
                return Err(ApiError::bad_request(
                    "unknown or repeated list query field",
                ));
            }
        }
    }
    Ok((kind, role))
}

fn decode_query(input: &str) -> Result<String, ApiError> {
    let invalid = || ApiError::bad_request("invalid query encoding");
    let mut decoded = Vec::with_capacity(input.len());
    let mut bytes = input.bytes();
    while let Some(byte) = bytes.next() {
        let byte = match byte {
            b'%' => {
                let high = bytes.next().and_then(|byte| char::from(byte).to_digit(16));
                let low = bytes.next().and_then(|byte| char::from(byte).to_digit(16));
                match (high, low) {
                    (Some(high), Some(low)) => (high * 16 + low) as u8,
                    _ => return Err(invalid()),
                }
            }
            b'+' => b' ',
            byte => byte,
        };
        decoded.push(byte);
    }
    String::from_utf8(decoded).map_err(|_| invalid())
}

#[derive(Debug)]
struct ApiError {
    status: StatusCode,
    kind: &'static str,
    message: String,
    exit_code: u8,
}

impl ApiError {
    fn new(
        status: StatusCode,
        kind: &'static str,
        message: impl Into<String>,
        exit_code: u8,
    ) -> Self {
        Self {
            status,
            kind,
            message: message.into(),
            exit_code,
        }
    }

    fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "InvalidRequest", message, 2)
    }

    fn unsupported_media_type() -> Self {
        Self::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "UnsupportedMediaType",
            "Content-Type must be application/json",
            2,
        )
    }
}

impl From<CliError> for ApiError {
    fn from(error: CliError) -> Self {
        let (kind, code) = error.kind_and_code();
        let status = match (kind, code) {
            ("NotFound", _) => StatusCode::NOT_FOUND,
            (_, 2) => StatusCode::BAD_REQUEST,
            (_, 3) => StatusCode::CONFLICT,
            (_, 4) => StatusCode::SERVICE_UNAVAILABLE,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        Self::new(status, kind, error.to_string(), code)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = ErrorOutput::new(self.kind, self.message.trim_end(), self.exit_code);
        let mut response = (self.status, Json(body)).into_response();
        if self.status == StatusCode::SERVICE_UNAVAILABLE {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from_static("1"));
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use std::{io, time::Duration};

    use axum::body::{Body, to_bytes};
    use clap::error::ErrorKind;
    use serde_json::{Value, json};
    use troll_core::{OperationError, ProbeError, Refused, StoreError};

    use super::*;

    #[test]
    fn host_is_exact_and_required_on_all_requests() {
        let access = Access::new(8123, SessionToken::generate().unwrap());
        let mut request = Request::new(Body::empty());
        assert_eq!(
            access.check(&request).unwrap_err().status,
            StatusCode::FORBIDDEN
        );
        for host in ["127.0.0.1:8123", "localhost:8123"] {
            request
                .headers_mut()
                .insert(header::HOST, HeaderValue::from_static(host));
            assert!(access.check(&request).is_ok());
        }
        for host in [
            "localhost",
            "127.0.0.1:8124",
            "LOCALHOST:8123",
            "localhost.:8123",
            "127.0.0.1:08123",
            "localhost:8123.evil.invalid",
        ] {
            request
                .headers_mut()
                .insert(header::HOST, HeaderValue::from_static(host));
            assert_eq!(
                access.check(&request).unwrap_err().status,
                StatusCode::FORBIDDEN
            );
        }
        request.headers_mut().remove(header::HOST);
        for host in ["localhost:8123", "127.0.0.1:8123"] {
            request
                .headers_mut()
                .append(header::HOST, HeaderValue::from_static(host));
        }
        assert_eq!(
            access.check(&request).unwrap_err().status,
            StatusCode::FORBIDDEN
        );
    }

    #[test]
    fn port_80_accepts_loopback_hosts_without_a_port() {
        let access = Access::new(80, SessionToken::generate().unwrap());
        for host in ["127.0.0.1", "localhost", "127.0.0.1:80", "localhost:80"] {
            let request = Request::builder()
                .header(header::HOST, host)
                .body(Body::empty())
                .unwrap();
            assert!(access.check(&request).is_ok(), "{host}");
        }
    }

    #[test]
    fn absolute_form_request_authority_must_be_an_allowed_host() {
        let access = Access::new(8123, SessionToken::generate().unwrap());
        for (target, allowed) in [
            ("http://127.0.0.1:8123/healthz", true),
            ("http://localhost:8123/healthz", true),
            ("http://localhost:8124/healthz", false),
            ("http://localhost/healthz", false),
            ("http://unlisted.invalid:8123/healthz", false),
        ] {
            let request = Request::builder()
                .uri(target)
                .header(header::HOST, "localhost:8123")
                .body(Body::empty())
                .unwrap();
            let status = access
                .check(&request)
                .map_or_else(|error| error.status, |_| StatusCode::OK);
            assert_eq!(
                status,
                if allowed {
                    StatusCode::OK
                } else {
                    StatusCode::FORBIDDEN
                },
                "{target}"
            );
        }
    }

    #[test]
    fn maps_cli_errors_to_http_status_and_preserves_the_envelope() {
        let refusal = |reason| CliError::Operation(OperationError::Refused(reason));
        let cases = [
            (
                CliError::Usage(clap::Error::raw(ErrorKind::InvalidValue, "test")),
                StatusCode::BAD_REQUEST,
            ),
            (
                CliError::Operation(OperationError::InvalidRequest("test".into())),
                StatusCode::BAD_REQUEST,
            ),
            (
                refusal(Refused::NotFound { port: 8123 }),
                StatusCode::NOT_FOUND,
            ),
            (
                refusal(Refused::PortTaken {
                    port: 8123,
                    by: "project".into(),
                }),
                StatusCode::CONFLICT,
            ),
            (
                refusal(Refused::RangeExhausted {
                    range: 20000..=24999,
                }),
                StatusCode::CONFLICT,
            ),
            (
                refusal(Refused::NotHolder {
                    port: 8123,
                    holder: "owner".into(),
                }),
                StatusCode::CONFLICT,
            ),
            (
                refusal(Refused::Ambiguous { port: 8123 }),
                StatusCode::CONFLICT,
            ),
            (
                refusal(Refused::Changed { port: 8123 }),
                StatusCode::CONFLICT,
            ),
            (
                refusal(Refused::DurationTooLong {
                    max: SignedDuration::hours(1),
                }),
                StatusCode::CONFLICT,
            ),
            (
                CliError::Store(StoreError::Locked {
                    path: "registry.lock".into(),
                    timeout: Duration::ZERO,
                }),
                StatusCode::SERVICE_UNAVAILABLE,
            ),
            (
                CliError::Probe(ProbeError::new("test")),
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
            (
                CliError::EphemeralRange(ProbeError::new("test")),
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
            (
                CliError::Output(io::Error::other("test")),
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
        ];
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        for (error, expected_status) in cases {
            let (kind, exit_code) = error.kind_and_code();
            let message = error.to_string();
            let response = ApiError::from(error).into_response();
            assert_eq!(response.status(), expected_status);
            assert_eq!(
                response
                    .headers()
                    .get(header::RETRY_AFTER)
                    .map(|value| value.to_str().unwrap()),
                (expected_status == StatusCode::SERVICE_UNAVAILABLE).then_some("1")
            );
            let body = runtime
                .block_on(to_bytes(response.into_body(), 4096))
                .unwrap();
            let body: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(
                body,
                json!({
                    "schema": 1,
                    "error": {"kind": kind, "message": message.trim_end(), "exit_code": exit_code}
                })
            );
        }
    }

    #[test]
    fn bodies_require_json_objects_with_known_fields() {
        for body in [
            b"{".as_slice(),
            br#"{"other":true}"#,
            br#"{"dry_run":null}"#,
            br#"{"dry_run":true,"dry_run":false}"#,
            br#"[true]"#,
            br#"{} {}"#,
        ] {
            let result = json_body(Json::<JsonObject<SweepBody>>::from_bytes(body));
            assert_eq!(result.err().unwrap().status, StatusCode::BAD_REQUEST);
        }
        assert!(
            !json_body(Json::<JsonObject<SweepBody>>::from_bytes(b"{}"))
                .unwrap()
                .dry_run
        );
        assert!(
            json_body(Json::<JsonObject<SweepBody>>::from_bytes(
                br#"{"dry_run":true}"#
            ))
            .unwrap()
            .dry_run
        );
    }

    #[test]
    fn lease_identity_is_optional_but_each_supplied_value_must_be_rfc3339() {
        let expected = OffsetDateTime::parse("2026-11-30T02:00:00Z", &Rfc3339).unwrap();
        assert_eq!(release_leased_at(None).unwrap(), None);
        assert_eq!(
            release_leased_at(Some("leased_at=2026-11-30T03%3A00%3A00%2B01%3A00")).unwrap(),
            Some(expected)
        );
        for query in [
            "leased_at=wrong",
            "leased_at",
            "leased_at=%",
            "leased_at=2026-11-30T02:00:00Z&leased_at=2026-11-30T02:00:00Z",
            "lease_at=2026-11-30T02:00:00Z",
        ] {
            assert_eq!(
                release_leased_at(Some(query)).unwrap_err().status,
                StatusCode::BAD_REQUEST
            );
        }

        for (body, leased_at) in [
            (r#"{}"#, None),
            (r#"{"leased_at":"2026-11-30T02:00:00Z"}"#, Some(expected)),
            (r#"{"leased_at":"2026-11-30t02:00:00z"}"#, Some(expected)),
        ] {
            let parsed = json_body(Json::<JsonObject<RenewBody>>::from_bytes(body.as_bytes()));
            assert_eq!(parsed.unwrap().leased_at, leased_at);
        }
        for body in [
            r#"{"leased_at":""}"#,
            r#"{"leased_at":null}"#,
            r#"{"leased_at":1}"#,
            r#"{"leased_at":"2026-11-30T02:00:00Z","leased_at":"2026-11-30T02:00:00Z"}"#,
        ] {
            let parsed = json_body(Json::<JsonObject<RenewBody>>::from_bytes(body.as_bytes()));
            assert_eq!(parsed.err().unwrap().status, StatusCode::BAD_REQUEST);
        }
    }

    #[test]
    fn renew_and_delete_reject_malformed_or_lossy_lease_timestamps() {
        for timestamp in [
            "2026-11-30X02:00:00.123456789Z",
            "2026-11-30T02:00:00.1234567891Z",
            "2016-12-31T23:59:60Z",
            "2026-11-30T02:00:00.123456789",
            "2026-11-30T02:00:00.Z",
            "2026-11-30T02:00:00+0200",
            "2026-02-30T02:00:00Z",
        ] {
            let body = json!({"leased_at": timestamp}).to_string();
            let result = json_body(Json::<JsonObject<RenewBody>>::from_bytes(body.as_bytes()));
            let error = result
                .err()
                .unwrap_or_else(|| panic!("renew accepted {timestamp}"));
            assert_eq!(error.status, StatusCode::BAD_REQUEST);
            assert_eq!(error.message, "invalid JSON request body");

            let query = format!("leased_at={}", timestamp.replace('+', "%2B"));
            let error = release_leased_at(Some(&query)).unwrap_err();
            assert_eq!(error.status, StatusCode::BAD_REQUEST);
            assert_eq!(error.message, "leased_at must be an RFC 3339 timestamp");
        }
    }

    #[cfg(target_os = "linux")]
    async fn dispatch_response<S>(mut service: S, request: Request) -> Response
    where
        S: axum::ServiceExt<Request, Response = Response, Error = std::convert::Infallible>,
    {
        service.call(request).await.unwrap()
    }

    #[cfg(target_os = "linux")]
    async fn dispatch<S>(service: S, request: Request) -> (StatusCode, Value)
    where
        S: axum::ServiceExt<Request, Response = Response, Error = std::convert::Infallible>,
    {
        let response = dispatch_response(service, request).await;
        let status = response.status();
        let body = to_bytes(response.into_body(), 4096).await.unwrap();
        (status, serde_json::from_slice(&body).unwrap())
    }

    #[cfg(target_os = "linux")]
    fn fixture_router(fixture: &crate::test_support::TempDir) -> (Router, String) {
        use std::fs;
        use troll_probe::LinuxProbe;

        let proc_root = fixture.path().join("proc");
        fs::create_dir_all(proc_root.join("sys/net/ipv4")).unwrap();
        fs::write(
            proc_root.join("sys/net/ipv4/ip_local_port_range"),
            "32768 60999",
        )
        .unwrap();
        fs::create_dir(proc_root.join("net")).unwrap();
        fs::write(
            proc_root.join("net/tcp"),
            "  sl  local_address rem_address st tx_queue rx_queue tr tm->when retrnsmt uid timeout inode\n",
        ).unwrap();
        let context =
            Context::load_from(fixture.path(), LinuxProbe::with_proc_root(proc_root)).unwrap();
        let token = SessionToken::generate().unwrap();
        let state = fixture.path().join("state");
        token.write(&state).unwrap();
        let credential = fs::read_to_string(state.join("serve.token")).unwrap();
        let (log, _logs) = Logger::start(io::sink()).unwrap();
        (router(Arc::new(context), 8123, token, log), credential)
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn page_routes_are_host_guarded_and_send_browser_headers() {
        const EXPECTED_CSP: &str = concat!(
            "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; ",
            "img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
        );

        let fixture = crate::test_support::TempDir::new();
        let (app, credential) = fixture_router(&fixture);
        for (path, content_type) in [
            ("/", "text/html; charset=utf-8"),
            ("/app.js", "text/javascript; charset=utf-8"),
            ("/style.css", "text/css; charset=utf-8"),
        ] {
            let request = |host| {
                Request::builder()
                    .uri(path)
                    .header(header::HOST, host)
                    .body(Body::empty())
                    .unwrap()
            };
            let response = dispatch_response(app.clone(), request("localhost:8123")).await;
            assert_eq!(response.status(), StatusCode::OK, "{path}");
            let headers = response.headers();
            for (name, value) in [
                (header::CONTENT_TYPE, content_type),
                (header::CONTENT_SECURITY_POLICY, EXPECTED_CSP),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                (header::REFERRER_POLICY, "no-referrer"),
                (header::X_FRAME_OPTIONS, "DENY"),
            ] {
                assert_eq!(headers[&name], value, "{path} {name}");
            }
            assert!(!headers.contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));
            if path == "/" {
                assert_eq!(headers[header::CACHE_CONTROL], "no-store");
            }
            let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
            let body = std::str::from_utf8(&body).unwrap();
            if path == "/" {
                assert!(body.contains(&format!(
                    r#"<meta name="troll-token" content="{credential}">"#
                )));
            } else {
                assert!(!body.is_empty());
                assert!(!body.contains(&credential));
            }

            let response = dispatch_response(app.clone(), request("unlisted.invalid:8123")).await;
            assert_eq!(response.status(), StatusCode::FORBIDDEN, "{path}");
            for (name, value) in [
                (header::CONTENT_SECURITY_POLICY, EXPECTED_CSP),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                (header::REFERRER_POLICY, "no-referrer"),
                (header::X_FRAME_OPTIONS, "DENY"),
            ] {
                assert_eq!(response.headers()[&name], value, "{path} {name}");
            }
            let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
            let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(body["error"]["kind"], "Forbidden");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn renew_and_delete_accept_a_numeric_offset_matching_the_stored_instant() {
        let fixture = crate::test_support::TempDir::new();
        let (app, credential) = fixture_router(&fixture);
        let stored = "2026-11-30T02:00:00.123456789Z";
        std::fs::write(
            fixture.path().join("registry.toml"),
            format!(
                "schema = 1\n[[lease]]\nport = 20000\nbind = '127.0.0.1'\nproject = 'test'\n\
                 purpose = 'preview'\nholder = 'test'\nleased_at = '{stored}'\n\
                 expires_at = '2026-11-30T03:00:00Z'\n"
            ),
        )
        .unwrap();
        let offset = "2026-11-30t04:00:00.123456789+02:00";
        let request = || {
            Request::builder()
                .header(header::HOST, "localhost:8123")
                .header(TOKEN_HEADER, &credential)
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let (status, body) = runtime.block_on(dispatch(
            app.clone(),
            request()
                .method(Method::POST)
                .uri("/api/v1/leases/20000/renew")
                .header(header::CONTENT_TYPE, JSON_TYPE)
                .body(Body::from(json!({"leased_at": offset}).to_string()))
                .unwrap(),
        ));
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["leased_at"], stored);

        let (status, body) = runtime.block_on(dispatch(
            app,
            request()
                .method(Method::DELETE)
                .uri(format!(
                    "/api/v1/leases/20000?leased_at={}",
                    offset.replace('+', "%2B")
                ))
                .body(Body::empty())
                .unwrap(),
        ));
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["leased_at"], stored);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn router_applies_guards_to_handlers_and_fallbacks_without_sockets() {
        let fixture = crate::test_support::TempDir::new();
        let (app, credential) = fixture_router(&fixture);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();

        let (status, body) = runtime.block_on(dispatch(
            app.clone(),
            Request::builder()
                .uri("/missing")
                .body(Body::empty())
                .unwrap(),
        ));
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(body["error"]["kind"], "Forbidden");

        let body = r#"{"project":"demo","purpose":"fixture"}"#;
        let post = || {
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/leases")
                .header(header::HOST, "localhost:8123")
        };
        let (status, _) = runtime.block_on(dispatch(
            app.clone(),
            post().body(Body::from(body)).unwrap(),
        ));
        assert_eq!(status, StatusCode::UNAUTHORIZED);

        let (status, rejection) = runtime.block_on(dispatch(
            app.clone(),
            post()
                .header(TOKEN_HEADER, &credential)
                .header(TOKEN_HEADER, &credential)
                .header(header::CONTENT_TYPE, JSON_TYPE)
                .body(Body::from(body))
                .unwrap(),
        ));
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(rejection["error"]["kind"], "Unauthorized");

        let (status, _) = runtime.block_on(dispatch(
            app.clone(),
            post()
                .header(TOKEN_HEADER, &credential)
                .body(Body::from(body))
                .unwrap(),
        ));
        assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);

        let (status, rejection) = runtime.block_on(dispatch(
            app.clone(),
            post()
                .header(TOKEN_HEADER, &credential)
                .header(header::CONTENT_TYPE, "application/problem+json")
                .body(Body::from(body))
                .unwrap(),
        ));
        assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert_eq!(rejection["error"]["kind"], "UnsupportedMediaType");

        let (status, body) = runtime.block_on(dispatch(
            app.clone(),
            post()
                .header(TOKEN_HEADER, &credential)
                .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
                .body(Body::from(body))
                .unwrap(),
        ));
        assert_eq!(status, StatusCode::CREATED);
        let port = body["port"].as_u64().unwrap();

        let (status, body) = runtime.block_on(dispatch(
            app,
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/api/v1/leases/{port}"))
                .header(header::HOST, "127.0.0.1:8123")
                .header(TOKEN_HEADER, &credential)
                .body(Body::empty())
                .unwrap(),
        ));
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["tier"], "lease");
        assert_eq!(body["port"], port);
    }

    #[test]
    fn list_query_uses_cli_filter_values() {
        let (kind, role) = list_filters(Some("kind=third%2Dparty&role=%73ervice")).unwrap();
        assert!(matches!(kind, Some(KindArg::ThirdParty)));
        assert!(matches!(role, Some(RoleArg::Service)));
        for query in [
            "kind=unknown",
            "role=invalid",
            "kind=ours&kind=system",
            "role=%",
            "%ff=x",
            "other=1",
        ] {
            let result = list_filters(Some(query));
            assert_eq!(result.err().unwrap().status, StatusCode::BAD_REQUEST);
        }
    }
}
