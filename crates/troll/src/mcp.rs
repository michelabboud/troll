mod wire;

use std::{
    borrow::Cow,
    io,
    net::IpAddr,
    num::{NonZeroU16, NonZeroU32},
    sync::Arc,
    time::Duration,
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
use tokio::{runtime::Builder, sync::Semaphore, task::spawn_blocking};
use troll_core::{Protocol, Zone, ZoneChanges, parse_duration};

use crate::{
    cli::{
        AppAllocationArgs, ClaimArgs, EditArgs, KindArg, LeaseArgs, ProtoFilterArg, ProtocolArg,
        RoleArg, WebArgs, WebScheme,
    },
    commands::{
        Context, app, edit, history, inspect, list, registry,
        timestamp::deserialize_required_leased_at, zone,
    },
    error::{CliError, ErrorOutput},
    json_object::JsonObject,
    serve::policy::PolicyStore,
};

const PRIMARY_PROTOCOL_VERSION: ProtocolVersion = ProtocolVersion::V_2026_07_28;
const SUPPORTED_PROTOCOL_VERSIONS: &[ProtocolVersion] =
    &[PRIMARY_PROTOCOL_VERSION, ProtocolVersion::V_2025_11_25];

// A cancelled request loses its response slot, but its blocking job can
// outlive it. Hold a separate permit through the end of that job.
const MAX_CALLS: usize = 16;
const MAX_DEPENDENTS: usize = 256;
tokio::task_local! {
    static PUBLICATION: troll_core::PublicationGate;
    static CANCELLED: Arc<dyn Fn() -> bool + Send + Sync>;
}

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
    /// Transport protocol ("tcp" or "udp"). Defaults to "tcp".
    #[serde(deserialize_with = "deserialize_protocol", default)]
    protocol: Option<ProtocolArg>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ListInput {
    #[serde(deserialize_with = "deserialize_kind", default)]
    kind: Option<KindFilter>,
    #[serde(deserialize_with = "deserialize_role", default)]
    role: Option<PortRole>,
    /// Filter by protocol ("all", "tcp", or "udp"). Defaults to "all".
    #[serde(deserialize_with = "deserialize_protocol_filter", default)]
    protocol: Option<ProtoFilterArg>,
    /// Include unregistered UDP sockets inside the OS ephemeral range.
    #[serde(default)]
    include_ephemeral_udp: bool,
    #[serde(deserialize_with = "deserialize_drift", default)]
    drift: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct LeaseInput {
    /// Unique 32 lowercase hex digits. Retry identical input with the same ID after a lost reply.
    #[serde(default, deserialize_with = "deserialize_present")]
    #[schemars(with = "Option<String>", regex(pattern = "^[a-f0-9]{32}$"))]
    request_id: Option<String>,
    #[serde(deserialize_with = "deserialize_project")]
    project: String,
    #[serde(deserialize_with = "deserialize_purpose")]
    purpose: String,
    /// Transport protocol ("tcp" or "udp"). Defaults to "tcp".
    #[serde(deserialize_with = "deserialize_protocol", default)]
    protocol: Option<ProtocolArg>,
    /// Positive integer followed by s, m, h or d, such as 2h. Defaults to the configured lease duration.
    #[serde(default, deserialize_with = "deserialize_duration")]
    #[schemars(with = "Option<String>", regex(pattern = "^[0-9]*[1-9][0-9]*[smhd]$"))]
    duration: Option<SignedDuration>,
    /// Optional process ID that informs lease reclamation.
    #[serde(deserialize_with = "deserialize_pid", default)]
    pid: Option<NonZeroU32>,
    #[serde(deserialize_with = "deserialize_bind", default)]
    bind: Option<IpAddr>,
    /// Component names for a temporary stack. Keep the returned group ID for renew and release.
    #[serde(deserialize_with = "deserialize_group", default)]
    group: Option<Vec<String>>,
    /// Optional named pool configured under [pools] in config.toml.
    #[serde(deserialize_with = "deserialize_pool", default)]
    pool: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("oneOf" = serde_json::json!([
    {"required": ["port", "leased_at"], "not": {"anyOf": [{"required": ["group"]}, {"required": ["if_tag"]}]}},
    {"required": ["group"], "not": {"anyOf": [{"required": ["port"]}, {"required": ["leased_at"]}]}},
])))]
struct RenewInput {
    #[serde(default, deserialize_with = "deserialize_target_port")]
    #[schemars(with = "NonZeroU16")]
    port: Option<NonZeroU16>,
    /// Transport protocol ("tcp" or "udp"). Defaults to "tcp".
    #[serde(deserialize_with = "deserialize_protocol", default)]
    protocol: Option<ProtocolArg>,
    /// Group ID returned when the stack was leased.
    #[serde(default, deserialize_with = "deserialize_present")]
    #[schemars(with = "String")]
    group: Option<String>,
    /// Complete group tag from the reviewed stack. Valid only with group.
    #[serde(default, deserialize_with = "deserialize_present")]
    #[schemars(with = "String")]
    if_tag: Option<String>,
    /// Positive integer followed by s, m, h or d, such as 2h. Defaults to the configured lease duration.
    #[serde(default, deserialize_with = "deserialize_duration")]
    #[schemars(with = "Option<String>", regex(pattern = "^[0-9]*[1-9][0-9]*[smhd]$"))]
    duration: Option<SignedDuration>,
    /// Original RFC 3339 lease identity from troll. Required with port.
    #[serde(default, deserialize_with = "deserialize_target_leased_at")]
    #[schemars(with = "String")]
    leased_at: Option<OffsetDateTime>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("oneOf" = serde_json::json!([
    {"required": ["port", "leased_at"], "not": {"anyOf": [{"required": ["group"]}, {"required": ["claim"]}]}},
    {"required": ["group"], "not": {"anyOf": [{"required": ["port"]}, {"required": ["leased_at"]}, {"required": ["claim"]}]}},
    {"required": ["claim"], "not": {"anyOf": [{"required": ["port"]}, {"required": ["leased_at"]}, {"required": ["group"]}, {"required": ["if_tag"]}]}},
])))]
struct ReleaseInput {
    #[serde(default, deserialize_with = "deserialize_target_port")]
    #[schemars(with = "NonZeroU16")]
    port: Option<NonZeroU16>,
    /// Transport protocol ("tcp" or "udp"). Defaults to "tcp".
    #[serde(deserialize_with = "deserialize_protocol", default)]
    protocol: Option<ProtocolArg>,
    /// Original RFC 3339 lease identity from troll. Required with port.
    #[serde(default, deserialize_with = "deserialize_target_leased_at")]
    #[schemars(with = "String")]
    leased_at: Option<OffsetDateTime>,
    /// Group ID returned when the stack was leased.
    #[serde(default, deserialize_with = "deserialize_present")]
    #[schemars(with = "String")]
    group: Option<String>,
    /// Reviewed lease tag (with port and leased_at) or stack group_tag (with group).
    #[serde(default, deserialize_with = "deserialize_present")]
    #[schemars(with = "String")]
    if_tag: Option<String>,
    /// Release a permanent claim.
    #[serde(default, deserialize_with = "deserialize_release_claim")]
    #[schemars(with = "ReleaseClaimInput")]
    claim: Option<JsonObject<ReleaseClaimInput>>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ReleaseClaimInput {
    #[serde(deserialize_with = "deserialize_port")]
    port: NonZeroU16,
    /// Transport protocol ("tcp" or "udp"). Defaults to "tcp".
    #[serde(deserialize_with = "deserialize_protocol", default)]
    protocol: Option<ProtocolArg>,
    /// Permit release of a service with dependent projects.
    #[serde(default)]
    force_shared: bool,
    /// Optional tag returned by troll_check for the confirmed claim.
    tag: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ClaimInput {
    #[serde(deserialize_with = "deserialize_port")]
    port: NonZeroU16,
    /// Transport protocol ("tcp" or "udp"). Defaults to "tcp".
    #[serde(deserialize_with = "deserialize_protocol", default)]
    protocol: Option<ProtocolArg>,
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
    #[schemars(extend("maxItems" = MAX_DEPENDENTS))]
    used_by: Option<Vec<String>>,
    /// Local web path, such as /admin.
    web: Option<String>,
    web_scheme: Option<WebScheme>,
    component: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct EditInput {
    #[serde(deserialize_with = "deserialize_port")]
    port: NonZeroU16,
    /// Transport protocol ("tcp" or "udp"). Defaults to "tcp".
    #[serde(deserialize_with = "deserialize_protocol", default)]
    protocol: Option<ProtocolArg>,
    /// The entry tag returned by troll_check.
    tag: String,
    #[serde(deserialize_with = "deserialize_edit_fields")]
    #[schemars(with = "EditFields")]
    changes: JsonObject<EditFields>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct EditFields {
    service: Option<String>,
    role: Option<PortRole>,
    bind: Option<IpAddr>,
    #[serde(deserialize_with = "deserialize_used_by", default)]
    #[schemars(extend("maxItems" = MAX_DEPENDENTS))]
    used_by: Option<Vec<String>>,
    #[serde(default)]
    clear_used_by: bool,
    /// Set the container name or pass null to clear it.
    #[serde(default, deserialize_with = "edit::deserialize_nullable_string")]
    #[schemars(with = "Option<String>")]
    container: Option<Option<String>>,
    /// Local web path, such as /admin.
    web: Option<String>,
    web_scheme: Option<WebScheme>,
    #[serde(default)]
    no_web: bool,
    component: Option<String>,
    #[serde(default)]
    no_component: bool,
}

impl TryFrom<EditFields> for edit::EditChanges {
    type Error = CliError;

    fn try_from(fields: EditFields) -> Result<Self, Self::Error> {
        EditArgs {
            tag: None,
            service: fields.service,
            role: fields.role.map(Into::into),
            bind: fields.bind,
            used_by: fields.used_by,
            clear_used_by: fields.clear_used_by,
            clear_container: fields.container == Some(None),
            container: fields.container.flatten(),
            web: WebArgs {
                web: fields.web,
                web_scheme: fields.web_scheme,
            },
            no_web: fields.no_web,
            component: fields.component,
            no_component: fields.no_component,
        }
        .try_into()
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct LeaseEditInput {
    #[serde(deserialize_with = "deserialize_port")]
    port: NonZeroU16,
    /// Transport protocol ("tcp" or "udp"). Defaults to "tcp".
    #[serde(deserialize_with = "deserialize_protocol", default)]
    protocol: Option<ProtocolArg>,
    /// The entry tag returned by troll_check.
    tag: String,
    purpose: Option<String>,
    /// Positive integer followed by s, m, h or d, such as 2h. Omit to keep the current expiry.
    #[serde(default, deserialize_with = "deserialize_duration")]
    #[schemars(with = "Option<String>", regex(pattern = "^[0-9]*[1-9][0-9]*[smhd]$"))]
    duration: Option<SignedDuration>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
#[schemars(extend("type" = "object"))]
enum ZoneInput {
    Add {
        label: String,
        /// Single ports and inclusive ranges, for example ["0-1023", "8080"].
        ports: Vec<String>,
        reason: Option<String>,
        /// Optional protocol restriction ("tcp" or "udp"). Omit for both.
        #[serde(deserialize_with = "deserialize_protocol", default)]
        protocol: Option<ProtocolArg>,
        #[serde(default)]
        disabled: bool,
    },
    List {},
    Enable {
        label: String,
    },
    Disable {
        label: String,
    },
    Edit {
        label: String,
        /// The zone tag returned by troll_zone list.
        tag: String,
        /// Omit to keep the reason or pass null to clear it.
        #[serde(default, deserialize_with = "edit::deserialize_nullable_string")]
        #[schemars(with = "Option<String>")]
        reason: Option<Option<String>>,
        /// Replacement port list. Omit to keep the current ranges.
        ports: Option<Vec<String>>,
        /// Omit to keep protocol unchanged, pass null for both, or "tcp"/"udp".
        #[serde(default, deserialize_with = "deserialize_nullable_protocol")]
        #[schemars(with = "Option<ProtocolArg>")]
        protocol: Option<Option<ProtocolArg>>,
    },
    Remove {
        label: String,
        /// Optional tag returned by troll_zone list for the confirmed zone.
        tag: Option<String>,
    },
}

#[derive(Deserialize, JsonSchema)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
#[schemars(extend("type" = "object"))]
enum HistoryInput {
    List {},
    Show { id: String },
    Restore { id: String },
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AppAllocationInput {
    app: String,
    /// Component names, with :service for supporting services.
    components: Vec<String>,
    /// Optional pins in COMPONENT=PORT form.
    #[serde(default)]
    pins: Vec<String>,
    bind: Option<IpAddr>,
}

impl From<AppAllocationInput> for AppAllocationArgs {
    fn from(input: AppAllocationInput) -> Self {
        Self {
            app: input.app,
            components: input.components,
            pins: input.pins,
            bind: input.bind,
        }
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
#[schemars(extend("type" = "object"))]
enum AppInput {
    Reserve(AppAllocationInput),
    Show {
        app: String,
    },
    Add(AppAllocationInput),
    Remove {
        app: String,
        component: String,
        #[serde(default)]
        force_shared: bool,
        /// Optional tag returned by troll_check or troll_app show for the confirmed component.
        tag: Option<String>,
    },
    Edit {
        app: String,
        component: String,
        /// The component's entry tag returned by troll_check.
        tag: String,
        #[serde(deserialize_with = "deserialize_edit_fields")]
        #[schemars(with = "EditFields")]
        changes: JsonObject<EditFields>,
    },
    Release {
        app: String,
        /// The app name, typed again to confirm release.
        confirm: String,
        /// Optional app tag returned by troll_app show for the confirmed membership.
        tag: Option<String>,
    },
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
    deserialize_protocol => "protocol",
    deserialize_protocol_filter => "protocol",
    deserialize_kind => "kind",
    deserialize_role => "role",
    deserialize_drift => "drift",
    deserialize_project => "project",
    deserialize_service => "service",
    deserialize_purpose => "purpose",
    deserialize_pid => "pid",
    deserialize_bind => "bind",
    deserialize_container => "container",
    deserialize_group => "group",
    deserialize_pool => "pool",
}

fn deserialize_used_by<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<String>>, D::Error> {
    let entries = Option::<Vec<String>>::deserialize(d)
        .map_err(|_| serde::de::Error::custom("used_by: expected an array of project names"))?;
    if entries.as_ref().is_some_and(|v| v.len() > MAX_DEPENDENTS) {
        return Err(serde::de::Error::custom(format!(
            "used_by: expected at most {MAX_DEPENDENTS} projects"
        )));
    }
    Ok(entries)
}

fn deserialize_nullable_protocol<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Option<ProtocolArg>>, D::Error> {
    Option::<ProtocolArg>::deserialize(deserializer)
        .map(Some)
        .map_err(|error| serde::de::Error::custom(format!("protocol: {error}")))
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

fn deserialize_present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

// Serde errors can contain fragments of the submitted arguments.
fn deserialize_release_claim<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<JsonObject<ReleaseClaimInput>>, D::Error> {
    deserialize_present(deserializer).map_err(|_| {
        serde::de::Error::custom("invalid claim: expected an object matching the input schema")
    })
}

fn deserialize_edit_fields<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<JsonObject<EditFields>, D::Error> {
    JsonObject::deserialize(deserializer).map_err(|_| {
        serde::de::Error::custom("invalid changes: expected an object matching the input schema")
    })
}

fn deserialize_target_port<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<NonZeroU16>, D::Error> {
    deserialize_port(deserializer).map(Some)
}

fn deserialize_target_leased_at<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<OffsetDateTime>, D::Error> {
    deserialize_required_leased_at(deserializer).map(Some)
}

struct TrollServer {
    tool_router: ToolRouter<Self>,
    calls: Arc<Semaphore>,
    publication: troll_core::PublicationGate,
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
        let protocol: Protocol = input.protocol.unwrap_or_default().into();
        run_tool(move |context| inspect::build_tagged_check(context, input.port.get(), protocol))
            .await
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
        let protocol = input.protocol.and_then(ProtoFilterArg::into_option);
        let include_ephemeral_udp = input.include_ephemeral_udp;
        if input.drift {
            run_tool(move |context| {
                list::build_drift(context, kind, role, protocol, include_ephemeral_udp)
            })
            .await
        } else {
            run_tool(move |context| {
                inspect::build_list(context, kind, role, protocol, include_ephemeral_udp)
            })
            .await
        }
    }

    #[tool(
        description = "Lease the lowest free port in the configured range, or set group to lease one \
                       port per component. For lost-reply recovery, supply request_id before creation and retry the same arguments and ID. Without a request ID, use the lost-reply guidance below. For a group, keep the returned ID for troll_renew or \
                       troll_release. For a single port, keep the leased_at from your own lease reply to renew or release. If you no longer have it, let the \
                       lease expire. \
                       Durations above the maximum are refused. A sweep reclaims a silent port \
                       after expiry, or earlier if the supplied pid has exited. Tests bind port 0 \
                       and never lease. If a lease reply was lost, do not renew or release any lease \
                       you find. Take a new lease if needed and let the unknown one expire. \
                       For a sweep, use the console or HTTP API with reviewed lease identities, or review troll sweep --dry-run first if you administer the whole registry."
    )]
    async fn troll_lease(
        &self,
        Parameters(input): Parameters<LeaseInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let args = LeaseArgs {
            request_id: input.request_id,
            proto: input.protocol.unwrap_or_default(),
            project: input.project,
            purpose: input.purpose,
            duration: input.duration,
            pid: input.pid.map(NonZeroU32::get),
            bind: input.bind,
            pool: input.pool,
        };
        if let Some(components) = input.group {
            run_tool(move |context| registry::build_lease_group(context, args, components)).await
        } else {
            run_tool(move |context| registry::build_lease(context, args)).await
        }
    }

    #[tool(
        description = "Set expiry to now plus the duration (configured default if omitted, capped \
                       at the configured maximum). A shorter duration can shorten the lease. \
                       Use group to renew an entire stack under the server's holder. Include if_tag \
                       from the reviewed stack to refuse changed membership or edits. For a single port, \
                       pass the leased_at from your own lease reply. If you no longer have it, \
                       let the lease expire. Tests bind port 0 and never lease. After cancellation, timeout \
                       or failure, wait for the lock timeout (10 seconds by default), then use \
                       troll_check or troll_list. A negative snapshot may precede the call reaching \
                       the lock. Check again later. For a single lease, retry only with the same \
                       leased_at. A different leased_at identifies a replacement. Leave it alone. If a lease reply was \
                       lost, do not renew or release any lease you find. Take a new lease if needed \
                       and let the unknown one expire. For a sweep, use the console or HTTP API with reviewed lease identities, or review troll sweep --dry-run first if you administer the whole registry."
    )]
    async fn troll_renew(
        &self,
        Parameters(input): Parameters<RenewInput>,
    ) -> Result<CallToolResult, ErrorData> {
        match (input.port, input.leased_at, input.group, input.if_tag) {
            (Some(port), Some(leased_at), None, None) => {
                let protocol: Protocol = input.protocol.unwrap_or_default().into();
                run_tool(move |context| {
                    registry::build_renew(
                        context,
                        port.get(),
                        protocol,
                        input.duration,
                        Some(leased_at),
                        None,
                    )
                })
                .await
            }
            (None, None, Some(group), tag) => {
                run_tool(move |context| {
                    registry::build_renew_group(context, group, input.duration, tag.as_deref())
                })
                .await
            }
            _ => tool_error(
                "InvalidRequest",
                "supply either port and leased_at, or group with optional if_tag",
                2,
            ),
        }
    }

    #[tool(
        description = "Release a single lease using the leased_at from your own lease reply. \
                       If you no longer have it, let the lease expire. Use group to release an entire \
                       stack under the server's holder. Supply if_tag with the reviewed lease tag or stack group_tag to refuse changes. Use claim to release a permanent port. \
                       Include the claim's tag from troll_check to release the version you confirmed. \
                       After cancellation, timeout or failure, wait for the lock \
                       timeout (10 seconds by default), then use troll_check or troll_list. A negative \
                       snapshot may precede the call reaching the lock. Check again later. \
                       For a single lease, retry only with the same leased_at. A different leased_at \
                       identifies a replacement. Leave it alone. If a lease reply was lost, do not renew \
                       or release any lease you find. Take a new lease if needed and let the unknown \
                       one expire. For a sweep, use the console or HTTP API with reviewed lease identities, or review troll sweep --dry-run first if you administer the whole registry."
    )]
    async fn troll_release(
        &self,
        Parameters(input): Parameters<ReleaseInput>,
    ) -> Result<CallToolResult, ErrorData> {
        match (input.port, input.leased_at, input.group, input.claim) {
            (Some(port), Some(leased_at), None, None) => {
                let protocol: Protocol = input.protocol.unwrap_or_default().into();
                run_tool(move |context| {
                    registry::build_release_lease(
                        context,
                        port.get(),
                        protocol,
                        Some(leased_at),
                        input.if_tag.as_deref(),
                    )
                })
                .await
            }
            (None, None, Some(group), None) => {
                run_tool(move |context| {
                    registry::build_release_group(context, group, input.if_tag.as_deref())
                })
                .await
            }
            (None, None, None, Some(JsonObject(claim))) if input.if_tag.is_none() => {
                let protocol: Protocol = claim.protocol.unwrap_or_default().into();
                run_tool(move |context| {
                    registry::build_release_claim(
                        context,
                        claim.port.get(),
                        protocol,
                        claim.force_shared,
                        claim.tag.as_deref(),
                    )
                })
                .await
            }
            _ => tool_error(
                "InvalidRequest",
                "supply exactly one of port and leased_at, group, or claim (use claim.tag instead of if_tag for claims)",
                2,
            ),
        }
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
                       For a sweep, use the console or HTTP API with reviewed lease identities, or review troll sweep --dry-run first if you administer the whole registry."
    )]
    async fn troll_claim(
        &self,
        Parameters(input): Parameters<ClaimInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let args = ClaimArgs {
            port: input.port.get(),
            proto: input.protocol.unwrap_or_default(),
            project: input.project,
            service: input.service,
            role: input.role.unwrap_or_default().into(),
            bind: input.bind,
            container: input.container,
            used_by: input.used_by,
            web: WebArgs {
                web: input.web,
                web_scheme: input.web_scheme,
            },
            component: input.component,
        };
        run_tool(move |context| registry::build_claim(context, args)).await
    }

    #[tool(
        description = "Edit, never release and re-claim, to change a permanent entry. Read the entry's tag \
                       with troll_check first. On a stale tag, read again and retry only if the change \
                       still makes sense. After a timeout or other failure, check the current entry before \
                       retrying. Tests bind port 0 and never claim."
    )]
    async fn troll_edit(
        &self,
        Parameters(input): Parameters<EditInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let JsonObject(changes) = input.changes;
        let protocol: Protocol = input.protocol.unwrap_or_default().into();
        run_tool(move |context| {
            edit::build_edit(
                context,
                input.port.get(),
                protocol,
                Some(&input.tag),
                changes.try_into()?,
            )
        })
        .await
    }

    #[tool(
        description = "Edit a lease in place to change its purpose or expiry. Read the entry's tag with \
                       troll_check first. On a stale tag, read again and retry only if the change still \
                       makes sense. After a timeout or other failure, check that you still have the same \
                       lease before retrying. Edit, never release and re-claim. Tests bind port 0 and \
                       never lease."
    )]
    async fn troll_lease_edit(
        &self,
        Parameters(input): Parameters<LeaseEditInput>,
    ) -> Result<CallToolResult, ErrorData> {
        let protocol: Protocol = input.protocol.unwrap_or_default().into();
        run_tool(move |context| {
            edit::build_lease_edit(
                context,
                input.port.get(),
                protocol,
                Some(&input.tag),
                input.purpose,
                input.duration,
            )
        })
        .await
    }

    #[tool(
        description = "Add, list, edit, enable, disable or remove red zones for future port allocations. \
                       Edit requires the zone tag from list. Use that tag to remove the confirmed zone. \
                       Review any reported conflicts with existing claims or leases. After a failure, \
                       list the zones to confirm the current policy before retrying. Tests bind port 0."
    )]
    async fn troll_zone(
        &self,
        Parameters(input): Parameters<ZoneInput>,
    ) -> Result<CallToolResult, ErrorData> {
        match input {
            ZoneInput::Add {
                label,
                ports,
                reason,
                protocol,
                disabled,
            } => {
                run_tool(move |context| {
                    zone::build_zone_add(
                        context,
                        Zone {
                            label,
                            ports,
                            reason,
                            protocol: protocol.map(Into::into),
                            enabled: !disabled,
                        },
                    )
                })
                .await
            }
            ZoneInput::List {} => run_tool(zone::build_zone_list).await,
            ZoneInput::Enable { label } => {
                run_tool(move |context| zone::build_zone_enabled(context, &label, true)).await
            }
            ZoneInput::Disable { label } => {
                run_tool(move |context| zone::build_zone_enabled(context, &label, false)).await
            }
            ZoneInput::Edit {
                label,
                tag,
                reason,
                ports,
                protocol,
            } => {
                run_tool(move |context| {
                    zone::build_zone_edit_if_match(
                        context,
                        &label,
                        &tag,
                        ZoneChanges {
                            reason,
                            ports,
                            protocol: protocol.map(|opt| opt.map(Into::into)),
                        },
                        None,
                    )
                })
                .await
            }
            ZoneInput::Remove { label, tag } => {
                run_tool(move |context| zone::build_zone_remove(context, &label, tag.as_deref()))
                    .await
            }
        }
    }

    #[tool(
        description = "Reserve several permanent ports for a new app, show its entries, or add, remove \
                       or edit a component. To release the whole app, pass its name again in confirm. \
                       Use the app tag or component tag from show to release the version you confirmed. \
                       After a failure, show the app before retrying. Edit, never release and re-claim. \
                       For an edit, read the entry's tag with troll_check first. On a stale tag, read \
                       again and retry only if the change still makes sense. Tests bind port 0."
    )]
    async fn troll_app(
        &self,
        Parameters(input): Parameters<AppInput>,
    ) -> Result<CallToolResult, ErrorData> {
        match input {
            AppInput::Reserve(args) => {
                run_tool(move |context| app::build_app_reserve(context, args.into())).await
            }
            AppInput::Show { app } => {
                run_tool(move |context| app::build_app_show(context, &app)).await
            }
            AppInput::Add(args) => {
                run_tool(move |context| app::build_app_add(context, args.into())).await
            }
            AppInput::Remove {
                app,
                component,
                force_shared,
                tag,
            } => {
                run_tool(move |context| {
                    app::build_app_remove(context, &app, &component, force_shared, tag.as_deref())
                })
                .await
            }
            AppInput::Edit {
                app,
                component,
                tag,
                changes: JsonObject(changes),
            } => {
                run_tool(move |context| {
                    app::build_app_edit(context, &app, &component, Some(&tag), changes.try_into()?)
                })
                .await
            }
            AppInput::Release { app, confirm, tag } => {
                run_tool(move |context| {
                    app::build_app_release(context, &app, &confirm, tag.as_deref())
                })
                .await
            }
        }
    }

    #[tool(
        description = "List, inspect, or restore apps, permanent claims, and leases removed within the last 30 days. \
                       Restore checks port availability and enabled red zones under the lock and refuses on conflict. \
                       Tests bind port 0."
    )]
    async fn troll_history(
        &self,
        Parameters(input): Parameters<HistoryInput>,
    ) -> Result<CallToolResult, ErrorData> {
        match input {
            HistoryInput::List {} => run_tool(history::build_history_list).await,
            HistoryInput::Show { id } => {
                run_tool(move |context| history::build_history_show(context, &id)).await
            }
            HistoryInput::Restore { id } => {
                run_tool(move |context| history::build_history_restore(context, &id)).await
            }
        }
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
        let permit = self
            .calls
            .clone()
            .try_acquire_owned()
            .map_err(|_| wire::busy())?;
        let token = context.ct.clone();
        let cancelled = Arc::new(move || {
            let _keep_permit = &permit;
            token.is_cancelled()
        });
        // Policies are read per call, rather than when the client launches this
        // process, so dashboard changes reach an existing MCP connection.
        let mutation = tool_is_mutation(request.name.as_ref(), request.arguments.as_ref());
        let policy = admitted_job(cancelled.clone(), || {
            let dir = crate::platform::state_home()
                .map_err(|error| io::Error::other(error.to_string()))?;
            PolicyStore::new(&dir).read()
        })
        .await;
        match policy {
            Ok(Ok(policy)) if policy.mcp.allows(mutation) => {}
            Ok(Ok(_)) => {
                return tool_error(
                    "AccessDenied",
                    "MCP access policy refuses this tool call",
                    3,
                )
                .map(Into::into);
            }
            Ok(Err(error)) => {
                return tool_error(
                    "AccessPolicyError",
                    &format!("could not load access policy: {error}"),
                    1,
                )
                .map(Into::into);
            }
            Err(error) => {
                return tool_error(
                    "AccessPolicyError",
                    &format!("could not load access policy: {error}"),
                    1,
                )
                .map(Into::into);
            }
        }
        // Keep unknown tools as protocol errors. Convert only rmcp's typed
        // argument extraction errors into troll's structured tool error envelope.
        let call = (route.call)(ToolCallContext::new(self, request, context));
        match PUBLICATION
            .scope(self.publication.clone(), CANCELLED.scope(cancelled, call))
            .await
        {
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

fn tool_is_mutation(
    name: &str,
    arguments: Option<&serde_json::Map<String, serde_json::Value>>,
) -> bool {
    let action = arguments
        .and_then(|arguments| arguments.get("action"))
        .and_then(serde_json::Value::as_str);
    !matches!(
        (name, action),
        ("troll_check" | "troll_list", _)
            | ("troll_zone", Some("list"))
            | ("troll_app", Some("show"))
            | ("troll_history", Some("list" | "show"))
    )
}

/// Dropping the caller does not abort blocking filesystem work. Keep the
/// permit until that work returns so it still counts toward the concurrency limit.
fn admitted_job<T: Send + 'static>(
    guard: Arc<dyn Fn() -> bool + Send + Sync>,
    job: impl FnOnce() -> T + Send + 'static,
) -> tokio::task::JoinHandle<T> {
    spawn_blocking(move || {
        let _permit = guard;
        job()
    })
}

async fn run_tool<T: Serialize>(
    build: impl FnOnce(&Context) -> Result<T, CliError> + Send + 'static,
) -> Result<CallToolResult, ErrorData> {
    // Load config per call, as the CLI does, so config errors are tool results.
    // This adapter only reads rmcp's cancellation flag. The guard and
    // mutable request state are never exposed to the store.
    let publication = PUBLICATION.with(Clone::clone);
    let guard = CANCELLED.with(Arc::clone);
    let cancelled = std::panic::AssertUnwindSafe(guard.clone());
    let result = admitted_job(guard, move || {
        let mut context = Context::load()?;
        context.store = context
            .store
            .with_publication_gate(publication)
            .with_cancellation(move || std::ops::Deref::deref(&cancelled)());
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
    let publication = troll_core::PublicationGate::default();
    let result = runtime.block_on(wire::serve(publication.clone()));
    // Wait only for durable publication. Requests blocked reading input or
    // configuration cannot enter the publication section after this point.
    publication.close();
    // Some platforms use Tokio's blocking stdio adapter. A stopped host
    // cannot be allowed to keep runtime teardown waiting on its pipe.
    runtime.shutdown_timeout(Duration::from_secs(1));
    result
}

async fn serve_stdio(
    transport: wire::Transport,
    publication: troll_core::PublicationGate,
) -> Result<(), CliError> {
    let server = TrollServer {
        tool_router: TrollServer::tool_router(),
        calls: Arc::new(Semaphore::new(MAX_CALLS)),
        publication,
    };
    let service = match server.serve(transport).await {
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn detached_jobs_retain_admission_until_the_last_file_operation() {
        let calls = Arc::new(Semaphore::new(MAX_CALLS));
        let permit = calls.clone().try_acquire_owned().unwrap();
        let guard = Arc::new(move || {
            let _keep = &permit;
            false
        });
        let (started, ready) = tokio::sync::oneshot::channel();
        let (resume, paused) = std::sync::mpsc::channel();
        let job = admitted_job(guard, move || {
            started.send(()).unwrap();
            paused.recv_timeout(Duration::from_secs(5)).unwrap();
        });
        ready.await.unwrap();
        drop(job);
        assert!(calls.try_acquire_many(MAX_CALLS as u32).is_err());
        resume.send(()).unwrap();
        let _drained =
            tokio::time::timeout(Duration::from_secs(5), calls.acquire_many(MAX_CALLS as u32))
                .await
                .unwrap()
                .unwrap();
    }

    #[test]
    fn read_only_policy_classifies_each_action_and_denies_unknown_actions() {
        for (name, action, mutation) in [
            ("troll_check", None, false),
            ("troll_list", None, false),
            ("troll_zone", Some("list"), false),
            ("troll_app", Some("show"), false),
            ("troll_history", Some("list"), false),
            ("troll_history", Some("show"), false),
            ("troll_history", Some("restore"), true),
            ("troll_claim", None, true),
            ("troll_lease", None, true),
            ("troll_renew", None, true),
            ("troll_release", None, true),
            ("troll_edit", None, true),
            ("troll_lease_edit", None, true),
            ("troll_zone", Some("enable"), true),
            ("troll_zone", Some("disable"), true),
            ("troll_zone", Some("edit"), true),
            ("troll_zone", Some("add"), true),
            ("troll_zone", Some("remove"), true),
            ("troll_zone", None, true),
            ("troll_app", Some("reserve"), true),
            ("troll_app", Some("add"), true),
            ("troll_app", Some("remove"), true),
            ("troll_app", Some("edit"), true),
            ("troll_app", Some("release"), true),
            ("future_tool", Some("show"), true),
        ] {
            let args = action
                .map(|action| serde_json::Map::from_iter([("action".to_owned(), json!(action))]));
            assert_eq!(
                tool_is_mutation(name, args.as_ref()),
                mutation,
                "{name} {action:?}"
            );
        }
    }

    #[test]
    fn action_tools_publish_object_schemas_and_require_action_specific_fields() {
        let router = TrollServer::tool_router();
        for tool in ["troll_app", "troll_zone"] {
            let schema = &router.map[tool].attr.input_schema;
            assert_eq!(schema["type"], "object");
            assert!(schema["oneOf"].is_array());
        }

        let app: AppInput = serde_json::from_value(json!({
            "action": "reserve", "app": "demo", "components": ["api", "db:service"],
        }))
        .unwrap();
        assert!(matches!(app, AppInput::Reserve(_)));
        assert!(
            serde_json::from_value::<AppInput>(json!({
                "action": "release", "app": "demo",
            }))
            .is_err()
        );
        let zone: ZoneInput = serde_json::from_value(json!({"action": "list"})).unwrap();
        assert!(matches!(zone, ZoneInput::List {}));
        assert!(
            serde_json::from_value::<ZoneInput>(json!({
                "action": "list", "label": "unused",
            }))
            .is_err()
        );
    }
}
