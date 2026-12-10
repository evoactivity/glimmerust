//! Visiting the statements of the Handlebars tree, the statement visitors of
//! `lib/parser/handlebars-node-visitors.ts`. Content goes through the HTML
//! tokenizer, and mustaches, blocks and comments are placed where the
//! tokenizer is.

use crate::ast::*;
use crate::handlebars as hbs;
use crate::html::{EventedTokenizer, State as TokenizerState};
use crate::source::{Location, SourceSpan, Span, UNKNOWN_POSITION};

use super::block_params::{has_invalid_name_character, invalid_name_message};
use super::builder::{Builder, Parent, Result};

pub(super) struct Parser<'s> {
    pub tokenizer: EventedTokenizer,
    pub builder: Builder<'s>,
}

impl<'s> Parser<'s> {
    /// The span of a Handlebars node, `source.spanFor(node.loc)` upstream.
    pub(super) fn span(&self, span: Span) -> SourceSpan {
        let source = self.builder.source;
        SourceSpan::for_hbs_location(Location {
            start: source.position_for(span.start).unwrap_or(UNKNOWN_POSITION),
            end: source.position_for(span.end).unwrap_or(UNKNOWN_POSITION),
        })
    }

    pub(super) fn parse(mut self, program: hbs::Program, locals: Vec<String>) -> Result<Template> {
        let source = self.builder.source;
        let loc = self.span(Span::new(0, source.text().len()));
        let template = Template {
            body: Vec::new(),
            block_params: locals,
            loc: loc.clone(),
            errors: None,
        };
        let Parent::Template(mut template) =
            self.parse_program(Parent::Template(template), program.body)?
        else {
            unreachable!("parse_program returns the node it is given");
        };
        // Upstream does not check that the tokenizer ended in a state where
        // the template is complete, so `<foo` is an empty template.
        self.builder.report_pending_error_at_end(loc.end())?;
        if self.builder.recover {
            template = self.finish_at_end(template)?;
            template.errors = Some(std::mem::take(&mut self.builder.errors));
        }
        Ok(template)
    }

    fn parse_program(&mut self, node: Parent, body: Vec<hbs::Statement>) -> Result<Parent> {
        if body.is_empty() {
            return Ok(node);
        }
        self.builder.element_stack.push(node);
        for child in body {
            self.accept_statement(child)?;
        }
        loop {
            match self.builder.element_stack.pop() {
                // When recovering, each element left open ends with the
                // block or template it is in.
                Some(Parent::Element(element)) => {
                    let tag = element.path.original();
                    self.builder
                        .report(format!("Unclosed element `{tag}`"), element.loc.clone())?;
                    self.builder.close_unclosed_element(*element);
                }
                Some(popped) => return Ok(popped),
                None => unreachable!("the node that was pushed is on the stack"),
            }
        }
    }

    /// Records an error when recovering, so the caller carries on, and
    /// returns it otherwise.
    pub(super) fn report(
        &mut self,
        description: impl Into<String>,
        location: SourceSpan,
    ) -> Result {
        self.builder.report(description, location)
    }

