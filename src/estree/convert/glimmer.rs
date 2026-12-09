//! Templates: the Glimmer tree of each tag, in ember-estree's shape.

use std::cell::OnceCell;

use biome_js_syntax::JsGlimmerTemplate;
use biome_rowan::AstNode;

use super::Converter;
use crate::ast;
use crate::estree::nodes::*;
use crate::estree::values::{GlimmerSpan, Loc, Span, StripCode, Text};
use crate::parser::ParseError;
use crate::source::{LineBreaks, LineIndex, Source, SourceSpan};
use crate::transfer::{DEFAULT_STRIP_FLAGS, EMPTY_STRIP_FLAGS};

impl Converter<'_> {
    /// The template of a tag, or `None` when no tag starts there.
    pub(super) fn convert_template(
        &self,
        template: &JsGlimmerTemplate,
    ) -> Option<Box<GlimmerTemplate>> {
        let start = usize::from(template.syntax().text_trimmed_range().start());
        let index = self.file.find_tag(start)?;
        Some(Box::new(self.convert_tag(index)))
    }

    /// The templates of the tags that start in `span`, such as those in a
    /// bogus node, in source order.
    pub(super) fn convert_templates_in(&self, span: Span) -> Vec<GlimmerTemplate> {
        let tags = &self.file.tags;
        let first = tags.partition_point(|tag| tag.start < span.start as usize);
        let end = tags.partition_point(|tag| tag.start < span.end as usize);
        (first..end).map(|index| self.convert_tag(index)).collect()
    }

    /// The template of `self.file.tags[index]`.
    pub(super) fn convert_tag(&self, index: usize) -> GlimmerTemplate {
        let tag = &self.file.tags[index];
        self.make_template_converter(index)
            .convert(&self.file.templates[index], Span::new(tag.start, tag.end))
    }

    /// The comments and text nodes of the template of
    /// `self.file.tags[index]` that its tokens need.
    pub(super) fn collect_template_marks(&self, index: usize) -> TemplateMarks {
        let mut marks = TemplateMarks::default();
        self.make_template_converter(index)
            .collect_marks(&self.file.templates[index].body, &mut marks);
        marks
    }

    fn make_template_converter(&self, index: usize) -> TemplateConverter<'_> {
        let tag = &self.file.tags[index];
        let content = &self.source[tag.content_start..tag.content_end];
        TemplateConverter {
            content,
            content_start: tag.content_start,
            source: Source::new(content, None),
            file_text: self.source,
            file_lines: &self.file_lines,
        }
    }
}

/// The comments and text nodes of a template that its tokens are built
/// from, in the order ember-estree's `processTemplate` collects them: the
/// order its walk of the Glimmer tree visits them.
#[derive(Default)]
pub(super) struct TemplateMarks {
    /// Every comment.
    pub comments: Vec<Span>,
    /// The text nodes that are not only whitespace, and every text node
    /// that is the whole value of an attribute and is not empty.
    pub texts: Vec<Span>,
}

/// Converts the tree of one template, whose spans are in its content.
struct TemplateConverter<'a> {
    content: &'a str,
    /// Where the content starts in the file, in bytes.
    content_start: usize,
    source: Source,
    file_text: &'a str,
    file_lines: &'a OnceCell<LineIndex>,
}

