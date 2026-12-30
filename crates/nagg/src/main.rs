mod check;
mod config;
mod files;
mod format;
mod snippet;
mod threads;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// A linter and formatter for GDScript.
///
/// Exits with 1 if there are problems, unformatted scripts or scripts that
/// can't be read, and with 2 if the arguments or the config are invalid.
#[derive(Debug, Parser)]
#[command(name = "nagg", version)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    Check(check::Arguments),
    Format(format::Arguments),
}

fn main() -> ExitCode {
    let result = match Arguments::parse().command {
        Command::Check(arguments) => check::run(&arguments),
        Command::Format(arguments) => format::run(&arguments),
    };
    result.unwrap_or_else(|error| {
        eprintln!("{error:#}");
        ExitCode::from(2)
    })
}
