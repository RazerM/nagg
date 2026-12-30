mod printer;

use std::io::{self, Read, Write, stderr, stdin, stdout};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::Args;
use nagg_formatter::{FormatError, FormatOptions, Indent, format, format_safely};
use nagg_source_file::SourceFile;
use rayon::prelude::*;

use crate::config::{ConfigFile, ConfigSource, NaggConfig, default_excluded_directories};
use crate::files::{describe_io_error, find_scripts, write_atomically};
use crate::output::{has_color, write_errors, write_text};
use crate::threads::initialize_thread_pool;

/// Format scripts.
#[derive(Debug, Args)]
pub(crate) struct Arguments {
    /// Scripts and directories to format, or '-' for standard input.
    #[arg(default_value = ".", value_name = "path")]
    paths: Vec<PathBuf>,
    /// Check whether files are formatted without modifying them.
    #[arg(short, long)]
    check: bool,
    /// Show a diff of changes without modifying files.
    #[arg(short, long)]
    diff: bool,
    /// Skip safety checks on the formatted output.
    #[arg(short, long)]
    fast: bool,
    /// Maximum line length.
    #[arg(short, long, value_name = "int")]
    line_length: Option<usize>,
    /// Indent with this many spaces instead of tabs.
    #[arg(short = 's', long, value_name = "int")]
    use_spaces: Option<usize>,
}

struct Settings {
    options: FormatOptions,
    has_safety_checks: bool,
}

enum Outcome {
    Unchanged,
    Formatted { diff: Option<(SourceFile, String)> },
    Failed(Failure),
}

enum Failure {
    Format {
        source: SourceFile,
        error: FormatError,
    },
    /// The script can't be read or written.
    Inaccessible(String),
}

pub(crate) fn run(arguments: &Arguments) -> Result<ExitCode> {
    let current_directory = std::env::current_dir().context("Cannot find the current directory")?;
    let mut settings = Settings::default();
    let mut excluded_directories = default_excluded_directories();
    if let Some(source) = ConfigSource::find(&current_directory, "gdformatrc") {
        let result = match &source {
            ConfigSource::Nagg(path) => {
                let config = NaggConfig::read(path)?;
                settings
                    .apply_nagg_config(&config)
                    .and_then(|()| config.excluded_directories())
            }
            ConfigSource::Gdtoolkit(path) => {
                let config = ConfigFile::read(path)?;
                settings
                    .apply_gdformatrc(&config)
                    .and_then(|()| config.excluded_directories())
            }
        };
        excluded_directories =
            result.with_context(|| format!("Invalid config file '{}'", source.path().display()))?;
    }
    settings.apply_arguments(arguments)?;

    if let [path] = arguments.paths.as_slice()
        && path == Path::new("-")
    {
        initialize_thread_pool(1);
        return rayon::scope(|_| format_stdin(arguments, &settings));
    }

    let writes_files = !arguments.check && !arguments.diff;
    let scripts = find_scripts(&arguments.paths, &excluded_directories);
    initialize_thread_pool(scripts.len());
    let outcomes: Vec<Outcome> = rayon::scope(|_| {
        scripts
            .par_iter()
            .map(|path| format_file(path, &settings, writes_files, arguments.diff))
            .collect()
    });

    let has_colored_errors = has_color(&stderr());
    let has_colored_output = has_color(&stdout());
    let mut errors = String::new();
    let mut output = String::new();
    let mut formatted_count = 0;
    let mut failed_count = 0;
    for (path, outcome) in scripts.iter().zip(&outcomes) {
        match outcome {
            Outcome::Unchanged => {}
            Outcome::Formatted { diff } => {
                formatted_count += 1;
                if let Some((source, formatted)) = diff {
                    printer::write_diff(path, source, formatted, has_colored_output, &mut output);
                } else {
                    printer::write_formatted(path, writes_files, has_colored_output, &mut output);
                }
            }
            Outcome::Failed(failure) => {
                failed_count += 1;
                printer::write_failure(path, failure, has_colored_errors, &mut errors);
            }
        }
    }
    let unchanged_count = outcomes.len() - formatted_count - failed_count;
    printer::write_summary(
        formatted_count,
        unchanged_count,
        failed_count,
        writes_files,
        // Standard output only has the diff, so that it can be saved as a patch.
        if arguments.diff {
            &mut errors
        } else {
            &mut output
        },
    );
    write_errors(&errors)?;
    write_text(stdout().lock(), &output)?;

    let has_unformatted = !writes_files && formatted_count > 0;
    Ok(ExitCode::from(u8::from(
        failed_count > 0 || has_unformatted,
    )))
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            options: FormatOptions::default(),
            has_safety_checks: true,
        }
    }
}

