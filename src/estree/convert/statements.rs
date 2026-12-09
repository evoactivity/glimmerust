//! Statements, variable declarations and the lists of statements.

use biome_js_syntax::{
    AnyJsExpression, AnyJsForInOrOfInitializer, AnyJsForInitializer, AnyJsModuleItem,
    AnyJsStatement, AnyJsSwitchClause, AnyTsVariableAnnotation, JsArrowFunctionExpression,
    JsBlockStatement, JsBogusStatement, JsBreakStatement, JsCatchClause, JsContinueStatement,
    JsDirectiveList, JsDoWhileStatement, JsExpressionStatement, JsForInStatement, JsForOfStatement,
    JsForStatement, JsForVariableDeclaration, JsIfStatement, JsLabel, JsLabeledStatement,
    JsModuleItemList, JsReturnStatement, JsStatementList, JsSwitchStatement, JsSyntaxKind,
    JsSyntaxNode, JsSyntaxToken, JsThrowStatement, JsTryFinallyStatement, JsTryStatement,
    JsVariableDeclaration, JsVariableDeclarator, JsWhileStatement, JsWithStatement,
    TsTypeAnnotation,
};
use biome_rowan::{
    AstNode, AstNodeList, AstSeparatedList, NodeOrToken, SyntaxResult, TriviaPieceKind,
};

use super::patterns::set_pattern_type_annotation;
use super::Converter;
use crate::estree::nodes::*;
use crate::estree::values::{Span, Text};

/// Whether an item makes oxc read a TypeScript file as a module: an import
/// or an export, an `import.meta` anywhere in it, or an `await` expression
/// outside any function.
pub(super) fn has_module_syntax(item: &AnyJsModuleItem) -> bool {
    match item {
        AnyJsModuleItem::JsImport(_) | AnyJsModuleItem::JsExport(_) => true,
        AnyJsModuleItem::AnyJsStatement(statement) => {
            statement
                .syntax()
                .descendants()
                .any(|node| match node.kind() {
                    JsSyntaxKind::JS_IMPORT_META_EXPRESSION => true,
                    JsSyntaxKind::JS_AWAIT_EXPRESSION => is_top_level_await(&node),
                    _ => false,
                })
        }
    }
}

