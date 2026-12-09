use super::{LineIndex, Location, Position, SourceOffset, SourceSpan};

const UNKNOWN_MODULE: &str = "an unknown module";

/// The text of a template, and the name of the module it came from.
#[derive(Clone, Debug)]
pub struct Source {
    text: String,
    module: String,
    lines: LineIndex,
}

impl Source {
    pub fn new(text: impl Into<String>, module: Option<&str>) -> Source {
        let text = text.into();
        let lines = LineIndex::new(&text);
        Source {
            text,
            module: module.unwrap_or(UNKNOWN_MODULE).to_owned(),
            lines,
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
        let line_index = self.lines.line_index(offset);
        let line_start = self.lines.line_start(line_index);
        let column = self.lines.utf16_offset(offset) - self.lines.utf16_offset(line_start);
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
        if line_index >= self.lines.line_count() {
            return None;
        }
        let line_start = self.lines.line_start(line_index);
        let line_end = self.lines.line_end(line_index);
        let target = self
            .lines
            .utf16_offset(line_start)
            .saturating_add(position.column);
        if target >= self.lines.utf16_offset(line_end) {
            return Some(line_end);
        }
        Some(self.lines.byte_offset(target))
    }
}
