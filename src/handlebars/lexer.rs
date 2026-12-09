//! The Handlebars lexer, a port of `src/handlebars.l` in `@handlebars/parser`.
//!
//! Jison tries the rules of the current state in order and uses the first
//! that matches, so the checks below are in the same order as the rules.

use crate::source::Span;

use super::error::{show_position, Error, JisonLines};
use super::repeated_text::RepeatedText;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TokenKind {
    Content,
    Comment,
    OpenSexpr,
    CloseSexpr,
    OpenArray,
    CloseArray,
    OpenRawBlock,
    CloseRawBlock,
    EndRawBlock,
    OpenPartial,
    OpenPartialBlock,
    OpenBlock,
    OpenEndBlock,
    Inverse,
    OpenInverse,
    OpenInverseChain,
    OpenUnescaped,
    Open,
    Equals,
    Id,
    PrivateSep,
    Sep,
    CloseUnescaped,
    Close,
    String,
    Data,
    Boolean,
    Undefined,
    Null,
    Number,
    OpenBlockParams,
    CloseBlockParams,
    Invalid,
    Eof,
    /// The end of the input inside a raw block. Jison has no rule for the
    /// end of the input there, so it gives its own end symbol, which it
    /// names `1`.
    RawEof,
}

impl TokenKind {
    /// The name Jison gives the token in error messages.
    pub(crate) fn name(self) -> &'static str {
        use TokenKind::*;
        match self {
            Content => "CONTENT",
            Comment => "COMMENT",
            OpenSexpr => "OPEN_SEXPR",
            CloseSexpr => "CLOSE_SEXPR",
            OpenArray => "OPEN_ARRAY",
            CloseArray => "CLOSE_ARRAY",
            OpenRawBlock => "OPEN_RAW_BLOCK",
            CloseRawBlock => "CLOSE_RAW_BLOCK",
            EndRawBlock => "END_RAW_BLOCK",
            OpenPartial => "OPEN_PARTIAL",
            OpenPartialBlock => "OPEN_PARTIAL_BLOCK",
            OpenBlock => "OPEN_BLOCK",
            OpenEndBlock => "OPEN_ENDBLOCK",
            Inverse => "INVERSE",
            OpenInverse => "OPEN_INVERSE",
            OpenInverseChain => "OPEN_INVERSE_CHAIN",
            OpenUnescaped => "OPEN_UNESCAPED",
            Open => "OPEN",
            Equals => "EQUALS",
            Id => "ID",
            PrivateSep => "PRIVATE_SEP",
            Sep => "SEP",
            CloseUnescaped => "CLOSE_UNESCAPED",
            Close => "CLOSE",
            String => "STRING",
            Data => "DATA",
            Boolean => "BOOLEAN",
            Undefined => "UNDEFINED",
            Null => "NULL",
            Number => "NUMBER",
            OpenBlockParams => "OPEN_BLOCK_PARAMS",
            CloseBlockParams => "CLOSE_BLOCK_PARAMS",
            Invalid => "INVALID",
            Eof => "EOF",
            RawEof => "1",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Token {
    pub kind: TokenKind,
    /// The token's value. It can differ from the source text, as when the `\`
    /// of an escaped mustache or the quotes of a string are taken off.
    pub text: String,
    /// The text the token was matched from.
    pub span: Span,
}

/// The lexer states. The names match `handlebars.l`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Initial,
    /// Inside a mustache.
    Mu,
    /// The text after an escaped mustache, such as `\{{foo}}`.
    Emu,
    /// A `{{!-- --}}` comment.
    Com,
    /// The content of a raw block.
    Raw,
    /// A segment in square brackets, such as `[foo bar]`.
    Escl,
}

#[derive(Clone)]
pub(crate) struct Lexer<'a> {
    source: &'a str,
    position: usize,
    states: Vec<State>,
    /// Whether `[foo]` is a segment of a path (`true`) or an array literal.
    square_is_segment: bool,
    /// Text that Jison shows twice before an offset in error messages.
    repeated_text: RepeatedText,
    /// The offset of the first `\0` at or after `position`, or the end of
    /// the source when there is none. Keeping it saves searching the rest of
    /// the source for each content token.
    next_nul: usize,
    lines: JisonLines<'a>,
}

