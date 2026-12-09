//! Converts between byte offsets, UTF-16 offsets and lines and columns of
//! the source, for writing spans and finding strings in the source.

use crate::source::{LineBreaks, LineIndex, Position, SourceSpan};

/// How far past a string's length to search the span of the node that holds
/// it. Strings sit near the start of their node, such as a name after `@` or
/// a comment after `<!--`, so this keeps the search short in large spans,
/// such as the template's own.
const SEARCH_SLACK: usize = 64;

pub(super) struct SourceOffsets<'s> {
    text: &'s str,
    /// The UTF-16 offset of each byte offset. It is empty for ASCII text,
    /// where the two are the same.
    utf16_by_byte: Vec<u32>,
    /// The byte offset of each UTF-16 offset. It is empty for ASCII text.
    byte_by_utf16: Vec<u32>,
    /// The lines, by the rule of the output: [LineBreaks::Template] for a
    /// template, which also reads the Handlebars lines and columns of its
    /// spans, and [LineBreaks::JavaScript] for a whole file.
    lines: LineIndex,
}

impl<'s> SourceOffsets<'s> {
    pub(super) fn new(text: &'s str, line_breaks: LineBreaks) -> SourceOffsets<'s> {
        let mut utf16_by_byte = Vec::new();
        let mut byte_by_utf16 = Vec::new();
        if !text.is_ascii() {
            utf16_by_byte.reserve(text.len() + 1);
            let mut utf16 = 0;
            for (byte, character) in text.char_indices() {
                for _ in 0..character.len_utf8() {
                    utf16_by_byte.push(utf16);
                }
                for _ in 0..character.len_utf16() {
                    byte_by_utf16.push(byte as u32);
                }
                utf16 += character.len_utf16() as u32;
            }
            utf16_by_byte.push(utf16);
            byte_by_utf16.push(text.len() as u32);
        }
        SourceOffsets {
            text,
            utf16_by_byte,
            byte_by_utf16,
            lines: LineIndex::with_breaks(text, line_breaks),
        }
    }

    /// The UTF-16 offset of a byte offset. Offsets past the end give the end.
    pub(super) fn get_utf16_offset(&self, byte: usize) -> u32 {
        if self.utf16_by_byte.is_empty() {
            return byte.min(self.text.len()) as u32;
        }
        self.utf16_by_byte[byte.min(self.text.len())]
    }

    /// The line, counted from 1, and the column, in UTF-16 code units counted
    /// from 0, of a byte offset, by the rule this was built with.
    pub(super) fn get_position(&self, byte: usize) -> Position {
        let byte = byte.min(self.text.len());
        let line_index = self.lines.line_index(byte);
        let line_start = self.lines.line_start(line_index);
        Position {
            line: line_index + 1,
            column: (self.get_utf16_offset(byte) - self.get_utf16_offset(line_start)) as usize,
        }
    }

    /// The byte offset where `text` is found in the source, searching from
    /// the start of `span`.
    pub(super) fn find_in_span(&self, text: &str, span: &SourceSpan) -> Option<usize> {
        if text.is_empty() {
            return None;
        }
        let (start, end) = self.get_byte_range(span)?;
        let mut end = end.min(start + text.len() + SEARCH_SLACK);
        while !self.text.is_char_boundary(end) {
            end -= 1;
        }
        let window = self.text.get(start..end)?;
        window.find(text).map(|index| start + index)
    }

    /// The byte offsets of a span, clamped to the source. A line and column
    /// that is not in the source may give the wrong offset, so callers must
    /// check the text they find there.
    fn get_byte_range(&self, span: &SourceSpan) -> Option<(usize, usize)> {
        let (start, end) = match span {
            SourceSpan::Char { start, end } => (*start, *end),
            SourceSpan::Hbs { start, end } => {
                (self.get_byte_offset(*start)?, self.get_byte_offset(*end)?)
            }
            SourceSpan::Invisible { .. } => return None,
        };
        let length = self.text.len();
        (start <= end).then_some((start.min(length), end.min(length)))
    }

    fn get_byte_offset(&self, position: Position) -> Option<usize> {
        let line_index = position.line.checked_sub(1)?;
        if line_index >= self.lines.line_count() {
            return None;
        }
        let line_start = self.lines.line_start(line_index);
        if self.byte_by_utf16.is_empty() {
            return Some(line_start + position.column);
        }
        let utf16 = self.utf16_by_byte[line_start] as usize + position.column;
        self.byte_by_utf16.get(utf16).map(|&byte| byte as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::Position;

    fn hbs_span(line: usize, start: usize, end: usize) -> SourceSpan {
        SourceSpan::Hbs {
            start: Position {
                line,
                column: start,
            },
            end: Position { line, column: end },
        }
    }

    #[test]
    fn converts_byte_offsets_to_utf16() {
        let offsets = SourceOffsets::new("😀<b>", LineBreaks::Template);
        assert_eq!(offsets.get_utf16_offset(4), 2);
        assert_eq!(offsets.get_utf16_offset(100), 5);
        assert_eq!(
            SourceOffsets::new("ab", LineBreaks::Template).get_utf16_offset(1),
            1
        );
    }

    #[test]
    fn finds_text_in_a_line_and_column_span() {
        let offsets = SourceOffsets::new("x\r\n😀 name", LineBreaks::Template);
        assert_eq!(offsets.find_in_span("name", &hbs_span(2, 3, 7)), Some(8));
        assert_eq!(offsets.find_in_span("other", &hbs_span(2, 3, 7)), None);
        assert_eq!(offsets.find_in_span("name", &hbs_span(9, 0, 1)), None);
    }

    #[test]
    fn ends_lines_at_a_lone_carriage_return() {
        let offsets = SourceOffsets::new("a\rbc", LineBreaks::Template);
        assert_eq!(offsets.find_in_span("c", &hbs_span(2, 1, 2)), Some(3));
    }

    #[test]
    fn gives_lines_and_utf16_columns() {
        let offsets = SourceOffsets::new("a\r\n😀b\rc", LineBreaks::Template);
        let position = |byte| {
            let Position { line, column } = offsets.get_position(byte);
            (line, column)
        };
        assert_eq!(position(0), (1, 0));
        assert_eq!(position(3), (2, 0));
        assert_eq!(position(7), (2, 2));
        assert_eq!(position(9), (3, 0));
        assert_eq!(position(100), (3, 1));
    }

    #[test]
    fn ends_javascript_lines_at_the_unicode_separators_too() {
        let text = "a\u{2028}b\u{2029}c";
        let position = |line_breaks, byte| {
            let Position { line, column } =
                SourceOffsets::new(text, line_breaks).get_position(byte);
            (line, column)
        };
        assert_eq!(position(LineBreaks::Template, 8), (1, 4));
        assert_eq!(position(LineBreaks::JavaScript, 1), (1, 1));
        assert_eq!(position(LineBreaks::JavaScript, 4), (2, 0));
        assert_eq!(position(LineBreaks::JavaScript, 8), (3, 0));
    }

    #[test]
    fn only_searches_near_the_start_of_the_span() {
        let source = format!("{}name", " ".repeat(100));
        let span = SourceSpan::Char {
            start: 0,
            end: source.len(),
        };
        let offsets = SourceOffsets::new(&source, LineBreaks::Template);
        assert_eq!(offsets.find_in_span("name", &span), None);
        assert_eq!(offsets.find_in_span(" ", &span), Some(0));
    }
}
