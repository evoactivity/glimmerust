//! Literals, which ESTree gives as `Literal` nodes that differ in `value`.

use crate::estree::values::{Span, Text};

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "Literal"))]
pub struct StringLiteral {
    /// The value, with escapes decoded.
    pub value: Text,
    pub raw: Text,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "Literal"))]
pub struct NumericLiteral {
    pub value: f64,
    pub raw: Text,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "Literal"))]
pub struct BooleanLiteral {
    pub value: bool,
    pub raw: Text,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "Literal", js_fields = "value: null"))]
pub struct NullLiteral {
    pub raw: Text,
    pub span: Span,
}

/// A regular expression. Its `value` is a `RegExp`, or `null` when this
/// JavaScript engine cannot build it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    any(),
    transfer(type_name = "Literal", js_fields = "value: createRegExp(regex)")
)]
pub struct RegExpLiteral {
    pub raw: Text,
    pub regex: RegExpValue,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(no_type))]
pub struct RegExpValue {
    pub pattern: Text,
    pub flags: Text,
}

/// A BigInt. `bigint` is its value in decimal digits.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    any(),
    transfer(type_name = "Literal", js_fields = "value: BigInt(bigint)")
)]
pub struct BigIntLiteral {
    pub raw: Text,
    pub bigint: Text,
    pub span: Span,
}