/// Whether an `await` expression makes oxc read the file as a module. oxc
/// does this for an `await` outside any function, namespace or static
/// block, when the token after it is on the same line and is a name, a
/// keyword or a literal, so that `await` cannot be an identifier.
fn is_top_level_await(node: &JsSyntaxNode) -> bool {
    let Some(await_token) = node.first_token() else {
        return false;
    };
    let Some(next) = await_token.next_token() else {
        return false;
    };
    // A comment with a line break counts as one.
    let has_line_break = await_token
        .trailing_trivia()
        .pieces()
        .chain(next.leading_trivia().pieces())
        .any(|piece| {
            matches!(
                piece.kind(),
                TriviaPieceKind::Newline | TriviaPieceKind::MultiLineComment
            )
        });
    let kind = next.kind();
    let is_unambiguous = !has_line_break
        && !matches!(next.text_trimmed(), "of" | "using")
        && !matches!(kind, JsSyntaxKind::IN_KW | JsSyntaxKind::INSTANCEOF_KW)
        && (kind.is_keyword()
            || matches!(
                kind,
                JsSyntaxKind::IDENT
                    | JsSyntaxKind::JS_STRING_LITERAL
                    | JsSyntaxKind::JS_NUMBER_LITERAL
                    | JsSyntaxKind::JS_BIGINT_LITERAL
                    // ember-estree gives oxc `void` in place of a template.
                    | JsSyntaxKind::GLIMMER_TEMPLATE_OPENING
            ));
    if !is_unambiguous {
        return false;
    }
    let mut child = node.clone();
    for ancestor in node.ancestors().skip(1) {
        match ancestor.kind() {
            JsSyntaxKind::JS_FUNCTION_BODY
            | JsSyntaxKind::JS_STATIC_INITIALIZATION_BLOCK_CLASS_MEMBER
            | JsSyntaxKind::TS_MODULE_BLOCK => return false,
            JsSyntaxKind::JS_ARROW_FUNCTION_EXPRESSION => {
                let is_body = JsArrowFunctionExpression::cast_ref(&ancestor)
                    .and_then(|arrow| arrow.body().ok())
                    .is_some_and(|body| body.syntax() == &child);
                if is_body {
                    return false;
                }
            }
            _ => {}
        }
        child = ancestor;
    }
    true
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
                    self.push_bogus_statement(bogus, &mut statements)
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
                    self.push_bogus_statement(bogus, &mut statements)
                }
                item => statements.push(self.convert_module_item(item)),
            }
        }
        statements
    }

    /// Adds a bogus statement to a list: the statement rebuilt from its
    /// children when they form one, or else its templates and stand-in.
    fn push_bogus_statement(&self, bogus: &JsBogusStatement, statements: &mut Vec<Statement>) {
        match self.rebuild_bogus_with(bogus) {
            Some(statement) => statements.push(statement),
            None => self.push_bogus_statements(bogus.syntax(), statements),
        }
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
            AnyJsStatement::JsBogusStatement(bogus) => self
                .rebuild_bogus_with(bogus)
                .unwrap_or_else(|| self.bogus(bogus.syntax())),
            // Statements family.
            AnyJsStatement::JsBlockStatement(block) => {
                Statement::Block(Box::new(self.convert_block_statement(block)))
            }
            AnyJsStatement::JsBreakStatement(statement) => self.convert_break(statement),
            AnyJsStatement::JsContinueStatement(statement) => self.convert_continue(statement),
            AnyJsStatement::JsDebuggerStatement(statement) => {
                Statement::Debugger(Box::new(DebuggerStatement {
                    span: self.span(statement.syntax()),
                }))
            }
            AnyJsStatement::JsDoWhileStatement(statement) => self.convert_do_while(statement),
            AnyJsStatement::JsEmptyStatement(statement) => {
                Statement::Empty(Box::new(EmptyStatement {
                    span: self.span(statement.syntax()),
                }))
            }
            AnyJsStatement::JsForInStatement(statement) => self.convert_for_in(statement),
            AnyJsStatement::JsForOfStatement(statement) => self.convert_for_of(statement),
            AnyJsStatement::JsForStatement(statement) => self.convert_for(statement),
            AnyJsStatement::JsIfStatement(statement) => self.convert_if(statement),
            AnyJsStatement::JsLabeledStatement(statement) => self.convert_labeled(statement),
            AnyJsStatement::JsReturnStatement(statement) => self.convert_return(statement),
            AnyJsStatement::JsSwitchStatement(statement) => self.convert_switch(statement),
            AnyJsStatement::JsThrowStatement(statement) => self.convert_throw(statement),
            AnyJsStatement::JsTryFinallyStatement(statement) => self.convert_try_finally(statement),
            AnyJsStatement::JsTryStatement(statement) => self.convert_try(statement),
            AnyJsStatement::JsWhileStatement(statement) => self.convert_while(statement),
            AnyJsStatement::JsWithStatement(statement) => self.convert_with(statement),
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
            .map(|(index, declarator)| {
                self.convert_declarator_slot(declarator, list.syntax(), 2 * index)
            })
            .collect();
        VariableDeclaration {
            kind,
            declarations,
            declare: false,
            span: self.span(outer),
        }
    }

    /// A declarator, or a declarator whose `id` is the stand-in for a
    /// missing one.
    fn convert_declarator_slot(
        &self,
        declarator: SyntaxResult<JsVariableDeclarator>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> VariableDeclarator {
        match declarator {
            Ok(declarator) => self.convert_variable_declarator(&declarator),
            Err(_) => VariableDeclarator {
                id: self.missing(parent, slot),
                init: None,
                definite: false,
                span: Span::empty(self.get_missing_offset(parent, slot)),
            },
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
            if let Some(annotation) = type_annotation {
                self.annotate_pattern(&mut id, &annotation);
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

    /// Puts a type annotation on a binding identifier or pattern, as
    /// typescript-estree does. The pattern's span then covers it.
    fn annotate_pattern(&self, pattern: &mut Pattern, annotation: &TsTypeAnnotation) {
        set_pattern_type_annotation(pattern, self.convert_type_annotation(annotation));
    }

    pub(super) fn convert_block_statement(&self, block: &JsBlockStatement) -> BlockStatement {
        BlockStatement {
            body: self.convert_statements(&block.statements()),
            span: self.span(block.syntax()),
        }
    }

    /// A block in a slot that must hold one, such as the body of a `try`.
    fn convert_block(
        &self,
        block: SyntaxResult<JsBlockStatement>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> Block {
        self.convert_required(block, parent, slot, |block| {
            Block::Block(Box::new(self.convert_block_statement(block)))
        })
    }

    /// A statement in a slot for one statement, such as the body of a loop.
    fn convert_body(
        &self,
        statement: SyntaxResult<AnyJsStatement>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> Statement {
        self.convert_required(statement, parent, slot, |statement| {
            self.convert_statement(statement)
        })
    }

    /// The identifier of a label, or the stand-in for the whole statement
    /// when its name is missing.
    fn convert_label(&self, label: &JsLabel) -> Result<Identifier, Statement> {
        match label.value_token() {
            Ok(token) => Ok(self.make_identifier(&token)),
            Err(_) => Err(self.missing(label.syntax(), 0)),
        }
    }

    fn convert_break(&self, statement: &JsBreakStatement) -> Statement {
        let label = match statement.label().map(|label| self.convert_label(&label)) {
            Some(Err(recovered)) => return recovered,
            label => label.and_then(Result::ok),
        };
        Statement::Break(Box::new(BreakStatement {
            label,
            span: self.span(statement.syntax()),
        }))
    }

    fn convert_continue(&self, statement: &JsContinueStatement) -> Statement {
        let label = match statement.label().map(|label| self.convert_label(&label)) {
            Some(Err(recovered)) => return recovered,
            label => label.and_then(Result::ok),
        };
        Statement::Continue(Box::new(ContinueStatement {
            label,
            span: self.span(statement.syntax()),
        }))
    }

    fn convert_labeled(&self, statement: &JsLabeledStatement) -> Statement {
        let node = statement.syntax();
        let label = match statement.label() {
            Ok(label) => match self.convert_label(&label) {
                Ok(label) => label,
                Err(recovered) => return recovered,
            },
            Err(_) => return self.missing(node, 0),
        };
        Statement::Labeled(Box::new(LabeledStatement {
            label,
            body: self.convert_body(statement.body(), node, 2),
            span: self.span(node),
        }))
    }

    fn convert_if(&self, statement: &JsIfStatement) -> Statement {
        let node = statement.syntax();
        let alternate = statement
            .else_clause()
            .map(|clause| self.convert_body(clause.alternate(), clause.syntax(), 1));
        Statement::If(Box::new(IfStatement {
            test: self.convert_required_expression(statement.test(), node, 2),
            consequent: self.convert_body(statement.consequent(), node, 4),
            alternate,
            span: self.span(node),
        }))
    }

    fn convert_for(&self, statement: &JsForStatement) -> Statement {
        let node = statement.syntax();
        let init = statement
            .initializer()
            .map(|initializer| match initializer {
                AnyJsForInitializer::JsVariableDeclaration(declaration) => ForInit::Variable(
                    Box::new(self.convert_variable_declaration(&declaration, declaration.syntax())),
                ),
                AnyJsForInitializer::AnyJsExpression(expression) => {
                    ForInit::Expression(self.convert_expression(&expression))
                }
            });
        Statement::For(Box::new(ForStatement {
            init,
            test: statement.test().map(|test| self.convert_expression(&test)),
            update: statement
                .update()
                .map(|update| self.convert_expression(&update)),
            body: self.convert_body(statement.body(), node, 8),
            span: self.span(node),
        }))
    }

    /// The left side of `for (x in y)` or `for (x of y)`.
    fn convert_for_left(
        &self,
        initializer: SyntaxResult<AnyJsForInOrOfInitializer>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> ForLeft {
        match initializer {
            Ok(AnyJsForInOrOfInitializer::JsForVariableDeclaration(declaration)) => {
                ForLeft::Variable(Box::new(
                    self.convert_for_variable_declaration(&declaration),
                ))
            }
            Ok(AnyJsForInOrOfInitializer::AnyJsAssignmentPattern(pattern)) => {
                ForLeft::Target(self.convert_assignment_pattern(&pattern))
            }
            Err(_) => ForLeft::Target(self.missing(parent, slot)),
        }
    }

    /// The declaration of `for (const x of y)`, which has one declarator.
    fn convert_for_variable_declaration(
        &self,
        declaration: &JsForVariableDeclaration,
    ) -> VariableDeclaration {
        let kind = match declaration.kind_token() {
            Ok(token) if declaration.await_token().is_some() => {
                Text::Owned(format!("await {}", token.text_trimmed()))
            }
            Ok(token) => self.token_text(&token),
            Err(_) => Text::Owned(String::new()),
        };
        let node = declaration.syntax();
        VariableDeclaration {
            kind,
            declarations: vec![self.convert_declarator_slot(declaration.declarator(), node, 2)],
            declare: false,
            span: self.span(node),
        }
    }

    fn convert_for_in(&self, statement: &JsForInStatement) -> Statement {
        let node = statement.syntax();
        Statement::ForIn(Box::new(ForInStatement {
            left: self.convert_for_left(statement.initializer(), node, 2),
            right: self.convert_required_expression(statement.expression(), node, 4),
            body: self.convert_body(statement.body(), node, 6),
            span: self.span(node),
        }))
    }

    fn convert_for_of(&self, statement: &JsForOfStatement) -> Statement {
        let node = statement.syntax();
        Statement::ForOf(Box::new(ForOfStatement {
            r#await: statement.await_token().is_some(),
            left: self.convert_for_left(statement.initializer(), node, 3),
            right: self.convert_required_expression(statement.expression(), node, 5),
            body: self.convert_body(statement.body(), node, 7),
            span: self.span(node),
        }))
    }

    fn convert_while(&self, statement: &JsWhileStatement) -> Statement {
        let node = statement.syntax();
        Statement::While(Box::new(WhileStatement {
            test: self.convert_required_expression(statement.test(), node, 2),
            body: self.convert_body(statement.body(), node, 4),
            span: self.span(node),
        }))
    }

    fn convert_do_while(&self, statement: &JsDoWhileStatement) -> Statement {
        let node = statement.syntax();
        Statement::DoWhile(Box::new(DoWhileStatement {
            body: self.convert_body(statement.body(), node, 1),
            test: self.convert_required_expression(statement.test(), node, 4),
            span: self.span(node),
        }))
    }

    fn convert_switch(&self, statement: &JsSwitchStatement) -> Statement {
        let node = statement.syntax();
        let cases = statement
            .cases()
            .iter()
            .map(|clause| match clause {
                AnyJsSwitchClause::JsCaseClause(clause) => SwitchCase {
                    test: Some(self.convert_required_expression(clause.test(), clause.syntax(), 1)),
                    consequent: self.convert_statements(&clause.consequent()),
                    span: self.span(clause.syntax()),
                },
                AnyJsSwitchClause::JsDefaultClause(clause) => SwitchCase {
                    test: None,
                    consequent: self.convert_statements(&clause.consequent()),
                    span: self.span(clause.syntax()),
                },
            })
            .collect();
        Statement::Switch(Box::new(SwitchStatement {
            discriminant: self.convert_required_expression(statement.discriminant(), node, 2),
            cases,
            span: self.span(node),
        }))
    }

    fn convert_catch_clause(&self, clause: &JsCatchClause) -> CatchClause {
        let param = clause.declaration().map(|declaration| {
            let mut param =
                self.convert_required(declaration.binding(), declaration.syntax(), 1, |binding| {
                    self.convert_binding_pattern(binding)
                });
            if let Some(annotation) = declaration.type_annotation() {
                self.annotate_pattern(&mut param, &annotation);
            }
            param
        });
        CatchClause {
            param,
            body: self.convert_block(clause.body(), clause.syntax(), 2),
            span: self.span(clause.syntax()),
        }
    }

    /// `try {} catch {}`. A missing `catch` clause gives a `handler` of
    /// `null`, as ESTree allows.
    fn convert_try(&self, statement: &JsTryStatement) -> Statement {
        let node = statement.syntax();
        Statement::Try(Box::new(TryStatement {
            block: self.convert_block(statement.body(), node, 1),
            handler: statement
                .catch_clause()
                .ok()
                .map(|clause| self.convert_catch_clause(&clause)),
            finalizer: None,
            span: self.span(node),
        }))
    }

    /// `try {} finally {}`, with or without a `catch` clause.
    fn convert_try_finally(&self, statement: &JsTryFinallyStatement) -> Statement {
        let node = statement.syntax();
        let finalizer = match statement.finally_clause() {
            Ok(clause) => self.convert_block(clause.body(), clause.syntax(), 1),
            Err(_) => self.missing(node, 3),
        };
        Statement::Try(Box::new(TryStatement {
            block: self.convert_block(statement.body(), node, 1),
            handler: statement
                .catch_clause()
                .map(|clause| self.convert_catch_clause(&clause)),
            finalizer: Some(finalizer),
            span: self.span(node),
        }))
    }

    fn convert_throw(&self, statement: &JsThrowStatement) -> Statement {
        let node = statement.syntax();
        Statement::Throw(Box::new(ThrowStatement {
            argument: self.convert_required_expression(statement.argument(), node, 1),
            span: self.span(node),
        }))
    }

    fn convert_return(&self, statement: &JsReturnStatement) -> Statement {
        Statement::Return(Box::new(ReturnStatement {
            argument: statement
                .argument()
                .map(|argument| self.convert_expression(&argument)),
            span: self.span(statement.syntax()),
        }))
    }

    fn convert_with(&self, statement: &JsWithStatement) -> Statement {
        self.make_with(
            statement.syntax(),
            statement.object(),
            statement.body(),
            None,
        )
    }

    fn make_with(
        &self,
        node: &JsSyntaxNode,
        object: SyntaxResult<AnyJsExpression>,
        body: SyntaxResult<AnyJsStatement>,
        recovered: Option<Text>,
    ) -> Statement {
        Statement::With(Box::new(WithStatement {
            object: self.convert_required_expression(object, node, 2),
            body: self.convert_body(body, node, 4),
            recovered,
            span: self.span(node),
        }))
    }

    /// Rebuilds a `with` statement from the children of a bogus statement,
    /// when they are `with`, `(`, an expression, `)` and a statement. Biome
    /// parses a `with` statement and then makes it bogus, because gjs and
    /// gts files are modules and so in strict mode, where `with` is an
    /// error. Rules such as `no-with` need the statement. The rebuilt
    /// statement has `recovered: "bogus"`, and Biome's error is kept, as
    /// for the class members that `rebuild_bogus_member` rebuilds.
    fn rebuild_bogus_with(&self, bogus: &JsBogusStatement) -> Option<Statement> {
        let node = bogus.syntax();
        let children: Vec<_> = node.children_with_tokens().collect();
        let [with_token, l_paren, NodeOrToken::Node(object), r_paren, NodeOrToken::Node(body)] =
            children.as_slice()
        else {
            return None;
        };
        let is_token = |element: &NodeOrToken<_, JsSyntaxToken>, kind| matches!(element, NodeOrToken::Token(token) if token.kind() == kind);
        if !is_token(with_token, JsSyntaxKind::WITH_KW)
            || !is_token(l_paren, JsSyntaxKind::L_PAREN)
            || !is_token(r_paren, JsSyntaxKind::R_PAREN)
        {
            return None;
        }
        let object = AnyJsExpression::cast_ref(object)?;
        let body = AnyJsStatement::cast_ref(body)?;
        Some(self.make_with(
            node,
            Ok(object),
            Ok(body),
            Some(Text::Owned("bogus".into())),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::estree::convert::convert_file;
    use crate::gjs::{parse_file, FileKind};

    fn convert(source: &str, kind: FileKind) -> Program {
        convert_file(&parse_file(source, kind), source).program
    }

    fn get_text<'a>(source: &'a str, text: &'a Text) -> &'a str {
        match text {
            Text::Source(span) => &source[span.start as usize..span.end as usize],
            Text::Owned(text) => text,
        }
    }

    fn get_source(source: &str, span: Span) -> &str {
        &source[span.start as usize..span.end as usize]
    }

    /// The span of a stand-in statement, and its `recovered`.
    fn get_recovered(statement: &Statement) -> (Span, &str) {
        match statement {
            Statement::Recovered(statement) => (statement.span, get_text("", &statement.recovered)),
            other => panic!("expected a recovered statement, got {other:?}"),
        }
    }

    fn get_recovered_expression(expression: &Expression) -> (Span, &str) {
        match expression {
            Expression::Recovered(identifier) => {
                (identifier.span, get_text("", &identifier.recovered))
            }
            other => panic!("expected a recovered expression, got {other:?}"),
        }
    }

    #[test]
    fn converts_blocks_and_simple_statements() {
        let source = "{ a; ; debugger; } throw b; l: for (;;) { break l; continue; }";
        let program = convert(source, FileKind::Gts);
        let Statement::Block(block) = &program.body[0] else {
            panic!("expected a block");
        };
        assert_eq!(get_source(source, block.span), "{ a; ; debugger; }");
        assert!(matches!(&block.body[1], Statement::Empty(empty) if empty.span == Span::new(5, 6)));
        assert!(
            matches!(&block.body[2], Statement::Debugger(debugger) if get_source(source, debugger.span) == "debugger;")
        );
        let Statement::Throw(throw) = &program.body[1] else {
            panic!("expected a throw");
        };
        assert_eq!(get_source(source, throw.span), "throw b;");
        assert!(matches!(&throw.argument, Expression::Identifier(_)));
        let Statement::Labeled(labeled) = &program.body[2] else {
            panic!("expected a labeled statement");
        };
        assert_eq!(get_text(source, &labeled.label.name), "l");
        let Statement::For(for_statement) = &labeled.body else {
            panic!("expected a for statement");
        };
        assert!(for_statement.init.is_none() && for_statement.test.is_none());
        let Statement::Block(body) = &for_statement.body else {
            panic!("expected a block");
        };
        let Statement::Break(break_statement) = &body.body[0] else {
            panic!("expected a break");
        };
        assert_eq!(
            break_statement
                .label
                .as_ref()
                .map(|label| get_text(source, &label.name)),
            Some("l")
        );
        assert_eq!(get_source(source, break_statement.span), "break l;");
        assert!(
            matches!(&body.body[1], Statement::Continue(statement) if statement.label.is_none())
        );
    }

    #[test]
    fn converts_conditionals_and_loops() {
        let source = "if (a) b; else if (c) {} else ;\nfor (let i = 0; i; i) {}\nfor (const k in o) ;\nfor await (x of y) {}\nfor (await using z of w) {}\nwhile (a) {}\ndo a; while (b)";
        let program = convert(source, FileKind::Gts);
        let Statement::If(if_statement) = &program.body[0] else {
            panic!("expected an if statement");
        };
        assert!(matches!(&if_statement.consequent, Statement::Expression(_)));
        let Some(Statement::If(else_if)) = &if_statement.alternate else {
            panic!("expected an else if");
        };
        assert!(matches!(&else_if.alternate, Some(Statement::Empty(_))));
        let Statement::For(for_statement) = &program.body[1] else {
            panic!("expected a for statement");
        };
        let Some(ForInit::Variable(declaration)) = &for_statement.init else {
            panic!("expected a declaration");
        };
        // A declaration in a `for` has no semicolon.
        assert_eq!(get_source(source, declaration.span), "let i = 0");
        let Statement::ForIn(for_in) = &program.body[2] else {
            panic!("expected a for in statement");
        };
        let ForLeft::Variable(declaration) = &for_in.left else {
            panic!("expected a declaration");
        };
        assert_eq!(get_source(source, declaration.span), "const k");
        assert_eq!(declaration.declarations.len(), 1);
        let Statement::ForOf(for_of) = &program.body[3] else {
            panic!("expected a for of statement");
        };
        assert!(for_of.r#await);
        assert!(matches!(&for_of.left, ForLeft::Target(_)));
        let Statement::ForOf(for_of) = &program.body[4] else {
            panic!("expected a for of statement");
        };
        assert!(!for_of.r#await);
        let ForLeft::Variable(declaration) = &for_of.left else {
            panic!("expected a declaration");
        };
        assert_eq!(get_text(source, &declaration.kind), "await using");
        assert!(matches!(&program.body[5], Statement::While(_)));
        let Statement::DoWhile(do_while) = &program.body[6] else {
            panic!("expected a do while statement");
        };
        assert_eq!(get_source(source, do_while.span), "do a; while (b)");
    }

    #[test]
    fn converts_switch_and_try() {
        let source = "switch (a) { case 1: b; c; default: }\ntry {} catch (e: unknown) {} finally {}\ntry {} catch {}\ntry {} finally {}";
        let program = convert(source, FileKind::Gts);
        let Statement::Switch(switch) = &program.body[0] else {
            panic!("expected a switch");
        };
        assert_eq!(switch.cases.len(), 2);
        assert!(switch.cases[0].test.is_some());
        assert_eq!(switch.cases[0].consequent.len(), 2);
        assert_eq!(get_source(source, switch.cases[0].span), "case 1: b; c;");
        assert!(switch.cases[1].test.is_none());
        assert_eq!(get_source(source, switch.cases[1].span), "default:");
        let Statement::Try(try_statement) = &program.body[1] else {
            panic!("expected a try statement");
        };
        let Some(handler) = &try_statement.handler else {
            panic!("expected a catch clause");
        };
        let Some(Pattern::Identifier(param)) = &handler.param else {
            panic!("expected a parameter");
        };
        // The parameter's span covers its type annotation.
        assert_eq!(get_source(source, param.span), "e: unknown");
        assert!(param.type_annotation.is_some());
        assert!(matches!(&try_statement.finalizer, Some(Block::Block(_))));
        let Statement::Try(try_statement) = &program.body[2] else {
            panic!("expected a try statement");
        };
        assert!(try_statement
            .handler
            .as_ref()
            .is_some_and(|handler| handler.param.is_none()));
        assert!(try_statement.finalizer.is_none());
        let Statement::Try(try_statement) = &program.body[3] else {
            panic!("expected a try statement");
        };
        assert!(try_statement.handler.is_none());
        assert!(try_statement.finalizer.is_some());
    }

    #[test]
    fn decides_the_source_type_as_oxc_does() {
        let get_source_type = |source: &str| {
            let program = convert(source, FileKind::Gts);
            get_text(source, &program.source_type).to_string()
        };
        for source in [
            "await x;",
            "{ await 'x'; }",
            "const a = await <template>a</template>;",
            "import.meta.url;",
            "function f() { import.meta.url; }",
            "export {};",
            "export = a;",
        ] {
            assert_eq!(get_source_type(source), "module", "{source}");
        }
        for source in [
            "x;",
            "async function f() { await x; }",
            "const f = async () => await x;",
            "class A { static { await x; } }",
            "namespace N { await x; }",
            "for await (const a of b) {}",
            "await using x = y;",
            "await -x;",
            "await (x);",
            "import a = require('b');",
        ] {
            assert_eq!(get_source_type(source), "script", "{source}");
        }
        // A gjs file is always a module.
        let program = convert("x;", FileKind::Gjs);
        assert_eq!(get_text("", &program.source_type), "module");
    }

    #[test]
    fn recovers_missing_parts_of_statements() {
        let source = "if () b;";
        let program = convert(source, FileKind::Gjs);
        let Statement::If(if_statement) = &program.body[0] else {
            panic!("expected an if statement");
        };
        assert_eq!(
            get_recovered_expression(&if_statement.test),
            (Span::empty(4), "missing")
        );

        let source = "while (a)";
        let program = convert(source, FileKind::Gjs);
        let Statement::While(while_statement) = &program.body[0] else {
            panic!("expected a while statement");
        };
        assert_eq!(
            get_recovered(&while_statement.body),
            (Span::empty(9), "missing")
        );

        let source = "if (a) b; else";
        let program = convert(source, FileKind::Gjs);
        let Statement::If(if_statement) = &program.body[0] else {
            panic!("expected an if statement");
        };
        let Some(alternate) = &if_statement.alternate else {
            panic!("expected an alternate");
        };
        assert_eq!(get_recovered(alternate), (Span::empty(14), "missing"));

        let source = "switch (a) { case : b; }";
        let program = convert(source, FileKind::Gjs);
        let Statement::Switch(switch) = &program.body[0] else {
            panic!("expected a switch");
        };
        let Some(test) = &switch.cases[0].test else {
            panic!("expected a test");
        };
        assert_eq!(get_recovered_expression(test), (Span::empty(17), "missing"));

        let source = "throw;";
        let program = convert(source, FileKind::Gjs);
        let Statement::Throw(throw) = &program.body[0] else {
            panic!("expected a throw, got {:?}", program.body[0]);
        };
        assert_eq!(
            get_recovered_expression(&throw.argument),
            (Span::empty(5), "missing")
        );

        let source = "do a; while ()";
        let program = convert(source, FileKind::Gjs);
        let Statement::DoWhile(do_while) = &program.body[0] else {
            panic!("expected a do while statement");
        };
        assert_eq!(
            get_recovered_expression(&do_while.test),
            (Span::empty(13), "missing")
        );

        let source = "for (x of) {}";
        let program = convert(source, FileKind::Gjs);
        let Statement::ForOf(for_of) = &program.body[0] else {
            panic!("expected a for of statement, got {:?}", program.body[0]);
        };
        assert_eq!(
            get_recovered_expression(&for_of.right),
            (Span::empty(9), "missing")
        );
    }

    #[test]
    fn recovers_missing_blocks() {
        let source = "try {} catch (e)";
        let program = convert(source, FileKind::Gjs);
        let Statement::Try(try_statement) = &program.body[0] else {
            panic!("expected a try statement");
        };
        let Some(handler) = &try_statement.handler else {
            panic!("expected a catch clause");
        };
        let Block::Recovered(block) = &handler.body else {
            panic!("expected a recovered block, got {:?}", handler.body);
        };
        assert_eq!(get_text("", &block.recovered), "missing");
        assert_eq!(block.span, Span::empty(16));
        assert!(block.body.is_empty());

        let source = "try {} finally";
        let program = convert(source, FileKind::Gjs);
        let Statement::Try(try_statement) = &program.body[0] else {
            panic!("expected a try statement");
        };
        let Some(Block::Recovered(block)) = &try_statement.finalizer else {
            panic!(
                "expected a recovered block, got {:?}",
                try_statement.finalizer
            );
        };
        assert_eq!(block.span, Span::empty(14));
    }

    #[test]
    fn rebuilds_with_statements_from_bogus_statements() {
        // gjs and gts files are modules, so Biome makes `with` bogus.
        for kind in [FileKind::Gjs, FileKind::Gts] {
            let source = "with (a.b) { c; }\nif (x) with (y) <template>z</template>";
            let program = convert(source, kind);
            let Statement::With(with) = &program.body[0] else {
                panic!("expected a with statement, got {:?}", program.body[0]);
            };
            assert_eq!(get_source(source, with.span), "with (a.b) { c; }");
            assert_eq!(
                with.recovered.as_ref().map(|text| get_text(source, text)),
                Some("bogus")
            );
            assert!(matches!(&with.object, Expression::Member(_)));
            assert!(matches!(&with.body, Statement::Block(_)));
            // In a slot for one statement.
            let Statement::If(if_statement) = &program.body[1] else {
                panic!("expected an if statement");
            };
            let Statement::With(with) = &if_statement.consequent else {
                panic!(
                    "expected a with statement, got {:?}",
                    if_statement.consequent
                );
            };
            assert!(matches!(&with.body, Statement::GlimmerTemplate(_)));
        }
        // Inside a function body, which is a plain statement list.
        let source = "function f() { with (a) b; }";
        let program = convert(source, FileKind::Gjs);
        let Statement::Declaration(Declaration::Function(function)) = &program.body[0] else {
            panic!("expected a function, got {:?}", program.body[0]);
        };
        let FunctionBodySlot::Body(body) = &function.body else {
            panic!("expected a body");
        };
        assert!(matches!(&body.body[0], Statement::With(_)));
    }

    #[test]
    fn gives_broken_with_statements_the_stand_in() {
        for source in [
            "with (a { b; }",
            "with a) { b; }",
            "with () {}",
            "with (a)",
            "with (a, b",
        ] {
            let program = convert(source, FileKind::Gjs);
            assert!(
                matches!(program.body.first(), Some(Statement::Recovered(_))),
                "{source}: {:?}",
                program.body
            );
            assert!(
                !program
                    .body
                    .iter()
                    .any(|statement| matches!(statement, Statement::With(_))),
                "{source}"
            );
        }
    }

    #[test]
    fn keeps_templates_in_bodies() {
        let source = "if (a) <template>x</template>\nelse { <template>y</template> }";
        let program = convert(source, FileKind::Gjs);
        let Statement::If(if_statement) = &program.body[0] else {
            panic!("expected an if statement");
        };
        assert!(matches!(
            &if_statement.consequent,
            Statement::GlimmerTemplate(_)
        ));
        let Some(Statement::Block(block)) = &if_statement.alternate else {
            panic!("expected a block");
        };
        assert!(matches!(&block.body[0], Statement::GlimmerTemplate(_)));
    }
}
