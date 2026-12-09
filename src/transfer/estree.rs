//! Writes the values of the ESTree tree that are not nodes, and the result
//! of parsing a whole file. `js/estree/reader.js` reads them.
//!
//! The nodes are written as the Glimmer nodes are (see the module comment
//! in `mod.rs`), with these values:
//!
//! - A `Text` is a string, which is a slice of the file or its own bytes.
//! - A `Span` is the UTF-16 offsets of its start and end.
//! - A `GlimmerSpan` is a `Span`, then a `Loc` of the same range.
//! - A `Loc` is the line and column of the start, then of the end. Lines
//!   count from 1 and columns from 0, in UTF-16 code units. Lines end at
//!   [LineBreaks::JavaScript], as in every `loc` of the file.
//! - A `StripCode` is one byte, as strip flags are.
//!
//! The result is one byte that is 0 for a JavaScript file, 1 for a
//! TypeScript one and 2 for an hbs one, then the `Program`, then the list of `Comment`s, then the
//! JavaScript syntax errors, each a message and a `Span`, then a byte that
//! is 1 when the tokens follow, as `tokens.rs` writes them, or 0.

use super::write_estree::{write_comment, write_program};
use super::writer::Writer;
use crate::estree::{ConvertedFile, FileTokens, GlimmerSpan, Loc, Span, Text};
use crate::gjs::{FileKind, JsSyntaxError};
use crate::source::LineBreaks;

impl Writer<'_> {
    pub(super) fn write_text(&mut self, text: &Text) {
        match text {
            Text::Source(span) => {
                self.write_u32(super::SOURCE_SLICE);
                self.write_file_span(span);
            }
            Text::Owned(text) => self.write_plain_string(text),
        }
    }

    pub(super) fn write_file_span(&mut self, span: &Span) {
        self.write_u32(self.get_utf16_offset(span.start as usize));
        self.write_u32(self.get_utf16_offset(span.end as usize));
    }

    pub(super) fn write_glimmer_span(&mut self, span: &GlimmerSpan) {
        self.write_file_span(&span.0);
        self.write_loc(&Loc(span.0));
    }

    pub(super) fn write_loc(&mut self, loc: &Loc) {
        for byte in [loc.0.start, loc.0.end] {
            let position = self.get_position(byte as usize);
            self.write_usize(position.line);
            self.write_usize(position.column);
        }
    }
}

/// Writes a converted file, and its tokens when there are any, into a new
/// buffer.
pub fn encode_file(
    file: &ConvertedFile,
    kind: FileKind,
    errors: &[JsSyntaxError],
    tokens: Option<&FileTokens>,
    source: &str,
) -> Vec<u8> {
    let mut writer = Writer::new(source, LineBreaks::JavaScript);
    writer.write_u8(match kind {
        FileKind::Gjs => 0,
        FileKind::Gts => 1,
        FileKind::Hbs => 2,
    });
    write_program(&mut writer, &file.program);
    writer.write_length(file.comments.len());
    for comment in &file.comments {
        write_comment(&mut writer, comment);
    }
    writer.write_length(errors.len());
    for error in errors {
        writer.write_plain_string(&error.message);
        writer.write_file_span(&Span::new(error.start, error.end));
    }
    writer.write_bool(tokens.is_some());
    if let Some(tokens) = tokens {
        writer.write_tokens(tokens);
    }
    writer.into_bytes()
}
