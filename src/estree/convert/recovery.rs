//! The stand-ins for a required child that Biome could not parse, and for a
//! bogus node. A family converter only calls [Converter::missing],
//! [Converter::convert_required], [Converter::bogus] and, for lists of
//! statements or class members, [Converter::push_bogus_statements] and
//! [Converter::push_bogus_class_members].
//!
//! - A missing child becomes the slot's simplest node, empty, at the end of
//!   the last token before the slot, with `recovered: "missing"`.
//! - A bogus node becomes the slot's simplest node over the bogus node's
//!   range, with `recovered: "bogus"`.
//!
//! Biome's lexer reads every template tag, so a bogus node can hold one.
//! The templates are kept, so that they are still linted. A template that
//! is the whole bogus node takes the slot as it is. Otherwise, in a list of
//! statements or class members each template becomes an item before the
//! stand-in, and in a slot for one statement, expression, object member or
//! class member the stand-in holds them. A binding, assignment target,
//! parameter, type, type member or specifier slot drops them.

use biome_js_syntax::JsSyntaxNode;
use biome_rowan::SyntaxSlot;

use super::Converter;
use crate::estree::nodes::*;
use crate::estree::values::{Span, Text};

/// Why a stand-in was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::estree) enum Recovery {
    Missing,
    Bogus,
}

impl Recovery {
    pub(super) fn to_text(self) -> Text {
        Text::Owned(
            match self {
                Recovery::Missing => "missing",
                Recovery::Bogus => "bogus",
            }
            .into(),
        )
    }
}

/// A slot of the ESTree tree that can hold a stand-in: one of the enums
/// that a converter returns.
pub(in crate::estree) trait RecoverSlot: Sized {
    /// The stand-in over `span`. `templates` are those in a bogus node, in
    /// source order, and are empty for a missing child.
    fn recover(recovery: Recovery, span: Span, templates: Vec<GlimmerTemplate>) -> Self;
}

impl Converter<'_> {
    /// The stand-in for a missing required child. `slot` is the child's
    /// index in `parent`: the position of its field in Biome's `...Fields`
    /// struct of the parent's kind. Item `n` of a separated list, such as
    /// the declarators of `let a, b`, is slot `2 * n` of the list, and item
    /// `n` of a plain list is slot `n`.
    pub(super) fn missing<Result: RecoverSlot>(
        &self,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> Result {
        let offset = self.get_missing_offset(parent, slot);
        Result::recover(Recovery::Missing, Span::empty(offset), Vec::new())
    }

    /// The stand-in for a bogus node, with the templates it holds.
    pub(super) fn bogus<Result: RecoverSlot>(&self, node: &JsSyntaxNode) -> Result {
        let span = self.span(node);
        Result::recover(Recovery::Bogus, span, self.convert_templates_in(span))
    }

    /// Adds a bogus node in a list of statements: each template it holds,
    /// then the stand-in.
    pub(super) fn push_bogus_statements(
        &self,
        node: &JsSyntaxNode,
        statements: &mut Vec<Statement>,
    ) {
        let span = self.span(node);
        let templates = self.convert_templates_in(span);
        let is_whole = is_whole_node(&templates, span);
        statements.extend(
            templates
                .into_iter()
                .map(|template| Statement::GlimmerTemplate(Box::new(template))),
        );
        if !is_whole {
            statements.push(Statement::recover(Recovery::Bogus, span, Vec::new()));
        }
    }

    /// Adds a bogus node in a class body: each template it holds, then the
    /// stand-in.
    pub(super) fn push_bogus_class_members(
        &self,
        node: &JsSyntaxNode,
        members: &mut Vec<ClassElement>,
    ) {
        let span = self.span(node);
        let templates = self.convert_templates_in(span);
        let is_whole = is_whole_node(&templates, span);
        members.extend(
            templates
                .into_iter()
                .map(|template| ClassElement::GlimmerTemplate(Box::new(template))),
        );
        if !is_whole {
            members.push(ClassElement::recover(Recovery::Bogus, span, Vec::new()));
        }
    }

    /// The end of the last token before `slot` in `parent`, or before
    /// `parent` when the slot is its first.
    pub(super) fn get_missing_offset(&self, parent: &JsSyntaxNode, slot: usize) -> usize {
        debug_assert!(
            matches!(parent.slots().nth(slot), Some(SyntaxSlot::Empty { .. })),
            "slot {slot} of {:?} is not empty",
            parent.kind()
        );
        let last_token = parent
            .slots()
            .take(slot)
            .filter_map(|element| match element {
                SyntaxSlot::Node(node) => node.last_token(),
                SyntaxSlot::Token(token) => Some(token),
                SyntaxSlot::Empty { .. } => None,
            })
            .next_back()
            .or_else(|| parent.first_token().and_then(|token| token.prev_token()));
        match last_token {
            Some(token) => self.token_span(&token).end as usize,
            None => self.span(parent).start as usize,
        }
    }
}

