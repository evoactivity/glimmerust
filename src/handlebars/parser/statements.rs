//! Statements: content, comments, mustaches, blocks and partials.

use super::helpers::*;
use super::{recovery, Parser, Result, EXPRESSION_STARTS, STATEMENT_STARTS, T};
use crate::handlebars::ast::*;
use crate::handlebars::lexer::{Token, TokenKind};

impl Parser<'_> {
    // program : statement*
    //
    // `allowed` says which `{{else}}` tags can end the program, which only
    // matters when recovering.
    pub(super) fn program(&mut self, allowed: recovery::Else) -> Result<Program> {
        let mut body = Vec::new();
        if self.recover {
            while let Some(statement) = self.recovering_statement(allowed) {
                body.push(statement);
            }
        } else {
            while self.at(STATEMENT_STARTS)? {
                body.push(self.statement()?);
            }
        }
        Ok(prepare_program(body, None))
    }

    /// Reads the closing tag of a block opened with `open`, which is the
    /// last of `open_blocks`. When recovering, a block with no closing tag
    /// of its own gives `None`.
    fn finish_block(
        &mut self,
        open: &Expression,
    ) -> Result<Option<(Option<Expression>, StripFlags)>> {
        self.open_blocks.pop();
        if !self.recover {
            let (path, strip) = self.close_block()?;
            return Ok(Some((Some(path), strip)));
        }
        Ok(match self.recovering_close(open) {
            recovery::Close::Matched(strip) => Some((None, strip)),
            recovery::Close::Missing => None,
        })
    }

    pub(super) fn statement(&mut self) -> Result<Statement> {
        match self.peek()? {
            T::Content => {
                let token = self.bump()?;
                Ok(Statement::Content(content(token)))
            }
            T::Comment => {
                let token = self.bump()?;
                Ok(Statement::Comment(CommentStatement {
                    value: strip_comment(&token.text),
                    strip: strip_flags(&token.text, &token.text),
                    loc: token.span,
                }))
            }
            T::Open | T::OpenUnescaped => self.mustache(),
            T::OpenBlock => self.block(),
            T::OpenInverse => self.inverse_block(),
            T::OpenRawBlock => self.raw_block(),
            T::OpenPartial => self.partial(),
            _ => self.partial_block(),
        }
    }

    // mustache
    //   : OPEN hash CLOSE
    //   | OPEN expr expr* hash? CLOSE
    //   | OPEN_UNESCAPED expr expr* hash? CLOSE_UNESCAPED
    pub(super) fn mustache(&mut self) -> Result<Statement> {
        let open = self.bump()?;
        let start = open.span.start;
        let close_kind = if open.kind == T::Open {
            T::Close
        } else {
            T::CloseUnescaped
        };

        if open.kind == T::Open && self.at_hash_segment()? {
            let hash = self.hash()?;
            let close = self.expect(&[T::Close])?;
            let loc = self.span_from(start);
            let path = Expression::HashLiteral(HashLiteral {
                pairs: hash.pairs,
                loc,
            });
            return Ok(prepare_mustache(
                path,
                Vec::new(),
                None,
                &open.text,
                strip_flags(&open.text, &close.text),
                loc,
            ));
        }

        let path = self.expr()?;
        let (params, hash) = self.params_and_hash()?;
        let close = self.expect_close(&[close_kind])?;
        let loc = self.span_from(start);
        Ok(prepare_mustache(
            path,
            params,
            hash,
            &open.text,
            strip_flags(&open.text, &close.text),
            loc,
        ))
    }

    /// Expects a closing token after params and a hash, where Jison would
    /// also have accepted another param or a hash.
    pub(super) fn expect_close(&mut self, kinds: &[TokenKind]) -> Result<Token> {
        if self.at(kinds)? {
            return self.bump();
        }
        let mut expected = kinds.to_vec();
        expected.extend_from_slice(EXPRESSION_STARTS);
        Err(self.parse_error(&expected))
    }

    // partial : OPEN_PARTIAL expr expr* hash? CLOSE
    pub(super) fn partial(&mut self) -> Result<Statement> {
        let open = self.bump()?;
        let name = self.expr()?;
        let (params, hash) = self.params_and_hash()?;
        let close = self.expect_close(&[T::Close])?;
        Ok(Statement::Partial(PartialStatement {
            name,
            params,
            hash,
            indent: String::new(),
            strip: strip_flags(&open.text, &close.text),
            loc: self.span_from(open.span.start),
        }))
    }

    // partialBlock : openPartialBlock program closeBlock
    // openPartialBlock : OPEN_PARTIAL_BLOCK expr expr* hash? CLOSE
    pub(super) fn partial_block(&mut self) -> Result<Statement> {
        let open = self.bump()?;
        let name = self.expr()?;
        let (params, hash) = self.params_and_hash()?;
        let close = self.expect_close(&[T::Close])?;
        let open_strip = strip_flags(&open.text, &close.text);
        self.open_blocks.push(name.clone());
        let program = self.program(recovery::Else::NotAllowed)?;
        let close = self.finish_block(&name)?;
        if let Some((Some(close_path), _)) = &close {
            validate_close(&name, close_path.original(), self.lexer.lines())?;
        }
        Ok(Statement::PartialBlock(PartialBlockStatement {
            name,
            params,
            hash,
            program,
            open_strip,
            close_strip: close.map(|(_, strip)| strip).unwrap_or_default(),
            loc: self.span_from(open.span.start),
        }))
    }

    // rawBlock : openRawBlock content* END_RAW_BLOCK
    // openRawBlock : OPEN_RAW_BLOCK helperName expr* hash? CLOSE_RAW_BLOCK
    pub(super) fn raw_block(&mut self) -> Result<Statement> {
        let open = self.bump()?;
        let path = self.helper_name()?;
        let (params, hash) = self.params_and_hash()?;
        self.expect_close(&[T::CloseRawBlock])?;
        let mut contents = Vec::new();
        while self.at(&[T::Content])? {
            let token = self.bump()?;
            contents.push(Statement::Content(content(token)));
        }
        match self.expect(&[T::Content, T::EndRawBlock]) {
            Ok(close) => {
                let valid =
                    validate_close(&path, Original::String(&close.text), self.lexer.lines());
                self.record(valid)?;
            }
            // The end of the template, which ends the block. The lexer is
            // still inside it, so it starts again outside.
            Err(error) if self.recover => {
                self.errors.push(error);
                self.lexer.restart_at(self.source.len());
                self.lookahead.clear();
            }
            Err(error) => return Err(error),
        }

        let loc = self.span_from(open.span.start);
        Ok(Statement::Block(BlockStatement {
            decorator: false,
            raw: true,
            path,
            params,
            hash,
            program: Some(Program {
                body: contents,
                block_params: None,
                chained: false,
                loc: Some(loc),
            }),
            inverse: None,
            open_strip: StripFlags::default(),
            inverse_strip: Some(StripFlags::default()),
            close_strip: Some(StripFlags::default()),
            loc,
        }))
    }

    // block : openBlock program inverseChain? closeBlock
    pub(super) fn block(&mut self) -> Result<Statement> {
        let open = self.open_tag()?;
        self.open_blocks.push(open.path.clone());
        let program = self.program(recovery::Else::PlainOrChained)?;
        let inverse = self.inverse_chain()?;
        let close = self.finish_block(&open.path)?;
        let loc = self.span_from(open.start);
        let close = close.as_ref().map(|(path, strip)| (path.as_ref(), *strip));
        self.finish_prepare_block(open, program, inverse, close, false, loc)
    }

    /// Checks the closing name and that a decorator block has no `{{else}}`,
    /// then builds the block. When recovering, the closing name was checked
    /// already, and an `{{else}}` on a decorator block is recorded as an
    /// error and kept.
    fn finish_prepare_block(
        &mut self,
        open: OpenTag,
        program: Program,
        inverse: Option<InverseAndProgram>,
        close: Option<(Option<&Expression>, StripFlags)>,
        inverted: bool,
        loc: crate::source::Span,
    ) -> Result<Statement> {
        if let Some((Some(close_path), _)) = close {
            validate_close(&open.path, close_path.original(), self.lexer.lines())?;
        }
        // Only `{{#*` opens a decorator block. Jison gives the other opening
        // tags no `open`, so they never do.
        if open.open.contains("#*") && inverse.is_some() {
            let error = inverse_on_decorator();
            if !self.recover {
                return Err(error);
            }
            self.errors.push(error);
        }
        let close_strip = close.map(|(_, strip)| strip);
        let block = prepare_block(open, program, inverse, close_strip, inverted, loc);
        Ok(Statement::Block(block))
    }

    // block : openInverse program inverseAndProgram? closeBlock
    pub(super) fn inverse_block(&mut self) -> Result<Statement> {
        let open = self.open_tag()?;
        self.open_blocks.push(open.path.clone());
        let program = self.program(recovery::Else::Plain)?;
        let inverse = if self.at(&[T::Inverse])? {
            Some(self.inverse_and_program()?)
        } else {
            None
        };
        let close = self.finish_block(&open.path)?;
        let loc = self.span_from(open.start);
        let close = close.as_ref().map(|(path, strip)| (path.as_ref(), *strip));
        self.finish_prepare_block(open, program, inverse, close, true, loc)
    }

    // openBlock : OPEN_BLOCK helperName expr* hash? blockParams? CLOSE
    // (and the same for OPEN_INVERSE and OPEN_INVERSE_CHAIN)
    pub(super) fn open_tag(&mut self) -> Result<OpenTag> {
        let open = self.bump()?;
        let path = self.helper_name()?;
        let (params, hash) = self.params_and_hash()?;
        let block_params = if self.at(&[T::OpenBlockParams])? {
            Some(self.block_params()?)
        } else {
            None
        };
        let close = if block_params.is_some() {
            self.expect(&[T::Close])?
        } else {
            let mut expected = vec![T::Close, T::OpenBlockParams];
            expected.extend_from_slice(EXPRESSION_STARTS);
            if !self.at(&[T::Close])? {
                return Err(self.parse_error(&expected));
            }
            self.bump()?
        };
        Ok(OpenTag {
            strip: strip_flags(&open.text, &close.text),
            open: open.text,
            path,
            params,
            hash,
            block_params,
            start: open.span.start,
        })
    }

    // blockParams : OPEN_BLOCK_PARAMS ID+ CLOSE_BLOCK_PARAMS
    pub(super) fn block_params(&mut self) -> Result<Vec<String>> {
        self.bump()?;
        let mut names = vec![self.expect(&[T::Id])?.text];
        while self.at(&[T::Id])? {
            names.push(self.bump()?.text);
        }
        self.expect(&[T::CloseBlockParams, T::Id])?;
        Ok(names)
    }

    // inverseChain
    //   : openInverseChain program inverseChain?
    //   | inverseAndProgram
    pub(super) fn inverse_chain(&mut self) -> Result<Option<InverseAndProgram>> {
        match self.peek()? {
            T::Inverse => Ok(Some(self.inverse_and_program()?)),
            T::OpenInverseChain => {
                let open = self.open_tag()?;
                let strip = open.strip;
                let program = self.program(recovery::Else::PlainOrChained)?;
                let program_loc = program.loc;
                let nested = self.inverse_chain()?;
                let loc = self.span_from(open.start);
                let close_strip = nested.as_ref().map(|nested| nested.strip);
                let inverse = prepare_block(open, program, nested, close_strip, false, loc);
                let mut program = prepare_program(vec![Statement::Block(inverse)], program_loc);
                program.chained = true;
                Ok(Some(InverseAndProgram {
                    strip,
                    program,
                    chain: true,
                }))
            }
            _ => Ok(None),
        }
    }

    // inverseAndProgram : INVERSE program
    pub(super) fn inverse_and_program(&mut self) -> Result<InverseAndProgram> {
        let inverse = self.bump()?;
        let program = self.program(recovery::Else::NotAllowed)?;
        Ok(InverseAndProgram {
            strip: strip_flags(&inverse.text, &inverse.text),
            program,
            chain: false,
        })
    }

    // closeBlock : OPEN_ENDBLOCK helperName CLOSE
    pub(super) fn close_block(&mut self) -> Result<(Expression, StripFlags)> {
        let open = self.expect(&[T::OpenEndBlock])?;
        let path = self.helper_name()?;
        let close = self.expect(&[T::Close])?;
        Ok((path, strip_flags(&open.text, &close.text)))
    }
}

fn content(token: Token) -> ContentStatement {
    ContentStatement {
        value: token.text.clone(),
        original: token.text,
        loc: token.span,
        left_stripped: false,
        right_stripped: false,
    }
}
