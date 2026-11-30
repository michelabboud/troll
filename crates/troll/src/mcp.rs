use std::{
    borrow::Cow,
    io,
    net::IpAddr,
    num::{NonZeroU16, NonZeroU32},
};

use rmcp::{
    ErrorData, RoleServer, ServerHandler, ServiceExt,
    handler::server::{
        tool::{ToolCallContext, ToolRouter},
        wrapper::Parameters,
    },
    model::{
        CallToolRequestMethod, CallToolRequestParams, CallToolResponse, CallToolResult,
        ConstString, CustomRequest, CustomResult, ErrorCode, Implementation, ProtocolVersion,
        ServerCapabilities, ServerConfig,
    },
    schemars::{self, JsonSchema},
    service::{QuitReason, RequestContext, ServerInitializeError},
    tool, tool_handler, tool_router,
};
use serde::{Deserialize, Deserializer, Serialize};
use time::{OffsetDateTime, SignedDuration};
use tokio::{runtime::Builder, task::spawn_blocking};
use troll_core::parse_duration;

use crate::{
    cli::{ClaimArgs, KindArg, LeaseArgs, RoleArg},
    commands::{Context, inspect, list, registry, timestamp::parse_leased_at},
    error::{CliError, ErrorOutput},
};

const PRIMARY_PROTOCOL_VERSION: ProtocolVersion = ProtocolVersion::V_2026_07_28;
const SUPPORTED_PROTOCOL_VERSIONS: &[ProtocolVersion] =
    &[PRIMARY_PROTOCOL_VERSION, ProtocolVersion::V_2025_11_25];

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
enum KindFilter {
    Ours,
    System,
    ThirdParty,
}

impl From<KindFilter> for KindArg {
    fn from(kind: KindFilter) -> Self {
        match kind {
            KindFilter::Ours => Self::Ours,
            KindFilter::System => Self::System,
            KindFilter::ThirdParty => Self::ThirdParty,
        }
    }
}

#[derive(Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum PortRole {
    #[default]
    App,
    Service,
}

