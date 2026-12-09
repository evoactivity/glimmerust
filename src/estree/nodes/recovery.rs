//! The nodes that stand in for a required child that Biome could not parse,
//! or for a bogus node. Each is the simplest node for its slot, with
//! `recovered` set to `"missing"` or `"bogus"`. Only `convert/recovery.rs`
//! builds them, and normal nodes have no `recovered` property.
//!
//! A missing child is empty, at the end of the token before it. A bogus
//! node's stand-in covers the bogus node's range.

use super::{Decorator, Expression, Statement, TsTypeAnnotation, TsTypeParameterInstantiation};
use crate::estree::values::{Span, Text};

/// An identifier with an empty name, for an expression, an assignment
/// target, a binding or a parameter.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "Identifier"))]
pub struct RecoveredIdentifier {
    #[cfg_attr(any(), transfer(ts))]
    pub decorators: Vec<Decorator>,
    pub name: Text,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub type_annotation: Option<Box<TsTypeAnnotation>>,
    pub recovered: Text,
    pub span: Span,
}

/// A statement, or a module item: an expression statement whose expression
/// is a [RecoveredIdentifier] with the same span.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "ExpressionStatement"))]
pub struct RecoveredStatement {
    pub expression: RecoveredIdentifier,
    #[cfg_attr(any(), transfer(ts))]
    pub directive: Option<Text>,
    pub recovered: Text,
    pub span: Span,
}

/// A bogus statement that holds templates, in a slot for one statement.
/// Its body is the templates.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "BlockStatement"))]
pub struct RecoveredBlock {
    pub body: Vec<Statement>,
    pub recovered: Text,
    pub span: Span,
}

/// A bogus expression that holds templates and more than one template's
/// text. Its expressions are the templates.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "SequenceExpression"))]
pub struct RecoveredSequence {
    pub expressions: Vec<Expression>,
    pub recovered: Text,
    pub span: Span,
}

/// An object member. Its argument is what a bogus expression over the same
/// range would give, so the templates in it are kept.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "SpreadElement"))]
pub struct RecoveredSpread {
    pub argument: Expression,
    pub recovered: Text,
    pub span: Span,
}

/// A class member: an empty static block.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "StaticBlock"))]
pub struct RecoveredClassElement {
    pub body: Vec<Statement>,
    pub recovered: Text,
    pub span: Span,
}

/// A type: a reference to a [RecoveredIdentifier].
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeReference"))]
pub struct RecoveredTsType {
    pub type_name: RecoveredIdentifier,
    pub type_arguments: Option<TsTypeParameterInstantiation>,
    pub recovered: Text,
    pub span: Span,
}

/// A member of an object type or an interface: a property signature whose
/// key is a [RecoveredIdentifier].
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSPropertySignature"))]
pub struct RecoveredTsSignature {
    pub computed: bool,
    pub optional: bool,
    pub readonly: bool,
    pub key: RecoveredIdentifier,
    pub type_annotation: Option<TsTypeAnnotation>,
    pub accessibility: Option<Text>,
    pub r#static: bool,
    pub recovered: Text,
    pub span: Span,
}

/// An import specifier whose names are a [RecoveredIdentifier].
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "ImportSpecifier"))]
pub struct RecoveredImportSpecifier {
    pub imported: RecoveredIdentifier,
    pub local: RecoveredIdentifier,
    #[cfg_attr(any(), transfer(ts))]
    pub import_kind: Text,
    pub recovered: Text,
    pub span: Span,
}

/// An export specifier whose names are a [RecoveredIdentifier].
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "ExportSpecifier"))]
pub struct RecoveredExportSpecifier {
    pub local: RecoveredIdentifier,
    pub exported: RecoveredIdentifier,
    #[cfg_attr(any(), transfer(ts))]
    pub export_kind: Text,
    pub recovered: Text,
    pub span: Span,
}
