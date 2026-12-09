//! Statements, variable declarations and the lists of statements.

use biome_js_syntax::{
    AnyJsModuleItem, AnyJsStatement, AnyTsVariableAnnotation, JsDirectiveList,
    JsExpressionStatement, JsModuleItemList, JsStatementList, JsSyntaxNode, JsVariableDeclaration,
    JsVariableDeclarator,
};
use biome_rowan::{AstNode, AstNodeList, AstSeparatedList};

use super::Converter;
use crate::estree::nodes::*;
use crate::estree::values::{Span, Text};

/// Whether an item is an import or an export, which makes the file a module.
pub(super) fn is_module_declaration(item: &AnyJsModuleItem) -> bool {
    matches!(
        item,
        AnyJsModuleItem::JsImport(_) | AnyJsModuleItem::JsExport(_)
    )
}

impl Converter<'_> {
    pub(super) fn convert_directives(&self, directives: JsDirectiveList) -> Vec<Statement> {
        let mut statements = Vec::new();
        for directive in directives.iter() {
            let Ok(token) = directive.value_token() else {
                statements.push(self.missing(directive.syntax(), 0));
                continue;
            };
            let expression = self.make_string_literal(&token);
            let raw = self.token_span(&token);
            let inner = Span {
                start: raw.start + 1,
                end: raw.end.saturating_sub(1).max(raw.start + 1),
            };
            statements.push(Statement::Directive(Box::new(Directive {
                expression,
                directive: Text::Source(inner),
                span: self.span(directive.syntax()),
            })));
        }
        statements
    }

    /// The statements of a list. A bogus statement gives the templates it
    /// holds, then its stand-in.
    pub(super) fn convert_statements(&self, list: &JsStatementList) -> Vec<Statement> {
        let mut statements = Vec::new();
        for statement in list.iter() {
            match &statement {
                AnyJsStatement::JsBogusStatement(bogus) => {
                    self.push_bogus_statements(bogus.syntax(), &mut statements)
                }
                statement => statements.push(self.convert_statement(statement)),
            }
        }
        statements
    }

    /// The items of a module, as [Converter::convert_statements] gives them.
    pub(super) fn convert_module_items(&self, list: &JsModuleItemList) -> Vec<Statement> {
        let mut statements = Vec::new();
        for item in list.iter() {
            match &item {
                AnyJsModuleItem::AnyJsStatement(AnyJsStatement::JsBogusStatement(bogus)) => {
                    self.push_bogus_statements(bogus.syntax(), &mut statements)
                }
                item => statements.push(self.convert_module_item(item)),
            }
        }
        statements
    }

    pub(super) fn convert_module_item(&self, item: &AnyJsModuleItem) -> Statement {
        match item {
            AnyJsModuleItem::AnyJsStatement(statement) => self.convert_statement(statement),
            AnyJsModuleItem::JsImport(import) => self.convert_import(import),
            AnyJsModuleItem::JsExport(export) => self.convert_export(export),
        }
    }

    /// Converts a statement in a slot for one statement, such as the body
    /// of an `if`.
    pub(super) fn convert_statement(&self, statement: &AnyJsStatement) -> Statement {
        match statement {
            AnyJsStatement::JsExpressionStatement(statement) => {
                self.convert_expression_statement(statement)
            }
            AnyJsStatement::JsVariableStatement(statement) => self.convert_required(
                statement.declaration(),
                statement.syntax(),
                0,
                |declaration| {
                    Statement::Declaration(Declaration::Variable(Box::new(
                        self.convert_variable_declaration(declaration, statement.syntax()),
                    )))
                },
            ),
            AnyJsStatement::JsBogusStatement(bogus) => self.bogus(bogus.syntax()),
            // Statements family.
            AnyJsStatement::JsBlockStatement(_)
            | AnyJsStatement::JsBreakStatement(_)
            | AnyJsStatement::JsContinueStatement(_)
            | AnyJsStatement::JsDebuggerStatement(_)
            | AnyJsStatement::JsDoWhileStatement(_)
            | AnyJsStatement::JsEmptyStatement(_)
            | AnyJsStatement::JsForInStatement(_)
            | AnyJsStatement::JsForOfStatement(_)
            | AnyJsStatement::JsForStatement(_)
            | AnyJsStatement::JsIfStatement(_)
            | AnyJsStatement::JsLabeledStatement(_)
            | AnyJsStatement::JsReturnStatement(_)
            | AnyJsStatement::JsSwitchStatement(_)
            | AnyJsStatement::JsThrowStatement(_)
            | AnyJsStatement::JsTryFinallyStatement(_)
            | AnyJsStatement::JsTryStatement(_)
            | AnyJsStatement::JsWhileStatement(_)
            | AnyJsStatement::JsWithStatement(_) => {
                Statement::Unconverted(self.unconverted(statement.syntax()))
            }
            // Classes family.
            AnyJsStatement::JsClassDeclaration(class) => Statement::Declaration(
                Declaration::Class(Box::new(self.convert_class_declaration(class))),
            ),
            // Functions family.
            AnyJsStatement::JsFunctionDeclaration(function) => {
                Statement::Declaration(self.convert_function_declaration(function))
            }
            AnyJsStatement::TsDeclareFunctionDeclaration(function) => {
                Statement::Declaration(self.convert_declare_function(function))
            }
            // TS declarations family.
            AnyJsStatement::TsDeclareStatement(statement) => {
                Statement::Declaration(self.convert_declare_statement(statement))
            }
            AnyJsStatement::TsEnumDeclaration(declaration) => {
                Statement::Declaration(self.convert_enum(declaration))
            }
            AnyJsStatement::TsExternalModuleDeclaration(declaration) => {
                Statement::Declaration(self.convert_external_module(declaration))
            }
            AnyJsStatement::TsGlobalDeclaration(declaration) => {
                Statement::Declaration(self.convert_global(declaration))
            }
            AnyJsStatement::TsInterfaceDeclaration(declaration) => {
                Statement::Declaration(self.convert_interface(declaration))
            }
            AnyJsStatement::TsModuleDeclaration(declaration) => {
                Statement::Declaration(self.convert_module_declaration(declaration))
            }
            AnyJsStatement::TsTypeAliasDeclaration(declaration) => {
                Statement::Declaration(self.convert_type_alias(declaration))
            }
            // Modules family.
            AnyJsStatement::TsImportEqualsDeclaration(declaration) => {
                Statement::Declaration(self.convert_import_equals(declaration))
            }
            // Only in GritQL patterns.
            AnyJsStatement::JsMetavariable(_) => {
                Statement::Unconverted(self.unconverted(statement.syntax()))
            }
        }
    }

    /// A template that is the whole statement, with no semicolon, takes the
    /// place of the statement, as in ember-estree. With a semicolon, it is
    /// the statement's expression.
    fn convert_expression_statement(&self, statement: &JsExpressionStatement) -> Statement {
        let span = self.span(statement.syntax());
        let expression =
            self.convert_required_expression(statement.expression(), statement.syntax(), 0);
        match expression {
            Expression::GlimmerTemplate(template) if template.span.0 == span => {
                Statement::GlimmerTemplate(template)
            }
            expression => Statement::Expression(Box::new(ExpressionStatement {
                expression,
                directive: None,
                span,
            })),
        }
    }

    /// Converts a declaration. `outer` is the statement or clause that holds
    /// it, whose span takes in the semicolon, as oxc's does.
    pub(super) fn convert_variable_declaration(
        &self,
        declaration: &JsVariableDeclaration,
        outer: &JsSyntaxNode,
    ) -> VariableDeclaration {
        let kind = match declaration.kind() {
            Ok(token) if declaration.await_token().is_some() => {
                Text::Owned(format!("await {}", token.text_trimmed()))
            }
            Ok(token) => self.token_text(&token),
            Err(_) => Text::Owned(String::new()),
        };
        let list = declaration.declarators();
        let declarations = list
            .iter()
            .enumerate()
            .map(|(index, declarator)| match declarator {
                Ok(declarator) => self.convert_variable_declarator(&declarator),
                Err(_) => {
                    let offset = self.get_missing_offset(list.syntax(), 2 * index);
                    VariableDeclarator {
                        id: self.missing(list.syntax(), 2 * index),
                        init: None,
                        definite: false,
                        span: Span::empty(offset),
                    }
                }
            })
            .collect();
        VariableDeclaration {
            kind,
            declarations,
            declare: false,
            span: self.span(outer),
        }
    }

    fn convert_variable_declarator(&self, declarator: &JsVariableDeclarator) -> VariableDeclarator {
        let mut id = self.convert_required(declarator.id(), declarator.syntax(), 0, |pattern| {
            self.convert_binding_pattern(pattern)
        });
        let mut definite = false;
        if let Some(annotation) = declarator.variable_annotation() {
            let type_annotation = match &annotation {
                AnyTsVariableAnnotation::TsTypeAnnotation(annotation) => Some(annotation.clone()),
                AnyTsVariableAnnotation::TsDefiniteVariableAnnotation(annotation) => {
                    definite = true;
                    annotation.type_annotation().ok()
                }
            };
            if let (Some(annotation), Pattern::Identifier(identifier)) = (type_annotation, &mut id)
            {
                // typescript-estree puts the annotation on the identifier,
                // whose span then covers it.
                let annotation = self.convert_type_annotation(&annotation);
                identifier.span.end = annotation.span.end;
                identifier.type_annotation = Some(Box::new(annotation));
            }
        }
        let init = declarator.initializer().map(|initializer| {
            self.convert_required_expression(initializer.expression(), initializer.syntax(), 1)
        });
        VariableDeclarator {
            id,
            init,
            definite,
            span: self.span(declarator.syntax()),
        }
    }
}
