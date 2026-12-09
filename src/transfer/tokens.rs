//! Writes the tokens of a whole file. `js/estree/tokens.js` reads them.
//!
//! The list is a count, then seven `u32`s for each token: its [TokenCode],
//! the UTF-16 offsets of its start and end, then the line and column of
//! its start and of its end. Lines count from 1 and columns from 0, in
//! UTF-16 code units. After it come the tokens of each template tag: a
//! count, then for each tag the UTF-16 offset where it starts and the index
//! of its first token and of the token after its last.
//!
//! JavaScript tokens have the lines that typescript-estree gives, which end
//! at `\r\n`, `\n`, `\r`, U+2028 and U+2029. Template tokens have the lines
//! that ember-estree gives, which end only at `\n`.

use super::writer::Writer;
use crate::estree::{FileTokens, Token, TokenKind};

/// The first `u32` of a token, which says its type and how JavaScript
/// builds it. `js/estree/tokens.js` has the same list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum TokenCode {
    Boolean = 0,
    Identifier = 1,
    Keyword = 2,
    Null = 3,
    Numeric = 4,
    Punctuator = 5,
    RegularExpression = 6,
    String = 7,
    Template = 8,
    PrivateIdentifier = 9,
    /// A `word` of a template, whose `loc` positions have an `index`.
    TemplateWord = 10,
    /// A `Punctuator` of a template, whose `loc` positions have an `index`.
    TemplatePunctuator = 11,
    /// A `Block` comment of a template.
    TemplateComment = 12,
    /// The text node that starts at the token's start.
    TemplateText = 13,
}

/// The byte offsets where lines start, by both rules.
struct LineStarts {
    /// Lines that end at `\n`.
    newline: Vec<usize>,
    /// Lines that end at `\r\n`, `\n`, `\r`, U+2028 or U+2029. Empty when
    /// the source has no line ends other than `\n`, as both are the same.
    javascript: Vec<usize>,
}

impl LineStarts {
    fn new(source: &str) -> LineStarts {
        let bytes = source.as_bytes();
        let mut newline = vec![0];
        let mut javascript = vec![0];
        let mut has_other_line_ends = false;
        for (index, &byte) in bytes.iter().enumerate() {
            let next = bytes.get(index + 1).copied();
            if byte == b'\n' {
                newline.push(index + 1);
                javascript.push(index + 1);
            } else if byte == b'\r' && next != Some(b'\n') {
                has_other_line_ends = true;
                javascript.push(index + 1);
            } else if byte == 0xe2 && next == Some(0x80) {
                // U+2028 and U+2029 are E2 80 A8 and E2 80 A9.
                if matches!(bytes.get(index + 2), Some(0xa8 | 0xa9)) {
                    has_other_line_ends = true;
                    javascript.push(index + 3);
                }
            }
        }
        if !has_other_line_ends {
            javascript = Vec::new();
        }
        LineStarts {
            newline,
            javascript,
        }
    }

    fn get(&self, is_template: bool) -> &[usize] {
        if is_template || self.javascript.is_empty() {
            &self.newline
        } else {
            &self.javascript
        }
    }
}

