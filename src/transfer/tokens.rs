//! Writes the tokens of a whole file. `js/estree/tokens.js` reads them.
//!
//! The list is a count, then seven `u32`s for each token: its [TokenCode],
//! the UTF-16 offsets of its start and end, then the line and column of
//! its start and of its end. Lines count from 1 and columns from 0, in
//! UTF-16 code units. After it come the tokens of each template tag: a
//! count, then for each tag the UTF-16 offset where it starts and the index
//! of its first token and of the token after its last.
//!
//! Lines end at `\r\n`, `\n`, `\r`, U+2028 and U+2029, as typescript-estree
//! ends them, in template tokens too.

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

impl Writer<'_> {
    pub(super) fn write_tokens(&mut self, file: &FileTokens) {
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
        for token in &file.tokens {
            let code = match token.kind {
                TokenKind::Boolean => TokenCode::Boolean,
                TokenKind::Identifier => TokenCode::Identifier,
                TokenKind::Keyword => TokenCode::Keyword,
                TokenKind::Null => TokenCode::Null,
                TokenKind::Numeric => TokenCode::Numeric,
                TokenKind::Punctuator | TokenKind::TemplateTag => TokenCode::Punctuator,
                TokenKind::RegularExpression => TokenCode::RegularExpression,
                TokenKind::String => TokenCode::String,
                TokenKind::Template => TokenCode::Template,
                TokenKind::PrivateIdentifier => TokenCode::PrivateIdentifier,
                TokenKind::TemplateWord => TokenCode::TemplateWord,
                TokenKind::TemplatePunctuator => TokenCode::TemplatePunctuator,
                TokenKind::TemplateComment => TokenCode::TemplateComment,
                TokenKind::TemplateText => TokenCode::TemplateText,
            };
            let start = self.get_utf16_offset(token.span.start as usize);
            let end = self.get_utf16_offset(token.span.end as usize);
            if is_written_as_two(token) {
                // ember-estree reads a template one UTF-16 code unit at a
                // time, so a character outside the Basic Multilingual Plane
                // is two punctuators, each half of a surrogate pair.
                let (line, column) = self.get_line_and_column(token.span.start);
                self.write_token(code, start, start + 1, (line, column), (line, column + 1));
                self.write_token(code, start + 1, end, (line, column + 1), (line, column + 2));
            } else {
                let start_position = self.get_line_and_column(token.span.start);
                let end_position = self.get_line_and_column(token.span.end);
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
    fn get_line_and_column(&self, byte: u32) -> (u32, u32) {
        let position = self.get_position(byte as usize);
        (position.line as u32, position.column as u32)
    }
}

/// Whether a token is a template punctuator of a character outside the
/// Basic Multilingual Plane, which is four bytes in UTF-8.
fn is_written_as_two(token: &Token) -> bool {
    token.kind == TokenKind::TemplatePunctuator && token.span.end - token.span.start == 4
}