impl From<PortRole> for RoleArg {
    fn from(role: PortRole) -> Self {
        match role {
            PortRole::App => Self::App,
            PortRole::Service => Self::Service,
        }
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct CheckInput {
    #[serde(deserialize_with = "deserialize_port")]
    port: NonZeroU16,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ListInput {
    #[serde(deserialize_with = "deserialize_kind", default)]
    kind: Option<KindFilter>,
    #[serde(deserialize_with = "deserialize_role", default)]
    role: Option<PortRole>,
    #[serde(deserialize_with = "deserialize_drift", default)]
    drift: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct LeaseInput {
    #[serde(deserialize_with = "deserialize_project")]
    project: String,
    #[serde(deserialize_with = "deserialize_purpose")]
    purpose: String,
    /// Positive integer followed by s, m, h or d, such as 2h. Defaults to the configured lease duration.
    #[serde(default, deserialize_with = "deserialize_duration")]
    #[schemars(with = "Option<String>", regex(pattern = "^[0-9]*[1-9][0-9]*[smhd]$"))]
    duration: Option<SignedDuration>,
    /// Optional process ID that informs lease reclamation.
    #[serde(deserialize_with = "deserialize_pid", default)]
    pid: Option<NonZeroU32>,
    #[serde(deserialize_with = "deserialize_bind", default)]
    bind: Option<IpAddr>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RenewInput {
    #[serde(deserialize_with = "deserialize_port")]
    port: NonZeroU16,
    /// Positive integer followed by s, m, h or d, such as 2h. Defaults to the configured lease duration.
    #[serde(default, deserialize_with = "deserialize_duration")]
    #[schemars(with = "Option<String>", regex(pattern = "^[0-9]*[1-9][0-9]*[smhd]$"))]
    duration: Option<SignedDuration>,
    /// Original RFC 3339 lease identity from troll.
    #[serde(deserialize_with = "deserialize_required_leased_at")]
    #[schemars(with = "String")]
    leased_at: OffsetDateTime,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ReleaseInput {
    #[serde(deserialize_with = "deserialize_port")]
    port: NonZeroU16,
    /// Original RFC 3339 lease identity from troll.
    #[serde(deserialize_with = "deserialize_required_leased_at")]
    #[schemars(with = "String")]
    leased_at: OffsetDateTime,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ClaimInput {
    #[serde(deserialize_with = "deserialize_port")]
    port: NonZeroU16,
    #[serde(deserialize_with = "deserialize_project")]
    project: String,
    #[serde(deserialize_with = "deserialize_service")]
    service: String,
    #[serde(deserialize_with = "deserialize_role", default)]
    role: Option<PortRole>,
    #[serde(deserialize_with = "deserialize_bind", default)]
    bind: Option<IpAddr>,
    #[serde(deserialize_with = "deserialize_container", default)]
    container: Option<String>,
    #[serde(deserialize_with = "deserialize_used_by", default)]
    used_by: Option<Vec<String>>,
}

// Serde's value errors do not identify the field on a JSON object. Add that
// context at each input boundary so clients can correct a rejected argument.
macro_rules! field_deserializer {
    ($($function:ident => $field:literal),+ $(,)?) => {$ (
        fn $function<'de, D, T>(deserializer: D) -> Result<T, D::Error>
        where
            D: Deserializer<'de>,
            T: Deserialize<'de>,
        {
            T::deserialize(deserializer)
                .map_err(|error| serde::de::Error::custom(format!("{}: {error}", $field)))
        }
    )+};
}

field_deserializer! {
    deserialize_port => "port",
    deserialize_kind => "kind",
    deserialize_role => "role",
    deserialize_drift => "drift",
    deserialize_project => "project",
    deserialize_service => "service",
    deserialize_purpose => "purpose",
    deserialize_pid => "pid",
    deserialize_bind => "bind",
    deserialize_container => "container",
    deserialize_used_by => "used_by",
}

fn deserialize_duration<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<SignedDuration>, D::Error> {
    let duration = Option::<String>::deserialize(deserializer)
        .map_err(|error| serde::de::Error::custom(format!("duration: {error}")))?;
    duration
        .as_deref()
        .map(parse_duration)
        .transpose()
        .map_err(|error| serde::de::Error::custom(format!("duration: {error}")))
}

fn deserialize_required_leased_at<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<OffsetDateTime, D::Error> {
    let value = String::deserialize(deserializer)
        .map_err(|error| serde::de::Error::custom(format!("leased_at: {error}")))?;
    parse_leased_at(&value).map_err(|error| serde::de::Error::custom(format!("leased_at: {error}")))
}

struct TrollServer {
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl TrollServer {
    #[tool(
        description = "Check whether a fixed port is registered or listening before you bind it. Tests bind port 0 so the operating system chooses the port. Tests never lease."
    )]
    async fn troll_check(
        &self,
        Parameters(input): Parameters<CheckInput>,
    ) -> Result<CallToolResult, ErrorData> {
        run_tool(move |context| inspect::build_check(context, input.port.get())).await
    }

    #[tool(
        description = "See registered ports and live listeners. Set drift to true to see where they differ. Tests bind port 0 and never lease."
    )]
    async fn troll_list(
        &self,
        Parameters(input): Parameters<ListInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let kind = input.kind.map(|kind| KindArg::from(kind).into());
        let role = input.role.map(|role| RoleArg::from(role).into());
        if input.drift {
            run_tool(move |context| list::build_drift(context, kind, role)).await
        } else {
            run_tool(move |context| inspect::build_list(context, kind, role)).await
        }
    }

    #[tool(
        description = "Lease the lowest free port in the configured range. Keep the leased_at from \
                       your own lease reply to renew or release. If you no longer have it, let the \
                       lease expire. \
                       Durations above the maximum are refused. A sweep reclaims a silent port \
                       after expiry, or earlier if the supplied pid has exited. Tests bind port 0 \
                       and never lease. If a lease reply was lost, do not renew or release any lease \
                       you find. Take a new lease if needed and let the unknown one expire. \
                       Run troll sweep to reclaim silent expired leases."
    )]
    async fn troll_lease(
        &self,
        Parameters(input): Parameters<LeaseInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let args = LeaseArgs {
            project: input.project,
            purpose: input.purpose,
            duration: input.duration,
            pid: input.pid.map(NonZeroU32::get),
            bind: input.bind,
        };
        run_tool(move |context| registry::build_lease(context, args)).await
    }

    #[tool(
        description = "Set expiry to now plus the duration (configured default if omitted, capped \
                       at the configured maximum). A shorter duration can shorten the lease. \
                       Pass the leased_at from your own lease reply. If you no longer have it, \
                       let the lease expire. Tests bind port 0 and never lease. After cancellation, timeout \
                       or failure, wait for the lock timeout (10 seconds by default), then use \
                       troll_check or troll_list. A negative snapshot may precede the call reaching \
                       the lock. Check again later. Retry only with the same leased_at. A different \
                       leased_at identifies a replacement. Leave it alone. If a lease reply was \
                       lost, do not renew or release any lease you find. Take a new lease if needed \
                       and let the unknown one expire. Run troll sweep to reclaim silent expired leases."
    )]
    async fn troll_renew(
        &self,
        Parameters(input): Parameters<RenewInput>,
    ) -> Result<CallToolResult, ErrorData> {
        run_tool(move |context| {
            registry::build_renew(
                context,
                input.port.get(),
                input.duration,
                Some(input.leased_at),
            )
        })
        .await
    }