    // When recovering, decorators are read as mustaches and blocks, partials
    // as mustaches, and partial blocks as blocks.
    fn accept_statement(&mut self, statement: hbs::Statement) -> Result {
        match statement {
            hbs::Statement::Mustache(mustache) if mustache.decorator => {
                self.report(
                    "Handlebars decorators are not supported",
                    self.span(mustache.loc),
                )?;
                self.mustache_statement(mustache)
            }
            hbs::Statement::Mustache(mustache) => self.mustache_statement(mustache),
            hbs::Statement::Block(block) if block.decorator => {
                self.report(
                    "Handlebars decorator blocks are not supported",
                    self.span(block.loc),
                )?;
                self.block_statement(block)
            }
            hbs::Statement::Block(block) => self.block_statement(block),
            hbs::Statement::Partial(partial) => {
                self.report(
                    "Handlebars partials are not supported",
                    self.span(partial.loc),
                )?;
                self.mustache_statement(hbs::MustacheStatement {
                    decorator: false,
                    path: partial.name,
                    params: partial.params,
                    hash: partial.hash,
                    escaped: true,
                    strip: partial.strip,
                    loc: partial.loc,
                })
            }
            hbs::Statement::PartialBlock(partial) => {
                self.report(
                    "Handlebars partial blocks are not supported",
                    self.span(partial.loc),
                )?;
                self.block_statement(hbs::BlockStatement {
                    decorator: false,
                    raw: false,
                    path: partial.name,
                    params: partial.params,
                    hash: partial.hash,
                    program: Some(partial.program),
                    inverse: None,
                    open_strip: partial.open_strip,
                    inverse_strip: None,
                    close_strip: Some(partial.close_strip),
                    loc: partial.loc,
                })
            }
            hbs::Statement::Content(content) => self.content_statement(content),
            hbs::Statement::Comment(comment) => self.comment_statement(comment),
            hbs::Statement::Invalid(invalid) => self.invalid_statement(invalid),
        }
    }

    fn block_statement(&mut self, block: hbs::BlockStatement) -> Result {
        if self.append_to_html_comment(block.loc)? {
            return Ok(());
        }
        let loc = self.span(block.loc);
        if !matches!(
            self.tokenizer.state,
            TokenizerState::Data | TokenizerState::BeforeData
        ) {
            self.report(
                "A block may only be used inside an HTML element or another block.",
                loc,
            )?;
            // When recovering, the block is placed as its source text.
            let text = self
                .builder
                .source
                .slice(block.loc.start, block.loc.end)
                .to_owned();
            return self.invalid_statement(hbs::InvalidStatement {
                text,
                loc: block.loc,
            });
        }
        // For an inverse section, `{{^foo}}...{{/foo}}`, the Handlebars parser
        // swaps the program and the inverse, so there is no program unless
        // the section has an `{{else}}`. When recovering, the program is
        // empty and the section is the inverse.
        let program = match block.program {
            Some(program) => program,
            None => {
                self.report(
                    "Inverse sections (`{{^foo}}...{{/foo}}`) are not supported. Use `{{#unless foo}}...{{/unless}}` instead",
                    loc.clone(),
                )?;
                hbs::Program {
                    body: Vec::new(),
                    block_params: None,
                    chained: false,
                    loc: None,
                }
            }
        };

        let (path, params, hash) = self.accept_call_nodes(block.path, block.params, block.hash)?;
        let source = self.builder.source;

        let mut block_params = Vec::new();
        let fallback_start = match program.block_params.as_deref() {
            Some(names) if !names.is_empty() => {
                // From just after the hash to the start of the block, which
                // holds `as |a b|`.
                let mut span = hash.loc.collapse_to_end(source);
                let end = match (program.loc, program.body.first()) {
                    (Some(program_loc), _) => self.span(program_loc).start(),
                    (None, Some(first)) => self.span(first.loc()).start(),
                    (None, None) => loc.end(),
                };
                span = span.with_end(end, source);
                let found = find_block_params(&span, names, source);
                block_params = self.keep_valid_block_params(found, &span)?;
                span
            }
            _ => loc.clone(),
        };

        let program_loc = match (program.loc, program.body.first(), program.body.last()) {
            (Some(program_loc), _, _) => self.span(program_loc),
            (None, Some(first), Some(last)) => {
                self.span(Span::new(first.loc().start, last.loc().end))
            }
            _ => fallback_start.with_end(loc.end(), source),
        };
        let inverse_loc = block.inverse.as_ref().map(|inverse| match inverse.loc {
            Some(inverse_loc) => self.span(inverse_loc),
            None => program_loc.end().collapsed(source),
        });

        let program = self.program(program, block_params, program_loc)?;
        let inverse = match (block.inverse, inverse_loc) {
            (Some(inverse), Some(inverse_loc)) => {
                Some(self.program(inverse, Vec::new(), inverse_loc)?)
            }
            _ => None,
        };

        let node = BlockStatement {
            raw: block.raw,
            path,
            params,
            hash,
            program,
            inverse,
            open_strip: block.open_strip,
            inverse_strip: block.inverse_strip.unwrap_or_default(),
            close_strip: block.close_strip.unwrap_or_default(),
            loc,
        };
        self.builder.append_child(Statement::Block(node));
        Ok(())
    }

