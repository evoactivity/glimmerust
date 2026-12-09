//! Identifiers, binding patterns and assignment targets.

use super::{Decorator, RecoveredIdentifier, TsParameterProperty, TsTypeAnnotation, Unconverted};
use crate::estree::values::{Span, Text};

/// An identifier in any position: a binding, a reference or a property
/// name.
#[derive(Clone, Debug, PartialEq)]
pub struct Identifier {
    #[cfg_attr(any(), transfer(ts))]
    pub decorators: Vec<Decorator>,
    pub name: Text,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub type_annotation: Option<Box<TsTypeAnnotation>>,
    pub span: Span,
}

/// A binding target, such as the `id` of a variable declarator or a
/// function parameter.
#[derive(Clone, Debug, PartialEq)]
pub enum Pattern {
    Identifier(Box<Identifier>),
    // Patterns family: add variants here.
    // Classes family: add variants here.
    ParameterProperty(Box<TsParameterProperty>),
    Recovered(Box<RecoveredIdentifier>),
    Unconverted(Box<Unconverted>),
}

/// The target of an assignment, or the left side of `for (x in y)` and
/// `for (x of y)`.
#[derive(Clone, Debug, PartialEq)]
pub enum AssignmentTarget {
    // Patterns family: add variants here.
    Recovered(Box<RecoveredIdentifier>),
    Unconverted(Box<Unconverted>),
}