    #[tool(
        description = "Release a lease when done. Pass the leased_at from your own lease reply. \
                       If you no longer have it, let the lease expire. Release permanent claims from \
                       the command line. After cancellation, timeout or failure, wait for the lock \
                       timeout (10 seconds by default), then use troll_check or troll_list. A negative \
                       snapshot may precede the call reaching the lock. Check again later. \
                       Retry only with the same leased_at. A different leased_at identifies a \
                       replacement. Leave it alone. If a lease reply was lost, do not renew or \
                       release any lease you find. Take a new lease if needed and let the unknown \
                       one expire. Run troll sweep to reclaim silent expired leases."
    )]
    async fn troll_release(
        &self,
        Parameters(input): Parameters<ReleaseInput>,
    ) -> Result<CallToolResult, ErrorData> {
        run_tool(move |context| {
            registry::build_release_lease(context, input.port.get(), Some(input.leased_at))
        })
        .await
    }

    #[tool(
        description = "Register a project's long-lived service or app port permanently. Tests \
                       bind port 0 and never lease. After cancellation, \
                       timeout or failure, wait for the lock timeout (10 seconds by default), then \
                       use troll_check. A negative snapshot may precede the call reaching the lock. \
                       Check again later. Renew or release only with the leased_at from your own \
                       lease reply. If you no longer have it, let the lease expire. If a lease reply \
                       was lost, do not renew or release any lease you find. Take a new lease if needed \
                       and let the unknown one expire. \
                       Run troll sweep to reclaim silent expired leases."
    )]
    async fn troll_claim(
        &self,
        Parameters(input): Parameters<ClaimInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let args = ClaimArgs {
            port: input.port.get(),
            project: input.project,
            service: input.service,
            role: input.role.unwrap_or_default().into(),
            bind: input.bind,
            container: input.container,
            used_by: input.used_by,
        };
        run_tool(move |context| registry::build_claim(context, args)).await
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for TrollServer {
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let route = self
            .tool_router
            .map
            .get(request.name.as_ref())
            .ok_or_else(|| ErrorData::invalid_params("tool not found", None))?;
        // Keep unknown tools as protocol errors. Convert only rmcp's typed
        // argument extraction errors into troll's structured tool error envelope.
        match (route.call)(ToolCallContext::new(self, request, context)).await {
            Err(error)
                if error.code == ErrorCode::INVALID_PARAMS
                    && error
                        .message
                        .starts_with("failed to deserialize parameters:") =>
            {
                tool_error("InvalidRequest", &error.message, 2).map(Into::into)
            }
            result => result,
        }
    }

    async fn on_custom_request(
        &self,
        request: CustomRequest,
        _context: RequestContext<RoleServer>,
    ) -> Result<CustomResult, ErrorData> {
        // rmcp falls back to CustomRequest for malformed tools/call envelopes.
        if request.method == CallToolRequestMethod::VALUE {
            return Err(ErrorData::invalid_params(
                "invalid tools/call parameters",
                None,
            ));
        }
        Err(ErrorData::new(
            ErrorCode::METHOD_NOT_FOUND,
            request.method,
            None,
        ))
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Borrowed(SUPPORTED_PROTOCOL_VERSIONS)
    }

    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_protocol_version(PRIMARY_PROTOCOL_VERSION)
            .with_server_info(Implementation::new("troll", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Claim a port for a long-lived service or app that belongs in the registry. \
                 Lease a port when a temporary process needs a known port. \
                 Tests bind port 0 and let the operating system choose.",
            )
    }
}

async fn run_tool<T: Serialize>(
    build: impl FnOnce(&Context) -> Result<T, CliError> + Send + 'static,
) -> Result<CallToolResult, ErrorData> {
    // Load config per call, as the CLI does, so config errors are tool results.
    let result = spawn_blocking(move || {
        let context = Context::load()?;
        serde_json::to_value(build(&context)?).map_err(CliError::Json)
    })
    .await
    .unwrap_or_else(|error| Err(service_error("run the MCP tool", error)));
    match result {
        Ok(value) => Ok(CallToolResult::structured(value)),
        Err(error) => {
            let (kind, exit_code) = error.kind_and_code();
            let message = error.to_string();
            tool_error(kind, message.trim_end(), exit_code)
        }
    }
}

fn tool_error(
    kind: &'static str,
    message: &str,
    exit_code: u8,
) -> Result<CallToolResult, ErrorData> {
    serde_json::to_value(ErrorOutput::new(kind, message, exit_code))
        .map(CallToolResult::structured_error)
        .map_err(|error| ErrorData::internal_error(error.to_string(), None))
}

pub(crate) fn run() -> Result<(), CliError> {
    let runtime = Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| CliError::Serve("start the MCP runtime", error))?;
    runtime.block_on(serve_stdio())
}

async fn serve_stdio() -> Result<(), CliError> {
    let server = TrollServer {
        tool_router: TrollServer::tool_router(),
    };
    let service = match server.serve(rmcp::transport::stdio_pipes()).await {
        Ok(service) => service,
        Err(ServerInitializeError::ConnectionClosed(_)) => return Ok(()),
        Err(error) => return Err(service_error("initialize the MCP server", error)),
    };
    match service.waiting().await {
        Ok(QuitReason::JoinError(error)) | Err(error) => {
            Err(service_error("run the MCP server", error))
        }
        Ok(_) => Ok(()),
    }
}

fn service_error(
    operation: &'static str,
    error: impl Into<Box<dyn std::error::Error + Send + Sync>>,
) -> CliError {
    CliError::Serve(operation, io::Error::other(error))
}
