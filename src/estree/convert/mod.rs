//! Converts Biome's tree of a gjs or gts file into ESTree nodes, with each
//! template's Glimmer tree in ember-estree's shape.
//!
//! Each file here converts one family of Biome nodes, and the matching file
//! of `src/estree/nodes` holds that family's ESTree nodes. A dispatcher,
//! such as `convert_expression`, has an arm for every Biome kind, which
//! calls a method in the file of the family that owns the kind. A Biome
//! node with no conversion yet becomes an [Unconverted] node.
//!
//! A required child that Biome could not parse, and a bogus node, become
//! the stand-ins of `recovery.rs`.

mod classes;
mod comments;
mod expressions;
mod functions;
mod glimmer;
mod literals;
mod modules;
mod patterns;
mod recovery;
mod statements;
mod tokens;
mod ts_declarations;
mod ts_types;

use std::cell::OnceCell;

use biome_js_syntax::{AnyJsExpression, AnyJsRoot, JsSyntaxNode, JsSyntaxToken};
use biome_rowan::{AstNode, AstNodeList, SyntaxResult, TextRange};

use super::nodes::*;
use super::values::{Span, Text};
use crate::gjs::{FileKind, ParsedFile};
use crate::source::LineIndex;

use recovery::RecoverSlot;

pub use tokens::{FileTokens, TemplateTokens, Token, TokenKind};

/// The ESTree tree of a whole file: the program, and the comments that
/// `File.comments` lists.
pub struct ConvertedFile {
    pub program: Program,
    pub comments: Vec<Comment>,
}

/// Converts a parsed file into its ESTree program and comments.
pub fn convert_file(file: &ParsedFile, source: &str) -> ConvertedFile {
    let converter = Converter {
        file,
        source,
        is_ts: file.kind == FileKind::Gts,
        file_lines: OnceCell::new(),
    };
    ConvertedFile {
        program: converter.convert_root(&file.root),
        comments: converter.convert_comments(&file.root),
    }
}

/// The tokens of a parsed file, for `program.tokens`.
pub fn convert_tokens(file: &ParsedFile, source: &str) -> FileTokens {
    let converter = Converter {
        file,
        source,
        is_ts: file.kind == FileKind::Gts,
        file_lines: OnceCell::new(),
    };
    converter.convert_tokens(&file.root)
}

pub(super) struct Converter<'a> {
    file: &'a ParsedFile,
    source: &'a str,
    /// Whether TypeScript properties get values. They are written either way.
    is_ts: bool,
    /// The lines of the whole file, by the rule every `loc` uses. They are
    /// found at the first template error, whose message quotes a position.
    file_lines: OnceCell<LineIndex>,
}

impl Converter<'_> {
    fn convert_root(&self, root: &AnyJsRoot) -> Program {
        let file_end = self.source.len();
        if self.file.kind == FileKind::Hbs {
            // The whole file is one template, as ember-estree's
            // `templateOnly` gives it.
            return Program {
                body: vec![Statement::GlimmerTemplate(Box::new(self.convert_tag(0)))],
                source_type: Text::Owned("module".into()),
                hashbang: None,
                span: Span::new(0, file_end),
            };
        }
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
        // The start of the first directive or statement in Biome's tree.
        let mut first_start = match root {
            AnyJsRoot::JsModule(module) => module.directives().syntax().first_token(),
            AnyJsRoot::JsScript(script) => script.directives().syntax().first_token(),
            _ => None,
        }
        .map(|token| self.token_span(&token).start as usize);
        let mut is_module = self.file.kind == FileKind::Gjs;
        match root {
            AnyJsRoot::JsModule(module) => {
                let items = module.items();
                is_module |= items
                    .iter()
                    .any(|item| statements::has_module_syntax(&item));
                first_start = first_start.or_else(|| self.get_first_token_start(items.syntax()));
                body.extend(self.convert_module_items(&items));
            }
            AnyJsRoot::JsScript(script) => {
                let statements = script.statements();
                first_start =
                    first_start.or_else(|| self.get_first_token_start(statements.syntax()));
                body.extend(self.convert_statements(&statements));
            }
            _ => body.push(Statement::Unconverted(self.unconverted(root.syntax()))),
        }
        // oxc starts a TypeScript program at its first statement, or at the
        // end when there is none, and a JavaScript program at 0.
        let start = if self.is_ts {
            first_start.unwrap_or(file_end)
        } else {
            0
        };
        Program {
            body,
            source_type: Text::Owned(if is_module { "module" } else { "script" }.into()),
            hashbang,
            span: Span::new(start, file_end),
        }
    }

    fn get_first_token_start(&self, node: &JsSyntaxNode) -> Option<usize> {
        node.first_token()
            .map(|token| self.token_span(&token).start as usize)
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

    /// Converts a required child, or gives the stand-in for a missing one.
    /// `slot` is the child's index in `parent`, which is the position of its
    /// field in Biome's `...Fields` struct of the parent's kind.
    pub(super) fn convert_required<Child, Result: RecoverSlot>(
        &self,
        child: SyntaxResult<Child>,
        parent: &JsSyntaxNode,
        slot: usize,
        convert: impl FnOnce(&Child) -> Result,
    ) -> Result {
        match child {
            Ok(child) => convert(&child),
            Err(_) => self.missing(parent, slot),
        }
    }

    /// Converts an expression, or gives the stand-in for a missing one.
    pub(super) fn convert_required_expression(
        &self,
        expression: SyntaxResult<AnyJsExpression>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> Expression {
        self.convert_required(expression, parent, slot, |expression| {
            self.convert_expression(expression)
        })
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

#[cfg(test)]
mod tests;
