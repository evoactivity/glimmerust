//! Recovery from errors, for [crate::handlebars::parse_recovering]. Each
//! error is recorded, and the parser carries on, so that every template
//! gives a program. Text that cannot be parsed becomes an
//! [InvalidStatement] that holds it as it is written.
//!
//! The first error recorded is the one that [crate::handlebars::parse]
//! returns for the same template.

use std::collections::VecDeque;

use super::{Parser, Result, STATEMENT_STARTS, T};
use crate::handlebars::ast::*;
use crate::handlebars::error::{Error, ErrorKind};
use crate::handlebars::lexer::{Lexer, Token};
use crate::source::Span;

/// The state of the parser at a point it can go back to.
pub(super) struct Checkpoint<'a> {
    lexer: Lexer<'a>,
    lookahead: VecDeque<Token>,
    last_end: usize,
    started: bool,
}

/// Which `{{else}}` tags can end a program. Only recovery uses this, as
/// strict parsing leaves any `{{else}}` to the rule that called it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Else {
    /// None, as at the top of the template or after an `{{else}}`.
    NotAllowed,
    /// `{{else}}` only, as in an inverse section such as `{{^foo}}`.
    Plain,
    /// `{{else}}` and `{{else if ...}}`, as in a block.
    PlainOrChained,
}

/// How a block's closing tag turned out.
pub(super) enum Close {
    /// `{{/name}}` with the block's own name.
    Matched(StripFlags),
    /// The block has no closing tag of its own. It ends before the closing
    /// tag of a block around it, or at the end of the template.
    Missing,
}

impl<'a> Parser<'a> {
    pub(super) fn checkpoint(&self) -> Checkpoint<'a> {
        Checkpoint {
            lexer: self.lexer.clone(),
            lookahead: self.lookahead.clone(),
            last_end: self.last_end,
            started: self.started,
        }
    }

    pub(super) fn rewind(&mut self, checkpoint: Checkpoint<'a>) {
        self.lexer = checkpoint.lexer;
        self.lookahead = checkpoint.lookahead;
        self.last_end = checkpoint.last_end;
        self.started = checkpoint.started;
    }

    /// Where the next token starts.
    pub(super) fn next_start(&self) -> usize {
        self.lookahead
            .front()
            .map_or(self.lexer.position(), |token| token.span.start)
    }

    /// Records `error`, and turns the text from `start` to the end of what
    /// failed into an [InvalidStatement]. Reading carries on after it.
    pub(super) fn invalid(&mut self, start: usize, error: Error) -> Statement {
        self.errors.push(error);
        let end = broken_end(self.source, start);
        self.lexer.restart_at(end);
        self.lookahead.clear();
        self.last_end = end;
        self.started = true;
        Statement::Invalid(InvalidStatement {
            text: self.source[start..end].to_owned(),
            loc: Span::new(start, end),
        })
    }

    /// Reads the next statement of a program, recovering from errors. It
    /// returns `None` where the program ends: at the end of the template,
    /// at an `{{else}}` that `allowed` lets end it, or at a closing tag for
    /// a block that is open.
    pub(super) fn recovering_statement(&mut self, allowed: Else) -> Option<Statement> {
        let start = self.next_start();
        let saved = self.checkpoint();
        let kind = match self.peek() {
            Ok(kind) => kind,
            Err(error) => {
                self.rewind(saved);
                return Some(self.invalid(start, error));
            }
        };
        match kind {
            T::Eof | T::RawEof => None,
            T::OpenEndBlock => self.stray_close(start),
            T::Inverse if allowed != Else::NotAllowed => None,
            // An `{{else if ...}}` whose opening tag cannot be read is
            // invalid text in the program, which carries on.
            T::OpenInverseChain if allowed == Else::PlainOrChained => match self.open_tag() {
                Ok(_) => {
                    self.rewind(saved);
                    None
                }
                Err(error) => {
                    self.rewind(saved);
                    Some(self.invalid(start, error))
                }
            },
            T::Inverse | T::OpenInverseChain => {
                let expected = if self.open_blocks.is_empty() {
                    T::Eof
                } else {
                    T::OpenEndBlock
                };
                let error = self.parse_error(&[expected]);
                Some(self.invalid(start, error))
            }
            kind if STATEMENT_STARTS.contains(&kind) => match self.statement() {
                Ok(statement) => Some(statement),
                Err(error) => {
                    self.rewind(saved);
                    Some(self.invalid(start, error))
                }
            },
            _ => {
                let error = self.parse_error(&[T::Eof]);
                Some(self.invalid(start, error))
            }
        }
    }

    /// A closing tag inside a program. When it closes a block that is open,
    /// it is left for that block, and this returns `None`. Otherwise it is
    /// invalid text.
    fn stray_close(&mut self, start: usize) -> Option<Statement> {
        // Strict parsing fails here when no block is open.
        let unexpected = self
            .open_blocks
            .is_empty()
            .then(|| self.parse_error(&[T::Eof]));
        let saved = self.checkpoint();
        let (path, _) = match self.close_block() {
            Ok(close) => close,
            Err(error) => {
                self.rewind(saved);
                return Some(self.invalid(start, unexpected.unwrap_or(error)));
            }
        };
        let closes_an_open_block = self
            .open_blocks
            .iter()
            .any(|open| open.original() == path.original());
        if closes_an_open_block {
            self.rewind(saved);
            return None;
        }
        // With a block open, strict parsing reads this as the block's own
        // closing tag, and fails because the names differ.
        let error = match (unexpected, self.open_blocks.last()) {
            (Some(error), _) => error,
            (None, Some(open)) => mismatch(open, &path, self.source),
            (None, None) => unreachable!("no block is open, so the error was made"),
        };
        self.errors.push(error);
        Some(Statement::Invalid(InvalidStatement {
            text: self.source[start..self.last_end].to_owned(),
            loc: Span::new(start, self.last_end),
        }))
    }

    /// Reads the closing tag of a block opened with `open`, recovering from
    /// a missing or mismatched one.
    pub(super) fn recovering_close(&mut self, open: &Expression) -> Close {
        let saved = self.checkpoint();
        match self.peek() {
            Ok(T::OpenEndBlock) => {}
            _ => {
                let error = if self.reported_end {
                    Error::exception(
                        ErrorKind::Unclosed,
                        format!("{} is not closed", open.original()),
                        open.loc(),
                        self.source,
                    )
                } else {
                    self.reported_end = true;
                    self.parse_error(&[T::OpenEndBlock])
                };
                self.errors.push(error);
                return Close::Missing;
            }
        }
        match self.close_block() {
            Ok((path, strip)) if path.original() == open.original() => Close::Matched(strip),
            Ok((path, _)) => {
                // It closes a block around this one.
                self.errors.push(mismatch(open, &path, self.source));
                self.rewind(saved);
                Close::Missing
            }
            Err(error) => {
                // `stray_close` only leaves closing tags that can be read.
                self.errors.push(error);
                self.rewind(saved);
                Close::Missing
            }
        }
    }

    /// Records an error and carries on, or returns it when not recovering.
    pub(super) fn record(&mut self, result: Result<()>) -> Result<()> {
        match result {
            Err(error) if self.recover => {
                self.errors.push(error);
                Ok(())
            }
            result => result,
        }
    }
}

