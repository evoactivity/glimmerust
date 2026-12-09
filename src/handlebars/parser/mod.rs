//! The Handlebars parser, a port of `src/handlebars.yy` and `lib/helpers.js`
//! in `@handlebars/parser`.
//!
//! Each rule's location runs from the start of its first token to the end
//! of the last token it read, which is how Jison computes it.

mod expressions;
mod helpers;
mod open_blocks;
mod recovery;
mod statements;

use std::collections::VecDeque;

use crate::source::Span;

use super::ast::Program;
use super::error::{Error, ErrorKind};
use super::lexer::{Lexer, Token, TokenKind};
use open_blocks::OpenBlocks;

use TokenKind as T;

type Result<T> = std::result::Result<T, Error>;

const STATEMENT_STARTS: &[TokenKind] = &[
    T::Content,
    T::Comment,
    T::Open,
    T::OpenUnescaped,
    T::OpenBlock,
    T::OpenInverse,
    T::OpenRawBlock,
    T::OpenPartial,
    T::OpenPartialBlock,
];

const EXPRESSION_STARTS: &[TokenKind] = &[
    T::Id,
    T::Data,
    T::String,
    T::Number,
    T::Boolean,
    T::Undefined,
    T::Null,
    T::OpenSexpr,
    T::OpenArray,
];

/// The tokens that can follow a path, in the order Jison lists them.
const PATH_FOLLOWERS: &[TokenKind] = &[
    T::CloseRawBlock,
    T::Close,
    T::CloseUnescaped,
    T::OpenSexpr,
    T::CloseSexpr,
    T::Id,
    T::OpenArray,
    T::CloseArray,
    T::OpenBlockParams,
    T::String,
    T::Number,
    T::Boolean,
    T::Undefined,
    T::Null,
    T::Data,
    T::Sep,
    T::PrivateSep,
];

pub(crate) struct Parser<'a> {
    source: &'a str,
    lexer: Lexer<'a>,
    lookahead: VecDeque<Token>,
    /// The end of the last token that was read.
    last_end: usize,
    /// Whether any token was read yet.
    started: bool,
    /// Whether errors are recorded in `errors` instead of returned.
    recover: bool,
    pub(crate) errors: Vec<Error>,
    /// The paths of the blocks whose closing tags have not been read yet.
    open_blocks: OpenBlocks,
    /// Whether the end of the template was reported inside a block.
    reported_end: bool,
}

impl<'a> Parser<'a> {
    pub(crate) fn new(source: &'a str, square_is_segment: bool, recover: bool) -> Parser<'a> {
        Parser {
            source,
            lexer: Lexer::new(source, square_is_segment),
            lookahead: VecDeque::new(),
            last_end: 0,
            started: false,
            recover,
            errors: Vec::new(),
            open_blocks: OpenBlocks::new(recover),
            reported_end: false,
        }
    }

    // root : program EOF
    pub(crate) fn parse_root(&mut self) -> Result<Program> {
        let program = self.program(recovery::Else::NotAllowed)?;
        self.expect(&[T::Eof])?;
        Ok(program)
    }

    pub(super) fn peek_nth(&mut self, index: usize) -> Result<&Token> {
        while self.lookahead.len() <= index {
            let token = self.lexer.next_token()?;
            self.lookahead.push_back(token);
        }
        Ok(&self.lookahead[index])
    }

    pub(super) fn peek(&mut self) -> Result<TokenKind> {
        Ok(self.peek_nth(0)?.kind)
    }

    pub(super) fn at(&mut self, kinds: &[TokenKind]) -> Result<bool> {
        Ok(kinds.contains(&self.peek()?))
    }

    pub(super) fn bump(&mut self) -> Result<Token> {
        self.peek_nth(0)?;
        let token = self.lookahead.pop_front().expect("a token was peeked");
        self.last_end = token.span.end;
        self.started = true;
        Ok(token)
    }

    pub(super) fn expect(&mut self, kinds: &[TokenKind]) -> Result<Token> {
        if self.at(kinds)? {
            self.bump()
        } else {
            Err(self.parse_error(kinds))
        }
    }

    /// A Jison parse error at the next token. `expected` lists what this
    /// parser would accept, which can be shorter than Jison's list.
    pub(super) fn parse_error(&mut self, expected: &[TokenKind]) -> Error {
        let token = match self.peek_nth(0) {
            Ok(token) => token.clone(),
            Err(error) => return error,
        };
        // Jison quotes the line where the last token ended, or the first.
        let quoted_offset = if self.started { self.last_end } else { 0 };
        let line = self.lexer.lines().line_number(quoted_offset);
        let expected: Vec<String> = expected
            .iter()
            .map(|kind| format!("'{}'", kind.name()))
            .collect();
        Error {
            kind: ErrorKind::Parse,
            message: format!(
                "Parse error on line {line}:\n{}\nExpecting {}, got '{}'",
                self.lexer.show_position(token.span),
                expected.join(", "),
                token.kind.name()
            ),
            span: Some(token.span),
            quoted_offset: Some(quoted_offset),
        }
    }

    pub(super) fn span_from(&self, start: usize) -> Span {
        Span::new(start, self.last_end)
    }
}
