//! Writes the errors that parsing stops at or recovers from.

use super::writer::Writer;
use crate::parser::ParseError;

impl Writer<'_> {
    /// A Glimmer syntax error keeps its code and location, so the JavaScript
    /// API can throw a `SyntaxError` like upstream's. Other errors are plain
    /// `Error`s with a message.
    pub(super) fn write_parse_error(&mut self, error: &ParseError) {
        match error {
            ParseError::Syntax(syntax) => {
                self.write_u8(0);
                self.write_plain_string(&syntax.message);
                self.write_plain_string(&syntax.code);
                self.write_span(&syntax.location);
            }
            _ => {
                self.write_u8(1);
                self.write_plain_string(&error.message());
            }
        }
    }
}