    /// Rejects a bracketed name such as `[x]` in `as |[x]|`, with the error
    /// the angle bracket form gives, at the name or else at `params_span`.
    /// Upstream crashes with a `TypeError` on one such name and keeps them
    /// as written when there are more. When recovering, the name is left
    /// out, as it is from an element.
    /// <https://github.com/emberjs/ember.js/pull/21877>
    /// The crash comes from the Handlebars grammar, which passes the list of
    /// names to `id()`.
    /// <https://github.com/handlebars-lang/handlebars-parser/issues/41>
    fn keep_valid_block_params(
        &mut self,
        params: Vec<VarHead>,
        params_span: &SourceSpan,
    ) -> Result<Vec<VarHead>> {
        let mut kept = Vec::with_capacity(params.len());
        for param in params {
            if has_invalid_name_character(&param.name) {
                let loc = if param.loc.is_invisible() {
                    params_span.clone()
                } else {
                    param.loc
                };
                self.report(invalid_name_message(&param.name), loc)?;
            } else {
                kept.push(param);
            }
        }
        Ok(kept)
    }

    fn program(
        &mut self,
        program: hbs::Program,
        params: Vec<VarHead>,
        loc: SourceSpan,
    ) -> Result<Block> {
        let block = Block {
            body: Vec::new(),
            params,
            chained: program.chained,
            loc,
        };
        let Parent::Block(block) = self.parse_program(Parent::Block(block), program.body)? else {
            unreachable!("parse_program returns the node it is given");
        };
        Ok(block)
    }

    fn mustache_statement(&mut self, raw: hbs::MustacheStatement) -> Result {
        let loc = self.span(raw.loc);
        self.builder.report_pending_error_at_mustache(loc.clone())?;
        if self.append_to_html_comment(raw.loc)? {
            return Ok(());
        }
        if raw.path.original() == hbs::Original::String("...attributes") {
            self.report("Illegal use of ...attributes", loc.clone())?;
        }

        let source = self.builder.source;
        let mustache = if is_hbs_literal(&raw.path) {
            let hash_loc = self.span(raw.path.loc()).collapse_to_end(source);
            MustacheStatement {
                path: self.accept_expression(raw.path)?,
                params: Vec::new(),
                hash: Hash {
                    pairs: Vec::new(),
                    loc: hash_loc,
                },
                trusting: !raw.escaped,
                strip: raw.strip,
                loc,
            }
        } else {
            let (path, params, hash) = self.accept_call_nodes(raw.path, raw.params, raw.hash)?;
            MustacheStatement {
                path,
                params,
                hash,
                trusting: !raw.escaped,
                strip: raw.strip,
                loc,
            }
        };

        // When recovering, a mustache where Glimmer allows none is left out.
        use TokenizerState as S;
        match self.tokenizer.state {
            S::TagOpen | S::TagName | S::EndTagOpen | S::EndTagName => {
                self.report("Cannot use mustaches in an elements tagname", mustache.loc)
            }
            S::BeforeAttributeName | S::SelfClosingStartTag => {
                if !self.allowed_in_tag("mustaches", &mustache.loc)? {
                    return Ok(());
                }
                // A `/` that is not followed by `>` is ignored, as in HTML.
                self.add_element_modifier(mustache)?;
                self.tokenizer.transition_to(S::BeforeAttributeName);
                Ok(())
            }
            S::AttributeName | S::AfterAttributeName => {
                if !self.allowed_in_tag("mustaches", &mustache.loc)? {
                    return Ok(());
                }
                self.builder
                    .begin_attribute_value_at(&self.tokenizer, false);
                self.builder.finish_attribute_value_at(&self.tokenizer)?;
                self.add_element_modifier(mustache)?;
                self.tokenizer.transition_to(S::BeforeAttributeName);
                Ok(())
            }
            S::AfterAttributeValueQuoted => {
                self.add_element_modifier(mustache)?;
                self.tokenizer.transition_to(S::BeforeAttributeName);
                Ok(())
            }
            S::BeforeAttributeValue => {
                self.builder
                    .begin_attribute_value_at(&self.tokenizer, false);
                self.builder.append_dynamic_attribute_value_part(mustache);
                self.tokenizer.transition_to(S::AttributeValueUnquoted);
                Ok(())
            }
            S::AttributeValueDoubleQuoted
            | S::AttributeValueSingleQuoted
            | S::AttributeValueUnquoted => {
                self.builder.append_dynamic_attribute_value_part(mustache);
                Ok(())
            }
            S::BeforeData | S::Data => {
                self.builder.append_child(Statement::Mustache(mustache));
                Ok(())
            }
            state => self.report(
                format!(
                    "Using a Handlebars mustache when in the `{}` state is not supported",
                    state.as_str()
                ),
                mustache.loc,
            ),
        }
    }

