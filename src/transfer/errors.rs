//! Writes the errors that parsing stops at or recovers from.

use super::writer::Writer;
use crate::handlebars::{self, ErrorKind};
use crate::parser::ParseError;
use crate::source::SourceSpan;

/// The byte that starts an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorForm {
    /// A Glimmer syntax error. Its message, code and location follow.
    Syntax = 0,
    /// An error with only a message, which follows.
    Plain = 1,
    /// An error from the Handlebars parser. Its message follows, then its
    /// position as an `Option`, then a [HandlebarsErrorForm] byte. The
    /// position is the span, then the start line and column and the end
    /// line and column as Jison counts them.
    Handlebars = 2,
}

/// The byte that says which kind of `@handlebars/parser` error a Handlebars
/// error is, which decides the properties the JavaScript API gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandlebarsErrorForm {
    /// A Jison lexical error, which has a `hash` with no token.
    Lexical = 0,
    /// A Jison parse error, which has a `hash` with the next token. The
    /// token's name follows as a string.
    Parse = 1,
    /// An `Exception`, which has the line and column of a node.
    Exception = 2,
}

impl Writer<'_> {
    /// A Glimmer syntax error keeps its code and location, so the JavaScript
    /// API can throw a `SyntaxError` like upstream's. A Handlebars error
    /// keeps its position. Other errors are plain `Error`s with a message.
    pub(super) fn write_parse_error(&mut self, error: &ParseError) {
        match error {
            ParseError::Syntax(syntax) => {
                self.write_u8(ErrorForm::Syntax as u8);
                self.write_plain_string(&syntax.message);
                self.write_plain_string(&syntax.code);
                self.write_span(&syntax.location);
            }
            ParseError::Handlebars(handlebars) => self.write_handlebars_error(handlebars),
            _ => {
                self.write_u8(ErrorForm::Plain as u8);
                self.write_plain_string(&error.message());
            }
        }
    }

    fn write_handlebars_error(&mut self, error: &handlebars::Error) {
        self.write_u8(ErrorForm::Handlebars as u8);
        self.write_plain_string(&error.message);
        match error.span {
            Some(span) => {
                self.write_u8(1);
                self.write_span(&SourceSpan::for_char_positions(span.start, span.end));
                for byte in [span.start, span.end] {
                    let position = self.get_position(byte);
                    self.write_usize(position.line);
                    self.write_usize(position.column);
                }
            }
            None => self.write_u8(0),
        }
        match error.kind {
            ErrorKind::Lexical => self.write_u8(HandlebarsErrorForm::Lexical as u8),
            ErrorKind::Parse => {
                self.write_u8(HandlebarsErrorForm::Parse as u8);
                self.write_plain_string(get_token_name(&error.message));
            }
            ErrorKind::MismatchedClose
            | ErrorKind::InvalidPath
            | ErrorKind::InverseOnDecorator
            | ErrorKind::Unclosed => self.write_u8(HandlebarsErrorForm::Exception as u8),
        }
    }
}

/// The name of the token that a Jison parse error message ends with, as in
/// "Expecting 'ID', got 'CLOSE'". The error keeps only its message, so the
/// name is read back from there.
fn get_token_name(message: &str) -> &str {
    message
        .rsplit_once("got '")
        .and_then(|(_, rest)| rest.strip_suffix('\''))
        .unwrap_or_default()
}
