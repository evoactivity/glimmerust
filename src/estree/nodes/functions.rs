//! Functions, arrow functions and their bodies. The parameters are
//! [Pattern]s, in `patterns.rs`.
//!
//! oxc gives every kind of function the same properties, so the structs
//! here differ only in their `type` and in which properties can be `None`.

use super::{
    Expression, Identifier, Pattern, RecoveredBlock, Statement, TsTypeAnnotation,
    TsTypeParameterDeclaration,
};
use crate::estree::values::Span;

/// `function f() {}` as a statement, or the function of
/// `export default function () {}`, whose `id` can be `None`.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionDeclaration {
    pub id: Option<Identifier>,
    pub generator: bool,
    pub r#async: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub declare: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub type_parameters: Option<TsTypeParameterDeclaration>,
    pub params: Vec<Pattern>,
    #[cfg_attr(any(), transfer(ts))]
    pub return_type: Option<Box<TsTypeAnnotation>>,
    pub body: FunctionBodySlot,
    /// Always false.
    pub expression: bool,
    pub span: Span,
}

/// `function () {}` as an expression, and the value of a method, getter,
/// setter or constructor.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionExpression {
    pub id: Option<Identifier>,
    pub generator: bool,
    pub r#async: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub declare: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub type_parameters: Option<TsTypeParameterDeclaration>,
    pub params: Vec<Pattern>,
    #[cfg_attr(any(), transfer(ts))]
    pub return_type: Option<Box<TsTypeAnnotation>>,
    pub body: FunctionBodySlot,
    /// Always false.
    pub expression: bool,
    pub span: Span,
}

/// `declare function f(): void;`, or an overload, which has no body.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSDeclareFunction"))]
pub struct TsDeclareFunction {
    pub id: Option<Identifier>,
    pub generator: bool,
    pub r#async: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub declare: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub type_parameters: Option<TsTypeParameterDeclaration>,
    pub params: Vec<Pattern>,
    #[cfg_attr(any(), transfer(ts))]
    pub return_type: Option<Box<TsTypeAnnotation>>,
    /// Always `None`.
    pub body: Option<FunctionBody>,
    /// Always false.
    pub expression: bool,
    pub span: Span,
}

/// The value of a method with no body, such as an abstract method or an
/// overload.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSEmptyBodyFunctionExpression"))]
pub struct TsEmptyBodyFunctionExpression {
    pub id: Option<Identifier>,
    pub generator: bool,
    pub r#async: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub declare: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub type_parameters: Option<TsTypeParameterDeclaration>,
    pub params: Vec<Pattern>,
    #[cfg_attr(any(), transfer(ts))]
    pub return_type: Option<Box<TsTypeAnnotation>>,
    /// Always `None`.
    pub body: Option<FunctionBody>,
    /// Always false.
    pub expression: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArrowFunctionExpression {
    /// Whether the body is an expression rather than a block.
    pub expression: bool,
    pub r#async: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub type_parameters: Option<TsTypeParameterDeclaration>,
    pub params: Vec<Pattern>,
    #[cfg_attr(any(), transfer(ts))]
    pub return_type: Option<Box<TsTypeAnnotation>>,
    pub body: ArrowFunctionBody,
    /// Always `None`.
    pub id: Option<Identifier>,
    /// Always false.
    pub generator: bool,
    pub span: Span,
}

/// An arrow function's block or expression. A missing body is an
/// expression's stand-in.
#[derive(Clone, Debug, PartialEq)]
pub enum ArrowFunctionBody {
    Block(Box<FunctionBody>),
    Expression(Expression),
}

/// The body of a function, or the stand-in for one that Biome could not
/// parse.
#[derive(Clone, Debug, PartialEq)]
pub enum FunctionBodySlot {
    Body(Box<FunctionBody>),
    Recovered(Box<RecoveredBlock>),
}

/// A function's `{ ... }`, with its directives first.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "BlockStatement"))]
pub struct FunctionBody {
    pub body: Vec<Statement>,
    pub span: Span,
}
