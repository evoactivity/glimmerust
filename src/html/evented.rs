//! The tokenizer, a port of `src/evented-tokenizer.ts` in
//! `simple-html-tokenizer`.
//!
//! Upstream reads the input one UTF-16 code unit at a time. This port reads
//! one `char` at a time, which gives the same callbacks with the same text,
//! except that a character outside the Basic Multilingual Plane comes in
//! one call instead of two. A callback that upstream makes between the two
//! halves, such as `beginStartTag` for `<😀>`, sees the column after the
//! whole character. Columns count UTF-16 code units, as upstream.

use super::{EntityParser, State, TokenizerDelegate, TokenizerError};

/// How `@glimmer/syntax` is reading the template.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// For compiling. A new line just after `<pre>` or `<textarea>` is
    /// dropped, as HTML does.
    #[default]
    Precompile,
    /// For codemods, which print the template back. Nothing is dropped.
    Codemod,
}

/// Reads HTML and calls a [TokenizerDelegate] for each part of it.
///
/// The delegate is passed to each method rather than kept in the tokenizer,
/// so that the delegate's callbacks can use the tokenizer.
#[derive(Clone, Debug)]
pub struct EventedTokenizer {
    pub state: State,
    /// The line of the next character, counting from 1.
    pub line: usize,
    /// The column of the next character in UTF-16 code units, counting from 0.
    pub column: usize,
    /// The line and column where the current step started reading. A
    /// delegate callback that receives text can find the start of that text
    /// here, which [Self::line] and [Self::column] have already moved past.
    pub step_line: usize,
    pub step_column: usize,
    input: String,
    /// The byte offset of the next character in `input`.
    index: usize,
    /// How many UTF-16 code units [Self::consume] moved past the end of the
    /// input. Upstream moves its index past the end, so the next part of the
    /// input starts with that many characters already read.
    overshoot: usize,
    /// The name of the last tag. It decides whether `<` starts a tag inside
    /// `<title>`, `<style>` and `<script>`, and whether a new line after
    /// `<pre>` is dropped. An end tag clears it once it ends.
    tag_name_buffer: String,
    entity_parser: EntityParser,
    mode: Mode,
}

impl EventedTokenizer {
    pub fn new(entity_parser: EntityParser, mode: Mode) -> Self {
        EventedTokenizer {
            state: State::BeforeData,
            line: 1,
            column: 0,
            step_line: 1,
            step_column: 0,
            input: String::new(),
            index: 0,
            overshoot: 0,
            tag_name_buffer: String::new(),
            entity_parser,
            mode,
        }
    }

    pub fn reset<D: TokenizerDelegate>(&mut self, delegate: &mut D) {
        self.transition_to(State::BeforeData);
        self.input.clear();
        self.tag_name_buffer.clear();
        self.index = 0;
        self.overshoot = 0;
        self.line = 1;
        self.column = 0;
        self.step_line = 1;
        self.step_column = 0;
        delegate.reset();
    }

    pub fn transition_to(&mut self, state: State) {
        self.state = state;
    }

    pub fn tokenize<D: TokenizerDelegate>(
        &mut self,
        input: &str,
        delegate: &mut D,
    ) -> Result<(), D::Error> {
        self.reset(delegate);
        self.tokenize_part(input, delegate)?;
        self.tokenize_eof(delegate)
    }

    /// Reads `input` after the input read so far. A `\r\n` or `\r` in it is
    /// read as `\n`.
    pub fn tokenize_part<D: TokenizerDelegate>(
        &mut self,
        input: &str,
        delegate: &mut D,
    ) -> Result<(), D::Error> {
        preprocess_input(input, &mut self.input);
        if self.skip_overshoot() {
            // Upstream reads the second half next. Only the doctype keyword
            // states consume past the end, and they fail on it.
            match self.state {
                State::AfterDoctypePublicKeyword => {
                    return Err(TokenizerError::Stuck(self.state).into())
                }
                State::AfterDoctypeSystemKeyword => {
                    return Err(TokenizerError::UnhandledState(self.state).into())
                }
                _ => {}
            }
        }
        while self.index < self.input.len() {
            self.step(delegate)?;
        }
        Ok(())
    }

    pub fn tokenize_eof<D: TokenizerDelegate>(&mut self, delegate: &mut D) -> Result<(), D::Error> {
        self.flush_data(delegate)
    }

