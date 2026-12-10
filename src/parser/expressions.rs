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
            hbs::Expression::Path(path) => self.path_expression(path)?,
            hbs::Expression::SubExpression(sexpr) => {
                Expression::SubExpression(self.sub_expression(sexpr)?)
            }
            // When recovering, `{{a=b}}` is read as `{{hash a=b}}`.
            hbs::Expression::HashLiteral(literal) => {
                self.report_hash_literal(&literal)?;
                let hash = self.hash_from_pairs(literal.pairs, literal.loc)?;
                return Ok((invented_path("hash"), Vec::new(), hash));
            }
            // When recovering, `{{[a b]}}` is read as `{{array a b}}`.
            hbs::Expression::ArrayLiteral(literal) => {
                self.builder.report_error(array_literal_error())?;
                return self.accept_call_nodes_with(invented_path("array"), literal.items, None);
            }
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
                // When recovering, the literal is kept as the path.
                self.report(
                    format!("{kind} \"{shown}\" cannot be called as a sub-expression, replace ({value}) with {value}"),
                    self.span(literal.loc()),
                )?;
                self.accept_expression(literal)?
            }
        };
        self.accept_call_nodes_with(path, params, hash)
    }

    /// The params and hash of a call whose path is read.
    fn accept_call_nodes_with(
        &mut self,
        path: Expression,
        params: Vec<hbs::Expression>,
        hash: Option<hbs::Hash>,
    ) -> Result<(Expression, Vec<Expression>, Hash)> {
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
            hbs::Expression::Path(path) => self.path_expression(path)?,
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
            // When recovering, these are read as `(hash ...)` and `(array ...)`.
            hbs::Expression::HashLiteral(literal) => {
                self.report_hash_literal(&literal)?;
                let loc = self.span(literal.loc);
                let hash = self.hash_from_pairs(literal.pairs, literal.loc)?;
                Expression::SubExpression(SubExpression {
                    path: Box::new(invented_path("hash")),
                    params: Vec::new(),
                    hash,
                    loc,
                })
            }
            hbs::Expression::ArrayLiteral(literal) => {
                self.builder.report_error(array_literal_error())?;
                let loc = self.span(literal.loc);
                let (path, params, hash) =
                    self.accept_call_nodes_with(invented_path("array"), literal.items, None)?;
                Expression::SubExpression(SubExpression {
                    path: Box::new(path),
                    params,
                    hash,
                    loc,
                })
            }
        })
    }

    fn report_hash_literal(&mut self, literal: &hbs::HashLiteral) -> Result {
        self.report(
            "Hash literals are not supported. Use named arguments (`{{helper foo=bar}}`) or the `hash` helper (`(hash foo=bar)`) instead",
            self.span(literal.loc),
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
        self.hash_from_pairs(hash.pairs, hash.loc)
    }

    fn hash_from_pairs(
        &mut self,
        pairs: Vec<hbs::HashPair>,
        loc: crate::source::Span,
    ) -> Result<Hash> {
        let pairs = pairs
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
            loc: self.span(loc),
        })
    }

    // When recovering, a path Glimmer does not allow is read as the
    // nearest path it does: `(foo).bar` as `(foo)`, `../foo/bar` and
    // `./foo` as `foo.bar` and `foo`, and `.` as `this`.
    fn path_expression(&mut self, path: hbs::PathExpression) -> Result<Expression> {
        let loc = self.span(path.loc);
        if let Some(hbs::PathHead::Expression(head)) = path.head {
            self.report(
                "A path cannot start with a sub-expression. Use the `get` helper (`(get (foo) \"bar\")`) instead",
                loc,
            )?;
            return self.accept_expression(*head);
        }
        let original = path.original.as_str();
        // An empty head, as in `{{[]}}` and `{{[].foo}}`, is left out of the
        // parts, as upstream's Handlebars parser does.
        let empty_head = matches!(&path.head, Some(hbs::PathHead::Name(name)) if name.is_empty());
        let all_parts = || {
            path.parts()
                .into_iter()
                .skip(usize::from(empty_head))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };

        let mut parts: Vec<String> = if original.contains('/') {
            let error = if original.starts_with("./") {
                Some("Using \"./\" is not supported in Glimmer and unnecessary")
            } else if original.starts_with("../") {
                Some("Changing context using \"../\" is not supported in Glimmer")
            } else if original.contains('.') {
                Some("Mixing '.' and '/' in paths is not supported in Glimmer; use only '.' to separate property paths")
            } else {
                None
            };
            match error {
                Some(error) => {
                    self.report(error, loc.clone())?;
                    all_parts()
                }
                None => vec![all_parts().join("/")],
            }
        } else if original == "." {
            self.report(
                "'.' is not a supported path in Glimmer; check for a path with a trailing '.'",
                loc.clone(),
            )?;
            Vec::new()
        } else {
            all_parts()
        };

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

        // Upstream's `preparePath` in @handlebars/parser leaves an empty head
        // out of `parts`, so `{{[].foo}}` reads as `{{foo}}`,
        // `{{this.[].foo}}` as `{{this.foo}}` and `{{@[].foo}}` as
        // `{{@foo}}`. This gives the error upstream gives when the empty head
        // is the whole path. When recovering, the empty head is read as it is
        // for that error, as `this` or `@`, and the other parts are kept.
        // https://github.com/emberjs/ember.js/pull/21880
        if empty_head && !parts.is_empty() {
            let head = if path.data {
                self.report(EMPTY_AT_HEAD, loc.clone())?;
                PathHead::At(AtHead {
                    loc: head_span(1),
                    name: "@".to_owned(),
                })
            } else {
                self.report(EMPTY_HEAD, loc.clone())?;
                PathHead::This(ThisHead { loc: loc.clone() })
            };
            return Ok(Expression::Path(PathExpression {
                head,
                tail: parts,
                loc,
            }));
        }

        // `{{this.foo}}` has the head `this`. The Handlebars tree drops it, so
        // it is found in `original`.
        let this_head = original == "this" || (original.starts_with("this.") && original.len() > 5);
        let head = if original == "." {
            PathHead::This(ThisHead { loc: loc.clone() })
        } else if this_head {
            PathHead::This(ThisHead { loc: head_span(4) })
        } else if path.data {
            if parts.is_empty() {
                self.report(EMPTY_AT_HEAD, loc.clone())?;
                parts.push(String::new());
            }
            let head = parts.remove(0);
            PathHead::At(AtHead {
                loc: head_span(head.encode_utf16().count() + 1),
                name: format!("@{head}"),
            })
        } else {
            if parts.is_empty() {
                self.report(EMPTY_HEAD, loc.clone())?;
                return Ok(Expression::Path(PathExpression {
                    head: PathHead::This(ThisHead { loc: loc.clone() }),
                    tail: Vec::new(),
                    loc,
                }));
            }
            let head = parts.remove(0);
            PathHead::Var(VarHead {
                loc: head_span(head.encode_utf16().count()),
                name: head,
            })
        };

        Ok(Expression::Path(PathExpression {
            head,
            tail: parts,
            loc,
        }))
    }
}

const EMPTY_HEAD: &str =
    "Attempted to parse a path expression, but it was not valid. Paths must start with a-z or A-Z.";
const EMPTY_AT_HEAD: &str = "Attempted to parse a path expression, but it was not valid. Paths beginning with @ must start with a-z.";

/// A path that recovery adds and that is not in the template, such as
/// `hash` for a hash literal. Its location is synthetic, which marks it.
fn invented_path(name: &str) -> Expression {
    let loc = SourceSpan::synthetic(name);
    Expression::Path(PathExpression {
        head: PathHead::Var(VarHead {
            name: name.to_owned(),
            loc: loc.clone(),
        }),
        tail: Vec::new(),
        loc,
    })
}

/// Upstream has no visitor for an array literal, so it fails with a
/// `TypeError` when it reaches one.
fn array_literal_error() -> ParseError {
    ParseError::Unsupported("Array literals are not supported".to_owned())
}
