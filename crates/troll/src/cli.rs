use std::{ffi::OsString, net::IpAddr, path::PathBuf};

use clap::{Args, Parser, Subcommand, ValueEnum, value_parser};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;
use time::{OffsetDateTime, SignedDuration};
use troll_core::{Protocol, Role, Web, parse_duration};
use troll_probe::Kind;

use crate::commands::timestamp::parse_leased_at;

#[derive(Parser)]
#[command(
    name = "troll",
    version,
    disable_version_flag = true,
    disable_help_subcommand = true,
    about
)]
pub struct Cli {
    /// Print the version
    #[arg(short = 'V', long, exclusive = true)]
    pub version: bool,

    /// Emit machine-readable JSON
    #[arg(long, global = true)]
    pub json: bool,

    /// Control terminal colour
    #[arg(long = "color", global = true, value_enum)]
    pub color: Option<Color>,

    /// Disable ANSI color everywhere
    #[arg(
        long = "no-ansi-colors",
        visible_aliases = ["no-color", "no-colors"],
        global = true
    )]
    pub no_color: bool,

    /// Print guidance for language models
    #[arg(long)]
    pub llm_guide: bool,

    /// Print the full guide
    #[arg(long = "full", requires = "llm_guide")]
    pub full: bool,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Args)]
