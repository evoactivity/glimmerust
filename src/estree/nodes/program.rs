//! The root of the tree.

use super::{Statement, StringLiteral};
use crate::estree::values::{Span, Text};

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub body: Vec<Statement>,
    /// `"module"` or `"script"`.
    pub source_type: Text,
    /// Not a visitor key, as in oxc-parser.
    #[cfg_attr(any(), transfer(no_visit))]
    pub hashbang: Option<Hashbang>,
    pub span: Span,
}

/// The `#!` line at the start of a file.
#[derive(Clone, Debug, PartialEq)]
pub struct Hashbang {
    pub value: Text,
    pub span: Span,
}

/// A directive such as `"use strict";`, which oxc gives as an
/// `ExpressionStatement` with a `directive`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "ExpressionStatement"))]
pub struct Directive {
    pub expression: StringLiteral,
    /// The text between the quotes, as it is written.
    pub directive: Text,
    pub span: Span,
}
