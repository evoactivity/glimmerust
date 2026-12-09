//! Classes, their members, and constructor parameters with modifiers.

use super::{
    Expression, GlimmerTemplate, Identifier, Pattern, RecoveredClassElement, Statement,
    TsTypeAnnotation, TsTypeParameterDeclaration, TsTypeParameterInstantiation, Unconverted,
};
use crate::estree::values::{Span, Text};

/// A class declaration, or the class of `export default class {}`, whose
/// `id` can be `None`.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassDeclaration {
    pub decorators: Vec<Decorator>,
    pub id: Option<Identifier>,
    #[cfg_attr(any(), transfer(ts))]
    pub type_parameters: Option<TsTypeParameterDeclaration>,
    pub super_class: Option<Expression>,
    #[cfg_attr(any(), transfer(ts))]
    pub super_type_arguments: Option<TsTypeParameterInstantiation>,
    #[cfg_attr(any(), transfer(ts))]
    pub implements: Vec<TsClassImplements>,
    pub body: ClassBody,
    #[cfg_attr(any(), transfer(ts))]
    pub r#abstract: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub declare: bool,
    pub span: Span,
}

/// A class expression, with the same properties as [ClassDeclaration].
#[derive(Clone, Debug, PartialEq)]
pub struct ClassExpression {
    pub decorators: Vec<Decorator>,
    pub id: Option<Identifier>,
    #[cfg_attr(any(), transfer(ts))]
    pub type_parameters: Option<TsTypeParameterDeclaration>,
    pub super_class: Option<Expression>,
    #[cfg_attr(any(), transfer(ts))]
    pub super_type_arguments: Option<TsTypeParameterInstantiation>,
    #[cfg_attr(any(), transfer(ts))]
    pub implements: Vec<TsClassImplements>,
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
    // Classes family: add variants here.
    Method(Box<MethodDefinition>),
    AbstractMethod(Box<TsAbstractMethodDefinition>),
    Property(Box<PropertyDefinition>),
    AbstractProperty(Box<TsAbstractPropertyDefinition>),
    Accessor(Box<AccessorProperty>),
    AbstractAccessor(Box<TsAbstractAccessorProperty>),
    StaticBlock(Box<StaticBlock>),
    IndexSignature(Box<TsClassIndexSignature>),
    Recovered(Box<RecoveredClassElement>),
    Unconverted(Box<Unconverted>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Decorator {
    pub expression: Expression,
    pub span: Span,
}

/// A method, getter, setter or constructor.
#[derive(Clone, Debug, PartialEq)]
pub struct MethodDefinition {
    pub decorators: Vec<Decorator>,
    pub key: Expression,
    pub value: Expression,
    /// `"method"`, `"get"`, `"set"` or `"constructor"`.
    pub kind: Text,
    pub computed: bool,
    pub r#static: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub r#override: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub accessibility: Option<Text>,
    /// `"bogus"` for a member rebuilt from a bogus member's children.
    #[cfg_attr(any(), transfer(assign_if_some))]
    pub recovered: Option<Text>,
    pub span: Span,
}

/// An abstract method, with the same properties as [MethodDefinition].
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSAbstractMethodDefinition"))]
pub struct TsAbstractMethodDefinition {
    pub decorators: Vec<Decorator>,
    pub key: Expression,
    pub value: Expression,
    pub kind: Text,
    pub computed: bool,
    pub r#static: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub r#override: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub accessibility: Option<Text>,
    #[cfg_attr(any(), transfer(assign_if_some))]
    pub recovered: Option<Text>,
    pub span: Span,
}

/// A field.
#[derive(Clone, Debug, PartialEq)]
pub struct PropertyDefinition {
    pub decorators: Vec<Decorator>,
    pub key: Expression,
    #[cfg_attr(any(), transfer(ts))]
    pub type_annotation: Option<TsTypeAnnotation>,
    pub value: Option<Expression>,
    pub computed: bool,
    pub r#static: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub declare: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub r#override: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub definite: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub readonly: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub accessibility: Option<Text>,
    /// `"bogus"` for a field rebuilt from a bogus member's children.
    #[cfg_attr(any(), transfer(assign_if_some))]
    pub recovered: Option<Text>,
    pub span: Span,
}

/// An abstract field, with the same properties as [PropertyDefinition].
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSAbstractPropertyDefinition"))]
pub struct TsAbstractPropertyDefinition {
    pub decorators: Vec<Decorator>,
    pub key: Expression,
    #[cfg_attr(any(), transfer(ts))]
    pub type_annotation: Option<TsTypeAnnotation>,
    pub value: Option<Expression>,
    pub computed: bool,
    pub r#static: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub declare: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub r#override: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub definite: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub readonly: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub accessibility: Option<Text>,
    #[cfg_attr(any(), transfer(assign_if_some))]
    pub recovered: Option<Text>,
    pub span: Span,
}

/// A field with the `accessor` modifier.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessorProperty {
    pub decorators: Vec<Decorator>,
    pub key: Expression,
    #[cfg_attr(any(), transfer(ts))]
    pub type_annotation: Option<TsTypeAnnotation>,
    pub value: Option<Expression>,
    pub computed: bool,
    pub r#static: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub r#override: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub definite: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub accessibility: Option<Text>,
    #[cfg_attr(any(), transfer(ts))]
    pub declare: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub readonly: bool,
    /// `"bogus"` for a field rebuilt from a bogus member's children.
    #[cfg_attr(any(), transfer(assign_if_some))]
    pub recovered: Option<Text>,
    pub span: Span,
}

/// An abstract `accessor` field, with the same properties as
/// [AccessorProperty].
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSAbstractAccessorProperty"))]
pub struct TsAbstractAccessorProperty {
    pub decorators: Vec<Decorator>,
    pub key: Expression,
    #[cfg_attr(any(), transfer(ts))]
    pub type_annotation: Option<TsTypeAnnotation>,
    pub value: Option<Expression>,
    pub computed: bool,
    pub r#static: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub r#override: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub definite: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub accessibility: Option<Text>,
    #[cfg_attr(any(), transfer(ts))]
    pub declare: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub readonly: bool,
    #[cfg_attr(any(), transfer(assign_if_some))]
    pub recovered: Option<Text>,
    pub span: Span,
}

/// `static { }`.
#[derive(Clone, Debug, PartialEq)]
pub struct StaticBlock {
    pub body: Vec<Statement>,
    pub span: Span,
}

/// An index signature in a class body, such as `[key: string]: T`. Each
/// parameter's span covers its type annotation.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSIndexSignature"))]
pub struct TsClassIndexSignature {
    pub parameters: Vec<Pattern>,
    pub type_annotation: TsTypeAnnotation,
    pub readonly: bool,
    pub r#static: bool,
    /// Always `None`, as TypeScript allows no accessibility here.
    pub accessibility: Option<Text>,
    pub span: Span,
}

/// A private member name such as `#a`, whose `name` leaves out the `#`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "PrivateIdentifier"))]
pub struct ClassPrivateName {
    pub name: Text,
    pub span: Span,
}

/// A constructor parameter with a modifier, such as `private a: T`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSParameterProperty"))]
pub struct TsParameterProperty {
    pub accessibility: Option<Text>,
    pub decorators: Vec<Decorator>,
    pub r#override: bool,
    pub parameter: Pattern,
    pub readonly: bool,
    /// Always `false`.
    pub r#static: bool,
    pub span: Span,
}

/// An item of `implements`, such as `A.B<T>`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSClassImplements"))]
pub struct TsClassImplements {
    pub expression: TsHeritageName,
    pub type_arguments: Option<TsTypeParameterInstantiation>,
    pub span: Span,
}

/// The name in an `implements` or interface `extends` item: an identifier,
/// or a member expression for a qualified name such as `A.B`.
#[derive(Clone, Debug, PartialEq)]
pub enum TsHeritageName {
    Name(Expression),
    Member(Box<HeritageMemberExpression>),
}

/// A qualified name such as `A.B` in an `implements` or `extends` item.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "MemberExpression"))]
pub struct HeritageMemberExpression {
    pub object: TsHeritageName,
    pub property: Expression,
    /// Always `false`.
    pub optional: bool,
    /// Always `false`.
    pub computed: bool,
    pub span: Span,
}
