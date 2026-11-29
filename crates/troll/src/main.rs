//! The `troll` binary. Until plan task 2.1 lands the command tree, it reports
//! its own version and nothing else, and says so.

use std::process::ExitCode;

/// Exit code for a command line this build does not understand (plan 3.5).
const EXIT_USAGE: u8 = 2;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match (args.next().as_deref(), args.next()) {
        (Some("--version" | "-V"), None) => {
            println!("troll {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!(
                "troll {}: no commands yet. Only `troll --version` works in this build.",
                env!("CARGO_PKG_VERSION")
            );
            ExitCode::from(EXIT_USAGE)
        }
    }
}
