//! Statements, variable declarations and binding patterns.

use biome_js_syntax::{
    AnyJsBinding, AnyJsBindingPattern, AnyJsModuleItem, AnyJsStatement, AnyTsVariableAnnotation,
    JsDirectiveList, JsExpressionStatement, JsSyntaxNode, JsVariableDeclaration,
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
                statements.push(Statement::Unconverted(self.unconverted(directive.syntax())));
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

    pub(super) fn convert_module_item(&self, item: &AnyJsModuleItem) -> Statement {
        match item {
            AnyJsModuleItem::AnyJsStatement(statement) => self.convert_statement(statement),
            AnyJsModuleItem::JsImport(import) => self.convert_import(import),
            AnyJsModuleItem::JsExport(export) => self.convert_export(export),
        }
    }

    pub(super) fn convert_statement(&self, statement: &AnyJsStatement) -> Statement {
        match statement {
            AnyJsStatement::JsExpressionStatement(statement) => {
                self.convert_expression_statement(statement)
            }
            AnyJsStatement::JsVariableStatement(statement) => match statement.declaration() {
                Ok(declaration) => Statement::Variable(Box::new(
                    self.convert_variable_declaration(&declaration, statement.syntax()),
                )),
                Err(_) => Statement::Unconverted(self.missing(statement.syntax())),
            },
            AnyJsStatement::JsClassDeclaration(class) => {
                Statement::Class(Box::new(self.convert_class_declaration(class)))
            }
            _ => Statement::Unconverted(self.unconverted(statement.syntax())),
        }
    }

    /// A template that is the whole statement, with no semicolon, takes the
    /// place of the statement, as in ember-estree. With a semicolon, it is
    /// the statement's expression.
    fn convert_expression_statement(&self, statement: &JsExpressionStatement) -> Statement {
        let span = self.span(statement.syntax());
        let expression =
            self.convert_required_expression(statement.expression(), statement.syntax());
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
        let declarations = declaration
            .declarators()
            .iter()
            .map(|declarator| match declarator {
                Ok(declarator) => self.convert_variable_declarator(&declarator),
                Err(_) => VariableDeclarator {
                    id: Pattern::Unconverted(self.missing(declaration.syntax())),
                    init: None,
                    definite: false,
                    span: Span::empty(self.span(declaration.syntax()).end as usize),
                },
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
        let mut id = match declarator.id() {
            Ok(pattern) => self.convert_binding_pattern(&pattern),
            Err(_) => Pattern::Unconverted(self.missing(declarator.syntax())),
        };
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
                let span = self.span(annotation.syntax());
                identifier.span.end = span.end;
                identifier.type_annotation = Some(Box::new(TsTypeAnnotation {
                    type_annotation: TsPlaceholder::Unconverted(match annotation.ty() {
                        Ok(ty) => self.unconverted(ty.syntax()),
                        Err(_) => self.missing(annotation.syntax()),
                    }),
                    span,
                }));
            }
        }
        let init = declarator.initializer().map(|initializer| {
            self.convert_required_expression(initializer.expression(), initializer.syntax())
        });
        VariableDeclarator {
            id,
            init,
            definite,
            span: self.span(declarator.syntax()),
        }
    }

    pub(super) fn convert_binding_pattern(&self, pattern: &AnyJsBindingPattern) -> Pattern {
        match pattern {
            AnyJsBindingPattern::AnyJsBinding(binding) => match self.convert_binding(binding) {
                Some(identifier) => Pattern::Identifier(Box::new(identifier)),
                None => Pattern::Unconverted(self.unconverted(binding.syntax())),
            },
            _ => Pattern::Unconverted(self.unconverted(pattern.syntax())),
        }
    }

    /// A binding's identifier, or `None` for a bogus or missing binding.
    pub(super) fn convert_binding(&self, binding: &AnyJsBinding) -> Option<Identifier> {
        match binding {
            AnyJsBinding::JsIdentifierBinding(binding) => binding
                .name_token()
                .ok()
                .map(|token| self.make_identifier(&token)),
            _ => None,
        }
    }
}
