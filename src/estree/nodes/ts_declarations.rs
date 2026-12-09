//! TypeScript declarations: interfaces, type aliases, enums and modules.

use super::{
    Expression, Pattern, Statement, StringLiteral, TsHeritageName, TsSignature, TsType,
    TsTypeParameterDeclaration, TsTypeParameterInstantiation,
};
use crate::estree::values::{Span, Text};

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSInterfaceDeclaration"))]
pub struct TsInterfaceDeclaration {
    pub id: Pattern,
    pub type_parameters: Option<TsTypeParameterDeclaration>,
    pub extends: Vec<TsInterfaceHeritage>,
    pub body: TsInterfaceBody,
    pub declare: bool,
    pub span: Span,
}

/// An item of an interface's `extends`, such as `A.B<T>`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSInterfaceHeritage"))]
pub struct TsInterfaceHeritage {
    pub expression: TsHeritageName,
    pub type_arguments: Option<TsTypeParameterInstantiation>,
    pub span: Span,
}

/// The members of an interface. Its span runs from `{` to `}`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSInterfaceBody"))]
pub struct TsInterfaceBody {
    pub body: Vec<TsSignature>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeAliasDeclaration"))]
pub struct TsTypeAliasDeclaration {
    pub id: Pattern,
    pub type_parameters: Option<TsTypeParameterDeclaration>,
    pub type_annotation: TsType,
    pub declare: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSEnumDeclaration"))]
pub struct TsEnumDeclaration {
    pub id: Pattern,
    pub body: TsEnumBody,
    pub r#const: bool,
    pub declare: bool,
    pub span: Span,
}

/// The members of an enum. Its span runs from `{` to `}`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSEnumBody"))]
pub struct TsEnumBody {
    pub members: Vec<TsEnumMember>,
    pub span: Span,
}

/// An enum member. `id` is an identifier, a string, or the expression of a
/// computed name such as `` [`a`] ``.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSEnumMember"))]
pub struct TsEnumMember {
    pub id: Expression,
    pub initializer: Option<Expression>,
    pub computed: bool,
    pub span: Span,
}

/// `namespace a.b { }`, `module a { }`, `module "a" { }` or `global { }`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSModuleDeclaration"))]
pub struct TsModuleDeclaration {
    pub id: TsModuleName,
    pub body: TsModuleBlock,
    /// `"namespace"`, `"module"` or `"global"`.
    pub kind: Text,
    pub declare: bool,
    pub global: bool,
    pub span: Span,
}

/// `declare module "a";`, which oxc gives with no `body` property.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSModuleDeclaration"))]
pub struct TsBodilessModuleDeclaration {
    pub id: TsModuleName,
    pub kind: Text,
    pub declare: bool,
    pub global: bool,
    pub span: Span,
}

/// The name of a module: an identifier, a string, or a qualified name such
/// as `a.b`.
#[derive(Clone, Debug, PartialEq)]
pub enum TsModuleName {
    Name(Pattern),
    String(Box<StringLiteral>),
    Qualified(Box<TsQualifiedModuleName>),
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSQualifiedName"))]
pub struct TsQualifiedModuleName {
    pub left: TsModuleName,
    pub right: Pattern,
    pub span: Span,
}

/// The body of a module. Its span runs from `{` to `}`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSModuleBlock"))]
pub struct TsModuleBlock {
    pub body: Vec<Statement>,
    /// `"missing"` for the empty stand-in of a body that Biome could not
    /// parse.
    #[cfg_attr(any(), transfer(assign_if_some))]
    pub recovered: Option<Text>,
    pub span: Span,
}
