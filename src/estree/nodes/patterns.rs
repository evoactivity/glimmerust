//! Identifiers, binding patterns and assignment targets.

use super::{
    Decorator, Expression, RecoveredIdentifier, TsParameterProperty, TsType, TsTypeAnnotation,
    Unconverted,
};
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
    Object(Box<ObjectPattern>),
    Array(Box<ArrayPattern>),
    Rest(Box<RestElement>),
    Assignment(Box<AssignmentPattern>),
    // Classes family: add variants here.
    ParameterProperty(Box<TsParameterProperty>),
    Recovered(Box<RecoveredIdentifier>),
    Unconverted(Box<Unconverted>),
}

/// `{ a, b: c, ...d }` as a binding. A parameter's decorators, `?` and type
/// annotation go on the pattern, whose span then covers them.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectPattern {
    #[cfg_attr(any(), transfer(ts))]
    pub decorators: Vec<Decorator>,
    pub properties: Vec<BindingPatternMember>,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub type_annotation: Option<Box<TsTypeAnnotation>>,
    pub span: Span,
}

/// An item of an object binding pattern's `properties`.
#[derive(Clone, Debug, PartialEq)]
pub enum BindingPatternMember {
    Property(Box<BindingProperty>),
    Rest(Box<RestElement>),
    Recovered(Box<RecoveredRestElement>),
    Unconverted(Box<Unconverted>),
}

/// `a`, `a = 1` or `a: b` in an object binding pattern.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "Property"))]
pub struct BindingProperty {
    /// Always `"init"`.
    pub kind: Text,
    pub key: Expression,
    pub value: Pattern,
    pub method: bool,
    pub shorthand: bool,
    pub computed: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    pub span: Span,
}

/// `[a, , b = 1, ...c]` as a binding. A hole is `None`.
#[derive(Clone, Debug, PartialEq)]
pub struct ArrayPattern {
    #[cfg_attr(any(), transfer(ts))]
    pub decorators: Vec<Decorator>,
    pub elements: Vec<Option<Pattern>>,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub type_annotation: Option<Box<TsTypeAnnotation>>,
    pub span: Span,
}

/// `...a` in a binding pattern or a parameter list. A rest parameter's type
/// annotation goes here, not on the argument.
#[derive(Clone, Debug, PartialEq)]
pub struct RestElement {
    #[cfg_attr(any(), transfer(ts))]
    pub decorators: Vec<Decorator>,
    pub argument: Pattern,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub type_annotation: Option<Box<TsTypeAnnotation>>,
    /// Always `None`.
    #[cfg_attr(any(), transfer(ts))]
    pub value: Option<Expression>,
    pub span: Span,
}

/// A binding with a default, `a = 1`. A parameter's decorators and `?` go
/// here, and its type annotation on `left`.
#[derive(Clone, Debug, PartialEq)]
pub struct AssignmentPattern {
    #[cfg_attr(any(), transfer(ts))]
    pub decorators: Vec<Decorator>,
    pub left: Pattern,
    pub right: Expression,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub type_annotation: Option<Box<TsTypeAnnotation>>,
    pub span: Span,
}

/// The stand-in for a member of an object pattern that Biome could not
/// parse: a rest element whose argument is a [RecoveredIdentifier].
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "RestElement"))]
pub struct RecoveredRestElement {
    #[cfg_attr(any(), transfer(ts))]
    pub decorators: Vec<Decorator>,
    pub argument: RecoveredIdentifier,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub type_annotation: Option<Box<TsTypeAnnotation>>,
    #[cfg_attr(any(), transfer(ts))]
    pub value: Option<Expression>,
    pub recovered: Text,
    pub span: Span,
}

/// The target of an assignment, or the left side of `for (x in y)` and
/// `for (x of y)`. Parentheses around a target are left out, as oxc does.
#[derive(Clone, Debug, PartialEq)]
pub enum AssignmentTarget {
    // Patterns family: add variants here.
    Identifier(Box<Identifier>),
    StaticMember(Box<StaticMemberAssignment>),
    ComputedMember(Box<ComputedMemberAssignment>),
    Object(Box<ObjectAssignmentPattern>),
    Array(Box<ArrayAssignmentPattern>),
    Rest(Box<AssignmentRestElement>),
    Default(Box<AssignmentTargetWithDefault>),
    TsAs(Box<TsAsAssignment>),
    TsSatisfies(Box<TsSatisfiesAssignment>),
    TsNonNull(Box<TsNonNullAssignment>),
    TsTypeAssertion(Box<TsTypeAssertionAssignment>),
    Recovered(Box<RecoveredIdentifier>),
    Unconverted(Box<Unconverted>),
}

