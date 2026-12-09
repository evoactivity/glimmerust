//! Expressions: paths, literals, sub-expressions, hashes and arrays.

use super::helpers::*;
use super::{Parser, Result, EXPRESSION_STARTS, PATH_FOLLOWERS, T};
use crate::handlebars::ast::*;

impl Parser<'_> {
    /// Whether the next tokens are `ID EQUALS`, which start a hash.
    pub(super) fn at_hash_segment(&mut self) -> Result<bool> {
        Ok(self.peek()? == T::Id && self.peek_nth(1)?.kind == T::Equals)
    }

    // expr* hash?
    pub(super) fn params_and_hash(&mut self) -> Result<(Vec<Expression>, Option<Hash>)> {
        let mut params = Vec::new();
        loop {
            if self.at_hash_segment()? {
                return Ok((params, Some(self.hash()?)));
            }
            if !self.at(EXPRESSION_STARTS)? {
                return Ok((params, None));
            }
            params.push(self.expr()?);
        }
    }

    // hash : hashSegment+
    // hashSegment : ID EQUALS expr
    pub(super) fn hash(&mut self) -> Result<Hash> {
        let start = self.peek_nth(0)?.span.start;
        let mut pairs = Vec::new();
        while self.at(&[T::Id])? {
            let key = self.bump()?;
            self.expect(&[T::Equals])?;
            let value = self.expr()?;
            pairs.push(HashPair {
                key: id(&key.text).to_owned(),
                value,
                loc: self.span_from(key.span.start),
            });
        }
        Ok(Hash {
            pairs,
            loc: self.span_from(start),
        })
    }

    // expr : helperName | exprHead
    pub(super) fn expr(&mut self) -> Result<Expression> {
        if self.at(&[T::OpenSexpr, T::OpenArray])? {
            let start = self.peek_nth(0)?.span.start;
            let head = self.expr_head()?;
            if self.at(&[T::Sep, T::PrivateSep])? {
                return self.path_from_head(head, start);
            }
            return Ok(head);
        }
        self.helper_name()
    }

    // helperName : path | dataName | STRING | NUMBER | BOOLEAN | UNDEFINED | NULL
    pub(super) fn helper_name(&mut self) -> Result<Expression> {
        let start = self.peek_nth(0)?.span.start;
        match self.peek()? {
            T::Id => {
                let segments = self.path_segments()?;
                self.check_path_follower()?;

                prepare_path(
                    false,
                    None,
                    segments,
                    self.span_from(start),
                    self.lexer.lines(),
                )
            }
            // dataName : DATA pathSegments
            T::Data => {
                self.bump()?;
                if !self.at(&[T::Id])? {
                    return Err(self.parse_error(&[T::Id]));
                }
                let segments = self.path_segments()?;
                self.check_path_follower()?;

                prepare_path(
                    true,
                    None,
                    segments,
                    self.span_from(start),
                    self.lexer.lines(),
                )
            }
            T::String => {
                let token = self.bump()?;
                Ok(Expression::String(StringLiteral {
                    value: token.text,
                    loc: token.span,
                }))
            }
            T::Number => {
                let token = self.bump()?;
                Ok(Expression::Number(NumberLiteral {
                    value: token.text.parse().unwrap_or(f64::NAN),
                    loc: token.span,
                }))
            }
            T::Boolean => {
                let token = self.bump()?;
                Ok(Expression::Boolean(BooleanLiteral {
                    value: token.text == "true",
                    loc: token.span,
                }))
            }
            T::Undefined => Ok(Expression::Undefined(self.bump()?.span)),
            T::Null => Ok(Expression::Null(self.bump()?.span)),
            // path : exprHead sep pathSegments
            T::OpenSexpr | T::OpenArray => {
                let head = self.expr_head()?;
                if !self.at(&[T::Sep, T::PrivateSep])? {
                    return Err(self.parse_error(&[T::Sep, T::PrivateSep]));
                }
                self.path_from_head(head, start)
            }
            _ => {
                let mut expected = EXPRESSION_STARTS.to_vec();
                expected.retain(|kind| *kind != T::OpenArray);
                Err(self.parse_error(&expected))
            }
        }
    }

    // path : exprHead sep pathSegments
    pub(super) fn path_from_head(&mut self, head: Expression, start: usize) -> Result<Expression> {
        // The grammar does not keep this separator.
        self.bump()?;
        let mut segments = vec![self.segment(None)?];
        self.more_segments(&mut segments)?;
        self.check_path_follower()?;

        prepare_path(
            false,
            Some(head),
            segments,
            self.span_from(start),
            self.lexer.lines(),
        )
    }

    /// Jison only builds a path, which can fail with "Invalid path", once
    /// the next token is one that can follow a path.
    pub(super) fn check_path_follower(&mut self) -> Result<()> {
        if self.at(PATH_FOLLOWERS)? {
            Ok(())
        } else {
            Err(self.parse_error(PATH_FOLLOWERS))
        }
    }

    // exprHead : arrayLiteral | sexpr
    pub(super) fn expr_head(&mut self) -> Result<Expression> {
        if self.at(&[T::OpenArray])? {
            self.array_literal()
        } else {
            self.sexpr()
        }
    }

    // sexpr
    //   : OPEN_SEXPR hash CLOSE_SEXPR
    //   | OPEN_SEXPR expr expr* hash? CLOSE_SEXPR
    pub(super) fn sexpr(&mut self) -> Result<Expression> {
        let open = self.bump()?;
        if self.at_hash_segment()? {
            let hash = self.hash()?;
            self.expect(&[T::CloseSexpr])?;
            return Ok(Expression::HashLiteral(HashLiteral {
                pairs: hash.pairs,
                loc: self.span_from(open.span.start),
            }));
        }
        let path = self.expr()?;
        let (params, hash) = self.params_and_hash()?;
        self.expect_close(&[T::CloseSexpr])?;
        Ok(Expression::SubExpression(SubExpression {
            path: Box::new(path),
            params,
            hash,
            loc: self.span_from(open.span.start),
        }))
    }

    // arrayLiteral : OPEN_ARRAY expr* CLOSE_ARRAY
    pub(super) fn array_literal(&mut self) -> Result<Expression> {
        let open = self.bump()?;
        let mut items = Vec::new();
        while self.at(EXPRESSION_STARTS)? {
            items.push(self.expr()?);
        }
        self.expect_close(&[T::CloseArray])?;
        Ok(Expression::ArrayLiteral(ArrayLiteral {
            items,
            loc: self.span_from(open.span.start),
        }))
    }

    // pathSegments : pathSegments sep ID | ID
    pub(super) fn path_segments(&mut self) -> Result<Vec<Segment>> {
        let mut segments = vec![self.segment(None)?];
        self.more_segments(&mut segments)?;
        Ok(segments)
    }

    pub(super) fn more_segments(&mut self, segments: &mut Vec<Segment>) -> Result<()> {
        while self.at(&[T::Sep, T::PrivateSep])? {
            let separator = self.bump()?;
            segments.push(self.segment(Some(separator.text))?);
        }
        Ok(())
    }

    pub(super) fn segment(&mut self, separator: Option<String>) -> Result<Segment> {
        let token = self.expect(&[T::Id])?;
        Ok(Segment {
            part: id(&token.text).to_owned(),
            original: token.text,
            separator,
        })
    }
}
