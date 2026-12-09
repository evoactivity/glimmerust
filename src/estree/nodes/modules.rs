//! Imports and exports.

use super::{
    Declaration, Expression, Identifier, Pattern, RecoveredExportSpecifier,
    RecoveredImportSpecifier, StringLiteral, Unconverted,
};
use crate::estree::values::{Span, Text};

#[derive(Clone, Debug, PartialEq)]
pub struct ImportDeclaration {
    pub specifiers: Vec<ImportDeclarationSpecifier>,
    pub source: StringLiteral,
    /// `"source"` or `"defer"` for an import phase, or `None`.
    pub phase: Option<Text>,
    pub attributes: Vec<ImportAttribute>,
    /// `"value"` or `"type"`.
    #[cfg_attr(any(), transfer(ts))]
    pub import_kind: Text,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ImportDeclarationSpecifier {
    Named(Box<ImportSpecifier>),
    Default(Box<ImportDefaultSpecifier>),
    Namespace(Box<ImportNamespaceSpecifier>),
    Recovered(Box<RecoveredImportSpecifier>),
    Unconverted(Box<Unconverted>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportSpecifier {
    pub imported: ModuleExportName,
    pub local: Identifier,
    #[cfg_attr(any(), transfer(ts))]
    pub import_kind: Text,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportDefaultSpecifier {
    pub local: Identifier,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportNamespaceSpecifier {
    pub local: Identifier,
    pub span: Span,
}

/// An entry of `with { type: "json" }`.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportAttribute {
    pub key: ModuleExportName,
    pub value: StringLiteral,
    pub span: Span,
}

/// A name in an import or export, which can be a string.
#[derive(Clone, Debug, PartialEq)]
pub enum ModuleExportName {
    Identifier(Box<Identifier>),
    String(Box<StringLiteral>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExportNamedDeclaration {
    pub declaration: Option<Declaration>,
    pub specifiers: Vec<AnyExportSpecifier>,
    pub source: Option<StringLiteral>,
    #[cfg_attr(any(), transfer(ts))]
    pub export_kind: Text,
    pub attributes: Vec<ImportAttribute>,
    pub span: Span,
}

/// An item of an export's `specifiers`.
#[derive(Clone, Debug, PartialEq)]
pub enum AnyExportSpecifier {
    Specifier(Box<ExportSpecifier>),
    Recovered(Box<RecoveredExportSpecifier>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExportSpecifier {
    pub local: ModuleExportName,
    pub exported: ModuleExportName,
    #[cfg_attr(any(), transfer(ts))]
    pub export_kind: Text,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExportDefaultDeclaration {
    pub declaration: ExportDefaultValue,
    #[cfg_attr(any(), transfer(ts))]
    pub export_kind: Text,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExportDefaultValue {
    /// A class, function or interface, whose `id` can be `None`.
    Declaration(Declaration),
    Expression(Expression),
}

/// `export * from "a"` or `export * as b from "a"`.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportAllDeclaration {
    pub exported: Option<ModuleExportName>,
    pub source: StringLiteral,
    pub attributes: Vec<ImportAttribute>,
    #[cfg_attr(any(), transfer(ts))]
    pub export_kind: Text,
    pub span: Span,
}

/// `export = a`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSExportAssignment"))]
pub struct TsExportAssignment {
    pub expression: Expression,
    pub span: Span,
}

/// `export as namespace a`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSNamespaceExportDeclaration"))]
pub struct TsNamespaceExportDeclaration {
    pub id: Identifier,
    pub span: Span,
}

/// `import a = require("b")` or `import a = b.c`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSImportEqualsDeclaration"))]
pub struct TsImportEqualsDeclaration {
    pub id: Pattern,
    pub module_reference: TsModuleReference,
    /// `"value"` or `"type"`.
    pub import_kind: Text,
    pub span: Span,
}

/// What `import a =` refers to.
#[derive(Clone, Debug, PartialEq)]
pub enum TsModuleReference {
    Identifier(Box<Identifier>),
    QualifiedName(Box<TsModuleQualifiedName>),
    External(Box<TsExternalModuleReference>),
}

/// `a.b` after `import x =`. The TS types family has its own struct for
/// qualified names in types.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSQualifiedName"))]
pub struct TsModuleQualifiedName {
    pub left: TsModuleEntityName,
    pub right: Identifier,
    pub span: Span,
}

/// The left side of a [TsModuleQualifiedName].
#[derive(Clone, Debug, PartialEq)]
pub enum TsModuleEntityName {
    Identifier(Box<Identifier>),
    QualifiedName(Box<TsModuleQualifiedName>),
}

/// `require("a")` after `import x =`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSExternalModuleReference"))]
pub struct TsExternalModuleReference {
    pub expression: StringLiteral,
    pub span: Span,
}