/// Whether the templates are one template over the whole of `span`.
fn is_whole_node(templates: &[GlimmerTemplate], span: Span) -> bool {
    matches!(templates, [template] if template.span.0 == span)
}

fn make_identifier(recovery: Recovery, span: Span) -> RecoveredIdentifier {
    RecoveredIdentifier {
        decorators: Vec::new(),
        name: Text::Owned(String::new()),
        optional: false,
        type_annotation: None,
        recovered: recovery.to_text(),
        span,
    }
}

fn make_statement(recovery: Recovery, span: Span) -> RecoveredStatement {
    RecoveredStatement {
        expression: make_identifier(recovery, span),
        directive: None,
        recovered: recovery.to_text(),
        span,
    }
}

impl RecoverSlot for Expression {
    fn recover(recovery: Recovery, span: Span, mut templates: Vec<GlimmerTemplate>) -> Self {
        if is_whole_node(&templates, span) {
            if let Some(template) = templates.pop() {
                return Expression::GlimmerTemplate(Box::new(template));
            }
        }
        if templates.is_empty() {
            return Expression::Recovered(Box::new(make_identifier(recovery, span)));
        }
        Expression::RecoveredSequence(Box::new(RecoveredSequence {
            expressions: templates
                .into_iter()
                .map(|template| Expression::GlimmerTemplate(Box::new(template)))
                .collect(),
            recovered: recovery.to_text(),
            span,
        }))
    }
}

impl RecoverSlot for Statement {
    fn recover(recovery: Recovery, span: Span, mut templates: Vec<GlimmerTemplate>) -> Self {
        if is_whole_node(&templates, span) {
            if let Some(template) = templates.pop() {
                return Statement::GlimmerTemplate(Box::new(template));
            }
        }
        if templates.is_empty() {
            return Statement::Recovered(Box::new(make_statement(recovery, span)));
        }
        Statement::RecoveredBlock(Box::new(RecoveredBlock {
            body: templates
                .into_iter()
                .map(|template| Statement::GlimmerTemplate(Box::new(template)))
                .collect(),
            recovered: recovery.to_text(),
            span,
        }))
    }
}

impl RecoverSlot for Block {
    fn recover(recovery: Recovery, span: Span, templates: Vec<GlimmerTemplate>) -> Self {
        Block::Recovered(Box::new(RecoveredBlock {
            body: templates
                .into_iter()
                .map(|template| Statement::GlimmerTemplate(Box::new(template)))
                .collect(),
            recovered: recovery.to_text(),
            span,
        }))
    }
}

impl RecoverSlot for Declaration {
    fn recover(recovery: Recovery, span: Span, _templates: Vec<GlimmerTemplate>) -> Self {
        Declaration::Recovered(Box::new(make_statement(recovery, span)))
    }
}

impl RecoverSlot for Pattern {
    fn recover(recovery: Recovery, span: Span, _templates: Vec<GlimmerTemplate>) -> Self {
        Pattern::Recovered(Box::new(make_identifier(recovery, span)))
    }
}

impl RecoverSlot for AssignmentTarget {
    fn recover(recovery: Recovery, span: Span, _templates: Vec<GlimmerTemplate>) -> Self {
        AssignmentTarget::Recovered(Box::new(make_identifier(recovery, span)))
    }
}

impl RecoverSlot for ClassElement {
    fn recover(recovery: Recovery, span: Span, mut templates: Vec<GlimmerTemplate>) -> Self {
        if is_whole_node(&templates, span) {
            if let Some(template) = templates.pop() {
                return ClassElement::GlimmerTemplate(Box::new(template));
            }
        }
        ClassElement::Recovered(Box::new(RecoveredClassElement {
            body: templates
                .into_iter()
                .map(|template| Statement::GlimmerTemplate(Box::new(template)))
                .collect(),
            recovered: recovery.to_text(),
            span,
        }))
    }
}

