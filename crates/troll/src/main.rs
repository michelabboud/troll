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
mod output;
mod platform;

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod test_support;

use cli::Cli;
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
            return CliError::Usage(error).report(json);
        }
    };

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
        return CliError::Usage(error).report(cli.json);
    }

    let result = if cli.version {
        writeln!(io::stdout().lock(), "troll {}", env!("CARGO_PKG_VERSION"))
            .map_err(CliError::Output)
    } else if cli.llm_guide {
        help::guide(cli.full).map_err(CliError::Output)
    } else if let Some(command) = cli.command {
        commands::run(command, cli.json)
    } else {
        help::print(
            false,
            platform::use_color(cli.color.unwrap_or(cli::Color::Auto)),
        )
        .map_err(CliError::Output)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => error.report(cli.json),
    }
}
