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
    port: NonZeroU16,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ListInput {
    kind: Option<KindFilter>,
    role: Option<PortRole>,
    #[serde(default)]
    drift: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct LeaseInput {
    project: String,
    purpose: String,
    /// Positive integer followed by s, m, h or d, such as 2h. Defaults to the configured lease duration.
    #[serde(default, deserialize_with = "deserialize_duration")]
    #[schemars(with = "Option<String>", regex(pattern = "^[0-9]*[1-9][0-9]*[smhd]$"))]
    duration: Option<SignedDuration>,
    /// Optional process ID that informs lease reclamation.
    pid: Option<NonZeroU32>,
    bind: Option<IpAddr>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RenewInput {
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
    port: NonZeroU16,
    /// Original RFC 3339 lease identity from troll.
    #[serde(deserialize_with = "deserialize_required_leased_at")]
    #[schemars(with = "String")]
    leased_at: OffsetDateTime,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ClaimInput {
    port: NonZeroU16,
    project: String,
    service: String,
    role: Option<PortRole>,
    bind: Option<IpAddr>,
    container: Option<String>,
    used_by: Option<Vec<String>>,
}

fn deserialize_duration<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<SignedDuration>, D::Error> {
    Option::<String>::deserialize(deserializer)?
        .as_deref()
        .map(parse_duration)
        .transpose()
        .map_err(serde::de::Error::custom)
}

fn deserialize_required_leased_at<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<OffsetDateTime, D::Error> {
    parse_leased_at(&String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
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
        description = "Lease a known port for a temporary process. Release when done. \
                       An expired lease on a silent port is removed by troll sweep or the HTTP \
                       service's sweep (hourly by default). It stays overdue while the port listens. \
                       Tests bind port 0 and never lease. After cancellation, timeout or failure, \
                       use troll_check before retrying. Use troll_list if you need to find the port."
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
                       Pass the original leased_at. If you only know the port, use troll_check or \
                       troll_list. Tests bind port 0 and never lease. After cancellation, timeout \
                       or failure, use troll_check before retrying."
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
        description = "Release a lease when done. Pass the original leased_at. If you only know \
                       the port, use troll_check or troll_list. Release permanent claims from the \
                       command line. After cancellation, timeout or failure, use troll_check \
                       before retrying."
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
        description = "Register a project's long-lived service or app port permanently. Prefer a \
                       lease when unsure. Tests bind port 0 and never lease. After cancellation, \
                       timeout or failure, use troll_check before retrying."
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
        // rmcp's router converts argument deserialization errors to tool results.
        // Invoke the fixed route directly to preserve their JSON-RPC error code.
        (route.call)(ToolCallContext::new(self, request, context)).await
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
            serde_json::to_value(ErrorOutput::new(kind, message.trim_end(), exit_code))
                .map(CallToolResult::structured_error)
                .map_err(|error| ErrorData::internal_error(error.to_string(), None))
        }
    }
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
