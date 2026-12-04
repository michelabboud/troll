use std::{ffi::OsString, net::IpAddr, path::PathBuf};

use clap::{Args, Parser, Subcommand, ValueEnum, value_parser};
use time::{OffsetDateTime, SignedDuration};
use troll_core::{Role, parse_duration};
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
    /// Lease a temporary stack for comma-separated component names
    #[arg(long, value_name = "COMPONENTS", value_delimiter = ',')]
    pub group: Option<Vec<String>>,
    #[arg(last = true, required = true, value_name = "COMMAND", num_args = 1..)]
    pub arguments: Vec<OsString>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Configure the lease range and claim troll's service port
    Init {
        /// Use defaults without prompting and keep any existing configuration
        #[arg(long)]
        yes: bool,
        /// Write the Linux user service unit without enabling it
        #[arg(long, requires = "yes")]
        service: bool,
    },
    /// Install one integration
    Setup {
        #[command(subcommand)]
        integration: Integration,
    },
    /// Check the registry, configuration and live listeners
    Doctor,
    /// Register a permanent port
    Claim(ClaimArgs),
    /// Reserve a port for a limited time
    Lease(LeaseArgs),
    /// Renew a lease from the current time
    Renew {
        #[arg(value_parser = value_parser!(u16).range(1..))]
        port: u16,
        #[arg(long = "for", value_parser = parse_duration, value_name = "DURATION")]
        duration: Option<SignedDuration>,
        /// Renew only the lease with this start time from your own lease reply
        #[arg(long, value_parser = parse_leased_at, value_name = "RFC 3339")]
        leased_at: Option<OffsetDateTime>,
    },
    /// Remove a permanent claim or a lease
    Release {
        #[arg(value_parser = value_parser!(u16).range(1..))]
        port: u16,
        /// Release a service even if other projects depend on it
        #[arg(long)]
        force_shared: bool,
        /// Release only the lease with this start time from your own lease reply
        #[arg(long, value_parser = parse_leased_at, value_name = "RFC 3339")]
        leased_at: Option<OffsetDateTime>,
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
    },
    /// List the registry entries and live listeners
    List {
        #[arg(long, value_enum)]
        kind: Option<KindArg>,
        #[arg(long, value_enum)]
        role: Option<RoleArg>,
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
}

#[derive(Args)]
pub struct LeaseArgs {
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
