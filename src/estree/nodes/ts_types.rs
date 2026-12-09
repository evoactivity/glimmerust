//! TypeScript types, type annotations, and type parameters and arguments.

use super::{Pattern, RecoveredTsSignature, RecoveredTsType, Unconverted};
use crate::estree::values::Span;

/// A type annotation, such as `: number`. Its span starts at the colon.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeAnnotation"))]
pub struct TsTypeAnnotation {
    pub type_annotation: TsType,
    pub span: Span,
}

/// A type.
#[derive(Clone, Debug, PartialEq)]
pub enum TsType {
    // TS types family: add variants here.
    Recovered(Box<RecoveredTsType>),
    Unconverted(Box<Unconverted>),
}

/// A member of an object type or an interface body, such as `a: T` or
/// `(): T`.
#[derive(Clone, Debug, PartialEq)]
pub enum TsSignature {
    // TS types family: add variants here.
    Recovered(Box<RecoveredTsSignature>),
    Unconverted(Box<Unconverted>),
}

/// The type parameters of a declaration, such as `<T extends U = V>`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeParameterDeclaration"))]
pub struct TsTypeParameterDeclaration {
    pub params: Vec<TsTypeParameter>,
    pub span: Span,
}

/// One type parameter. Its span takes in the `const`, `in` and `out`
/// modifiers before it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeParameter"))]
pub struct TsTypeParameter {
    pub name: Pattern,
    pub constraint: Option<TsType>,
    pub default: Option<TsType>,
    pub r#in: bool,
    pub out: bool,
    pub r#const: bool,
    pub span: Span,
}

/// The type arguments of a reference or a call, such as `<T, U>`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeParameterInstantiation"))]
pub struct TsTypeParameterInstantiation {
    pub params: Vec<TsType>,
    pub span: Span,
}
