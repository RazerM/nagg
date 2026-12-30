use text_size::{TextRange, TextSize};

/// Byte offsets of every line start, for turning offsets into line numbers.
#[derive(Clone, Debug)]
pub struct LineIndex {
    line_starts: Vec<TextSize>,
    length: TextSize,
}

/// A one-based line and a one-based column counted in characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LineColumn {
    pub line: usize,
    pub column: usize,
}

impl LineIndex {
    pub fn from_source_text(text: &str) -> Self {
        let mut line_starts = Vec::with_capacity(text.len() / 32 + 1);
        line_starts.push(TextSize::new(0));
        line_starts.extend(
            memchr::memchr_iter(b'\n', text.as_bytes())
                .map(|index| TextSize::try_from(index + 1).expect("source fits in 4 GiB")),
        );
        Self {
            line_starts,
            length: TextSize::of(text),
        }
    }

    /// Number of lines, counting the empty one after a trailing newline.
    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    /// One-based line containing `offset`.
    pub fn line(&self, offset: TextSize) -> usize {
        self.line_starts.partition_point(|start| *start <= offset)
    }

    pub fn line_column(&self, offset: TextSize, text: &str) -> LineColumn {
        let line = self.line(offset);
        let prefix = &text[TextRange::new(self.line_start(line), offset)];
        LineColumn {
            line,
            column: prefix.chars().count() + 1,
        }
    }

    /// Offset of the first byte of a one-based line.
    pub fn line_start(&self, line: usize) -> TextSize {
        self.line_starts
            .get(line - 1)
            .copied()
            .unwrap_or(self.length)
    }

    /// Range of a one-based line, without its newline.
    pub fn line_range(&self, line: usize) -> TextRange {
        let start = self.line_start(line);
        let end = match self.line_starts.get(line) {
            Some(next) => *next - TextSize::new(1),
            None => self.length,
        };
        TextRange::new(start, end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_count_characters() {
        let text = "a\nbé c\n";
        let index = LineIndex::from_source_text(text);
        assert_eq!(index.line_count(), 3);
        let offset = TextSize::try_from(text.find('c').unwrap()).unwrap();
        assert_eq!(
            index.line_column(offset, text),
            LineColumn { line: 2, column: 4 }
        );
        assert_eq!(&text[index.line_range(2)], "bé c");
        assert_eq!(&text[index.line_range(3)], "");
    }
}