/// `a.b` or `a.#b` as an assignment target.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "MemberExpression"))]
pub struct StaticMemberAssignment {
    pub object: Expression,
    pub property: AssignmentMemberName,
    pub optional: bool,
    pub computed: bool,
    pub span: Span,
}

/// The property of a [StaticMemberAssignment].
#[derive(Clone, Debug, PartialEq)]
pub enum AssignmentMemberName {
    Identifier(Box<Identifier>),
    Private(Box<AssignmentPrivateName>),
    Recovered(Box<RecoveredIdentifier>),
    Unconverted(Box<Unconverted>),
}

/// `#b` in `a.#b = 1`. Its name has no `#`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "PrivateIdentifier"))]
pub struct AssignmentPrivateName {
    pub name: Text,
    pub span: Span,
}

/// `a[b]` as an assignment target.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "MemberExpression"))]
pub struct ComputedMemberAssignment {
    pub object: Expression,
    pub property: Expression,
    pub optional: bool,
    pub computed: bool,
    pub span: Span,
}

/// `{ a, b: c, ...d }` as an assignment target.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "ObjectPattern"))]
pub struct ObjectAssignmentPattern {
    #[cfg_attr(any(), transfer(ts))]
    pub decorators: Vec<Decorator>,
    pub properties: Vec<AssignmentPatternMember>,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub type_annotation: Option<Box<TsTypeAnnotation>>,
    pub span: Span,
}

/// An item of an object assignment pattern's `properties`.
#[derive(Clone, Debug, PartialEq)]
pub enum AssignmentPatternMember {
    Property(Box<AssignmentTargetProperty>),
    Rest(Box<AssignmentRestElement>),
    Recovered(Box<RecoveredRestElement>),
}

/// `a`, `a = 1` or `a: b` in an object assignment pattern.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "Property"))]
pub struct AssignmentTargetProperty {
    /// Always `"init"`.
    pub kind: Text,
    pub key: Expression,
    pub value: AssignmentTarget,
    pub method: bool,
    pub shorthand: bool,
    pub computed: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    pub span: Span,
}

/// `[a, , b = 1, ...c]` as an assignment target. A hole is `None`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "ArrayPattern"))]
pub struct ArrayAssignmentPattern {
    #[cfg_attr(any(), transfer(ts))]
    pub decorators: Vec<Decorator>,
    pub elements: Vec<Option<AssignmentTarget>>,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub type_annotation: Option<Box<TsTypeAnnotation>>,
    pub span: Span,
}

/// `...a` in an assignment pattern.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "RestElement"))]
pub struct AssignmentRestElement {
    #[cfg_attr(any(), transfer(ts))]
    pub decorators: Vec<Decorator>,
    pub argument: AssignmentTarget,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub type_annotation: Option<Box<TsTypeAnnotation>>,
    /// Always `None`.
    #[cfg_attr(any(), transfer(ts))]
    pub value: Option<Expression>,
    pub span: Span,
}

/// A target with a default, `a = 1`, in an assignment pattern.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "AssignmentPattern"))]
pub struct AssignmentTargetWithDefault {
    #[cfg_attr(any(), transfer(ts))]
    pub decorators: Vec<Decorator>,
    pub left: AssignmentTarget,
    pub right: Expression,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub type_annotation: Option<Box<TsTypeAnnotation>>,
    pub span: Span,
}

/// `a as T` as an assignment target.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSAsExpression"))]
pub struct TsAsAssignment {
    pub expression: AssignmentTarget,
    pub type_annotation: TsType,
    pub span: Span,
}

/// `a satisfies T` as an assignment target.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSSatisfiesExpression"))]
pub struct TsSatisfiesAssignment {
    pub expression: AssignmentTarget,
    pub type_annotation: TsType,
    pub span: Span,
}

/// `a!` as an assignment target.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSNonNullExpression"))]
pub struct TsNonNullAssignment {
    pub expression: AssignmentTarget,
    pub span: Span,
}

/// `<T>a` as an assignment target.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeAssertion"))]
pub struct TsTypeAssertionAssignment {
    pub type_annotation: TsType,
    pub expression: AssignmentTarget,
    pub span: Span,
}
