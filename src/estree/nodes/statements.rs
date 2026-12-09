//! Statements and declarations.

use super::{
    ClassDeclaration, Directive, ExportDefaultDeclaration, ExportNamedDeclaration, Expression,
    GlimmerTemplate, ImportDeclaration, Pattern, RecoveredBlock, RecoveredStatement,
    TsBodilessModuleDeclaration, TsEnumDeclaration, TsInterfaceDeclaration, TsModuleDeclaration,
    TsTypeAliasDeclaration, Unconverted,
};
use crate::estree::values::{Span, Text};

/// A statement or a module declaration, as an item of a program or a block.
#[derive(Clone, Debug, PartialEq)]
pub enum Statement {
    Expression(Box<ExpressionStatement>),
    Directive(Box<Directive>),
    Declaration(Declaration),
    Import(Box<ImportDeclaration>),
    ExportNamed(Box<ExportNamedDeclaration>),
    ExportDefault(Box<ExportDefaultDeclaration>),
    /// A template that is a whole statement. ember-estree gives the
    /// template in place of its expression statement.
    GlimmerTemplate(Box<GlimmerTemplate>),
    // Statements family: add variants here.
    // Modules family: add variants here.
    Recovered(Box<RecoveredStatement>),
    RecoveredBlock(Box<RecoveredBlock>),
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

/// A declaration, which can be a statement or come after `export`.
#[derive(Clone, Debug, PartialEq)]
pub enum Declaration {
    Variable(Box<VariableDeclaration>),
    Class(Box<ClassDeclaration>),
    // Functions family: add variants here.
    // TS declarations family: add variants here.
    TsInterface(Box<TsInterfaceDeclaration>),
    TsTypeAlias(Box<TsTypeAliasDeclaration>),
    TsEnum(Box<TsEnumDeclaration>),
    TsModule(Box<TsModuleDeclaration>),
    TsBodilessModule(Box<TsBodilessModuleDeclaration>),
    // Modules family: add variants here.
    Recovered(Box<RecoveredStatement>),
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
