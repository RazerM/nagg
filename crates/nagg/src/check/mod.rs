mod options;
mod printer;
mod selection;

use std::io::{Write, stderr, stdout};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{Args, ValueEnum};
use nagg_linter::{
    Applicability, Diagnostic, RuleSelector, Settings, add_ignores, lint, lint_and_fix,
};
use nagg_source_file::{LineIndex, SourceFile};
use rayon::prelude::*;

use self::printer::{Counts, Printer};
use self::selection::{PerFileIgnores, RuleSelection};
use crate::config::{ConfigFile, ConfigSource, NaggConfig, default_excluded_directories};
use crate::files::{describe_io_error, find_scripts, write_atomically};
use crate::output::{has_color, write_errors, write_text};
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
    /// With `--fix`, include fixes that may change script behaviour.
    #[arg(long, requires = "fix")]
    unsafe_fixes: bool,
    /// Add or extend ignore comments to suppress existing problems.
    #[arg(long, conflicts_with_all = ["fix", "statistics", "output_format"])]
    add_ignore: bool,
    /// Rules or categories to turn on instead of the defaults or config.
    #[arg(long, value_name = "rules", value_delimiter = ',', value_parser = parse_selector)]
    select: Option<Vec<RuleSelector>>,
    /// Rules or categories to turn on in addition to the defaults or config.
    #[arg(long, value_name = "rules", value_delimiter = ',', value_parser = parse_selector)]
    extend_select: Vec<RuleSelector>,
    /// Rules or categories to turn off.
    #[arg(long, value_name = "rules", value_delimiter = ',', value_parser = parse_selector)]
    ignore: Vec<RuleSelector>,
    /// Show the config file and loaded settings.
    #[arg(short, long)]
    verbose: bool,
    /// Output format for problems.
    #[arg(long, value_enum, default_value_t)]
    output_format: OutputFormat,
    /// Show problem counts by rule, most frequent first.
    #[arg(long, conflicts_with = "output_format")]
    statistics: bool,
}

fn parse_selector(name: &str) -> Result<RuleSelector, &'static str> {
    RuleSelector::from_name(name).ok_or("unknown rule or category")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
enum OutputFormat {
    /// Show the code of each problem.
    #[default]
    Full,
    /// One line per problem.
    Concise,
    /// Annotations for GitHub Actions.
    Github,
    /// A code quality report for GitLab.
    Gitlab,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Check,
    Fix(Applicability),
    AddIgnores,
}

struct Outcome {
    path: PathBuf,
    result: Result<Checked, String>,
}

struct Checked {
    /// The normalised text, after applying the fixes.
    text: String,
    diagnostics: Vec<Diagnostic>,
    fixed_count: usize,
    ignored_count: usize,
}