    /// If the HTML tokenizer is inside an HTML comment, adds the source of
    /// the node to the comment and returns `true`. The tokenizer may be part
    /// of the way through a `-` or `--` that is not followed by `>`, so those
    /// are added first, as the tokenizer would add them.
    pub(super) fn append_to_html_comment(&mut self, node_loc: Span) -> Result<bool> {
        use TokenizerState as S;
        let pending = match self.tokenizer.state {
            S::Comment | S::CommentStart => "",
            S::CommentStartDash | S::CommentEndDash => "-",
            S::CommentEnd => "--",
            _ => return Ok(false),
        };
        let text = format!("{pending}{}", self.builder.source_for(&self.span(node_loc)));
        let Parser { tokenizer, builder } = self;
        crate::html::TokenizerDelegate::append_to_comment_data(builder, tokenizer, &text)?;
        self.tokenizer.transition_to(S::Comment);
        Ok(true)
    }

    /// Whether the tag being read can hold mustaches or comments, which an
    /// end tag cannot. When recovering, `false` means the node is left out.
    fn allowed_in_tag(&mut self, what: &str, loc: &SourceSpan) -> Result<bool> {
        if self.builder.current_tag_is_end_tag() {
            self.report(
                format!("Invalid end tag: closing tag must not contain {what}"),
                loc.clone(),
            )?;
            return Ok(false);
        }
        Ok(true)
    }

    fn add_element_modifier(&mut self, mustache: MustacheStatement) -> Result {
        if mustache.path.is_literal() {
            let modifier = format!("{{{{{}}}}}", print_literal(&mustache.path));
            let name = self
                .builder
                .current_start_tag()
                .map(|tag| tag.name.clone())
                .unwrap_or_default();
            let tag = format!("<{name} ... {modifier} ...");
            // When recovering, the modifier is left out.
            return self.report(
                format!("In {tag}, {modifier} is not a valid modifier"),
                mustache.loc,
            );
        }
        let modifier = ElementModifierStatement {
            path: mustache.path,
            params: mustache.params,
            hash: mustache.hash,
            loc: mustache.loc,
        };
        if let Some(tag) = self.builder.current_start_tag() {
            tag.modifiers.push(modifier);
        }
        Ok(())
    }

    fn content_statement(&mut self, content: hbs::ContentStatement) -> Result {
        self.update_tokenizer_location(&content);
        let Parser { tokenizer, builder } = self;
        tokenizer
            .tokenize_part(&content.value, builder)
            .and_then(|()| tokenizer.flush_data(builder))
    }