impl Settings {
    fn apply_nagg_config(&mut self, config: &NaggConfig) -> Result<()> {
        const DEFAULT_INDENT_WIDTH: usize = 4;

        let section = &config.format;
        section.expect_options(&["indent-style", "indent-width", "safety-checks"])?;
        if let Some(line_length) = config.line_length()? {
            self.options.line_length = line_length;
        }
        let width = section.number("indent-width")?;
        self.options.indent = match (section.string("indent-style")?, width) {
            (Some("space"), width) => Indent::Spaces(width.unwrap_or(DEFAULT_INDENT_WIDTH)),
            (Some("tab") | None, None) => Indent::Tab,
            (Some("tab") | None, Some(_)) => {
                bail!("Option 'indent-width' needs 'indent-style = \"space\"'")
            }
            (Some(_), _) => bail!("Option 'indent-style' has to be \"tab\" or \"space\""),
        };
        if let Some(safety_checks) = section.boolean("safety-checks")? {
            self.has_safety_checks = safety_checks;
        }
        self.expect_valid_indent()
    }

    fn apply_gdformatrc(&mut self, config: &ConfigFile) -> Result<()> {
        if let Some(line_length) = config.number("line_length")? {
            self.options.line_length = line_length;
        }
        if let Some(count) = config.number("use_spaces")? {
            self.options.indent = Indent::Spaces(count);
        }
        if let Some(safety_checks) = config.boolean("safety_checks")? {
            self.has_safety_checks = safety_checks;
        }
        self.expect_valid_indent()
    }

    fn apply_arguments(&mut self, arguments: &Arguments) -> Result<()> {
        if let Some(line_length) = arguments.line_length {
            self.options.line_length = line_length;
        }
        if let Some(count) = arguments.use_spaces {
            self.options.indent = Indent::Spaces(count);
        }
        self.has_safety_checks &= !arguments.fast;
        self.expect_valid_indent()
    }

    fn expect_valid_indent(&self) -> Result<()> {
        if self.options.indent == Indent::Spaces(0) {
            bail!("Code has to be indented by at least one space");
        }
        Ok(())
    }
}

fn format_file(path: &Path, settings: &Settings, writes_file: bool, shows_diff: bool) -> Outcome {
    let (source, formatted) = match format_bytes(std::fs::read(path), settings) {
        Ok(Some(formatted)) => formatted,
        Ok(None) => return Outcome::Unchanged,
        Err(failure) => return Outcome::Failed(failure),
    };
    if writes_file && let Err(error) = write_atomically(path, source.encode(&formatted).as_bytes())
    {
        return Outcome::Failed(Failure::Inaccessible(describe_io_error(&error)));
    }
    Outcome::Formatted {
        diff: shows_diff.then_some((source, formatted)),
    }
}

/// Formats the contents of a script, if it could be read. Returns `None` if it
/// is formatted already.
fn format_bytes(
    bytes: io::Result<Vec<u8>>,
    settings: &Settings,
) -> Result<Option<(SourceFile, String)>, Failure> {
    let source = bytes
        .map_err(|error| describe_io_error(&error))
        .and_then(|bytes| SourceFile::from_bytes(bytes).map_err(|error| error.to_string()))
        .map_err(Failure::Inaccessible)?;
    let result = if settings.has_safety_checks {
        format_safely(source.text(), &settings.options)
    } else {
        format(source.text(), &settings.options)
    };
    match result {
        Ok(formatted) if formatted == source.text() => Ok(None),
        Ok(formatted) => Ok(Some((source, formatted))),
        Err(error) => Err(Failure::Format { source, error }),
    }
}

fn format_stdin(arguments: &Arguments, settings: &Settings) -> Result<ExitCode> {
    let path = Path::new("STDIN");
    let mut bytes = Vec::new();
    let result = stdin().read_to_end(&mut bytes).map(|_| bytes.clone());
    let writes_script = !arguments.check && !arguments.diff;
    let output = match format_bytes(result, settings) {
        Ok(None) if writes_script => bytes,
        Ok(None) => return Ok(ExitCode::SUCCESS),
        Ok(Some((source, formatted))) if writes_script => source.encode(&formatted).into_bytes(),
        Ok(Some((source, formatted))) => {
            if arguments.diff {
                let mut diff = String::new();
                let has_color = has_color(&stdout());
                printer::write_diff(path, &source, &formatted, has_color, &mut diff);
                write_text(stdout().lock(), &diff)?;
            }
            return Ok(ExitCode::FAILURE);
        }
        Err(failure) => {
            let mut message = String::new();
            printer::write_failure(path, &failure, has_color(&stderr()), &mut message);
            write_errors(&message)?;
            return Ok(ExitCode::FAILURE);
        }
    };
    stdout().write_all(&output)?;
    Ok(ExitCode::SUCCESS)
}