impl<'a> Lexer<'a> {
    pub(crate) fn new(source: &'a str, square_is_segment: bool) -> Lexer<'a> {
        Lexer {
            source,
            position: 0,
            states: vec![State::Initial],
            square_is_segment,
            repeated_text: RepeatedText::default(),
            next_nul: find_nul(source, 0),
            lines: JisonLines::new(source),
        }
    }

    /// Lines and columns of the source, for error messages.
    pub(crate) fn lines(&self) -> &JisonLines<'a> {
        &self.lines
    }

    /// Where the next token starts, unless whitespace is skipped first.
    pub(crate) fn position(&self) -> usize {
        self.position
    }

    /// Continues reading at `offset`, outside any mustache.
    pub(crate) fn restart_at(&mut self, offset: usize) {
        // `next_nul` stays right when moving forward. Moving back, only the
        // text passed over again can hold a nearer `\0`.
        if let Some(index) = self
            .source
            .get(offset..self.position)
            .and_then(|text| text.find('\0'))
        {
            self.next_nul = offset + index;
        }
        self.position = offset;
        self.states = vec![State::Initial];
    }

    pub(crate) fn next_token(&mut self) -> Result<Token, Error> {
        loop {
            let state = *self.states.last().unwrap_or(&State::Initial);
            let matched = match state {
                State::Initial => self.initial(),
                State::Mu => self.mu(),
                State::Emu => self.emu(),
                State::Com => self.com(),
                State::Raw => self.raw(),
                State::Escl => self.escl(),
            };
            match matched {
                Some(Some(token)) => return Ok(token),
                // A rule matched without making a token, such as whitespace
                // in a mustache. Read on.
                Some(None) => continue,
                None if self.position == self.source.len() => {
                    let kind = if state == State::Raw {
                        TokenKind::RawEof
                    } else {
                        TokenKind::Eof
                    };
                    return Ok(self.token(kind, self.position, ""));
                }
                None => return Err(self.lexical_error()),
            }
        }
    }