    /// Moves the tokenizer to where the content starts, after any whitespace
    /// that whitespace control removed from its start.
    fn update_tokenizer_location(&mut self, content: &hbs::ContentStatement) {
        let start = self
            .builder
            .source
            .position_for(content.loc.start)
            .unwrap_or(UNKNOWN_POSITION);
        let (lines, columns) = right_stripped_offsets(&content.original, &content.value);
        self.tokenizer.line = start.line + lines;
        self.tokenizer.column = if lines > 0 {
            columns
        } else {
            start.column + columns
        };
    }

    fn comment_statement(&mut self, raw: hbs::CommentStatement) -> Result {
        if self.append_to_html_comment(raw.loc)? {
            return Ok(());
        }
        let comment = MustacheCommentStatement {
            value: raw.value,
            loc: self.span(raw.loc),
        };
        use TokenizerState as S;
        match self.tokenizer.state {
            S::BeforeAttributeName | S::AfterAttributeName => {
                if !self.allowed_in_tag("Handlebars comments", &comment.loc)? {
                    return Ok(());
                }
                if let Some(tag) = self.builder.current_start_tag() {
                    tag.comments.push(comment);
                }
                Ok(())
            }
            S::BeforeData | S::Data => {
                self.builder
                    .append_child(Statement::MustacheComment(comment));
                Ok(())
            }
            state => self.report(
                format!(
                    "Using a Handlebars comment when in the `{}` state is not supported",
                    state.as_str()
                ),
                comment.loc,
            ),
        }
    }
}

/// The lines and columns that whitespace control removed from the start of
/// a content statement. This is `calculateRightStrippedOffsets` upstream.
fn right_stripped_offsets(original: &str, value: &str) -> (usize, usize) {
    if value.is_empty() {
        return (original.matches('\n').count(), 0);
    }
    let difference = original
        .find(value)
        .map_or(original, |index| &original[..index]);
    let lines = difference.matches('\n').count();
    let last_line = difference.rsplit('\n').next().unwrap_or_default();
    (lines, last_line.encode_utf16().count())
}

/// Finds each block param name in `span`, which holds `as |a b|`, and gives
/// it its location. A name that is not found gets no location.
fn find_block_params(
    span: &SourceSpan,
    names: &[String],
    source: &crate::source::Source,
) -> Vec<VarHead> {
    let content = span.as_string(source);
    // Upstream uses `indexOf`, which gives -1 when nothing is found.
    let index_of = |needle: &str, from: isize| -> isize {
        let from = from.max(0) as usize;
        content
            .get(from..)
            .and_then(|rest| rest.find(needle))
            .map_or(-1, |index| (from + index) as isize)
    };
    let mut skip_start = index_of("|", 0) + 1;
    let limit = index_of("|", skip_start);
    names
        .iter()
        .map(|name| {
            let name_start = if skip_start >= limit {
                -1
            } else {
                index_of(name, skip_start)
            };
            let loc = if name_start == -1 || name_start + name.len() as isize > limit {
                skip_start = limit;
                SourceSpan::non_existent()
            } else {
                skip_start = name_start + name.len() as isize;
                span.slice_start_chars(name_start as usize, name.len(), source)
            };
            VarHead {
                name: name.clone(),
                loc,
            }
        })
        .collect()
}

fn is_hbs_literal(expression: &hbs::Expression) -> bool {
    matches!(
        expression,
        hbs::Expression::String(_)
            | hbs::Expression::Boolean(_)
            | hbs::Expression::Number(_)
            | hbs::Expression::Null(_)
            | hbs::Expression::Undefined(_)
    )
}

/// A literal as upstream's `printLiteral` writes it, which is `undefined` or
/// the value as JSON.
fn print_literal(literal: &Expression) -> String {
    match literal {
        Expression::String(literal) => json_string(&literal.value),
        Expression::Boolean(literal) => literal.value.to_string(),
        Expression::Number(literal) if literal.value.is_finite() => {
            crate::handlebars::format_js_number(literal.value)
        }
        Expression::Number(_) | Expression::Null(_) => "null".to_owned(),
        _ => "undefined".to_owned(),
    }
}

/// A string as `JSON.stringify` writes it.
pub(super) fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x08' => out.push_str("\\b"),
            '\x0C' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