pub struct WithCommand {
    /// Transport protocol for the leased port(s)
    #[arg(long = "proto", alias = "protocol", value_enum, default_value = "tcp")]
    pub proto: ProtocolArg,
    /// Lease a temporary stack for comma-separated component names
    #[arg(long, value_name = "COMPONENTS", value_delimiter = ',')]
    pub group: Option<Vec<String>>,
    /// Duration for the acquired lease (defaults to lease_default)
    #[arg(long = "for", value_parser = parse_duration, value_name = "DURATION")]
    pub duration: Option<SignedDuration>,
    /// Allocate from a named pool configured under [pools] in config.toml
    #[arg(long, value_name = "NAME")]
    pub pool: Option<String>,
    /// Periodically renew the lease while the command runs (bounded by lease_max)
    #[arg(long)]
    pub heartbeat: bool,
    #[arg(last = true, required = true, value_name = "COMMAND", num_args = 1..)]
    pub arguments: Vec<OsString>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Check for a stable release or upgrade this installation
    Upgrade {
        /// Show version availability without downloading or installing the package
        #[arg(long, conflicts_with = "yes")]
        check: bool,
        /// Apply the upgrade without an interactive confirmation
        #[arg(long)]
        yes: bool,
        /// Identify a custom user-owned standalone installation
        #[arg(long)]
        standalone: bool,
    },
    /// Configure the lease range and claim troll's service port
    Init {
        /// Use defaults without prompting and keep any existing configuration
        #[arg(long)]
        yes: bool,
        /// Write the Linux user service unit without enabling it
        #[arg(long, requires = "yes")]
        service: bool,
    },
    /// List clients and manage the troll skill for CLIs and desktop agents
    Skills(crate::skills::Skills),
    /// Install one integration
    Setup {
        #[command(subcommand)]
        integration: Integration,
    },
    /// Check the registry, configuration and live listeners
    Doctor,
    /// List visible listeners in other Linux network namespaces (read-only)
    #[cfg(target_os = "linux")]
    Namespaces,
    /// Register a permanent port
    Claim(ClaimArgs),
    /// Edit a permanent claim in place
    Edit {
        #[arg(value_parser = value_parser!(u16).range(1..))]
        port: u16,
        /// Transport protocol of the claim to edit
        #[arg(long = "proto", alias = "protocol", value_enum, default_value = "tcp")]
        proto: ProtocolArg,
        #[command(flatten)]
        changes: EditArgs,
    },
    /// Reserve a port for a limited time
    Lease {
        #[command(flatten)]
        args: LeaseArgs,
        /// Lease one port per comma-separated component
        #[arg(long, value_name = "COMPONENTS", value_delimiter = ',')]
        group: Option<Vec<String>>,
    },
    /// Edit a lease in place
    LeaseEdit {
        #[arg(value_parser = value_parser!(u16).range(1..))]
        port: u16,
        /// Transport protocol of the lease to edit
        #[arg(long = "proto", alias = "protocol", value_enum, default_value = "tcp")]
        proto: ProtocolArg,
        /// Require this entry tag. If omitted, read the current tag and edit that version.
        #[arg(long)]
        tag: Option<String>,
        #[arg(long)]
        purpose: Option<String>,
        #[arg(long = "for",
            alias = "expires-in",
            value_parser = parse_duration,
            value_name = "DURATION")]
        duration: Option<SignedDuration>,
    },
    /// Renew a lease from the current time
    Renew {
        #[command(flatten)]
        target: LeaseTargetArgs,
        #[arg(long = "for", value_parser = parse_duration, value_name = "DURATION")]
        duration: Option<SignedDuration>,
        /// Renew a group only if its complete reviewed member tag still matches
        #[arg(long, requires = "group", conflicts_with_all = ["port", "proto", "leased_at"])]
        if_tag: Option<String>,
    },
    /// Remove a permanent claim or a lease
    Release {
        #[command(flatten)]
        target: ReleaseTargetArgs,
        /// Release a service even if other projects depend on it
        #[arg(long, conflicts_with = "group")]
        force_shared: bool,
    },
    /// Inspect or restore apps and ports removed within the last 30 days
    History {
        #[command(subcommand)]
        action: Option<HistoryCommand>,
    },
    /// Save components without reservations, then review and reclaim their ports
    Parking {
        #[command(subcommand)]
        action: ParkingCommand,
    },
    /// Manage red zones that exclude ports from new allocations
    Zone {
        #[command(subcommand)]
        action: ZoneCommand,
    },
    /// Reserve and manage a project's ports together
    App {
        #[command(subcommand)]
        action: AppCommand,
    },
    /// Print an app's component ports as environment assignments
    Env {
        app: String,
        /// Atomically update matching PORT_* lines in an existing or new .env file
        #[arg(long, value_name = "PATH")]
        write: Option<PathBuf>,
    },
    /// Sync declarative component ports from a troll.toml manifest
    Sync {
        /// Path to the manifest file
        #[arg(short = 'f', long, default_value = "troll.toml", value_name = "PATH")]
        file: PathBuf,
        /// Preview changes without modifying the registry or writing .env
        #[arg(long)]
        dry_run: bool,
        /// Atomically update PORT_* lines in this .env file after syncing
        #[arg(long, value_name = "PATH")]
        write_env: Option<PathBuf>,
    },
    /// Run a command with a leased port
    With {
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        purpose: Option<String>,
        #[command(flatten)]
        command: WithCommand,
    },
    /// Check whether a port is listening, claimed or free
    Check {
        #[arg(value_parser = value_parser!(u16).range(1..))]
        port: u16,
        /// Transport protocol to inspect
        #[arg(long = "proto", alias = "protocol", value_enum, default_value = "tcp")]
        proto: ProtocolArg,
    },
    /// Explain a port's registry state, listeners, red zones, and 30-day history
    Explain {
        #[arg(value_parser = value_parser!(u16).range(1..))]
        port: u16,
        /// Transport protocol to explain
        #[arg(long = "proto", alias = "protocol", value_enum, default_value = "tcp")]
        proto: ProtocolArg,
    },
    /// List the registry entries and live listeners
    List {
        #[arg(long, value_enum)]
        kind: Option<KindArg>,
        #[arg(long, value_enum)]
        role: Option<RoleArg>,
        /// Filter by transport protocol
        #[arg(long = "proto", alias = "protocol", value_enum, default_value = "all")]
        proto: ProtoFilterArg,
        /// Include unregistered UDP sockets inside the OS ephemeral range
        #[arg(long)]
        include_ephemeral_udp: bool,
        /// Show divergence between registry entries and live listeners
        #[arg(long)]
        drift: bool,
    },
    /// Remove reclaimable leases
    Sweep {
        /// Report what would be removed
        #[arg(long)]
        dry_run: bool,
    },
    /// Preview or apply an import of legacy port claims
    ImportLegacy {
        dir: PathBuf,
        /// Preview the import (default)
        #[arg(long, conflicts_with = "apply")]
        dry_run: bool,
        /// Register unconflicted permanent candidates in one update
        #[arg(long)]
        apply: bool,
    },
    /// Serve the local HTTP API and run automatic sweeps
    Serve {
        /// Require user troll and the password in the state directory's serve.password
        #[arg(long)]
        private: bool,
        /// Listening port (0 asks the operating system to choose)
        #[arg(long)]
        port: Option<u16>,
        /// Listening address (127.0.0.1 only)
        #[arg(long, default_value = "127.0.0.1", value_name = "ADDRESS")]
        bind: IpAddr,
    },
    /// Serve the Model Context Protocol over standard input and output
    #[command(after_help = "The MCP protocol is always JSON. --json has no effect.")]
    Mcp,
}

