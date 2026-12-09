//! Classes.

use super::{Expression, GlimmerTemplate, Identifier, TsPlaceholder, Unconverted};
use crate::estree::values::Span;

/// A class declaration, or the class of `export default class {}`, whose
/// `id` can be `None`.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassDeclaration {
    pub decorators: Vec<Decorator>,
    pub id: Option<Identifier>,
    #[cfg_attr(any(), transfer(ts))]
    pub type_parameters: Option<TsPlaceholder>,
    pub super_class: Option<Expression>,
    #[cfg_attr(any(), transfer(ts))]
    pub super_type_arguments: Option<TsPlaceholder>,
    #[cfg_attr(any(), transfer(ts))]
    pub implements: Vec<TsPlaceholder>,
    pub body: ClassBody,
    #[cfg_attr(any(), transfer(ts))]
    pub r#abstract: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub declare: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClassBody {
    pub body: Vec<ClassElement>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClassElement {
    /// A template in a class body, which ember-estree gives in place of the
    /// static block it used to stand for it.
    GlimmerTemplate(Box<GlimmerTemplate>),
    Unconverted(Box<Unconverted>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Decorator {
    pub expression: Expression,
    pub span: Span,
}
