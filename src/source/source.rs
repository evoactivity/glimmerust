use super::{Location, Position, SourceOffset, SourceSpan};

const UNKNOWN_MODULE: &str = "an unknown module";

/// The text of a template, and the name of the module it came from.
#[derive(Clone, Debug)]
pub struct Source {
    text: String,
    module: String,
    /// The byte offset of the character that ends each line, which is a
    /// `\n`, or a `\r` that no `\n` follows.
    newline_offsets: Vec<usize>,
}

impl Source {
    pub fn new(text: impl Into<String>, module: Option<&str>) -> Source {
        let text = text.into();
        let newline_offsets = line_end_offsets(&text);
        Source {
            text,
            module: module.unwrap_or(UNKNOWN_MODULE).to_owned(),
            newline_offsets,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn module(&self) -> &str {
        &self.module
    }

    /// Whether `offset` is a position in the text, between two characters.
    pub fn validate(&self, offset: usize) -> bool {
        self.text.is_char_boundary(offset)
    }

    /// The text from `start` to `end`. Like JavaScript's `slice`, it is empty
    /// when `end` is before `start`, and offsets past the end are clamped.
    pub fn slice(&self, start: usize, end: usize) -> &str {
        let end = end.min(self.text.len());
        let start = start.min(end);
        self.text.get(start..end).unwrap_or("")
    }

    pub fn offset_for(&self, line: usize, column: usize) -> SourceOffset {
        SourceOffset::Hbs(Position { line, column })
    }

    pub fn span_for(&self, location: Location) -> SourceSpan {
        SourceSpan::for_hbs_location(location)
    }

    /// The line and column of a byte offset, or `None` when the offset is not
    /// in the text. This is `hbsPosFor` in `@glimmer/syntax`.
    pub fn position_for(&self, offset: usize) -> Option<Position> {
        if !self.validate(offset) {
            return None;
        }
        let line_index = self
            .newline_offsets
            .partition_point(|&newline| newline < offset);
        let line_start = self.line_start(line_index);
        let column = self.text[line_start..offset].encode_utf16().count();
        Some(Position {
            line: line_index + 1,
            column,
        })
    }

    /// The byte offset of a line and column, or `None` when the line is not
    /// in the text. A column past the end of its line gives the end of the
    /// line. A column inside a character gives the start of that character.
    /// This is `charPosFor` in `@glimmer/syntax`.
    pub fn offset_for_position(&self, position: Position) -> Option<usize> {
        let line_index = position.line.checked_sub(1)?;
        if line_index > self.newline_offsets.len() {
            return None;
        }
        let line_start = self.line_start(line_index);
        let line_end = self
            .newline_offsets
            .get(line_index)
            .copied()
            .unwrap_or(self.text.len());

        let mut units = 0;
        for (index, character) in self.text[line_start..line_end].char_indices() {
            units += character.len_utf16();
            if units > position.column {
                return Some(line_start + index);
            }
        }
        Some(line_end)
    }

    fn line_start(&self, line_index: usize) -> usize {
        match line_index {
            0 => 0,
            _ => self.newline_offsets[line_index - 1] + 1,
        }
    }
}

/// The byte offsets of the line breaks in `text`. A lone `\r` is a line
/// break, as it is for the Handlebars parser and the HTML tokenizer. Upstream
/// `Source` only counts `\n`, which makes its locations disagree with theirs
/// after a lone `\r`.
fn line_end_offsets(text: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    bytes
        .iter()
        .enumerate()
        .filter(|&(index, &byte)| {
            byte == b'\n' || (byte == b'\r' && bytes.get(index + 1) != Some(&b'\n'))
        })
        .map(|(index, _)| index)
        .collect()
}
