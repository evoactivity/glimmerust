//! Expressions.

use super::{
    BigIntLiteral, BooleanLiteral, GlimmerTemplate, Identifier, NullLiteral, NumericLiteral,
    RecoveredIdentifier, RecoveredSequence, RecoveredSpread, RegExpLiteral, StringLiteral,
    Unconverted,
};
// The TS types family's expressions.
use super::{
    TsAsExpression, TsInstantiationExpression, TsNonNullExpression, TsSatisfiesExpression,
    TsTypeAssertion,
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
    // Expressions family: add variants here.
    // Literals family: add variants here.
    // Functions family: add variants here.
    // Classes family: add variants here.
    // TS types family: add variants here.
    TsAs(Box<TsAsExpression>),
    TsSatisfies(Box<TsSatisfiesExpression>),
    TsNonNull(Box<TsNonNullExpression>),
    TsTypeAssertion(Box<TsTypeAssertion>),
    TsInstantiation(Box<TsInstantiationExpression>),
    Recovered(Box<RecoveredIdentifier>),
    RecoveredSequence(Box<RecoveredSequence>),
    Unconverted(Box<Unconverted>),
}

/// An item of an object expression's `properties`.
#[derive(Clone, Debug, PartialEq)]
pub enum ObjectMember {
    // Expressions family: add variants here.
    Recovered(Box<RecoveredSpread>),
    Unconverted(Box<Unconverted>),
}