impl TemplateConverter<'_> {
    fn convert(&self, template: &ast::Template, tag_span: Span) -> GlimmerTemplate {
        GlimmerTemplate {
            body: self.convert_statements(&template.body),
            block_params: Vec::new(),
            errors: template
                .errors
                .iter()
                .flatten()
                .map(|error| self.convert_error(error))
                .collect(),
            block_param_nodes: Vec::new(),
            contents: Text::Source(Span::new(
                self.content_start,
                self.content_start + self.content.len(),
            )),
            span: GlimmerSpan(tag_span),
        }
    }

    /// The span of a node in the file. A span with no place in the content
    /// is at the line and column it records, which is the start for most.
    fn file_span(&self, span: &SourceSpan) -> Span {
        let (start, end) = span.offsets(&self.source).unwrap_or_else(|| {
            let location = span.loc(&self.source);
            let start = self.source.offset_for_position(location.start).unwrap_or(0);
            let end = self
                .source
                .offset_for_position(location.end)
                .unwrap_or(start);
            (start, end)
        });
        Span::new(self.content_start + start, self.content_start + end)
    }

    fn glimmer_span(&self, span: &SourceSpan) -> GlimmerSpan {
        GlimmerSpan(self.file_span(span))
    }

    /// The line, from 1, and the column, in UTF-16 code units from 0, of a
    /// byte offset in the file, as every `loc` gives them.
    fn file_position(&self, offset: usize) -> (usize, usize) {
        let lines = self
            .file_lines
            .get_or_init(|| LineIndex::with_breaks(self.file_text, LineBreaks::JavaScript));
        let line_index = lines.line_index(offset);
        let line_start = lines.line_start(line_index);
        let column = lines.utf16_offset(offset) - lines.utf16_offset(line_start);
        (line_index + 1, column)
    }

    /// The error with the line and column in its message counted in the
    /// file, where the parser counted them in the template.
    fn convert_error(&self, error: &ParseError) -> TemplateError {
        let text = |value: &str| Text::Owned(value.to_owned());
        match error {
            ParseError::Syntax(syntax) => {
                let span = self.glimmer_span(&syntax.location);
                let (line, column) = self.file_position(span.0.start as usize);
                TemplateError {
                    name: text("SyntaxError"),
                    message: Text::Owned(syntax.message_at(&self.source, line, column)),
                    code: Some(text(&syntax.code)),
                    span: Some(span),
                }
            }
            ParseError::Handlebars(handlebars) => {
                let message = match handlebars.quoted_offset {
                    Some(offset) => {
                        let (line, column) = self.file_position(self.content_start + offset);
                        handlebars.message_at(line, column)
                    }
                    None => handlebars.message.clone(),
                };
                TemplateError {
                    name: text("Error"),
                    message: Text::Owned(message),
                    code: None,
                    span: handlebars.span.map(|span| {
                        GlimmerSpan(Span::new(
                            self.content_start + span.start,
                            self.content_start + span.end,
                        ))
                    }),
                }
            }
            _ => TemplateError {
                name: text("Error"),
                message: Text::Owned(error.message()),
                code: None,
                span: None,
            },
        }
    }

    /// Converts the statements of a body, leaving out the text nodes that
    /// are only whitespace, as ember-estree does.
    fn convert_statements(&self, statements: &[ast::Statement]) -> Vec<GlimmerStatement> {
        statements
            .iter()
            .filter(|statement| {
                !matches!(statement, ast::Statement::Text(text) if is_js_whitespace(&text.chars))
            })
            .map(|statement| self.convert_statement(statement))
            .collect()
    }

    fn convert_statement(&self, statement: &ast::Statement) -> GlimmerStatement {
        match statement {
            ast::Statement::Mustache(mustache) => {
                GlimmerStatement::Mustache(Box::new(self.convert_mustache(mustache)))
            }
            ast::Statement::Block(block) => {
                GlimmerStatement::Block(Box::new(self.convert_block_statement(block)))
            }
            ast::Statement::Comment(comment) => {
                GlimmerStatement::Comment(Box::new(GlimmerCommentStatement {
                    value: Text::Owned(comment.value.clone()),
                    span: self.glimmer_span(&comment.loc),
                }))
            }
            ast::Statement::MustacheComment(comment) => {
                GlimmerStatement::MustacheComment(Box::new(self.convert_mustache_comment(comment)))
            }
            ast::Statement::Element(element) => {
                GlimmerStatement::Element(Box::new(self.convert_element(element)))
            }
            ast::Statement::Text(text) => GlimmerStatement::Text(Box::new(self.convert_text(text))),
        }
    }

    fn collect_marks(&self, statements: &[ast::Statement], marks: &mut TemplateMarks) {
        for statement in statements {
            match statement {
                ast::Statement::Block(block) => {
                    self.collect_marks(&block.program.body, marks);
                    if let Some(inverse) = &block.inverse {
                        self.collect_marks(&inverse.body, marks);
                    }
                }
                ast::Statement::Comment(comment) => {
                    marks.comments.push(self.file_span(&comment.loc))
                }
                ast::Statement::MustacheComment(comment) => {
                    marks.comments.push(self.file_span(&comment.loc))
                }
                ast::Statement::Element(element) => {
                    for attribute in &element.attributes {
                        match &attribute.value {
                            ast::AttrValue::Text(text) => {
                                // The value of an attribute with no value,
                                // such as `disabled`, is an empty text node
                                // with no source text, so it is no token.
                                let span = self.file_span(&text.loc);
                                if span.start < span.end {
                                    marks.texts.push(span);
                                }
                            }
                            ast::AttrValue::Concat(concat) => {
                                for part in &concat.parts {
                                    if let ast::AttrPart::Text(text) = part {
                                        self.collect_text(text, marks);
                                    }
                                }
                            }
                            ast::AttrValue::Mustache(_) => {}
                        }
                    }
                    self.collect_marks(&element.children, marks);
                    for comment in &element.comments {
                        marks.comments.push(self.file_span(&comment.loc));
                    }
                }
                ast::Statement::Text(text) => self.collect_text(text, marks),
                ast::Statement::Mustache(_) => {}
            }
        }
    }

    fn collect_text(&self, text: &ast::TextNode, marks: &mut TemplateMarks) {
        if !is_js_whitespace(&text.chars) {
            marks.texts.push(self.file_span(&text.loc));
        }
    }

    fn convert_mustache(&self, mustache: &ast::MustacheStatement) -> GlimmerMustacheStatement {
        GlimmerMustacheStatement {
            path: self.convert_expression(&mustache.path),
            params: self.convert_expressions(&mustache.params),
            hash: self.convert_optional_hash(&mustache.hash),
            trusting: mustache.trusting,
            strip: encode_strip_flags(&mustache.strip),
            span: self.glimmer_span(&mustache.loc),
        }
    }

    fn convert_block_statement(&self, block: &ast::BlockStatement) -> GlimmerBlockStatement {
        // As in the Glimmer transfer: a raw block's flags are `{}`, and a
        // block with no inverse has upstream's default inverse flags.
        let strip = |flags: &ast::StripFlags| {
            if block.raw {
                StripCode(EMPTY_STRIP_FLAGS)
            } else {
                encode_strip_flags(flags)
            }
        };
        let inverse_strip = if !block.raw && block.inverse.is_none() {
            StripCode(DEFAULT_STRIP_FLAGS)
        } else {
            strip(&block.inverse_strip)
        };
        GlimmerBlockStatement {
            path: self.convert_expression(&block.path),
            params: self.convert_expressions(&block.params),
            hash: self.convert_optional_hash(&block.hash),
            program: self.convert_block(&block.program),
            inverse: block
                .inverse
                .as_ref()
                .map(|inverse| self.convert_block(inverse)),
            open_strip: strip(&block.open_strip),
            inverse_strip,
            close_strip: strip(&block.close_strip),
            span: self.glimmer_span(&block.loc),
        }
    }

    fn convert_block(&self, block: &ast::Block) -> GlimmerBlock {
        GlimmerBlock {
            body: self.convert_statements(&block.body),
            params: block
                .params
                .iter()
                .map(|param| self.convert_raw_var_head(param))
                .collect(),
            block_params: get_param_names(&block.params),
            chained: block.chained,
            block_param_nodes: self.convert_block_param_nodes(&block.params),
            span: self.glimmer_span(&block.loc),
        }
    }

    fn convert_block_param_nodes(&self, params: &[ast::VarHead]) -> Vec<GlimmerBlockParam> {
        params
            .iter()
            .map(|param| GlimmerBlockParam {
                name: Text::Owned(param.name.clone()),
                original: Text::Owned(param.name.clone()),
                span: self.glimmer_span(&param.loc),
            })
            .collect()
    }

    fn convert_mustache_comment(
        &self,
        comment: &ast::MustacheCommentStatement,
    ) -> GlimmerMustacheCommentStatement {
        let span = self.file_span(&comment.loc);
        let start = span.start as usize - self.content_start;
        GlimmerMustacheCommentStatement {
            value: Text::Owned(comment.value.clone()),
            long_form: self.content.get(start..start + 4) == Some("{{!-"),
            span: GlimmerSpan(span),
        }
    }

    fn convert_element(&self, element: &ast::ElementNode) -> GlimmerElementNode {
        let tag = element.path.original();
        let head = element.path.head.original().to_owned();
        GlimmerElementNode {
            path: self.convert_raw_path(&element.path),
            attributes: element
                .attributes
                .iter()
                .map(|attribute| GlimmerAttrNode {
                    name: Text::Owned(attribute.name.clone()),
                    value: self.convert_attr_value(&attribute.value),
                    span: self.glimmer_span(&attribute.loc),
                })
                .collect(),
            modifiers: element
                .modifiers
                .iter()
                .map(|modifier| GlimmerElementModifierStatement {
                    path: self.convert_expression(&modifier.path),
                    params: self.convert_expressions(&modifier.params),
                    hash: self.convert_hash(&modifier.hash),
                    span: self.glimmer_span(&modifier.loc),
                })
                .collect(),
            params: element
                .params
                .iter()
                .map(|param| self.convert_raw_var_head(param))
                .collect(),
            children: self.convert_statements(&element.children),
            comments: element
                .comments
                .iter()
                .map(|comment| self.convert_mustache_comment(comment))
                .collect(),
            open_tag: Loc(self.file_span(&element.open_tag)),
            close_tag: element
                .close_tag
                .as_ref()
                .map(|span| Loc(self.file_span(span))),
            tag: Text::Owned(tag.clone()),
            block_params: get_param_names(&element.params),
            self_closing: element.self_closing,
            name: Text::Owned(tag),
            block_param_nodes: self.convert_block_param_nodes(&element.params),
            parts: vec![GlimmerElementNodePart {
                original: Text::Owned(head.clone()),
                name: Text::Owned(head),
                span: self.glimmer_span(element.path.head.loc()),
            }],
            span: self.glimmer_span(&element.loc),
        }
    }

    fn convert_attr_value(&self, value: &ast::AttrValue) -> GlimmerAttrValue {
        match value {
            ast::AttrValue::Text(text) => GlimmerAttrValue::Text(Box::new(self.convert_text(text))),
            ast::AttrValue::Mustache(mustache) => {
                GlimmerAttrValue::Mustache(Box::new(self.convert_mustache(mustache)))
            }
            ast::AttrValue::Concat(concat) => {
                GlimmerAttrValue::Concat(Box::new(GlimmerConcatStatement {
                    parts: concat
                        .parts
                        .iter()
                        .map(|part| match part {
                            ast::AttrPart::Text(text) => {
                                GlimmerAttrPart::Text(Box::new(self.convert_text(text)))
                            }
                            ast::AttrPart::Mustache(mustache) => {
                                GlimmerAttrPart::Mustache(Box::new(self.convert_mustache(mustache)))
                            }
                        })
                        .collect(),
                    span: self.glimmer_span(&concat.loc),
                }))
            }
        }
    }

    /// A text node's characters are a slice of the file when they are
    /// written as they are, which they are in codemod mode.
    fn convert_text(&self, text: &ast::TextNode) -> GlimmerTextNode {
        let span = self.file_span(&text.loc);
        let start = span.start as usize - self.content_start;
        let end = span.end as usize - self.content_start;
        let chars = if self.content.get(start..end) == Some(text.chars.as_str()) {
            Text::Source(span)
        } else {
            Text::Owned(text.chars.clone())
        };
        GlimmerTextNode {
            chars,
            span: GlimmerSpan(span),
        }
    }

    fn convert_expressions(&self, expressions: &[ast::Expression]) -> Vec<GlimmerExpression> {
        expressions
            .iter()
            .map(|expression| self.convert_expression(expression))
            .collect()
    }

    fn convert_expression(&self, expression: &ast::Expression) -> GlimmerExpression {
        match expression {
            ast::Expression::Path(path) => {
                GlimmerExpression::Path(Box::new(self.convert_path(path)))
            }
            ast::Expression::SubExpression(sub) => {
                GlimmerExpression::SubExpression(Box::new(GlimmerSubExpression {
                    path: self.convert_expression(&sub.path),
                    params: self.convert_expressions(&sub.params),
                    hash: self.convert_optional_hash(&sub.hash),
                    span: self.glimmer_span(&sub.loc),
                }))
            }
            ast::Expression::String(literal) => {
                GlimmerExpression::String(Box::new(GlimmerStringLiteral {
                    value: Text::Owned(literal.value.clone()),
                    span: self.glimmer_span(&literal.loc),
                }))
            }
            ast::Expression::Boolean(literal) => {
                GlimmerExpression::Boolean(Box::new(GlimmerBooleanLiteral {
                    value: literal.value,
                    span: self.glimmer_span(&literal.loc),
                }))
            }
            ast::Expression::Number(literal) => {
                GlimmerExpression::Number(Box::new(GlimmerNumberLiteral {
                    value: literal.value,
                    span: self.glimmer_span(&literal.loc),
                }))
            }
            ast::Expression::Undefined(literal) => {
                GlimmerExpression::Undefined(Box::new(GlimmerUndefinedLiteral {
                    span: self.glimmer_span(&literal.loc),
                }))
            }
            ast::Expression::Null(literal) => {
                GlimmerExpression::Null(Box::new(GlimmerNullLiteral {
                    span: self.glimmer_span(&literal.loc),
                }))
            }
        }
    }

    fn convert_path(&self, path: &ast::PathExpression) -> GlimmerPathExpression {
        let head = match &path.head {
            ast::PathHead::This(head) => GlimmerHead::This(Box::new(GlimmerThisHead {
                span: self.glimmer_span(&head.loc),
            })),
            ast::PathHead::At(head) => GlimmerHead::At(Box::new(GlimmerAtHead {
                name: Text::Owned(head.name.clone()),
                span: self.glimmer_span(&head.loc),
            })),
            ast::PathHead::Var(head) => GlimmerHead::Var(Box::new(GlimmerVarHead {
                name: Text::Owned(head.name.clone()),
                span: self.glimmer_span(&head.loc),
            })),
        };
        GlimmerPathExpression {
            head,
            tail: path
                .tail
                .iter()
                .map(|part| Text::Owned(part.clone()))
                .collect(),
            original: Text::Owned(path.original()),
            span: self.glimmer_span(&path.loc),
        }
    }

    fn convert_raw_path(&self, path: &ast::PathExpression) -> RawPathExpression {
        let head = match &path.head {
            ast::PathHead::This(head) => RawHead::This(Box::new(RawThisHead {
                loc: Loc(self.file_span(&head.loc)),
            })),
            ast::PathHead::At(head) => RawHead::At(Box::new(RawAtHead {
                name: Text::Owned(head.name.clone()),
                loc: Loc(self.file_span(&head.loc)),
            })),
            ast::PathHead::Var(head) => RawHead::Var(Box::new(self.convert_raw_var_head(head))),
        };
        RawPathExpression {
            head,
            tail: path
                .tail
                .iter()
                .map(|part| Text::Owned(part.clone()))
                .collect(),
            original: Text::Owned(path.original()),
            loc: Loc(self.file_span(&path.loc)),
        }
    }

    fn convert_raw_var_head(&self, head: &ast::VarHead) -> RawVarHead {
        RawVarHead {
            name: Text::Owned(head.name.clone()),
            loc: Loc(self.file_span(&head.loc)),
        }
    }

    /// ember-estree gives `null` for the hash of a mustache, block or
    /// sub-expression with no pairs.
    fn convert_optional_hash(&self, hash: &ast::Hash) -> Option<GlimmerHash> {
        (!hash.pairs.is_empty()).then(|| self.convert_hash(hash))
    }

    fn convert_hash(&self, hash: &ast::Hash) -> GlimmerHash {
        GlimmerHash {
            pairs: hash
                .pairs
                .iter()
                .map(|pair| GlimmerHashPair {
                    key: Text::Owned(pair.key.clone()),
                    value: self.convert_expression(&pair.value),
                    span: self.glimmer_span(&pair.loc),
                })
                .collect(),
            span: self.glimmer_span(&hash.loc),
        }
    }
}

fn get_param_names(params: &[ast::VarHead]) -> Vec<Text> {
    params
        .iter()
        .map(|param| Text::Owned(param.name.clone()))
        .collect()
}

fn encode_strip_flags(flags: &ast::StripFlags) -> StripCode {
    StripCode(flags.open as u8 | (flags.close as u8) << 1)
}

/// Whether a string is empty after JavaScript's `trim()`, which removes
/// white space and line terminators. Rust's `char::is_whitespace` differs:
/// it has U+0085 and lacks U+FEFF.
fn is_js_whitespace(text: &str) -> bool {
    text.chars().all(|character| {
        character == '\u{feff}' || (character != '\u{85}' && character.is_whitespace())
    })
}