#[derive(Args)]
pub struct ClaimArgs {
    #[arg(value_parser = value_parser!(u16).range(1..))]
    pub port: u16,
    /// Transport protocol for this claim
    #[arg(long = "proto", alias = "protocol", value_enum, default_value = "tcp")]
    pub proto: ProtocolArg,
    #[arg(long)]
    pub project: String,
    #[arg(long)]
    pub service: String,
    #[arg(long, value_name = "ADDRESS")]
    pub bind: Option<IpAddr>,
    #[arg(long, value_enum, default_value = "app")]
    pub role: RoleArg,
    #[arg(long)]
    pub container: Option<String>,
    #[arg(long, value_delimiter = ',')]
    pub used_by: Option<Vec<String>>,
    #[command(flatten)]
    pub web: WebArgs,
    /// Name this port's component within the project
    #[arg(long)]
    pub component: Option<String>,
}

#[derive(Args, Default)]
pub struct WebArgs {
    /// Local web path (such as /admin)
    #[arg(long, value_name = "PATH")]
    pub web: Option<String>,
    /// Scheme for the local web link
    #[arg(long, value_enum)]
    pub web_scheme: Option<WebScheme>,
}

impl WebArgs {
    pub(crate) fn apply(self, current: Option<&Web>) -> Option<Web> {
        if self.web.is_none() && self.web_scheme.is_none() {
            return None;
        }
        let mut web = current.cloned().unwrap_or_default();
        if let Some(path) = self.web {
            web.path = path;
        }
        if let Some(scheme) = self.web_scheme {
            web.scheme = match scheme {
                WebScheme::Http => "http",
                WebScheme::Https => "https",
            }
            .into();
        }
        Some(web)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum WebScheme {
    Http,
    Https,
}

#[derive(Args)]
pub struct EditArgs {
    /// Require this entry tag. If omitted, read the current tag and edit that version.
    #[arg(long)]
    pub tag: Option<String>,
    #[arg(long)]
    pub service: Option<String>,
    #[arg(long, value_enum)]
    pub role: Option<RoleArg>,
    #[arg(long, value_name = "ADDRESS")]
    pub bind: Option<IpAddr>,
    #[arg(long, value_delimiter = ',')]
    pub used_by: Option<Vec<String>>,
    /// Remove all dependent projects from a service
    #[arg(long, conflicts_with = "used_by")]
    pub clear_used_by: bool,
    #[arg(long)]
    pub container: Option<String>,
    /// Clear the container name
    #[arg(long, conflicts_with = "container")]
    pub clear_container: bool,
    #[command(flatten)]
    pub web: WebArgs,
    /// Remove the web link
    #[arg(long, conflicts_with_all = ["web", "web_scheme"])]
    pub no_web: bool,
    #[arg(id = "new_component", long = "component", value_name = "NAME")]
    pub component: Option<String>,
    /// Remove the component label
    #[arg(long, conflicts_with = "new_component")]
    pub no_component: bool,
}

#[derive(Args)]
pub struct LeaseArgs {
    /// Recover the same allocation after a lost reply. Reuse only with identical fields.
    #[arg(long, value_name = "32_LOWERCASE_HEX")]
    pub request_id: Option<String>,
    /// Transport protocol for the leased port(s)
    #[arg(long = "proto", alias = "protocol", value_enum, default_value = "tcp")]
    pub proto: ProtocolArg,
    #[arg(long)]
    pub project: String,
    #[arg(long)]
    pub purpose: String,
    #[arg(long = "for", value_parser = parse_duration, value_name = "DURATION")]
    pub duration: Option<SignedDuration>,
    #[arg(long, value_parser = value_parser!(u32).range(1..))]
    pub pid: Option<u32>,
    #[arg(long, value_name = "ADDRESS")]
    pub bind: Option<IpAddr>,
    /// Allocate from a named pool configured under [pools] in config.toml
    #[arg(long, value_name = "NAME")]
    pub pool: Option<String>,
}

#[derive(Args)]
#[group(skip)]
pub struct LeaseTargetArgs {
    #[arg(required_unless_present = "group", value_parser = value_parser!(u16).range(1..))]
    pub port: Option<u16>,
    /// Transport protocol of the target port (defaults to tcp)
    #[arg(
        long = "proto",
        alias = "protocol",
        value_enum,
        conflicts_with = "group"
    )]
    pub proto: Option<ProtocolArg>,
    /// Target a lease group by its ID
    #[arg(long, conflicts_with = "port", value_name = "ID")]
    pub group: Option<String>,
    /// Target only the lease with this start time from your own lease reply
    #[arg(long, conflicts_with = "group", value_parser = parse_leased_at, value_name = "RFC 3339")]
    pub leased_at: Option<OffsetDateTime>,
}

