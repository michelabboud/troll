use std::io::{self, Write};

use crate::cli::Color;

const GOLD: &str = "\x1b[1;33m";
const RESET: &str = "\x1b[0m";
const BANNER: &str = "  /\\_/\\\n ( o.o )  TROLL\n  > ^ <";
const SHORT_GUIDE: &str = include_str!("../../../docs/llm-guide.md");
const FULL_GUIDE: &str = include_str!("../../../docs/llm-guide-full.md");

const AGENT: &[(&str, &str)] = &[
    (
        "troll --llm-guide",
        "Read the short agent guide; prefer --json for commands.",
    ),
    ("troll --llm-guide --full", "Read the complete manual."),
];
const BUILT: &[(&str, &str)] = &[
    ("doctor", "Inspect registry health and drift."),
    ("claim", "Register a permanent port."),
    ("edit", "Edit a permanent claim in place."),
    ("lease", "Reserve a port or stack for a limited time."),
    ("lease-edit", "Edit a lease in place."),
    ("renew", "Reset the expiry of a lease or group."),
    ("release", "Release a claim, lease, or lease group."),
    ("zone", "Manage red zones and inspect allocation conflicts."),
    ("app", "Reserve and manage an app's ports."),
    (
        "env",
        "Print an app's component ports as environment assignments.",
    ),
    ("with", "Run a child with a leased port."),
    ("check", "Check a port and its listeners."),
    ("list", "List entries and listeners."),
    ("sweep", "Remove reclaimable leases."),
    ("serve", "Run the local HTTP API and automatic sweep."),
    ("init", "Configure troll and claim its service port."),
    (
        "setup",
        "Prepare agent plugins or write the Linux user service unit.",
    ),
    ("import-legacy", "Preview or import legacy port claims."),
    (
        "mcp",
        "Model Context Protocol server over standard input and output.",
    ),
];
const OPTIONS: &[(&str, &str)] = &[
    (
        "-h, --help",
        "Print this help; use a command's --help for its options.",
    ),
    ("-V, --version", "Print the version."),
    ("--json", "Print command results as JSON."),
    (
        "--color <auto|always|never>",
        "Control title colour (default: auto).",
    ),
    (
        "--llm-guide [--full]",
        "Print the agent guide or full manual.",
    ),
];
const EXIT: &[(&str, &str)] = &[
    ("0", "Success."),
    ("1", "Failure."),
    ("2", "Usage error."),
    ("3", "Operation refused."),
    ("4", "Registry lock timeout."),
];
const FILES: &[(&str, &str)] = &[
    (
        "$XDG_CONFIG_HOME/troll/",
        "Config home; defaults to $HOME/.config/troll/.",
    ),
    ("config.toml", "Optional configuration in the config home."),
    (
        "registry.toml",
        "Registry in registry_home (the config home by default).",
    ),
];

fn section(
    out: &mut dyn Write,
    title: &str,
    rows: &[(&str, &str)],
    width: usize,
    color: bool,
) -> io::Result<()> {
    if color {
        writeln!(out, "{GOLD}{title}{RESET}")?;
    } else {
        writeln!(out, "{title}")?;
    }
    for (left, right) in rows {
        writeln!(out, "  {left:width$}  {right}")?;
    }
    writeln!(out)
}

pub fn print(full: bool, color: bool) -> io::Result<()> {
    let mut out = io::stdout().lock();
    render(&mut out, full, color)
}

fn render(out: &mut dyn Write, full: bool, color: bool) -> io::Result<()> {
    let sections = [AGENT, BUILT, OPTIONS, EXIT, FILES];
    let width = sections
        .iter()
        .flat_map(|rows| rows.iter())
        .map(|(left, _)| left.len())
        .max()
        .unwrap_or(0);
    writeln!(
        out,
        "{BANNER}\n\ntroll {}: {}\n",
        env!("CARGO_PKG_VERSION"),
        env!("CARGO_PKG_DESCRIPTION")
    )?;
    section(out, "IF YOU ARE AN LLM:", AGENT, width, color)?;
    if full {
        for (title, rows) in [
            ("COMMANDS:", BUILT),
            ("GLOBAL OPTIONS:", OPTIONS),
            ("EXIT CODES:", EXIT),
            ("FILES:", FILES),
        ] {
            section(out, title, rows, width, color)?;
        }
    } else {
        writeln!(out, "Run troll --help for all commands and options.")?;
    }
    Ok(())
}

pub fn guide(full: bool) -> io::Result<()> {
    io::stdout()
        .lock()
        .write_all(if full { FULL_GUIDE } else { SHORT_GUIDE }.as_bytes())
}

// clap exits early for help, so read the global colour option from the arguments
// that it accepted for the top-level help request.
pub fn help_color(args: &[std::ffi::OsString]) -> Color {
    let mut color = Color::Auto;
    let mut args = args.iter().skip(1);
    while let Some(arg) = args.next() {
        let value = if arg == "--color" {
            args.next().and_then(|v| v.to_str())
        } else {
            arg.to_str().and_then(|s| s.strip_prefix("--color="))
        };
        color = match value {
            Some("always") => Color::Always,
            Some("never") => Color::Never,
            Some("auto") => Color::Auto,
            _ => color,
        };
    }
    color
}

pub fn is_root_help(error: &clap::Error) -> bool {
    error.kind() == clap::error::ErrorKind::DisplayHelp
        && error
            .to_string()
            .lines()
            .any(|line| line.starts_with("Usage: troll [OPTIONS]"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Cli;
    use clap::CommandFactory;
    #[test]
    fn all_clap_commands_are_in_help_and_manual() {
        let mut help = Vec::new();
        render(&mut help, true, false).unwrap();
        let help = String::from_utf8(help).unwrap();
        for command in Cli::command().get_subcommands() {
            let name = command.get_name();
            assert!(
                BUILT.iter().any(|(entry, _)| *entry == name),
                "missing help for {name}"
            );
            assert!(
                help.lines()
                    .any(|line| line.split_whitespace().next() == Some(name)),
                "missing help for {name}"
            );
            assert!(
                FULL_GUIDE.contains(&format!("## {name}\n")),
                "missing manual section for {name}"
            );
        }
    }
}
