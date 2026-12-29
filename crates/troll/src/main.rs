//! The troll command-line interface.

use std::{
    env,
    ffi::OsStr,
    io::{self, Write},
    process::ExitCode,
};

use clap::{CommandFactory, Parser, error::ErrorKind};

mod cli;
mod commands;
mod error;
mod help;
mod json_object;
mod mcp;
mod output;
mod platform;
mod serve;
mod setup;
mod skills;
mod style;
mod upgrade;
mod wizard;

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod test_support;

use cli::{Cli, Command};
use error::CliError;

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().collect();
    let cli = match Cli::try_parse_from(&args) {
        Ok(cli) => cli,
        Err(error) if help::is_root_help(&error) => {
            return match help::print(true, platform::use_color(help::help_color(&args))) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => CliError::Output(error).report(false),
            };
        }
        Err(error) if !error.use_stderr() => {
            return match error.print() {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => CliError::Output(error).report(false),
            };
        }
        Err(error) => {
            // Parsing may stop before it reaches the global flag. Respect it
            // anywhere before a child's argument separator.
            let json = args
                .iter()
                .skip(1)
                .take_while(|arg| *arg != OsStr::new("--"))
                .any(|arg| arg == "--json");
            let error = CliError::Usage(error);
            return match requested_subcommand(&args).and_then(OsStr::to_str) {
                Some("with") => error.report_for_with(json),
                Some("mcp") => error.report(false),
                _ => error.report(json),
            };
        }
    };

    let with = matches!(cli.command, Some(Command::With { .. }));
    let json = cli.json && !matches!(cli.command, Some(Command::Mcp));
    if cli.command.is_some() && (cli.version || cli.llm_guide) {
        let flag = if cli.version {
            "--version"
        } else {
            "--llm-guide"
        };
        let error = Cli::command().error(
            ErrorKind::ArgumentConflict,
            format!("{flag} cannot be combined with a subcommand"),
        );
        let error = CliError::Usage(error);
        return if with {
            error.report_for_with(json)
        } else {
            error.report(json)
        };
    }

    let color = if cli.no_color {
        cli::Color::Never
    } else {
        cli.color.unwrap_or(cli::Color::Auto)
    };
    if let Some(command) = cli.command {
        return match commands::run(command, json, color) {
            Ok(0) => ExitCode::SUCCESS,
            Ok(code) => std::process::exit(code),
            Err(error) if with => error.report_for_with(json),
            Err(error) => error.report(json),
        };
    }

    let result = if cli.version {
        writeln!(io::stdout().lock(), "troll {}", env!("CARGO_PKG_VERSION"))
            .map_err(CliError::Output)
    } else if cli.llm_guide {
        help::guide(cli.full).map_err(CliError::Output)
    } else {
        help::print(false, platform::use_color(color)).map_err(CliError::Output)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => error.report(json),
    }
}

// A parse error may occur before clap produces a subcommand value.
fn requested_subcommand(args: &[std::ffi::OsString]) -> Option<&OsStr> {
    let mut args = args.iter().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--color" {
            args.next();
        } else if arg == "--" {
            return None;
        } else if !arg.as_encoded_bytes().starts_with(b"-") {
            return Some(arg.as_os_str());
        }
    }
    None
}
