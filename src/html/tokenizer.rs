//! A delegate that collects tokens, a port of `src/tokenizer.ts` and
//! `src/tokenize.ts` in `simple-html-tokenizer`. `@glimmer/syntax` has its
//! own delegate, so this is for tests and for reading plain HTML.

use std::fmt;

use super::{EntityParser, EventedTokenizer, Mode, TokenizerDelegate, TokenizerError};
use crate::source::{Location, Position};

/// An attribute of a start tag: its name, its value, and whether the value
/// was quoted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attribute {
    pub name: String,
    pub value: String,
    pub quoted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Doctype {
        name: String,
        public_identifier: Option<String>,
        system_identifier: Option<String>,
    },
    StartTag {
        tag_name: String,
        attributes: Vec<Attribute>,
        self_closing: bool,
    },
    EndTag {
        tag_name: String,
    },
    Chars {
        chars: String,
    },
    Comment {
        chars: String,
    },
}

impl TokenKind {
    /// The `type` of the token upstream.
    pub fn name(&self) -> &'static str {
        match self {
            TokenKind::Doctype { .. } => "Doctype",
            TokenKind::StartTag { .. } => "StartTag",
            TokenKind::EndTag { .. } => "EndTag",
            TokenKind::Chars { .. } => "Chars",
            TokenKind::Comment { .. } => "Comment",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    /// Only set when [TokenizeOptions::loc] is.
    pub loc: Option<Location>,
    /// The last syntax error reported while reading the token.
    pub syntax_error: Option<String>,
}

impl Token {
    pub fn new(kind: TokenKind) -> Token {
        Token {
            kind,
            loc: None,
            syntax_error: None,
        }
    }
}

/// Why [tokenize] failed. Upstream throws an `Error` with the same message,
/// except where [TokenizerError::Stuck] says otherwise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenizeError {
    Tokenizer(TokenizerError),
    /// A callback for a start tag was called while reading another kind of
    /// token, as for the attribute of `</div foo>`. It holds the name of
    /// that kind.
    UnexpectedTokenType(&'static str),
}

impl From<TokenizerError> for TokenizeError {
    fn from(error: TokenizerError) -> Self {
        TokenizeError::Tokenizer(error)
    }
}

impl fmt::Display for TokenizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenizeError::Tokenizer(error) => error.fmt(f),
            TokenizeError::UnexpectedTokenType(name) => {
                write!(f, "token type was unexpectedly {name}")
            }
        }
    }
}

impl std::error::Error for TokenizeError {}

#[derive(Clone, Copy, Debug, Default)]
pub struct TokenizeOptions {
    pub mode: Mode,
    /// Whether to give each token its location.
    pub loc: bool,
}

/// Reads HTML into a list of tokens, decoding character references.
pub fn tokenize(input: &str, options: TokenizeOptions) -> Result<Vec<Token>, TokenizeError> {
    Tokenizer::new(EntityParser::Html5, options).tokenize(input)
}

/// Collects the tokens that an [EventedTokenizer] reads.
pub struct Tokenizer {
    options: TokenizeOptions,
    tokenizer: EventedTokenizer,
    tokens: Vec<Token>,
    start: Position,
    current_attribute: Attribute,
}

impl Tokenizer {
    pub fn new(entity_parser: EntityParser, options: TokenizeOptions) -> Tokenizer {
        Tokenizer {
            options,
            tokenizer: EventedTokenizer::new(entity_parser, options.mode),
            tokens: Vec::new(),
            start: Position { line: 1, column: 0 },
            current_attribute: Attribute::default(),
        }
    }

    pub fn tokenize(&mut self, input: &str) -> Result<Vec<Token>, TokenizeError> {
        let mut tokens = Collector {
            options: self.options,
            tokens: std::mem::take(&mut self.tokens),
            start: self.start,
            current_attribute: std::mem::take(&mut self.current_attribute),
        };
        tokens.tokens.clear();
        let result = self.tokenizer.tokenize(input, &mut tokens);
        self.start = tokens.start;
        result.map(|()| tokens.tokens)
    }
}

/// The state of [Tokenizer] that its callbacks change. It is kept apart from
/// the [EventedTokenizer], which the callbacks are given.
struct Collector {
    options: TokenizeOptions,
    tokens: Vec<Token>,
    start: Position,
    current_attribute: Attribute,
}

type Result_ = Result<(), TokenizeError>;

impl Collector {
    fn push(&mut self, kind: TokenKind) {
        self.tokens.push(Token::new(kind));
    }

    fn current(&mut self) -> &mut Token {
        self.tokens.last_mut().expect("there is a current token")
    }

    /// The current token, which must be a start tag.
    fn current_start_tag(&mut self) -> Result<&mut TokenKind, TokenizeError> {
        let kind = &mut self.current().kind;
        match kind {
            TokenKind::StartTag { .. } => Ok(kind),
            other => Err(TokenizeError::UnexpectedTokenType(other.name())),
        }
    }

    fn add_loc_info(&mut self, tokenizer: &EventedTokenizer) {
        let end = Position {
            line: tokenizer.line,
            column: tokenizer.column,
        };
        if self.options.loc {
            let start = self.start;
            self.current().loc = Some(Location { start, end });
        }
        self.start = end;
    }

