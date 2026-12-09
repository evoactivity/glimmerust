//! Visiting the expressions of the Handlebars tree, the expression visitors
//! of `lib/parser/handlebars-node-visitors.ts`.

use crate::ast::*;
use crate::handlebars as hbs;
use crate::source::{Location, Position, SourceSpan, UNKNOWN_POSITION};

use super::builder::Result;
use super::statements::Parser;
use super::ParseError;

impl Parser<'_> {
    /// The path, params and hash of a mustache, block or sub-expression.
    /// This is `acceptCallNodes` upstream.
    pub(super) fn accept_call_nodes(
        &mut self,
        path: hbs::Expression,
        params: Vec<hbs::Expression>,
        hash: Option<hbs::Hash>,
    ) -> Result<(Expression, Vec<Expression>, Hash)> {
        let path = match path {
            hbs::Expression::Path(path) => Expression::Path(self.path_expression(path)?),
            hbs::Expression::SubExpression(sexpr) => {
                Expression::SubExpression(self.sub_expression(sexpr)?)
            }
            hbs::Expression::HashLiteral(hash) => return self.hash_literal(hash),
            hbs::Expression::ArrayLiteral(_) => return Err(array_literal_error()),
            literal => {
                let (kind, value, shown) = match &literal {
                    hbs::Expression::Boolean(node) => {
                        let value = node.value.to_string();
                        ("BooleanLiteral", value.clone(), value)
                    }
                    hbs::Expression::String(node) => (
                        "StringLiteral",
                        format!("\"{}\"", node.value),
                        node.value.clone(),
                    ),
                    hbs::Expression::Null(_) => {
                        ("NullLiteral", "null".to_owned(), "null".to_owned())
                    }
                    hbs::Expression::Number(node) => {
                        let value = hbs::format_js_number(node.value);
                        ("NumberLiteral", value.clone(), value)
                    }
                    _ => (
                        "UndefinedLiteral",
                        "undefined".to_owned(),
                        "undefined".to_owned(),
                    ),
                };
                return self.error(
                    format!("{kind} \"{shown}\" cannot be called as a sub-expression, replace ({value}) with {value}"),
                    self.span(literal.loc()),
                );
            }
        };

        let params = params
            .into_iter()
            .map(|param| self.accept_expression(param))
            .collect::<Result<Vec<_>>>()?;

        let hash = match hash {
            Some(hash) => self.hash(hash)?,
            None => {
                // Without a hash, an empty one goes just after the last param,
                // or the path if there are no params.
                let end = params.last().map_or(path.loc(), Expression::loc);
                Hash {
                    pairs: Vec::new(),
                    loc: end.collapse_to_end(self.builder.source),
                }
            }
        };
        Ok((path, params, hash))
    }

    pub(super) fn accept_expression(&mut self, expression: hbs::Expression) -> Result<Expression> {
        Ok(match expression {
            hbs::Expression::Path(path) => Expression::Path(self.path_expression(path)?),
            hbs::Expression::SubExpression(sexpr) => {
                Expression::SubExpression(self.sub_expression(sexpr)?)
            }
            hbs::Expression::String(node) => Expression::String(StringLiteral {
                value: node.value,
                loc: self.span(node.loc),
            }),
            hbs::Expression::Boolean(node) => Expression::Boolean(BooleanLiteral {
                value: node.value,
                loc: self.span(node.loc),
            }),
            hbs::Expression::Number(node) => Expression::Number(NumberLiteral {
                value: node.value,
                loc: self.span(node.loc),
            }),
            hbs::Expression::Undefined(loc) => Expression::Undefined(UndefinedLiteral {
                loc: self.span(loc),
            }),
            hbs::Expression::Null(loc) => Expression::Null(NullLiteral {
                loc: self.span(loc),
            }),
            hbs::Expression::HashLiteral(hash) => return self.hash_literal(hash),
            hbs::Expression::ArrayLiteral(_) => return Err(array_literal_error()),
        })
    }

    fn hash_literal<T>(&self, hash: hbs::HashLiteral) -> Result<T> {
        self.error(
            "Hash literals are not supported. Use named arguments (`{{helper foo=bar}}`) or the `hash` helper (`(hash foo=bar)`) instead",
            self.span(hash.loc),
        )
    }

    fn sub_expression(&mut self, sexpr: hbs::SubExpression) -> Result<SubExpression> {
        let (path, params, hash) = self.accept_call_nodes(*sexpr.path, sexpr.params, sexpr.hash)?;
        Ok(SubExpression {
            path: Box::new(path),
            params,
            hash,
            loc: self.span(sexpr.loc),
        })
    }

    fn hash(&mut self, hash: hbs::Hash) -> Result<Hash> {
        let pairs = hash
            .pairs
            .into_iter()
            .map(|pair| {
                Ok(HashPair {
                    key: pair.key,
                    value: self.accept_expression(pair.value)?,
                    loc: self.span(pair.loc),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Hash {
            pairs,
            loc: self.span(hash.loc),
        })
    }

    fn path_expression(&mut self, path: hbs::PathExpression) -> Result<PathExpression> {
        let loc = self.span(path.loc);
        let original = path.original.as_str();
        if matches!(path.head, Some(hbs::PathHead::Expression(_))) {
            return self.error(
                "A path cannot start with a sub-expression. Use the `get` helper (`(get (foo) \"bar\")`) instead",
                loc,
            );
        }

        let mut parts: Vec<String> = if original.contains('/') {
            if original.starts_with("./") {
                return self.error(
                    "Using \"./\" is not supported in Glimmer and unnecessary",
                    loc,
                );
            }
            if original.starts_with("../") {
                return self.error(
                    "Changing context using \"../\" is not supported in Glimmer",
                    loc,
                );
            }
            if original.contains('.') {
                return self.error(
                    "Mixing '.' and '/' in paths is not supported in Glimmer; use only '.' to separate property paths",
                    loc,
                );
            }
            vec![path.parts().join("/")]
        } else if original == "." {
            return self.error(
                "'.' is not a supported path in Glimmer; check for a path with a trailing '.'",
                loc,
            );
        } else {
            path.parts().into_iter().map(str::to_owned).collect()
        };

        // `{{this.foo}}` has the head `this`. The Handlebars tree drops it, so
        // it is found in `original`.
        let this_head = original == "this" || (original.starts_with("this.") && original.len() > 5);
        let start = self
            .builder
            .source
            .position_for(path.loc.start)
            .unwrap_or(UNKNOWN_POSITION);
        // The head's location is measured in UTF-16 code units from the
        // start, as upstream does, whatever the head was written as.
        let head_span = |columns: usize| {
            SourceSpan::for_hbs_location(Location {
                start,
                end: Position {
                    line: start.line,
                    column: start.column + columns,
                },
            })
        };

        let head = if this_head {
            PathHead::This(ThisHead { loc: head_span(4) })
        } else if path.data {
            if parts.is_empty() {
                return self.error(
                    "Attempted to parse a path expression, but it was not valid. Paths beginning with @ must start with a-z.",
                    loc,
                );
            }
            let head = parts.remove(0);
            PathHead::At(AtHead {
                loc: head_span(head.encode_utf16().count() + 1),
                name: format!("@{head}"),
            })
        } else {
            if parts.is_empty() {
                return self.error(
                    "Attempted to parse a path expression, but it was not valid. Paths must start with a-z or A-Z.",
                    loc,
                );
            }
            let head = parts.remove(0);
            PathHead::Var(VarHead {
                loc: head_span(head.encode_utf16().count()),
                name: head,
            })
        };

        Ok(PathExpression {
            head,
            tail: parts,
            loc,
        })
    }
}

/// Upstream has no visitor for an array literal, so it fails with a
/// `TypeError` when it reaches one.
fn array_literal_error() -> ParseError {
    ParseError::Unsupported("Array literals are not supported".to_owned())
}