impl RecoverSlot for ObjectMember {
    fn recover(recovery: Recovery, span: Span, templates: Vec<GlimmerTemplate>) -> Self {
        ObjectMember::Recovered(Box::new(RecoveredSpread {
            argument: Expression::recover(recovery, span, templates),
            recovered: recovery.to_text(),
            span,
        }))
    }
}

impl RecoverSlot for TsType {
    fn recover(recovery: Recovery, span: Span, _templates: Vec<GlimmerTemplate>) -> Self {
        TsType::Recovered(Box::new(RecoveredTsType {
            type_name: make_identifier(recovery, span),
            type_arguments: None,
            recovered: recovery.to_text(),
            span,
        }))
    }
}

impl RecoverSlot for TsTypeName {
    fn recover(recovery: Recovery, span: Span, _templates: Vec<GlimmerTemplate>) -> Self {
        TsTypeName::Recovered(Box::new(make_identifier(recovery, span)))
    }
}

impl RecoverSlot for TsSignature {
    fn recover(recovery: Recovery, span: Span, _templates: Vec<GlimmerTemplate>) -> Self {
        TsSignature::Recovered(Box::new(RecoveredTsSignature {
            computed: false,
            optional: false,
            readonly: false,
            key: make_identifier(recovery, span),
            type_annotation: None,
            accessibility: None,
            r#static: false,
            recovered: recovery.to_text(),
            span,
        }))
    }
}

impl RecoverSlot for ImportDeclarationSpecifier {
    fn recover(recovery: Recovery, span: Span, _templates: Vec<GlimmerTemplate>) -> Self {
        ImportDeclarationSpecifier::Recovered(Box::new(RecoveredImportSpecifier {
            imported: make_identifier(recovery, span),
            local: make_identifier(recovery, span),
            import_kind: Text::Owned("value".into()),
            recovered: recovery.to_text(),
            span,
        }))
    }
}

impl RecoverSlot for AnyExportSpecifier {
    fn recover(recovery: Recovery, span: Span, _templates: Vec<GlimmerTemplate>) -> Self {
        AnyExportSpecifier::Recovered(Box::new(RecoveredExportSpecifier {
            local: make_identifier(recovery, span),
            exported: make_identifier(recovery, span),
            export_kind: Text::Owned("value".into()),
            recovered: recovery.to_text(),
            span,
        }))
    }
}

#[cfg(test)]
mod tests {
    use biome_js_syntax::AnyJsRoot;
    use biome_rowan::AstNode;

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

    fn assert_identifier(identifier: &RecoveredIdentifier, recovered: &str, span: Span) {
        assert_eq!(get_text("", &identifier.name), "");
        assert_eq!(get_text("", &identifier.recovered), recovered);
        assert_eq!(identifier.span, span);
    }

    fn get_first_declarator(program: &Program) -> &VariableDeclarator {
        match &program.body[0] {
            Statement::Declaration(Declaration::Variable(declaration)) => {
                &declaration.declarations[0]
            }
            other => panic!("expected a variable declaration, got {other:?}"),
        }
    }

    /// The template of a file that is only `<template>a</template>`.
    fn make_template() -> GlimmerTemplate {
        match convert("<template>a</template>", FileKind::Gjs).body.pop() {
            Some(Statement::GlimmerTemplate(template)) => *template,
            other => panic!("expected a template, got {other:?}"),
        }
    }

    #[test]
    fn puts_a_missing_expression_after_the_token_before_it() {
        let program = convert("let x = ;", FileKind::Gjs);
        let Some(Expression::Recovered(identifier)) = &get_first_declarator(&program).init else {
            panic!("expected a recovered initializer");
        };
        assert_identifier(identifier, "missing", Span::empty(7));
    }

    #[test]
    fn puts_a_missing_list_item_after_the_separator_before_it() {
        let program = convert("let a, , b;", FileKind::Gjs);
        let Statement::Declaration(Declaration::Variable(declaration)) = &program.body[0] else {
            panic!("expected a variable declaration");
        };
        assert_eq!(declaration.declarations.len(), 3);
        let Pattern::Recovered(identifier) = &declaration.declarations[1].id else {
            panic!("expected a recovered binding");
        };
        assert_identifier(identifier, "missing", Span::empty(6));
        assert_eq!(declaration.declarations[1].span, Span::empty(6));
    }