pub(crate) fn run(arguments: &Arguments) -> Result<ExitCode> {
    let current_directory = std::env::current_dir().context("Cannot find the current directory")?;
    let mut settings = Settings::default();
    let mut per_file_ignores = PerFileIgnores::default();
    let mut excluded_directories = default_excluded_directories();
    let config = ConfigSource::find(&current_directory, "gdlintrc");
    if arguments.verbose {
        match &config {
            Some(config) => {
                write_errors(&format!(
                    "Config file found: '{}'\n",
                    config.path().display()
                ))?;
            }
            None => write_errors("No config file found. Using default config...\n")?,
        }
    }
    if let Some(source) = config {
        let result = match &source {
            ConfigSource::Nagg(path) => {
                let config = NaggConfig::read(path)?;
                let directory = path.parent().unwrap_or(&current_directory);
                options::apply_nagg_config(&config, directory, &mut settings).and_then(|ignores| {
                    per_file_ignores = ignores;
                    config.excluded_directories()
                })
            }
            ConfigSource::Gdtoolkit(path) => {
                let config = ConfigFile::read(path)?;
                options::apply_gdlintrc(&config, &mut settings)
                    .and_then(|()| config.excluded_directories())
            }
        };
        excluded_directories =
            result.with_context(|| format!("Invalid config file '{}'", source.path().display()))?;
    }
    let selection = RuleSelection {
        select: arguments.select.clone(),
        extend_select: arguments.extend_select.clone(),
        ignore: arguments.ignore.clone(),
    };
    selection.apply(&mut settings.rules);
    if arguments.verbose {
        write_errors(&format!(
            "Loaded config: {settings:#?}\nPer-file ignores: {per_file_ignores:#?}\n"
        ))?;
    }

    let mode = if arguments.add_ignore {
        Mode::AddIgnores
    } else if arguments.unsafe_fixes {
        Mode::Fix(Applicability::Unsafe)
    } else if arguments.fix {
        Mode::Fix(Applicability::Safe)
    } else {
        Mode::Check
    };
    let scripts = find_scripts(&arguments.paths, &excluded_directories);
    initialize_thread_pool(scripts.len());
    let outcomes: Vec<Outcome> = rayon::scope(|_| {
        scripts
            .into_par_iter()
            .map(|path| Outcome {
                result: check_file(
                    &path,
                    &per_file_ignores.settings_for(&path, &current_directory, &settings),
                    mode,
                ),
                path,
            })
            .collect()
    });

    let checked = || {
        outcomes
            .iter()
            .filter_map(|outcome| outcome.result.as_ref().ok())
    };
    let diagnostics = || checked().flat_map(|checked| &checked.diagnostics);
    let unreadable_count = outcomes.len() - checked().count();
    let count_fixes = |applicability| {
        diagnostics()
            .filter_map(|diagnostic| diagnostic.fix.as_ref())
            .filter(|fix| fix.applicability == applicability)
            .count()
    };
    let counts = Counts {
        problems: diagnostics().count() + unreadable_count,
        fixed: checked().map(|checked| checked.fixed_count).sum(),
        ignored: checked().map(|checked| checked.ignored_count).sum(),
        fixable: count_fixes(Applicability::Safe),
        unsafely_fixable: count_fixes(Applicability::Unsafe),
    };

    let is_gitlab = arguments.output_format == OutputFormat::Gitlab;
    let printer = Printer {
        format: arguments.output_format,
        has_color: if is_gitlab {
            has_color(&stderr())
        } else {
            has_color(&stdout())
        },
        mode,
    };
    let mut output = if arguments.statistics {
        printer.render_statistics(&outcomes)
    } else {
        outcomes
            .par_iter()
            .map(|outcome| printer.render_problems(outcome))
            .collect::<Vec<_>>()
            .concat()
    };
    if is_gitlab {
        write_errors(&output)?;
        let report = serde_json::to_string_pretty(&printer::gitlab_issues(&outcomes))?;
        writeln!(stdout(), "{report}")?;
    } else {
        printer.write_summary(counts, &mut output);
        write_text(stdout().lock(), &output)?;
    }
    Ok(ExitCode::from(u8::from(counts.problems > 0)))
}

fn check_file(path: &Path, settings: &Settings, mode: Mode) -> Result<Checked, String> {
    let bytes = std::fs::read(path).map_err(|error| describe_io_error(&error))?;
    let source = SourceFile::from_bytes(bytes).map_err(|error| error.to_string())?;
    let (text, diagnostics, fixed_count, ignored_count) = match mode {
        Mode::Check => {
            let line_index = LineIndex::from_source_text(source.text());
            let diagnostics = lint(source.text(), Some(path), &line_index, settings);
            return Ok(Checked {
                text: source.into_text(),
                diagnostics,
                fixed_count: 0,
                ignored_count: 0,
            });
        }
        Mode::Fix(applicability) => {
            let result = lint_and_fix(source.text(), Some(path), settings, applicability);
            (result.text, result.diagnostics, result.fixed_count, 0)
        }
        Mode::AddIgnores => {
            let result = add_ignores(source.text(), Some(path), settings);
            (result.text, result.diagnostics, 0, result.ignored_count)
        }
    };
    if text != source.text() {
        write_atomically(path, source.encode(&text).as_bytes())
            .map_err(|error| describe_io_error(&error))?;
    }
    Ok(Checked {
        text,
        diagnostics,
        fixed_count,
        ignored_count,
    })
}
