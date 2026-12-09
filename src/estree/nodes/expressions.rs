//! Expressions.

use super::{
    BigIntLiteral, BooleanLiteral, GlimmerTemplate, Identifier, NullLiteral, NumericLiteral,
    RegExpLiteral, StringLiteral, Unconverted,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Expression {
    Identifier(Box<Identifier>),
    String(Box<StringLiteral>),
    Numeric(Box<NumericLiteral>),
    Boolean(Box<BooleanLiteral>),
    Null(Box<NullLiteral>),
    RegExp(Box<RegExpLiteral>),
    BigInt(Box<BigIntLiteral>),
    GlimmerTemplate(Box<GlimmerTemplate>),
    Unconverted(Box<Unconverted>),
}