    pub fn flush_data<D: TokenizerDelegate>(&mut self, delegate: &mut D) -> Result<(), D::Error> {
        if self.state == State::Data {
            delegate.finish_data(self)?;
            self.transition_to(State::BeforeData);
        }
        Ok(())
    }

    /// The next character, or `None` at the end of the input read so far.
    pub fn peek(&self) -> Option<char> {
        self.input[self.index..].chars().next()
    }

    /// Moves past the next character and returns it. At the end of the input
    /// it returns `None`, and still counts a column, as upstream does.
    pub fn consume(&mut self) -> Option<char> {
        let Some(c) = self.peek() else {
            self.overshoot += 1;
            self.column += 1;
            return None;
        };
        self.index += c.len_utf8();
        if c == '\n' {
            self.line += 1;
            self.column = 0;
        } else {
            self.column += c.len_utf16();
        }
        Some(c)
    }

    /// Consumes `count` UTF-16 code units. Returns whether that would end
    /// between the two halves of a character, which this port consumes whole.
    pub(super) fn consume_code_units(&mut self, count: usize) -> bool {
        let mut units = 0;
        while units < count {
            units += self.consume().map_or(1, char::len_utf16);
        }
        units > count
    }

    /// Skips the characters that [Self::consume] already counted past the
    /// end of the input. Returns whether that ends between the two halves of
    /// a character, which this port skips whole.
    fn skip_overshoot(&mut self) -> bool {
        while self.overshoot > 0 {
            let Some(c) = self.peek() else {
                return false;
            };
            self.index += c.len_utf8();
            if c.len_utf16() > self.overshoot {
                self.overshoot = 0;
                return true;
            }
            self.overshoot -= c.len_utf16();
        }
        false
    }

    /// Like [Self::consume], for the state handlers, which only run when
    /// there is a character left.
    pub(super) fn consume_char(&mut self) -> char {
        self.consume().unwrap_or_default()
    }

