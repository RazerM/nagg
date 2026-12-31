//! Prints problems in the same layout as Ruff.

use std::borrow::Cow;
use std::fmt::{Display, Write as _};
use std::io::{self, Write as _, stderr};
use std::path::Path;

use annotate_snippets::renderer::DEFAULT_LINE_NUM_STYLE;
use annotate_snippets::{AnnotationKind, Group, Level, Renderer, Snippet};
use anstream::stream::{AsLockedWrite, RawStream};
use anstream::{AutoStream, ColorChoice};
use anstyle::{AnsiColor, Style};
use nagg_source_file::{LineColumn, LineIndex};
use text_size::{TextRange, TextSize};

use crate::files::relative_to_current_directory;

pub(crate) const BOLD: Style = Style::new().bold();
pub(crate) const CYAN: Style = AnsiColor::Cyan.on_default();
pub(crate) const GREEN: Style = AnsiColor::Green.on_default();
pub(crate) const RED: Style = AnsiColor::Red.on_default();

/// Lines to show before and after the ones with the problem.
const CONTEXT_LINES: usize = 2;

pub(crate) fn has_color(stream: &impl RawStream) -> bool {
    AutoStream::choice(stream) != ColorChoice::Never
}

pub(crate) fn write_text(mut stream: impl RawStream + AsLockedWrite, text: &str) -> io::Result<()> {
    // Without colour, `AutoStream` would remove escape sequences that are part
    // of a script from a diff.
    if has_color(&stream) {
        AutoStream::auto(stream).write_all(text.as_bytes())
    } else {
        stream.write_all(text.as_bytes())
    }
}

/// Writes to standard error. If nobody reads it, standard output still matters.
pub(crate) fn write_errors(text: &str) -> io::Result<()> {
    match write_text(stderr(), text) {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}

pub(crate) fn paint(text: impl Display, style: Style, has_color: bool) -> String {
    if has_color {
        format!("{style}{text}{style:#}")
    } else {
        text.to_string()
    }
}

/// The path to show for a script.
pub(crate) fn display_path(path: &Path) -> String {
    let path = relative_to_current_directory(path);
    escape_control_characters(&path.to_string_lossy()).into_owned()
}

/// Marks problems that `--fix` can fix.
pub(crate) fn fixable_marker(has_color: bool) -> String {
    format!("[{}]", paint('*', CYAN, has_color))
}

pub(crate) struct Problem<'a> {
    pub(crate) path: &'a str,
    pub(crate) name: &'a str,
    pub(crate) message: &'a str,
    /// Absent if the script can't be read or formatted.
    pub(crate) location: Option<Location<'a>>,
    pub(crate) is_fixable: bool,
    pub(crate) help: Option<&'a str>,
}

pub(crate) struct Location<'a> {
    pub(crate) source: &'a str,
    pub(crate) line_index: &'a LineIndex,
    pub(crate) range: TextRange,
    /// Off for problems with the whole script.
    pub(crate) shows_code: bool,
}

