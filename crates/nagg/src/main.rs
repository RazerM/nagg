mod check;
mod config;
mod files;
mod format;
mod output;
mod threads;

use std::io::{self, stderr};
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::output::{RED, escape_control_characters, has_color, paint, write_errors};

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
        let is_broken_pipe = error
            .downcast_ref::<io::Error>()
            .is_some_and(|error| error.kind() == io::ErrorKind::BrokenPipe);
        if is_broken_pipe {
            // Whoever reads the output has seen enough of it.
            return ExitCode::SUCCESS;
        }
        let prefix = paint("error:", RED.bold(), has_color(&stderr()));
        let mut message = format!("{prefix} ");
        // Errors about invalid TOML have several lines.
        for line in format!("{error:#}").lines() {
            message.push_str(&escape_control_characters(line));
            message.push('\n');
        }
        let _ = write_errors(&message);
        ExitCode::from(2)
    })
}
