//! Converts Biome's tree of a gjs or gts file into ESTree nodes, with each
//! template's Glimmer tree in ember-estree's shape.
//!
//! Each file here converts one family of Biome nodes. A Biome node with no
//! conversion yet becomes an [Unconverted] node, and so does a required
//! child that Biome could not parse.

mod classes;
mod glimmer;
mod literals;
mod modules;
mod statements;

use biome_js_syntax::{AnyJsExpression, AnyJsRoot, JsSyntaxNode, JsSyntaxToken};
use biome_rowan::{AstNode, SyntaxResult, TextRange};

use super::nodes::*;
use super::values::{Span, Text};
use crate::gjs::{FileKind, ParsedFile};

/// The `biomeKind` of the placeholder for a required child that is missing.
pub const MISSING_KIND: &str = "MISSING";

/// Converts a parsed file into its ESTree program.
pub fn convert_file(file: &ParsedFile, source: &str) -> Program {
    let converter = Converter {
        file,
        source,
        is_ts: file.kind == FileKind::Gts,
    };
    converter.convert_root(&file.root)
}

pub(super) struct Converter<'a> {
    file: &'a ParsedFile,
    source: &'a str,
    /// Whether TypeScript properties get values. They are written either way.
    is_ts: bool,
}

impl Converter<'_> {
    fn convert_root(&self, root: &AnyJsRoot) -> Program {
        let file_end = self.source.len();
        let (hashbang, mut body) = match root {
            AnyJsRoot::JsModule(module) => (
                module
                    .interpreter_token()
                    .map(|token| self.convert_hashbang(&token)),
                self.convert_directives(module.directives()),
            ),
            AnyJsRoot::JsScript(script) => (
                script
                    .interpreter_token()
                    .map(|token| self.convert_hashbang(&token)),
                self.convert_directives(script.directives()),
            ),
            _ => (None, Vec::new()),
        };
        let mut is_module = self.file.kind == FileKind::Gjs;
        match root {
            AnyJsRoot::JsModule(module) => {
                for item in module.items() {
                    is_module |= statements::is_module_declaration(&item);
                    body.push(self.convert_module_item(&item));
                }
            }
            AnyJsRoot::JsScript(script) => {
                for statement in script.statements() {
                    body.push(self.convert_statement(&statement));
                }
            }
            _ => body.push(Statement::Unconverted(self.unconverted(root.syntax()))),
        }
        // oxc starts a TypeScript program at its first statement, or at the
        // end when there is none, and a JavaScript program at 0.
        let start = match body.first() {
            _ if !self.is_ts => 0,
            Some(statement) => get_statement_span(statement).start as usize,
            None => file_end,
        };
        Program {
            body,
            source_type: Text::Owned(if is_module { "module" } else { "script" }.into()),
            hashbang,
            span: Span::new(start, file_end),
        }
    }

    fn convert_hashbang(&self, token: &JsSyntaxToken) -> Hashbang {
        let span = self.token_span(token);
        let text = token.text_trimmed();
        let value_start = span.start as usize + text.len().min(2);
        let value = text.get(2..).unwrap_or_default();
        Hashbang {
            value: Text::Source(Span::new(value_start, value_start + value.trim_end().len())),
            span,
        }
    }

    /// The span of a node, without the trivia around it.
    pub(super) fn span(&self, node: &JsSyntaxNode) -> Span {
        to_span(node.text_trimmed_range())
    }

    pub(super) fn token_span(&self, token: &JsSyntaxToken) -> Span {
        to_span(token.text_trimmed_range())
    }

    /// A token's text, as a slice of the file.
    pub(super) fn token_text(&self, token: &JsSyntaxToken) -> Text {
        Text::Source(self.token_span(token))
    }

    /// The placeholder for a node with no conversion yet.
    pub(super) fn unconverted(&self, node: &JsSyntaxNode) -> Box<Unconverted> {
        Box::new(Unconverted {
            biome_kind: Text::Owned(format!("{:?}", node.kind())),
            span: self.span(node),
        })
    }

    /// The placeholder for a required child that Biome could not parse. It
    /// is empty, at the end of its parent.
    pub(super) fn missing(&self, parent: &JsSyntaxNode) -> Box<Unconverted> {
        let end = usize::from(parent.text_trimmed_range().end());
        Box::new(Unconverted {
            biome_kind: Text::Owned(MISSING_KIND.into()),
            span: Span::empty(end),
        })
    }

    /// Converts an expression, or gives the placeholder for a missing one.
    pub(super) fn convert_required_expression(
        &self,
        expression: SyntaxResult<AnyJsExpression>,
        parent: &JsSyntaxNode,
    ) -> Expression {
        match expression {
            Ok(expression) => self.convert_expression(&expression),
            Err(_) => Expression::Unconverted(self.missing(parent)),
        }
    }

    pub(super) fn convert_expression(&self, expression: &AnyJsExpression) -> Expression {
        match expression {
            AnyJsExpression::AnyJsLiteralExpression(literal) => self.convert_literal(literal),
            AnyJsExpression::JsIdentifierExpression(identifier) => match identifier.name() {
                Ok(name) => match name.value_token() {
                    Ok(token) => Expression::Identifier(Box::new(self.make_identifier(&token))),
                    Err(_) => Expression::Unconverted(self.missing(identifier.syntax())),
                },
                Err(_) => Expression::Unconverted(self.missing(identifier.syntax())),
            },
            AnyJsExpression::JsGlimmerTemplate(template) => match self.convert_template(template) {
                Some(template) => Expression::GlimmerTemplate(template),
                None => Expression::Unconverted(self.unconverted(template.syntax())),
            },
            _ => Expression::Unconverted(self.unconverted(expression.syntax())),
        }
    }

    /// An identifier from its name token. The name has its escapes decoded.
    pub(super) fn make_identifier(&self, token: &JsSyntaxToken) -> Identifier {
        let text = token.text_trimmed();
        let name = if text.contains('\\') {
            Text::Owned(biome_js_syntax::unescape_js_identifier(text).into_owned())
        } else {
            self.token_text(token)
        };
        Identifier {
            decorators: Vec::new(),
            name,
            optional: false,
            type_annotation: None,
            span: self.token_span(token),
        }
    }

    /// `"value"`, or `"type"` when there is a `type` keyword.
    pub(super) fn get_import_kind(&self, type_token: Option<JsSyntaxToken>) -> Text {
        Text::Owned(
            if type_token.is_some() {
                "type"
            } else {
                "value"
            }
            .into(),
        )
    }
}

fn to_span(range: TextRange) -> Span {
    Span::new(usize::from(range.start()), usize::from(range.end()))
}

fn get_statement_span(statement: &Statement) -> Span {
    match statement {
        Statement::Expression(node) => node.span,
        Statement::Directive(node) => node.span,
        Statement::Variable(node) => node.span,
        Statement::Class(node) => node.span,
        Statement::Import(node) => node.span,
        Statement::ExportNamed(node) => node.span,
        Statement::ExportDefault(node) => node.span,
        Statement::GlimmerTemplate(node) => node.span.0,
        Statement::Unconverted(node) => node.span,
    }
}

#[cfg(test)]
mod tests;