    fn rest(&self) -> &'a str {
        &self.source[self.position..]
    }

    fn begin(&mut self, state: State) {
        self.states.push(state);
    }

    /// Jison never pops the last state.
    fn pop_state(&mut self) {
        if self.states.len() > 1 {
            self.states.pop();
        }
    }

    fn token(&self, kind: TokenKind, start: usize, text: &str) -> Token {
        Token {
            kind,
            text: text.to_owned(),
            span: Span::new(start, self.position),
        }
    }

    /// Consumes `length` bytes and returns a token whose value is its text.
    fn take(&mut self, kind: TokenKind, length: usize) -> Option<Option<Token>> {
        let start = self.position;
        self.position += length;
        let text = &self.source[start..self.position];
        Some(Some(self.token(kind, start, text)))
    }

    fn lexical_error(&self) -> Error {
        let span = Span::new(self.position, self.position);
        Error::lexical(
            format!(
                "Lexical error on line {}. Unrecognized text.\n{}",
                self.lines.line_number(self.position),
                self.show_position(span)
            ),
            span,
        )
    }

    /// The text around a token, as Jison's `showPosition` shows it.
    pub(crate) fn show_position(&self, token: Span) -> String {
        // Only the last 20 UTF-16 code units of the past text are shown, and
        // whether there are more. Starting 21 characters back keeps both the
        // same without copying the whole source before the token.
        let window_start = self.source[..token.start]
            .char_indices()
            .rev()
            .nth(PAST_CHARACTERS_KEPT - 1)
            .map_or(0, |(index, _)| index);
        let mut past = String::new();
        let mut copied = window_start;
        for (offset, length) in self.repeated_text.between(window_start, token.start) {
            past.push_str(&self.source[copied..offset]);
            past.push_str(&self.source[offset..offset + length]);
            copied = offset;
        }
        past.push_str(&self.source[copied..token.start]);
        show_position(&past, &self.source[token.start..], token.end - token.start)
    }

    fn initial(&mut self) -> Option<Option<Token>> {
        if self.next_nul < self.position {
            self.next_nul = find_nul(self.source, self.position);
        }
        let rest = self.rest();
        let before_nul = &self.source[self.position..self.next_nul];
        let start = self.position;

        // [^\x00]*?/("{{")
        if let Some(length) = before_nul.find("{{") {
            let text = &rest[..length];
            self.position += length;
            let value = if text.ends_with("\\\\") {
                self.begin(State::Mu);
                &text[..text.len() - 1]
            } else if let Some(value) = text.strip_suffix('\\') {
                self.begin(State::Emu);
                value
            } else {
                self.begin(State::Mu);
                text
            };
            if value.is_empty() {
                return Some(None);
            }
            return Some(Some(self.token(TokenKind::Content, start, value)));
        }

        // [^\x00]+
        if !before_nul.is_empty() {
            return self.take(TokenKind::Content, before_nul.len());
        }
        None
    }

    fn emu(&mut self) -> Option<Option<Token>> {
        // [^\x00]{2,}?/("{{"|"\\{{"|"\\\\{{"|<<EOF>>)
        let rest = self.rest();
        for (count, (index, character)) in rest.char_indices().enumerate() {
            if character == '\0' {
                return None;
            }
            let end = index + character.len_utf8();
            let after = &rest[end..];
            if count >= 1
                && (after.is_empty()
                    || after.starts_with("{{")
                    || after.starts_with("\\{{")
                    || after.starts_with("\\\\{{"))
            {
                self.pop_state();
                return self.take(TokenKind::Content, end);
            }
        }
        None
    }

    fn com(&mut self) -> Option<Option<Token>> {
        // [\s\S]*?"--"{RIGHT_STRIP}?"}}"
        let rest = self.rest();
        let end = rest.match_indices("--").find_map(|(index, _)| {
            let after = &rest[index + 2..];
            if after.starts_with("}}") {
                Some(index + 4)
            } else if after.starts_with("~}}") {
                Some(index + 5)
            } else {
                None
            }
        })?;
        self.pop_state();
        self.take(TokenKind::Comment, end)
    }

    fn raw(&mut self) -> Option<Option<Token>> {
        let rest = self.rest();

        // "{{{{"/[^/]
        if rest.starts_with("{{{{") && rest[4..].chars().next().is_some_and(|c| c != '/') {
            self.begin(State::Raw);
            return self.take(TokenKind::Content, 4);
        }

        // "{{{{/"{ID}"}}}}", where the ID must be followed by "}}}}".
        if let Some(after) = rest.strip_prefix("{{{{/") {
            let name_length = id_length(after);
            if name_length > 0 && after[name_length..].starts_with("}}}}") {
                let start = self.position;
                let length = 5 + name_length + 4;
                self.position += length;
                self.pop_state();
                if self.states.last() == Some(&State::Raw) {
                    return Some(Some(self.token(TokenKind::Content, start, &rest[..length])));
                }
                return Some(Some(self.token(
                    TokenKind::EndRawBlock,
                    start,
                    &after[..name_length],
                )));
            }
        }

        // [^\x00]+?/("{{{{")
        for (index, character) in rest.char_indices() {
            if character == '\0' {
                return None;
            }
            let end = index + character.len_utf8();
            if rest[end..].starts_with("{{{{") {
                return self.take(TokenKind::Content, end);
            }
        }
        None
    }

    fn escl(&mut self) -> Option<Option<Token>> {
        // '['('\\]'|[^\]])*']'
        let rest = self.rest();
        let length = bracketed_length(rest, '[', ']')?;
        let text = &rest[..length];
        // replace(/\\([\\\]])/g, '$1')
        let mut value = String::with_capacity(length);
        let mut characters = text.chars().peekable();
        while let Some(character) = characters.next() {
            match (character, characters.peek()) {
                ('\\', Some(&next @ ('\\' | ']'))) => {
                    value.push(next);
                    characters.next();
                }
                _ => value.push(character),
            }
        }
        let start = self.position;
        self.position += length;
        self.pop_state();
        Some(Some(self.token(TokenKind::Id, start, &value)))
    }

    fn mu(&mut self) -> Option<Option<Token>> {
        use TokenKind::*;
        let rest = self.rest();
        let first = rest.chars().next()?;

        match first {
            '(' => return self.take(OpenSexpr, 1),
            ')' => return self.take(CloseSexpr, 1),
            '[' => {
                if self.square_is_segment {
                    self.begin(State::Escl);
                    return Some(None);
                }
                return self.take(OpenArray, 1);
            }
            ']' => return self.take(CloseArray, 1),
            _ => {}
        }

        if rest.starts_with("{{{{") {
            return self.take(OpenRawBlock, 4);
        }
        if rest.starts_with("}}}}") {
            self.pop_state();
            self.begin(State::Raw);
            return self.take(CloseRawBlock, 4);
        }
        if rest.starts_with("{{") {
            return self.open_mustache();
        }

        match first {
            '=' => return self.take(Equals, 1),
            '.' => {
                if rest.starts_with("..") {
                    return self.take(Id, 2);
                }
                if rest[1..].chars().next().is_some_and(is_lookahead) {
                    return self.take(Id, 1);
                }
                if rest.starts_with(".#") {
                    return self.take(PrivateSep, 2);
                }
                return self.take(Sep, 1);
            }
            '/' => return self.take(Sep, 1),
            _ => {}
        }

        if is_js_whitespace(first) {
            self.position += whitespace_length(rest);
            return Some(None);
        }

        if rest.starts_with("}}}") || rest.starts_with("}~}}") {
            self.pop_state();
            return self.take(CloseUnescaped, if rest.starts_with("}}}") { 3 } else { 4 });
        }
        if rest.starts_with("}}") || rest.starts_with("~}}") {
            self.pop_state();
            return self.take(Close, if rest.starts_with("}}") { 2 } else { 3 });
        }

        if first == '"' || first == '\'' {
            if let Some(length) = bracketed_length(rest, first, first) {
                let start = self.position;
                self.position += length;
                let escaped_quote = format!("\\{first}");
                let value = rest[1..length - 1].replace(&escaped_quote, &first.to_string());
                return Some(Some(self.token(String, start, &value)));
            }
        }

        if first == '@' {
            return self.take(Data, 1);
        }

        for (word, kind) in [
            ("true", Boolean),
            ("false", Boolean),
            ("undefined", Undefined),
            ("null", Null),
        ] {
            if rest.starts_with(word)
                && rest[word.len()..]
                    .chars()
                    .next()
                    .is_some_and(is_literal_lookahead)
            {
                return self.take(kind, word.len());
            }
        }

        if let Some(length) = number_length(rest) {
            return self.take(Number, length);
        }

        if let Some(after_as) = rest.strip_prefix("as") {
            let spaces = whitespace_length(after_as);
            if spaces > 0 && after_as[spaces..].starts_with('|') {
                return self.take(OpenBlockParams, 2 + spaces + 1);
            }
        }
        if first == '|' {
            return self.take(CloseBlockParams, 1);
        }

        let length = id_length(rest);
        if length > 0 && rest[length..].chars().next().is_some_and(is_lookahead) {
            return self.take(Id, length);
        }

        self.take(Invalid, first.len_utf8())
    }

    /// The rules for text that starts with `{{` in a mustache.
    fn open_mustache(&mut self) -> Option<Option<Token>> {
        use TokenKind::*;
        let rest = self.rest();
        let after_strip = if rest[2..].starts_with('~') { 3 } else { 2 };
        let after = &rest[after_strip..];

        if after.starts_with('>') {
            return self.take(OpenPartial, after_strip + 1);
        }
        if after.starts_with("#>") {
            return self.take(OpenPartialBlock, after_strip + 2);
        }
        if after.starts_with("#*") {
            return self.take(OpenBlock, after_strip + 2);
        }
        if after.starts_with('#') {
            return self.take(OpenBlock, after_strip + 1);
        }
        if after.starts_with('/') {
            return self.take(OpenEndBlock, after_strip + 1);
        }
        if let Some(after_caret) = after.strip_prefix('^') {
            if let Some(length) = closing_braces_after_whitespace(after_caret) {
                self.pop_state();
                return self.take(Inverse, after_strip + 1 + length);
            }
        }
        let spaces = whitespace_length(after);
        if let Some(after_else) = after[spaces..].strip_prefix("else") {
            if let Some(length) = closing_braces_after_whitespace(after_else) {
                self.pop_state();
                return self.take(Inverse, after_strip + spaces + 4 + length);
            }
        }
        if after.starts_with('^') {
            return self.take(OpenInverse, after_strip + 1);
        }
        // Jison adds a word boundary after "else", so `{{elsewhere}}` is a
        // mustache.
        if let Some(after_else) = after[spaces..].strip_prefix("else") {
            if !after_else.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
                return self.take(OpenInverseChain, after_strip + spaces + 4);
            }
        }
        if after.starts_with('{') {
            return self.take(OpenUnescaped, after_strip + 1);
        }
        if after.starts_with('&') {
            return self.take(Open, after_strip + 1);
        }
        if after.starts_with("!--") {
            // The whole comment is read again in the `com` state. Jison's
            // `unput` leaves all but the last character of the opening in
            // the text it shows in error messages.
            self.repeated_text.push(self.position, after_strip + 2);
            self.pop_state();
            self.begin(State::Com);
            return Some(None);
        }
        if let Some(comment) = after.strip_prefix('!') {
            if let Some(end) = comment.find("}}") {
                self.pop_state();
                return self.take(Comment, after_strip + 1 + end + 2);
            }
        }
        if after.starts_with('*') {
            return self.take(Open, after_strip + 1);
        }
        self.take(Open, after_strip)
    }
}