    #[test]
    fn puts_a_missing_first_item_after_the_token_before_its_parent() {
        let program = convert("import { , } from 'b';", FileKind::Gjs);
        let Statement::Import(import) = &program.body[0] else {
            panic!("expected an import");
        };
        let ImportDeclarationSpecifier::Recovered(specifier) = &import.specifiers[0] else {
            panic!("expected a recovered specifier");
        };
        assert_eq!(get_text("", &specifier.recovered), "missing");
        assert_eq!(specifier.span, Span::empty(8));
        assert_identifier(&specifier.local, "missing", Span::empty(8));
    }

    #[test]
    fn recovers_missing_statements() {
        let program = convert("export", FileKind::Gjs);
        let Statement::Recovered(statement) = &program.body[0] else {
            panic!("expected a recovered statement, got {:?}", program.body[0]);
        };
        assert_eq!(get_text("", &statement.recovered), "missing");
        assert_eq!(statement.span, Span::empty(6));
        assert_identifier(&statement.expression, "missing", Span::empty(6));
        // A missing source gives a stand-in for the whole import.
        let program = convert("import a, { b } from;", FileKind::Gjs);
        assert!(
            matches!(&program.body[0], Statement::Recovered(statement) if statement.span == Span::empty(20))
        );
    }

    #[test]
    fn recovers_missing_and_bogus_specifiers() {
        let program = convert("import { a as } from 'b';", FileKind::Gjs);
        let Statement::Import(import) = &program.body[0] else {
            panic!("expected an import");
        };
        assert!(matches!(
            &import.specifiers[0],
            ImportDeclarationSpecifier::Recovered(specifier) if specifier.span == Span::empty(13)
        ));
        let program = convert("import { 1 } from 'b';", FileKind::Gjs);
        let Statement::Import(import) = &program.body[0] else {
            panic!("expected an import");
        };
        let ImportDeclarationSpecifier::Recovered(specifier) = &import.specifiers[0] else {
            panic!("expected a recovered specifier");
        };
        assert_eq!(get_text("", &specifier.recovered), "bogus");
        assert_eq!(specifier.span, Span::new(9, 10));
        let program = convert("export { a as } ;", FileKind::Gjs);
        let Statement::ExportNamed(export) = &program.body[0] else {
            panic!("expected an export");
        };
        let AnyExportSpecifier::Recovered(specifier) = &export.specifiers[0] else {
            panic!("expected a recovered specifier");
        };
        assert_eq!(specifier.span, Span::empty(13));
        assert_identifier(&specifier.exported, "missing", Span::empty(13));
    }

    #[test]
    fn recovers_missing_types() {
        let program = convert("let a: = 1;", FileKind::Gts);
        let Pattern::Identifier(identifier) = &get_first_declarator(&program).id else {
            panic!("expected an identifier");
        };
        let Some(annotation) = &identifier.type_annotation else {
            panic!("expected a type annotation");
        };
        let TsType::Recovered(ty) = &annotation.type_annotation else {
            panic!("expected a recovered type");
        };
        assert_eq!(ty.span, Span::empty(6));
        assert_identifier(&ty.type_name, "missing", Span::empty(6));
        let program = convert("class A extends B<,> {}", FileKind::Gts);
        let Statement::Declaration(Declaration::Class(class)) = &program.body[0] else {
            panic!("expected a class");
        };
        let Some(arguments) = &class.super_type_arguments else {
            panic!("expected type arguments");
        };
        let spans: Vec<Span> = arguments
            .params
            .iter()
            .map(|ty| match ty {
                TsType::Recovered(ty) => ty.span,
                other => panic!("expected a recovered type, got {other:?}"),
            })
            .collect();
        assert_eq!(spans, vec![Span::empty(18), Span::empty(19)]);
    }

    #[test]
    fn keeps_the_templates_of_a_bogus_statement_before_its_stand_in() {
        let source = "@ class A { <template>x</template> }";
        let program = convert(source, FileKind::Gjs);
        assert_eq!(program.body.len(), 2);
        let Statement::GlimmerTemplate(template) = &program.body[0] else {
            panic!("expected a template, got {:?}", program.body[0]);
        };
        assert_eq!(template.span.0, Span::new(12, 34));
        let Statement::Recovered(statement) = &program.body[1] else {
            panic!("expected a recovered statement");
        };
        assert_eq!(get_text(source, &statement.recovered), "bogus");
        assert_eq!(statement.span, Span::new(0, 36));
    }

