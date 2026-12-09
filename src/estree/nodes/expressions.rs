//! Expressions.

use super::{
    ArrowFunctionExpression, BigIntLiteral, BooleanLiteral, ClassExpression, ClassPrivateName,
    FunctionExpression, GlimmerTemplate, Identifier, NullLiteral, NumericLiteral,
    RecoveredIdentifier, RecoveredSequence, RecoveredSpread, RegExpLiteral, StringLiteral,
    TsEmptyBodyFunctionExpression, Unconverted,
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
    Function(Box<FunctionExpression>),
    ArrowFunction(Box<ArrowFunctionExpression>),
    TsEmptyBodyFunction(Box<TsEmptyBodyFunctionExpression>),
    // Classes family: add variants here.
    Class(Box<ClassExpression>),
    ClassPrivateName(Box<ClassPrivateName>),
    // TS types family: add variants here.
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