    fn append_to_chars(&mut self, text: &str) {
        if let TokenKind::Chars { chars } | TokenKind::Comment { chars } = &mut self.current().kind
        {
            chars.push_str(text);
        }
    }
}

impl TokenizerDelegate for Collector {
    type Error = TokenizeError;

    fn reset(&mut self) {
        self.start = Position { line: 1, column: 0 };
    }

    fn begin_doctype(&mut self, _: &mut EventedTokenizer) -> Result_ {
        self.push(TokenKind::Doctype {
            name: String::new(),
            public_identifier: None,
            system_identifier: None,
        });
        Ok(())
    }

    fn append_to_doctype_name(&mut self, _: &mut EventedTokenizer, text: &str) -> Result_ {
        if let TokenKind::Doctype { name, .. } = &mut self.current().kind {
            name.push_str(text);
        }
        Ok(())
    }

    fn append_to_doctype_public_identifier(
        &mut self,
        _: &mut EventedTokenizer,
        text: &str,
    ) -> Result_ {
        if let TokenKind::Doctype {
            public_identifier, ..
        } = &mut self.current().kind
        {
            public_identifier
                .get_or_insert_with(String::new)
                .push_str(text);
        }
        Ok(())
    }

    fn append_to_doctype_system_identifier(
        &mut self,
        _: &mut EventedTokenizer,
        text: &str,
    ) -> Result_ {
        if let TokenKind::Doctype {
            system_identifier, ..
        } = &mut self.current().kind
        {
            system_identifier
                .get_or_insert_with(String::new)
                .push_str(text);
        }
        Ok(())
    }

    fn end_doctype(&mut self, tokenizer: &mut EventedTokenizer) -> Result_ {
        self.add_loc_info(tokenizer);
        Ok(())
    }

    fn begin_data(&mut self, _: &mut EventedTokenizer) -> Result_ {
        self.push(TokenKind::Chars {
            chars: String::new(),
        });
        Ok(())
    }

    fn append_to_data(&mut self, _: &mut EventedTokenizer, text: &str) -> Result_ {
        self.append_to_chars(text);
        Ok(())
    }

    fn finish_data(&mut self, tokenizer: &mut EventedTokenizer) -> Result_ {
        self.add_loc_info(tokenizer);
        Ok(())
    }

    fn begin_comment(&mut self, _: &mut EventedTokenizer) -> Result_ {
        self.push(TokenKind::Comment {
            chars: String::new(),
        });
        Ok(())
    }

    fn append_to_comment_data(&mut self, _: &mut EventedTokenizer, text: &str) -> Result_ {
        self.append_to_chars(text);
        Ok(())
    }

    fn finish_comment(&mut self, tokenizer: &mut EventedTokenizer) -> Result_ {
        self.add_loc_info(tokenizer);
        Ok(())
    }

    fn tag_open(&mut self, _: &mut EventedTokenizer) -> Result_ {
        Ok(())
    }

    fn begin_start_tag(&mut self, _: &mut EventedTokenizer) -> Result_ {
        self.push(TokenKind::StartTag {
            tag_name: String::new(),
            attributes: Vec::new(),
            self_closing: false,
        });
        Ok(())
    }

    fn begin_end_tag(&mut self, _: &mut EventedTokenizer) -> Result_ {
        self.push(TokenKind::EndTag {
            tag_name: String::new(),
        });
        Ok(())
    }

    fn finish_tag(&mut self, tokenizer: &mut EventedTokenizer) -> Result_ {
        self.add_loc_info(tokenizer);
        Ok(())
    }

    fn mark_tag_as_self_closing(&mut self, _: &mut EventedTokenizer) -> Result_ {
        if let TokenKind::StartTag { self_closing, .. } = self.current_start_tag()? {
            *self_closing = true;
        }
        Ok(())
    }

    fn append_to_tag_name(&mut self, _: &mut EventedTokenizer, text: &str) -> Result_ {
        if let TokenKind::StartTag { tag_name, .. } | TokenKind::EndTag { tag_name } =
            &mut self.current().kind
        {
            tag_name.push_str(text);
        }
        Ok(())
    }

    fn begin_attribute(&mut self, _: &mut EventedTokenizer) -> Result_ {
        self.current_attribute = Attribute::default();
        Ok(())
    }

    fn append_to_attribute_name(&mut self, _: &mut EventedTokenizer, text: &str) -> Result_ {
        self.current_attribute.name.push_str(text);
        Ok(())
    }

    fn begin_attribute_value(&mut self, _: &mut EventedTokenizer, quoted: bool) -> Result_ {
        self.current_attribute.quoted = quoted;
        Ok(())
    }

    fn append_to_attribute_value(&mut self, _: &mut EventedTokenizer, text: &str) -> Result_ {
        self.current_attribute.value.push_str(text);
        Ok(())
    }

    fn finish_attribute_value(&mut self, _: &mut EventedTokenizer) -> Result_ {
        let attribute = self.current_attribute.clone();
        if let TokenKind::StartTag { attributes, .. } = self.current_start_tag()? {
            attributes.push(attribute);
        }
        Ok(())
    }

    fn report_syntax_error(&mut self, _: &mut EventedTokenizer, message: &str) -> Result_ {
        self.current().syntax_error = Some(message.to_owned());
        Ok(())
    }
}
