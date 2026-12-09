use crate::source::Span;

/// An error from the Handlebars parser. The messages match the ones
/// `@handlebars/parser` throws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    pub message: String,
    /// Where the error is. It is `None` only for an inverse on a decorator
    /// block, which `@handlebars/parser` reports without a location.
    pub span: Option<Span>,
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
        }
    }

    /// An error that `@handlebars/parser` throws as an `Exception`, whose
    /// message ends with the line and column of the node.
    pub(crate) fn exception(kind: ErrorKind, message: String, span: Span, source: &str) -> Error {
        let (line, column) = jison_position(source, span.start);
        Error {
            kind,
            message: format!("{message} - {line}:{column}"),
            span: Some(span),
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// Jison counts `\r\n`, `\r` and `\n` as line breaks.
fn line_breaks(text: &str) -> impl Iterator<Item = usize> + '_ {
    let bytes = text.as_bytes();
    bytes
        .iter()
        .enumerate()
        .filter_map(move |(index, byte)| match byte {
            b'\n' if index > 0 && bytes[index - 1] == b'\r' => None,
            b'\n' | b'\r' => Some(index),
            _ => None,
        })
}

/// The line, counted from 1, after the text before `offset`.
pub(crate) fn line_number(source: &str, offset: usize) -> usize {
    line_breaks(&source[..offset]).count() + 1
}

/// The line and column of `offset`, as Jison counts them. Columns count
/// UTF-16 code units.
pub(crate) fn jison_position(source: &str, offset: usize) -> (usize, usize) {
    let before = &source[..offset];
    let line_start = match line_breaks(before).last() {
        Some(index) if before[index..].starts_with("\r\n") => index + 2,
        Some(index) => index + 1,
        None => 0,
    };
    (
        line_number(source, offset),
        before[line_start..].encode_utf16().count(),
    )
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
    if upcoming[..token_length].encode_utf16().count() > 20 {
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