impl Writer<'_> {
    pub(super) fn write_tokens(&mut self, file: &FileTokens, source: &str) {
        let lines = LineStarts::new(source);
        // The index of each token in the written list, which differs from
        // its index in `file.tokens` after a token written as two.
        let mut written_index = Vec::with_capacity(file.tokens.len() + 1);
        let mut count = 0;
        for token in &file.tokens {
            written_index.push(count);
            count += if is_written_as_two(token) { 2 } else { 1 };
        }
        written_index.push(count);
        self.write_u32(count);
        // Tokens are in source order, so each table is read with a cursor
        // that moves from the line of the last lookup.
        let mut template_cursor = LineCursor::default();
        let mut javascript_cursor = LineCursor::default();
        for token in &file.tokens {
            let (code, is_template) = match token.kind {
                TokenKind::Boolean => (TokenCode::Boolean, false),
                TokenKind::Identifier => (TokenCode::Identifier, false),
                TokenKind::Keyword => (TokenCode::Keyword, false),
                TokenKind::Null => (TokenCode::Null, false),
                TokenKind::Numeric => (TokenCode::Numeric, false),
                TokenKind::Punctuator => (TokenCode::Punctuator, false),
                TokenKind::RegularExpression => (TokenCode::RegularExpression, false),
                TokenKind::String => (TokenCode::String, false),
                TokenKind::Template => (TokenCode::Template, false),
                TokenKind::PrivateIdentifier => (TokenCode::PrivateIdentifier, false),
                TokenKind::TemplateTag => (TokenCode::Punctuator, true),
                TokenKind::TemplateWord => (TokenCode::TemplateWord, true),
                TokenKind::TemplatePunctuator => (TokenCode::TemplatePunctuator, true),
                TokenKind::TemplateComment => (TokenCode::TemplateComment, true),
                TokenKind::TemplateText => (TokenCode::TemplateText, true),
            };
            let line_starts = lines.get(is_template);
            let cursor = if is_template {
                &mut template_cursor
            } else {
                &mut javascript_cursor
            };
            let start = self.get_utf16_offset(token.span.start as usize);
            let end = self.get_utf16_offset(token.span.end as usize);
            if is_written_as_two(token) {
                // ember-estree reads a template one UTF-16 code unit at a
                // time, so a character outside the Basic Multilingual Plane
                // is two punctuators, each half of a surrogate pair.
                let (line, column) =
                    self.get_line_and_column(token.span.start, line_starts, cursor);
                self.write_token(code, start, start + 1, (line, column), (line, column + 1));
                self.write_token(code, start + 1, end, (line, column + 1), (line, column + 2));
            } else {
                let start_position =
                    self.get_line_and_column(token.span.start, line_starts, cursor);
                let end_position = self.get_line_and_column(token.span.end, line_starts, cursor);
                // A template comment's range starts one UTF-16 code unit after
                // the comment, but its `loc` is the comment's.
                let range_start = if token.kind == TokenKind::TemplateComment {
                    (start + 1).min(end)
                } else {
                    start
                };
                self.write_token(code, range_start, end, start_position, end_position);
            }
        }

        self.write_length(file.templates.len());
        for template in &file.templates {
            self.write_u32(self.get_utf16_offset(template.start as usize));
            self.write_u32(written_index[template.first]);
            self.write_u32(written_index[template.end]);
        }
    }

    fn write_token(
        &mut self,
        code: TokenCode,
        start: u32,
        end: u32,
        start_position: (u32, u32),
        end_position: (u32, u32),
    ) {
        let values = [
            code as u32,
            start,
            end,
            start_position.0,
            start_position.1,
            end_position.0,
            end_position.1,
        ];
        let mut bytes = [0; 28];
        for (chunk, value) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(values) {
            chunk.copy_from_slice(&value.to_le_bytes());
        }
        self.write_bytes(&bytes);
    }

    /// The line, counted from 1, and the UTF-16 column of a byte offset.
    fn get_line_and_column(
        &self,
        byte: u32,
        line_starts: &[usize],
        cursor: &mut LineCursor,
    ) -> (u32, u32) {
        let byte = byte as usize;
        let index = cursor.find(line_starts, byte);
        let column = self.get_utf16_offset(byte) - self.get_utf16_offset(line_starts[index]);
        (index as u32 + 1, column)
    }
}

/// The index of the line found last in a table of line starts.
#[derive(Default)]
struct LineCursor {
    index: usize,
}

impl LineCursor {
    /// The index of the line that holds `byte`. `line_starts` starts with 0.
    fn find(&mut self, line_starts: &[usize], byte: usize) -> usize {
        while self.index > 0 && line_starts[self.index] > byte {
            self.index -= 1;
        }
        while line_starts
            .get(self.index + 1)
            .is_some_and(|&start| start <= byte)
        {
            self.index += 1;
        }
        self.index
    }
}

/// Whether a token is a template punctuator of a character outside the
/// Basic Multilingual Plane, which is four bytes in UTF-8.
fn is_written_as_two(token: &Token) -> bool {
    token.kind == TokenKind::TemplatePunctuator && token.span.end - token.span.start == 4
}
