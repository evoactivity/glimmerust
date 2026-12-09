//! Statements and declarations.

use super::{
    ClassDeclaration, Decorator, Directive, ExportDefaultDeclaration, ExportNamedDeclaration,
    Expression, GlimmerTemplate, ImportDeclaration, TsTypeAnnotation, Unconverted,
};
use crate::estree::values::{Span, Text};

/// A statement or a module declaration, as an item of a program or a block.
#[derive(Clone, Debug, PartialEq)]
pub enum Statement {
    Expression(Box<ExpressionStatement>),
    Directive(Box<Directive>),
    Variable(Box<VariableDeclaration>),
    Class(Box<ClassDeclaration>),
    Import(Box<ImportDeclaration>),
    ExportNamed(Box<ExportNamedDeclaration>),
    ExportDefault(Box<ExportDefaultDeclaration>),
    /// A template that is a whole statement. ember-estree gives the
    /// template in place of its expression statement.
    GlimmerTemplate(Box<GlimmerTemplate>),
    Unconverted(Box<Unconverted>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExpressionStatement {
    pub expression: Expression,
    /// typescript-estree gives every expression statement a `directive`,
    /// which is `null` unless it is a [Directive].
    #[cfg_attr(any(), transfer(ts))]
    pub directive: Option<Text>,
    pub span: Span,
}

/// A declaration that `export` can come before.
#[derive(Clone, Debug, PartialEq)]
pub enum Declaration {
    Variable(Box<VariableDeclaration>),
    Class(Box<ClassDeclaration>),
    Unconverted(Box<Unconverted>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct VariableDeclaration {
    /// `"var"`, `"let"`, `"const"`, `"using"` or `"await using"`.
    pub kind: Text,
    pub declarations: Vec<VariableDeclarator>,
    #[cfg_attr(any(), transfer(ts))]
    pub declare: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VariableDeclarator {
    pub id: Pattern,
    pub init: Option<Expression>,
    #[cfg_attr(any(), transfer(ts))]
    pub definite: bool,
    pub span: Span,
}

/// A binding target, such as the `id` of a variable declarator.
#[derive(Clone, Debug, PartialEq)]
pub enum Pattern {
    Identifier(Box<Identifier>),
    Unconverted(Box<Unconverted>),
}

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
