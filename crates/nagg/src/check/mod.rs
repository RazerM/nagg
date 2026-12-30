mod options;
mod printer;

use std::fmt::Write as _;
use std::io::{Write, stderr, stdout};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{Args, ValueEnum};
use nagg_linter::{Diagnostic, FixResult, Settings, lint, lint_and_fix};
use nagg_source_file::{LineIndex, SourceFile};
use rayon::prelude::*;

use crate::config::{ConfigFile, ConfigSource, NaggConfig, default_excluded_directories};
use crate::files::{describe_io_error, find_scripts, write_atomically};
use crate::threads::initialize_thread_pool;

/// Check scripts for problems.
#[derive(Debug, Args)]
pub(crate) struct Arguments {
    /// Scripts and directories to check.
    #[arg(default_value = ".", value_name = "path")]
    paths: Vec<PathBuf>,
    /// Fix problems where possible and only report the rest.
    #[arg(long)]
    fix: bool,
    /// Show the config file and loaded settings.
    #[arg(short, long)]
    verbose: bool,
    /// Output format for problems.
    #[arg(long, value_enum, default_value_t)]
    output_format: OutputFormat,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
enum OutputFormat {
    #[default]
    Text,
    /// A code quality report for GitLab.
    Gitlab,
}

struct Outcome {
    path: PathBuf,
    result: Result<Checked, String>,
}

struct Checked {
    /// After applying the fixes.
    source: SourceFile,
    diagnostics: Vec<Diagnostic>,
    fixed_count: usize,
}

pub(crate) fn run(arguments: &Arguments) -> Result<ExitCode> {
    let is_gitlab = arguments.output_format == OutputFormat::Gitlab;

    let current_directory = std::env::current_dir().context("Cannot find the current directory")?;
    let mut settings = Settings::default();
    let mut excluded_directories = default_excluded_directories();
    let config = ConfigSource::find(&current_directory, "gdlintrc");
    if arguments.verbose {
        match &config {
            Some(config) => eprintln!("Config file found: '{}'", config.path().display()),
            None => eprintln!("No config file found. Using default config..."),
        }
    }
    if let Some(source) = config {
        let result = match &source {
            ConfigSource::Nagg(path) => {
                let config = NaggConfig::read(path)?;
                options::apply_nagg_config(&config, &mut settings)
                    .and_then(|()| config.excluded_directories())
            }
            ConfigSource::Gdtoolkit(path) => {
                let config = ConfigFile::read(path)?;
                options::apply(&config, &mut settings).and_then(|()| config.excluded_directories())
            }
        };
        excluded_directories =
            result.with_context(|| format!("Invalid config file '{}'", source.path().display()))?;
    }
    if arguments.verbose {
        eprintln!("Loaded config: {settings:#?}");
    }

    initialize_thread_pool();
    let outcomes: Vec<Outcome> = find_scripts(&arguments.paths, &excluded_directories)
        .into_par_iter()
        .map(|path| Outcome {
            result: check_file(&path, &settings, arguments.fix),
            path,
        })
        .collect();

    let problem_count: usize = outcomes
        .iter()
        .map(|outcome| match &outcome.result {
            Ok(checked) => checked.diagnostics.len(),
            Err(_) => 1,
        })
        .sum();
    let exit_code = ExitCode::from(u8::from(problem_count > 0));

    let mut messages = String::new();
    for outcome in &outcomes {
        printer::write_messages(outcome, is_gitlab, &mut messages);
    }
    let checked = || {
        outcomes
            .iter()
            .filter_map(|outcome| outcome.result.as_ref().ok())
    };
    let fixed_count: usize = checked().map(|checked| checked.fixed_count).sum();
    if fixed_count > 0 {
        let _ = writeln!(messages, "Fixed {}", count_problems(fixed_count));
    }
    stderr().lock().write_all(messages.as_bytes())?;
    if is_gitlab {
        let report = serde_json::to_string_pretty(&printer::gitlab_issues(&outcomes))?;
        writeln!(stdout(), "{report}")?;
    } else if problem_count > 0 {
        let fixable_count = checked()
            .flat_map(|checked| &checked.diagnostics)
            .filter(|diagnostic| diagnostic.fix.is_some())
            .count();
        eprintln!("Failure: {} found", count_problems(problem_count));
        if fixable_count > 0 && !arguments.fix {
            eprintln!("{} can be fixed with --fix", count_problems(fixable_count));
        }
    } else {
        writeln!(stdout(), "Success: no problems found")?;
    }
    Ok(exit_code)
}

fn count_problems(count: usize) -> String {
    format!("{count} problem{}", if count == 1 { "" } else { "s" })
}

fn check_file(path: &Path, settings: &Settings, applies_fixes: bool) -> Result<Checked, String> {
    let bytes = std::fs::read(path).map_err(|error| describe_io_error(&error))?;
    let source = SourceFile::from_bytes(bytes).map_err(|error| error.to_string())?;
    if !applies_fixes {
        let line_index = LineIndex::from_source_text(source.text());
        let diagnostics = lint(source.text(), &line_index, settings);
        return Ok(Checked {
            source,
            diagnostics,
            fixed_count: 0,
        });
    }
    let FixResult {
        text,
        fixed_count,
        diagnostics,
    } = lint_and_fix(source.text(), settings);
    if fixed_count == 0 {
        return Ok(Checked {
            source,
            diagnostics,
            fixed_count,
        });
    }
    write_atomically(path, source.encode(&text).as_bytes())
        .map_err(|error| describe_io_error(&error))?;
    Ok(Checked {
        source: SourceFile::new(text),
        diagnostics,
        fixed_count,
    })
}