/// The error for a closing tag that does not match its block.
fn mismatch(open: &Expression, close: &Expression, source: &str) -> Error {
    Error::exception(
        ErrorKind::MismatchedClose,
        format!("{} doesn't match {}", open.original(), close.original()),
        open.loc(),
        source,
    )
}

/// Where the broken part of a template that starts at `start` ends. A
/// mustache ends after its `}}`, before a `{{` or `<` that interrupts it,
/// or at the end of the template. A string in quotes is skipped when it
/// closes on its line. A `{{!--` comment ends after its `--}}`.
pub(super) fn broken_end(source: &str, start: usize) -> usize {
    let rest = &source[start..];
    let first_length = rest.chars().next().map_or(0, char::len_utf8);
    let opener = rest.bytes().take_while(|&byte| byte == b'{').count().min(4);
    if opener < 2 {
        return start + first_length;
    }

    let after_opener = rest[opener..].strip_prefix('~').unwrap_or(&rest[opener..]);
    if after_opener.starts_with("!--") {
        return match rest.find("--}}").or_else(|| rest.find("--~}}")) {
            Some(index) => start + index + rest[index..].find("}}").unwrap_or(0) + 2,
            None => source.len(),
        };
    }

    let bytes = rest.as_bytes();
    let mut index = opener;
    while index < bytes.len() {
        match bytes[index] {
            quote @ (b'"' | b'\'') => {
                let line = rest[index + 1..].split('\n').next().unwrap_or_default();
                if let Some(length) = line.find(quote as char) {
                    index += length + 2;
                    continue;
                }
            }
            b'}' if bytes.get(index + 1) == Some(&b'}') => {
                let mut end = index + 2;
                while end < bytes.len() && bytes[end] == b'}' && end - index < opener {
                    end += 1;
                }
                return start + end;
            }
            b'{' if bytes.get(index + 1) == Some(&b'{') => return start + index,
            b'<' => return start + index,
            _ => {}
        }
        index += 1;
    }
    source.len()
}

#[cfg(test)]
mod tests {
    use super::broken_end;

    fn end(text: &str) -> &str {
        &text[..broken_end(text, 0)]
    }

    #[test]
    fn broken_parts_end_where_expected() {
        assert_eq!(end("{{foo bar=}} x"), "{{foo bar=}}");
        assert_eq!(end("{{foo \"}}\" =}} x"), "{{foo \"}}\" =}}");
        assert_eq!(end("{{foo \"x\n}} y"), "{{foo \"x\n}}");
        assert_eq!(end("{{{foo =}}} x"), "{{{foo =}}}");
        assert_eq!(end("{{foo =}}} x"), "{{foo =}}");
        assert_eq!(end("{{foo <p>"), "{{foo ");
        assert_eq!(end("{{foo {{bar}}"), "{{foo ");
        assert_eq!(end("{{foo"), "{{foo");
        assert_eq!(end("{{!-- a }} b --}} c"), "{{!-- a }} b --}}");
        assert_eq!(end("{{!-- a"), "{{!-- a");
        assert_eq!(end("\0x"), "\0");
    }
}