    /// Reads a character reference after a `&` that was consumed, such as
    /// `amp;`. It is only consumed if it decodes.
    pub(super) fn consume_char_ref(&mut self) -> Option<String> {
        // Upstream takes the text up to the next `;` and decodes it if it is
        // `#x` and hex digits, `#` and digits, or letters and digits. Taking
        // only those characters, and then a `;`, decodes the same text.
        let rest = &self.input[self.index..];
        let length = rest
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'#')
            .count();
        if rest.as_bytes().get(length) != Some(&b';') {
            return None;
        }
        let chars = self.entity_parser.parse(&rest[..length])?;
        for _ in 0..=length {
            self.consume();
        }
        Some(chars)
    }

    pub(super) fn mark_tag_start<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<(), D::Error> {
        delegate.tag_open(self)
    }

    pub(super) fn append_to_tag_name<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
        c: char,
    ) -> Result<(), D::Error> {
        self.tag_name_buffer.push(c);
        delegate.append_to_tag_name(self, c.encode_utf8(&mut [0; 4]))
    }

    pub(super) fn tag_name_buffer(&self) -> &str {
        &self.tag_name_buffer
    }

    pub(super) fn clear_tag_name_buffer(&mut self) {
        self.tag_name_buffer.clear();
    }

    pub(super) fn mode(&self) -> Mode {
        self.mode
    }

    /// Whether a `<` is text, because it is inside `<title>`, `<style>` or
    /// `<script>` and does not start the end tag.
    pub(super) fn is_ignored_end_tag(&self) -> bool {
        let rest = &self.input[self.index..];
        match self.tag_name_buffer.as_str() {
            "title" => !rest.starts_with("</title>"),
            "style" => !rest.starts_with("</style>"),
            "script" => !rest.starts_with("</script>"),
            _ => false,
        }
    }

    /// Whether `first` and the next `count` UTF-16 code units, upper-cased
    /// the way upstream does it, are `word`.
    pub(super) fn next_upper_case_is(&self, first: char, count: usize, word: &str) -> bool {
        let mut text = upper_case_code_unit(first);
        let mut units = 0;
        for c in self.input[self.index..].chars() {
            if units == count {
                break;
            }
            units += c.len_utf16();
            if units > count {
                // Upstream would take half of a surrogate pair, which is
                // never part of `word`.
                return false;
            }
            text.extend(c.to_uppercase());
        }
        text == word
    }

    fn step<D: TokenizerDelegate>(&mut self, delegate: &mut D) -> Result<(), D::Error> {
        use State as S;
        self.step_line = self.line;
        self.step_column = self.column;
        match self.state {
            S::BeforeData => self.before_data(delegate),
            S::Data => self.data(delegate),
            S::TagOpen => self.tag_open(delegate),
            S::MarkupDeclarationOpen => self.markup_declaration_open(delegate),
            S::CommentStart => self.comment_start(delegate),
            S::CommentStartDash => self.comment_start_dash(delegate),
            S::Comment => self.comment(delegate),
            S::CommentEndDash => self.comment_end_dash(delegate),
            S::CommentEnd => self.comment_end(delegate),
            S::TagName => self.tag_name(delegate),
            S::EndTagName => self.end_tag_name(delegate),
            S::BeforeAttributeName => self.before_attribute_name(delegate),
            S::AttributeName => self.attribute_name(delegate),
            S::AfterAttributeName => self.after_attribute_name(delegate),
            S::BeforeAttributeValue => self.before_attribute_value(delegate),
            S::AttributeValueDoubleQuoted => self.attribute_value_quoted(delegate, '"'),
            S::AttributeValueSingleQuoted => self.attribute_value_quoted(delegate, '\''),
            S::AttributeValueUnquoted => self.attribute_value_unquoted(delegate),
            S::AfterAttributeValueQuoted => self.after_attribute_value_quoted(delegate),
            S::SelfClosingStartTag => self.self_closing_start_tag(delegate),
            S::EndTagOpen => self.end_tag_open(delegate),
            S::Doctype => {
                self.doctype();
                Ok(())
            }
            S::BeforeDoctypeName => self.before_doctype_name(delegate),
            S::DoctypeName => self.doctype_name(delegate),
            S::AfterDoctypeName => self.after_doctype_name(delegate),
            S::AfterDoctypePublicKeyword => self.after_doctype_public_keyword(delegate),
            S::DoctypePublicIdentifierDoubleQuoted => self.doctype_public_identifier(delegate, '"'),
            S::DoctypePublicIdentifierSingleQuoted => {
                self.doctype_public_identifier(delegate, '\'')
            }
            S::AfterDoctypePublicIdentifier => self.after_doctype_public_identifier(delegate),
            S::BetweenDoctypePublicAndSystemIdentifiers => {
                self.between_doctype_public_and_system_identifiers(delegate)
            }
            S::DoctypeSystemIdentifierDoubleQuoted => self.doctype_system_identifier(delegate, '"'),
            S::DoctypeSystemIdentifierSingleQuoted => {
                self.doctype_system_identifier(delegate, '\'')
            }
            S::AfterDoctypeSystemIdentifier => self.after_doctype_system_identifier(delegate),
            S::BeforeDoctypePublicIdentifier | S::AfterDoctypeSystemKeyword => {
                Err(TokenizerError::UnhandledState(self.state).into())
            }
        }
    }
}

/// HTML whitespace, which is `[\t\n\f ]` upstream. A `\r` was already
/// turned into `\n`.
pub(super) fn is_space(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\x0C' | ' ')
}

/// Appends `input` to `output` with each `\r\n` and `\r` turned into `\n`.
fn preprocess_input(input: &str, output: &mut String) {
    let mut rest = input;
    while let Some(index) = rest.find('\r') {
        output.push_str(&rest[..index]);
        output.push('\n');
        rest = &rest[index + 1..];
        rest = rest.strip_prefix('\n').unwrap_or(rest);
    }
    output.push_str(rest);
}

/// Upper-cases one character the way JavaScript upper-cases one UTF-16 code
/// unit, which leaves a character outside the Basic Multilingual Plane as it
/// is.
fn upper_case_code_unit(c: char) -> String {
    if c.len_utf16() == 1 {
        c.to_uppercase().collect()
    } else {
        c.to_string()
    }
}

/// Lower-cases one character in the same way as [upper_case_code_unit].
pub(super) fn lower_case_code_unit(c: char) -> String {
    if c.len_utf16() == 1 {
        c.to_lowercase().collect()
    } else {
        c.to_string()
    }
}