impl Problem<'_> {
    /// Appends the problem as a single line.
    pub(crate) fn write_concise(&self, has_color: bool, output: &mut String) {
        let separator = paint(':', CYAN, has_color);
        output.push_str(&paint(self.path, BOLD, has_color));
        if let Some(location) = &self.location {
            let start = location.start();
            let _ = write!(
                output,
                "{separator}{}{separator}{}",
                start.line, start.column
            );
        }
        let _ = write!(output, "{separator} ");
        self.write_title(Style::new(), has_color, output);
    }

    /// Appends the problem as an annotation for GitHub Actions.
    pub(crate) fn write_github(&self, output: &mut String) {
        let Self {
            path,
            name,
            message,
            ..
        } = self;
        let _ = write!(
            output,
            "::error title=nagg ({name}),file={}",
            escape_github_property(path)
        );
        let mut position = String::new();
        if let Some(location) = &self.location {
            let start = location.start();
            let end = location.end();
            let _ = write!(output, ",line={},endLine={}", start.line, end.line);
            // GitHub ignores column numbers in multiline annotations.
            if start.line == end.line {
                let _ = write!(output, ",col={},endColumn={}", start.column, end.column);
            }
            position = format!("{}:{}:", start.line, start.column);
        }
        let message = format!("{path}:{position} {name}: {message}");
        let _ = writeln!(output, "::{}", escape_github_data(&message));
    }

    /// Appends the problem with the code around it.
    pub(crate) fn write_full(&self, has_color: bool, output: &mut String) {
        self.write_title(BOLD, has_color, output);
        match &self.location {
            Some(location) if location.shows_code => {
                self.write_code(location, has_color, output);
            }
            location => {
                let arrow = paint("-->", DEFAULT_LINE_NUM_STYLE, has_color);
                let _ = write!(output, " {arrow} {}", self.path);
                if let Some(location) = location {
                    let start = location.start();
                    let _ = write!(output, ":{}:{}", start.line, start.column);
                }
            }
        }
        output.push_str("\n\n");
    }

    fn write_code(&self, location: &Location, has_color: bool, output: &mut String) {
        let renderer = if has_color {
            Renderer::styled()
        } else {
            Renderer::plain()
        };
        let mut group = Group::with_level(Level::ERROR).element(location.snippet(self.path));
        if let Some(help) = self.help {
            group = group.element(Level::HELP.message(help));
        }
        output.push_str(&renderer.render(&[group]));
    }

    fn write_title(&self, message_style: Style, has_color: bool, output: &mut String) {
        let _ = write!(
            output,
            "{} ",
            paint(format_args!("{}:", self.name), RED.bold(), has_color)
        );
        if self.is_fixable {
            let _ = write!(output, "{} ", fixable_marker(has_color));
        }
        let message = escape_control_characters(self.message);
        let _ = writeln!(output, "{}", paint(message, message_style, has_color));
    }
}

impl<'a> Location<'a> {
    fn start(&self) -> LineColumn {
        self.line_index.line_column(self.range.start(), self.source)
    }

    fn end(&self) -> LineColumn {
        self.line_index
            .line_column(self.range_without_newlines().end(), self.source)
    }

    /// A range that ends with a newline doesn't include the next line.
    fn range_without_newlines(&self) -> TextRange {
        let text = self.source[self.range].trim_end_matches('\n');
        TextRange::at(self.range.start(), TextSize::of(text))
    }

    fn snippet(&self, path: &'a str) -> Snippet<'a, annotate_snippets::Annotation<'a>> {
        let Self {
            source, line_index, ..
        } = self;
        let is_blank = |line: usize| source[line_index.line_range(line)].trim().is_empty();

        let range = self.range_without_newlines();
        let start_line = line_index.line(range.start());
        let end_line = line_index.line(range.end());
        let mut first_line = start_line.saturating_sub(CONTEXT_LINES).max(1);
        while first_line < start_line && is_blank(first_line) {
            first_line += 1;
        }
        let mut last_line = (end_line + CONTEXT_LINES).min(line_index.line_count());
        while last_line > end_line && is_blank(last_line) {
            last_line -= 1;
        }

        let offset = line_index.line_start(first_line);
        let relative = |range: TextRange| (range - offset).into();
        let context_before = TextRange::new(offset, line_index.line_start(start_line));
        let context_after = TextRange::new(
            line_index.line_range(end_line).end(),
            line_index.line_range(last_line).end(),
        );
        // The final newline is there for problems on the empty line at the end
        // of a script.
        let code = format!("{}\n", &source[TextRange::new(offset, context_after.end())]);
        Snippet::source(code)
            .path(path)
            .line_start(first_line)
            .annotation(AnnotationKind::Primary.span(relative(range)))
            .annotations(
                [context_before, context_after]
                    .into_iter()
                    .filter(|context| !context.is_empty())
                    .map(|context| AnnotationKind::Visible.span(relative(context))),
            )
    }
}

fn escape_github_data(text: &str) -> String {
    text.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

fn escape_github_property(text: &str) -> String {
    escape_github_data(text)
        .replace(':', "%3A")
        .replace(',', "%2C")
}

/// Keeps text on one line, and from controlling the terminal.
pub(crate) fn escape_control_characters(text: &str) -> Cow<'_, str> {
    // The other ones change the direction of text.
    let is_control = |character: char| {
        character.is_control()
            || matches!(character, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    if !text.contains(is_control) {
        return Cow::Borrowed(text);
    }
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if is_control(character) {
            escaped.extend(character.escape_default());
        } else {
            escaped.push(character);
        }
    }
    Cow::Owned(escaped)
}
