//! Statements and declarations.

use super::{
    AssignmentTarget, ClassDeclaration, Directive, ExportAllDeclaration, ExportDefaultDeclaration,
    ExportNamedDeclaration, Expression, FunctionDeclaration, GlimmerTemplate, Identifier,
    ImportDeclaration, Pattern, RecoveredBlock, RecoveredStatement, TsBodilessModuleDeclaration,
    TsDeclareFunction, TsEnumDeclaration, TsExportAssignment, TsImportEqualsDeclaration,
    TsInterfaceDeclaration, TsModuleDeclaration, TsNamespaceExportDeclaration,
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
    Block(Box<BlockStatement>),
    If(Box<IfStatement>),
    For(Box<ForStatement>),
    ForIn(Box<ForInStatement>),
    ForOf(Box<ForOfStatement>),
    While(Box<WhileStatement>),
    DoWhile(Box<DoWhileStatement>),
    Switch(Box<SwitchStatement>),
    Try(Box<TryStatement>),
    Throw(Box<ThrowStatement>),
    Return(Box<ReturnStatement>),
    Break(Box<BreakStatement>),
    Continue(Box<ContinueStatement>),
    Labeled(Box<LabeledStatement>),
    Empty(Box<EmptyStatement>),
    Debugger(Box<DebuggerStatement>),
    With(Box<WithStatement>),
    // Modules family: add variants here.
    ExportAll(Box<ExportAllDeclaration>),
    TsExportAssignment(Box<TsExportAssignment>),
    TsNamespaceExport(Box<TsNamespaceExportDeclaration>),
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
    Function(Box<FunctionDeclaration>),
    TsDeclareFunction(Box<TsDeclareFunction>),
    // TS declarations family: add variants here.
    TsInterface(Box<TsInterfaceDeclaration>),
    TsTypeAlias(Box<TsTypeAliasDeclaration>),
    TsEnum(Box<TsEnumDeclaration>),
    TsModule(Box<TsModuleDeclaration>),
    TsBodilessModule(Box<TsBodilessModuleDeclaration>),
    // Modules family: add variants here.
    TsImportEquals(Box<TsImportEqualsDeclaration>),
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

#[derive(Clone, Debug, PartialEq)]
pub struct BlockStatement {
    pub body: Vec<Statement>,
    pub span: Span,
}

/// A slot that holds a block, such as the body of a `try` or a `catch`.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Block(Box<BlockStatement>),
    Recovered(Box<RecoveredBlock>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct IfStatement {
    pub test: Expression,
    pub consequent: Statement,
    pub alternate: Option<Statement>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ForStatement {
    pub init: Option<ForInit>,
    pub test: Option<Expression>,
    pub update: Option<Expression>,
    pub body: Statement,
    pub span: Span,
}

/// The first part of `for (;;)`.
#[derive(Clone, Debug, PartialEq)]
pub enum ForInit {
    Variable(Box<VariableDeclaration>),
    Expression(Expression),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ForInStatement {
    pub left: ForLeft,
    pub right: Expression,
    pub body: Statement,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ForOfStatement {
    pub r#await: bool,
    pub left: ForLeft,
    pub right: Expression,
    pub body: Statement,
    pub span: Span,
}

/// The left side of `for (x in y)` or `for (x of y)`.
#[derive(Clone, Debug, PartialEq)]
pub enum ForLeft {
    Variable(Box<VariableDeclaration>),
    Target(AssignmentTarget),
}

#[derive(Clone, Debug, PartialEq)]
pub struct WhileStatement {
    pub test: Expression,
    pub body: Statement,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DoWhileStatement {
    pub body: Statement,
    pub test: Expression,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SwitchStatement {
    pub discriminant: Expression,
    pub cases: Vec<SwitchCase>,
    pub span: Span,
}

/// A `case` clause, or the `default` clause, whose `test` is `None`.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchCase {
    pub test: Option<Expression>,
    pub consequent: Vec<Statement>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TryStatement {
    pub block: Block,
    pub handler: Option<CatchClause>,
    pub finalizer: Option<Block>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CatchClause {
    pub param: Option<Pattern>,
    pub body: Block,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThrowStatement {
    pub argument: Expression,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReturnStatement {
    pub argument: Option<Expression>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BreakStatement {
    pub label: Option<Identifier>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContinueStatement {
    pub label: Option<Identifier>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LabeledStatement {
    pub label: Identifier,
    pub body: Statement,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EmptyStatement {
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DebuggerStatement {
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WithStatement {
    pub object: Expression,
    pub body: Statement,
    /// `"bogus"` for a statement rebuilt from a bogus statement's children.
    #[cfg_attr(any(), transfer(assign_if_some))]
    pub recovered: Option<Text>,
    pub span: Span,
}
