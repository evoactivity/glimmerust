//! Imports and exports.

use super::{
    Declaration, Expression, Identifier, RecoveredExportSpecifier, RecoveredImportSpecifier,
    StringLiteral, Unconverted,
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
