use std::cell::OnceCell;
use std::rc::Rc;

use crate::source::{LineIndex, Span};

/// An error from the Handlebars parser. The messages match the ones
/// `@handlebars/parser` throws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    pub message: String,
    /// Where the error is. It is `None` only for an inverse on a decorator
    /// block, which `@handlebars/parser` reports without a location.
    pub span: Option<Span>,
    /// The offset whose line the message quotes, and for an exception also
    /// its column. It is `None` when the message quotes no position.
    pub quoted_offset: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// Text that no lexer rule matches.
    Lexical,
    /// A token that the grammar does not allow where it is.
    Parse,
    /// A block whose closing name differs from its opening name.
    MismatchedClose,
    /// A path with `.`, `..` or `this` after its first segment.
    InvalidPath,
    /// A decorator block with an `{{else}}`.
    InverseOnDecorator,
    /// A block with no closing tag. Only recovery reports this, for each
    /// block after the first that the end of the template leaves open.
    Unclosed,
}

impl Error {
    pub(crate) fn lexical(message: String, span: Span) -> Error {
        Error {
            kind: ErrorKind::Lexical,
            message,
            span: Some(span),
            quoted_offset: Some(span.start),
        }
    }

    /// An error that `@handlebars/parser` throws as an `Exception`, whose
    /// message ends with the line and column of the node.
    pub(crate) fn exception(
        kind: ErrorKind,
        message: String,
        span: Span,
        lines: &JisonLines,
    ) -> Error {
        let (line, column) = lines.position(span.start);
        Error {
            kind,
            message: format!("{message} - {line}:{column}"),
            span: Some(span),
            quoted_offset: Some(span.start),
        }
    }

    /// The message with `line` and `column` in place of the position it
    /// quotes, for a template that starts part-way through a larger file.
    /// Lexical and parse errors quote only a line, after "on line ".
    /// Exceptions end with " - line:column".
    pub fn message_at(&self, line: usize, column: usize) -> String {
        let replace_line = |prefix: &str, end: char| {
            let rest = self.message.strip_prefix(prefix)?;
            let number_end = rest.find(end)?;
            Some(format!("{prefix}{line}{}", &rest[number_end..]))
        };
        let rewritten = match self.kind {
            ErrorKind::Lexical => replace_line("Lexical error on line ", '.'),
            ErrorKind::Parse => replace_line("Parse error on line ", ':'),
            ErrorKind::MismatchedClose | ErrorKind::InvalidPath | ErrorKind::Unclosed => self
                .message
                .rsplit_once(" - ")
                .map(|(text, _)| format!("{text} - {line}:{column}")),
            ErrorKind::InverseOnDecorator => None,
        };
        rewritten.unwrap_or_else(|| self.message.clone())
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// Finds lines and columns as Jison counts them, where `\r\n`, `\r` and
/// `\n` are line breaks and columns count UTF-16 code units. The line index
/// is built at the first error, so a template without errors does not pay
/// for it. Clones share the index.
#[derive(Clone)]
pub(crate) struct JisonLines<'a> {
    text: &'a str,
    index: Rc<OnceCell<LineIndex>>,
}

impl<'a> JisonLines<'a> {
    pub(crate) fn new(text: &'a str) -> JisonLines<'a> {
        JisonLines {
            text,
            index: Rc::new(OnceCell::new()),
        }
    }

    /// The line, counted from 1, after the text before `offset`.
    pub(crate) fn line_number(&self, offset: usize) -> usize {
        self.position(offset).0
    }

    /// The line and column of `offset`.
    pub(crate) fn position(&self, offset: usize) -> (usize, usize) {
        let index = self.index.get_or_init(|| LineIndex::new(self.text));
        let line_index = index.line_index(offset);
        // `LineIndex` puts a `\r\n` break at the `\n`, and Jison at the
        // `\r`, so an offset between the two starts Jison's next line.
        let bytes = self.text.as_bytes();
        if offset > 0 && bytes[offset - 1] == b'\r' && bytes.get(offset) == Some(&b'\n') {
            return (line_index + 2, 0);
        }
        let line_start = index.line_start(line_index);
        let column = index.utf16_offset(offset) - index.utf16_offset(line_start);
        (line_index + 1, column)
    }
}

/// The text around a token and a `^` under its start, as Jison's
/// `showPosition` shows it. `past` is the text before the token, and
/// `upcoming` starts with the token, whose length is `token_length` bytes.
/// Lengths are counted in UTF-16 code units, as in JavaScript.
pub(crate) fn show_position(past: &str, upcoming: &str, token_length: usize) -> String {
    let past_units = past.encode_utf16().count();
    let mut past_text = String::new();
    if past_units > 20 {
        past_text.push_str("...");
    }
    past_text.push_str(last_utf16_units(past, 20));
    let past_text = past_text.replace('\n', "");

    let mut upcoming_text = first_utf16_units(upcoming, 20).to_owned();
    if upcoming[..token_length].encode_utf16().nth(20).is_some() {
        upcoming_text.push_str("...");
    }
    let upcoming_text = upcoming_text.replace('\n', "");

    let pointer = "-".repeat(past_text.encode_utf16().count());
    format!("{past_text}{upcoming_text}\n{pointer}^")
}

/// The longest start of `text` that is at most `units` UTF-16 code units.
fn first_utf16_units(text: &str, units: usize) -> &str {
    let mut count = 0;
    for (index, character) in text.char_indices() {
        count += character.len_utf16();
        if count > units {
            return &text[..index];
        }
    }
    text
}

/// The longest end of `text` that is at most `units` UTF-16 code units.
fn last_utf16_units(text: &str, units: usize) -> &str {
    let mut count = 0;
    for (index, character) in text.char_indices().rev() {
        count += character.len_utf16();
        if count > units {
            return &text[index + character.len_utf8()..];
        }
    }
    text
}