#[derive(Args)]
pub struct ReleaseTargetArgs {
    #[command(flatten)]
    pub lease: LeaseTargetArgs,
    /// Check the reviewed claim tag, lease tag (with --leased-at) or stack tag (with --group)
    #[arg(long)]
    pub if_tag: Option<String>,
}

#[derive(Subcommand)]
pub enum HistoryCommand {
    /// List removed apps and ports kept from the last 30 days
    List,
    /// Show details for one history entry
    Show { id: String },
    /// Restore a removed app, claim, or lease back into the registry
    Restore { id: String },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum ParkingScopeArg {
    Claims,
    All,
}

impl From<ParkingScopeArg> for troll_core::ParkingScope {
    fn from(value: ParkingScopeArg) -> Self {
        match value {
            ParkingScopeArg::Claims => Self::Claims,
            ParkingScopeArg::All => Self::All,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum ParkingActionArg {
    Park,
    Reactivate,
    Release,
}

impl From<ParkingActionArg> for troll_core::ParkingAction {
    fn from(value: ParkingActionArg) -> Self {
        match value {
            ParkingActionArg::Park => Self::Park,
            ParkingActionArg::Reactivate => Self::Reactivate,
            ParkingActionArg::Release => Self::Release,
        }
    }
}

#[derive(Args)]
pub struct ParkingTargetArgs {
    pub app: String,
    /// Permanent claims only, or claims and leases together
    #[arg(long, value_enum, default_value = "all")]
    pub scope: ParkingScopeArg,
    /// Select an individual preferred port
    #[arg(long, value_parser = value_parser!(u16).range(1..))]
    pub port: Option<u16>,
    /// Protocol for an individual port; application scopes include both protocols
    #[arg(long = "proto", alias = "protocol", value_enum, default_value = "tcp")]
    pub proto: ProtocolArg,
    /// Select one saved component by its stable ID
    #[arg(long)]
    pub id: Option<String>,
}

#[derive(Subcommand)]
pub enum ParkingCommand {
    /// List saved components; optionally restrict to one application
    List { app: Option<String> },
    /// Review a park, reactivation, or release without changing reservations
    Preview {
        #[command(flatten)]
        target: ParkingTargetArgs,
        #[arg(long, value_enum, default_value = "reactivate")]
        action: ParkingActionArg,
    },
    /// Save components and release the exact reservations reviewed by a preview
    Park {
        #[command(flatten)]
        target: ParkingTargetArgs,
        /// Require the selection tag returned by a park preview
        #[arg(long, value_parser = clap::builder::NonEmptyStringValueParser::new())]
        expected_tag: String,
    },
    /// Reclaim exactly the numbers in a saved JSON reactivation preview
    Reactivate {
        #[command(flatten)]
        target: ParkingTargetArgs,
        /// JSON receipt from `parking preview --json` or the HTTP preview
        #[arg(long, value_name = "PATH")]
        preview: PathBuf,
        /// Explicitly accept changed port numbers in that preview
        #[arg(long)]
        confirm_replacements: bool,
    },
    /// Release the reviewed active reservations and saved metadata
    Release {
        #[command(flatten)]
        target: ParkingTargetArgs,
        /// Require the selection tag returned by a release preview
        #[arg(long, value_parser = clap::builder::NonEmptyStringValueParser::new())]
        expected_tag: String,
        /// Type the exact application name
        #[arg(long)]
        confirm: String,
    },
}

#[derive(Subcommand)]
pub enum ZoneCommand {
    /// Add a red zone
    Add {
        label: String,
        #[arg(long, required = true, value_delimiter = ',', value_name = "PORTS")]
        ports: Vec<String>,
        #[arg(long)]
        reason: Option<String>,
        /// Restrict this zone to one protocol (omit to cover both TCP and UDP)
        #[arg(long = "proto", alias = "protocol", value_enum)]
        proto: Option<ProtocolArg>,
        #[arg(long)]
        disabled: bool,
    },
    /// List zones and any allocation conflicts
    List,
    /// Enable a zone and report any allocation conflicts
    Enable { label: String },
    /// Disable a zone
    Disable { label: String },
    /// Edit the port list or reason for a zone
    Edit {
        label: String,
        #[arg(long, value_delimiter = ',', value_name = "PORTS")]
        ports: Option<Vec<String>>,
        #[arg(long)]
        reason: Option<String>,
        #[arg(long, conflicts_with = "reason")]
        no_reason: bool,
        /// Restrict this zone to one protocol
        #[arg(long = "proto", alias = "protocol", value_enum)]
        proto: Option<ProtocolArg>,
        /// Clear the protocol restriction so the zone covers both TCP and UDP
        #[arg(long, conflicts_with = "proto")]
        any_proto: bool,
    },
    /// Remove a zone
    Remove {
        label: String,
        /// Require the current zone tag to match
        #[arg(long)]
        if_tag: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum AppCommand {
    /// Reserve the ports of a new app
    Reserve(AppAllocationArgs),
    /// List apps and their ports
    List,
    /// Show an app and its ports
    Show { app: String },
    /// Add ports to an existing app
    Add(AppAllocationArgs),
    /// Release one component's port
    Remove {
        app: String,
        component: String,
        /// Release a service even if other projects depend on it
        #[arg(long)]
        force_shared: bool,
        /// Require the current component tag to match
        #[arg(long)]
        if_tag: Option<String>,
    },
    /// Edit a component's port in place
    Edit {
        app: String,
        component: String,
        #[command(flatten)]
        changes: EditArgs,
    },
    /// Release every port in an app
    Release {
        app: String,
        /// The app name, typed again to confirm release
        #[arg(long)]
        confirm: String,
        /// Require the current app tag to match
        #[arg(long)]
        if_tag: Option<String>,
    },
}

#[derive(Args)]
pub struct AppAllocationArgs {
    pub app: String,
    /// Comma-separated names, with :service for supporting services
    #[arg(long, required = true, value_delimiter = ',')]
    pub components: Vec<String>,
    /// Pin a component to a port (repeatable)
    #[arg(long = "port", value_name = "COMPONENT=PORT")]
    pub pins: Vec<String>,
    #[arg(long, value_name = "ADDRESS")]
    pub bind: Option<IpAddr>,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Color {
    Auto,
    Always,
    Never,
}

#[derive(Subcommand)]
pub enum Integration {
    /// Prepare the Claude Code plugin marketplace
    Claude {
        /// Replace files whose contents differ
        #[arg(long)]
        force: bool,
    },
    /// Prepare the Codex plugin marketplace
    Codex {
        /// Replace files whose contents differ
        #[arg(long)]
        force: bool,
    },
    /// Write the Linux systemd user unit
    Service {
        /// Replace an existing unit whose contents differ
        #[arg(long)]
        force: bool,
    },
}

#[derive(Clone, Copy, Default, Deserialize, Eq, JsonSchema, PartialEq, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum ProtocolArg {
    #[default]
    Tcp,
    Udp,
}

impl From<ProtocolArg> for Protocol {
    fn from(proto: ProtocolArg) -> Self {
        match proto {
            ProtocolArg::Tcp => Self::Tcp,
            ProtocolArg::Udp => Self::Udp,
        }
    }
}

impl From<Protocol> for ProtocolArg {
    fn from(proto: Protocol) -> Self {
        match proto {
            Protocol::Tcp => Self::Tcp,
            Protocol::Udp => Self::Udp,
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize, Eq, JsonSchema, PartialEq, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum ProtoFilterArg {
    #[default]
    All,
    Tcp,
    Udp,
}

impl ProtoFilterArg {
    pub fn into_option(self) -> Option<Protocol> {
        match self {
            Self::All => None,
            Self::Tcp => Some(Protocol::Tcp),
            Self::Udp => Some(Protocol::Udp),
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum RoleArg {
    App,
    Service,
}

impl From<RoleArg> for Role {
    fn from(role: RoleArg) -> Self {
        match role {
            RoleArg::App => Self::App,
            RoleArg::Service => Self::Service,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum KindArg {
    Ours,
    System,
    ThirdParty,
}

impl From<KindArg> for Kind {
    fn from(kind: KindArg) -> Self {
        match kind {
            KindArg::Ours => Self::Ours,
            KindArg::System => Self::System,
            KindArg::ThirdParty => Self::ThirdParty,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn console_command_tree_parses_edits_and_app_component_pins() {
        Cli::command().debug_assert();
        let cli = Cli::try_parse_from([
            "troll",
            "edit",
            "8100",
            "--tag",
            "abc",
            "--clear-used-by",
            "--web",
            "/admin",
            "--web-scheme",
            "https",
            "--no-component",
        ])
        .unwrap();
        let Some(Command::Edit { port, changes, .. }) = cli.command else {
            panic!("expected edit")
        };
        assert_eq!(port, 8100);
        assert_eq!(changes.tag.as_deref(), Some("abc"));
        assert!(changes.clear_used_by && changes.no_component);
        assert_eq!(changes.web.web.as_deref(), Some("/admin"));
        assert!(matches!(changes.web.web_scheme, Some(WebScheme::Https)));

        let cli =
            Cli::try_parse_from(["troll", "lease-edit", "20000", "--expires-in", "2h"]).unwrap();
        assert!(
            matches!(cli.command, Some(Command::LeaseEdit { duration: Some(duration), .. })
            if duration == SignedDuration::hours(2))
        );

        let cli = Cli::try_parse_from([
            "troll",
            "app",
            "reserve",
            "demo",
            "--components",
            "api,db:service",
            "--port",
            "api=8100",
            "--port",
            "db=8101",
        ])
        .unwrap();
        let Some(Command::App {
            action: AppCommand::Reserve(args),
        }) = cli.command
        else {
            panic!("expected app reserve")
        };
        assert_eq!(args.components, ["api", "db:service"]);
        assert_eq!(args.pins, ["api=8100", "db=8101"]);
    }

    #[test]
    fn console_command_tree_rejects_conflicting_or_missing_arguments() {
        for args in [
            &["edit", "8100", "--used-by", "demo", "--clear-used-by"][..],
            &["edit", "8100", "--no-web", "--web", "/"],
            &["edit", "8100", "--no-web", "--web-scheme", "http"],
            &[
                "app",
                "edit",
                "demo",
                "api",
                "--component",
                "ui",
                "--no-component",
            ],
            &["zone", "edit", "mine", "--reason", "new", "--no-reason"],
            &["zone", "add", "mine"],
            &["app", "release", "demo"],
            &["release"],
            &["renew", "8100", "--group", "g-123"],
            &["renew", "8100", "--if-tag", "reviewed"],
            &["renew", "--if-tag", "reviewed"],
            &[
                "renew",
                "--group",
                "g-123",
                "--leased-at",
                "2026-01-01T00:00:00Z",
            ],
            &["release", "--group", "g-123", "--force-shared"],
            &["lease-edit", "0"],
            &["lease-edit", "8100", "--for", "0h"],
        ] {
            let result = Cli::try_parse_from(std::iter::once("troll").chain(args.iter().copied()));
            assert_eq!(
                result
                    .err()
                    .unwrap_or_else(|| panic!("accepted invalid arguments {args:?}"))
                    .exit_code(),
                2,
                "{args:?}"
            );
        }
    }

    #[test]
    fn group_commands_parse_without_a_port() {
        let cli = Cli::try_parse_from([
            "troll",
            "lease",
            "--project",
            "demo",
            "--purpose",
            "preview",
            "--group",
            "api,db",
        ])
        .unwrap();
        let Some(Command::Lease {
            group: Some(components),
            ..
        }) = cli.command
        else {
            panic!("expected grouped lease")
        };
        assert_eq!(components, ["api", "db"]);

        let cli =
            Cli::try_parse_from(["troll", "renew", "--group", "g-123", "--for", "2h"]).unwrap();
        let Some(Command::Renew {
            target,
            duration,
            if_tag,
        }) = cli.command
        else {
            panic!("expected renew")
        };
        assert_eq!(target.group.as_deref(), Some("g-123"));
        assert!(target.port.is_none());
        assert_eq!(duration, Some(SignedDuration::hours(2)));
        assert!(if_tag.is_none());

        let cli =
            Cli::try_parse_from(["troll", "renew", "--group", "g-123", "--if-tag", "reviewed"])
                .unwrap();
        let Some(Command::Renew { if_tag, .. }) = cli.command else {
            panic!("expected tagged group renew")
        };
        assert_eq!(if_tag.as_deref(), Some("reviewed"));

        let cli = Cli::try_parse_from(["troll", "release", "--group", "g-123"]).unwrap();
        let Some(Command::Release { target, .. }) = cli.command else {
            panic!("expected release")
        };
        assert_eq!(target.lease.group.as_deref(), Some("g-123"));
        assert!(target.lease.port.is_none());
    }
}