/// JavaScript's `\s`.
pub(crate) fn is_js_whitespace(character: char) -> bool {
    matches!(
        character,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// One more character than the 20 UTF-16 code units of past text that
/// error messages show, so that the `...` before them is kept.
const PAST_CHARACTERS_KEPT: usize = 21;

fn find_nul(source: &str, from: usize) -> usize {
    source[from..]
        .find('\0')
        .map_or(source.len(), |index| from + index)
}

fn whitespace_length(text: &str) -> usize {
    text.find(|c| !is_js_whitespace(c)).unwrap_or(text.len())
}

/// A character that can follow an ID: `[=~}\s\/.)\]|]`.
fn is_lookahead(character: char) -> bool {
    matches!(character, '=' | '~' | '}' | '/' | '.' | ')' | ']' | '|')
        || is_js_whitespace(character)
}

/// A character that can follow a literal: `[~}\s)\]]`.
fn is_literal_lookahead(character: char) -> bool {
    matches!(character, '~' | '}' | ')' | ']') || is_js_whitespace(character)
}

/// Any character except whitespace and `!"#%&'()*+,./;<=>@[\]^`{|}~`.
fn is_id_character(character: char) -> bool {
    !is_js_whitespace(character) && !"!\"#%&'()*+,./;<=>@[\\]^`{|}~".contains(character)
}

fn id_length(text: &str) -> usize {
    text.find(|c| !is_id_character(c)).unwrap_or(text.len())
}

/// `\s*~?}}`, the end of `{{^}}` and `{{else}}`.
fn closing_braces_after_whitespace(text: &str) -> Option<usize> {
    let spaces = whitespace_length(text);
    let after = &text[spaces..];
    if after.starts_with("}}") {
        Some(spaces + 2)
    } else if after.starts_with("~}}") {
        Some(spaces + 3)
    } else {
        None
    }
}

/// `\-?[0-9]+(?:\.[0-9]+)?`, followed by a literal lookahead character.
fn number_length(text: &str) -> Option<usize> {
    let sign = usize::from(text.starts_with('-'));
    let digits = |from: usize| {
        text[from..]
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(text.len() - from)
    };
    let whole = digits(sign);
    if whole == 0 {
        return None;
    }
    let integer_end = sign + whole;
    let followed_by_lookahead =
        |end: usize| text[end..].chars().next().is_some_and(is_literal_lookahead);

    if text[integer_end..].starts_with('.') {
        let fraction = digits(integer_end + 1);
        if fraction > 0 && followed_by_lookahead(integer_end + 1 + fraction) {
            return Some(integer_end + 1 + fraction);
        }
    }
    followed_by_lookahead(integer_end).then_some(integer_end)
}

/// The length of text that starts with `open` and ends at a `close` that is
/// not escaped with `\`, as the regular expressions for strings and bracketed
/// segments match it. When no `close` is free, the last escaped one ends the
/// text, as the regular expression does when it backtracks.
fn bracketed_length(text: &str, open: char, close: char) -> Option<usize> {
    if !text.starts_with(open) {
        return None;
    }
    let mut last_escaped_close = None;
    let mut characters = text.char_indices().skip(1).peekable();
    while let Some((index, character)) = characters.next() {
        if character == '\\' {
            if let Some(&(close_index, next)) = characters.peek() {
                if next == close {
                    last_escaped_close = Some(close_index + close.len_utf8());
                    characters.next();
                    continue;
                }
            }
        } else if character == close {
            return Some(index + close.len_utf8());
        }
    }
    last_escaped_close
}