    #[test]
    fn keeps_the_templates_of_a_bogus_expression() {
        let source = "let x = @ class A { <template>a</template> <template>b</template> };";
        let program = convert(source, FileKind::Gjs);
        let Some(Expression::RecoveredSequence(sequence)) = &get_first_declarator(&program).init
        else {
            panic!("expected a recovered sequence");
        };
        assert_eq!(get_text(source, &sequence.recovered), "bogus");
        assert_eq!(sequence.span, Span::new(8, 67));
        let contents: Vec<&str> = sequence
            .expressions
            .iter()
            .map(|expression| match expression {
                Expression::GlimmerTemplate(template) => get_text(source, &template.contents),
                other => panic!("expected a template, got {other:?}"),
            })
            .collect();
        assert_eq!(contents, vec!["a", "b"]);
    }

    #[test]
    fn keeps_the_templates_of_a_bogus_class_member() {
        let source = "@ class A { <template>x</template> }";
        let file = parse_file(source, FileKind::Gjs);
        let converter = Converter {
            file: &file,
            source,
            is_ts: false,
            file_lines: std::cell::OnceCell::new(),
        };
        let AnyJsRoot::JsModule(module) = &file.root else {
            panic!("expected a module");
        };
        let Some(bogus) = module.items().syntax().first_child() else {
            panic!("expected a bogus statement");
        };
        let mut members = Vec::new();
        converter.push_bogus_class_members(&bogus, &mut members);
        assert!(matches!(&members[0], ClassElement::GlimmerTemplate(_)));
        let ClassElement::Recovered(member) = &members[1] else {
            panic!("expected a recovered member");
        };
        assert!(member.body.is_empty());
        assert_eq!(member.span, Span::new(0, 36));
        // A bogus member with no template is an empty static block.
        let source = "class A { ) }";
        let file = parse_file(source, FileKind::Gjs);
        let converter = Converter {
            file: &file,
            source,
            is_ts: false,
            file_lines: std::cell::OnceCell::new(),
        };
        let Some(bogus) = file
            .root
            .syntax()
            .descendants()
            .find(|node| node.kind() == biome_js_syntax::JsSyntaxKind::JS_BOGUS_MEMBER)
        else {
            panic!("expected a bogus member");
        };
        let mut members = Vec::new();
        converter.push_bogus_class_members(&bogus, &mut members);
        assert!(matches!(
            &members[..],
            [ClassElement::Recovered(member)] if member.span == Span::new(10, 11)
        ));
    }

    #[test]
    fn gives_a_whole_template_its_slot() {
        let template = make_template();
        let span = template.span.0;
        let templates = || vec![template.clone()];
        assert!(matches!(
            Expression::recover(Recovery::Bogus, span, templates()),
            Expression::GlimmerTemplate(_)
        ));
        assert!(matches!(
            Statement::recover(Recovery::Bogus, span, templates()),
            Statement::GlimmerTemplate(_)
        ));
        assert!(matches!(
            ClassElement::recover(Recovery::Bogus, span, templates()),
            ClassElement::GlimmerTemplate(_)
        ));
    }

    #[test]
    fn holds_templates_in_a_slot_for_one_node() {
        let template = make_template();
        let span = Span::new(0, template.span.0.end as usize + 1);
        let templates = || vec![template.clone()];
        let Statement::RecoveredBlock(block) =
            Statement::recover(Recovery::Bogus, span, templates())
        else {
            panic!("expected a recovered block");
        };
        assert!(matches!(&block.body[..], [Statement::GlimmerTemplate(_)]));
        let ClassElement::Recovered(member) =
            ClassElement::recover(Recovery::Bogus, span, templates())
        else {
            panic!("expected a recovered member");
        };
        assert!(matches!(&member.body[..], [Statement::GlimmerTemplate(_)]));
        let ObjectMember::Recovered(spread) =
            ObjectMember::recover(Recovery::Bogus, span, templates())
        else {
            panic!("expected a recovered spread");
        };
        assert!(matches!(&spread.argument, Expression::RecoveredSequence(_)));
        // Slots that cannot hold a template drop it.
        assert!(matches!(
            TsType::recover(Recovery::Bogus, span, templates()),
            TsType::Recovered(_)
        ));
        assert!(matches!(
            Pattern::recover(Recovery::Bogus, span, templates()),
            Pattern::Recovered(_)
        ));
        assert!(matches!(
            TsSignature::recover(Recovery::Bogus, span, templates()),
            TsSignature::Recovered(signature) if signature.span == span
        ));
    }
}
