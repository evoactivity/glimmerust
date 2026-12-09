//! Reading attributes and their values, from `tokenizer-event-handlers.ts`
//! and `handlebars-node-visitors.ts`.

use crate::ast::*;
use crate::html::EventedTokenizer;
use crate::source::SourceSpan;

use super::builder::{Attribute, Builder, Result};

impl Builder<'_> {
    pub(super) fn begin_attribute_at(&mut self, tokenizer: &EventedTokenizer) {
        let offset = self.offset(tokenizer);
        self.current_attribute = Some(Attribute {
            name: String::new(),
            current_part: None,
            parts: Vec::new(),
            is_quoted: false,
            is_dynamic: false,
            start: offset,
            value_span: offset.collapsed(self.source),
        });
    }

    pub(super) fn begin_attribute_value_at(&mut self, tokenizer: &EventedTokenizer, quoted: bool) {
        let value_span = self.offset(tokenizer).collapsed(self.source);
        let attribute = self.current_attr();
        attribute.is_quoted = quoted;
        attribute.current_part = None;
        attribute.value_span = value_span;
    }

    /// Ends the text part that is being read, if there is one.
    pub(super) fn finalize_text_part(&mut self) {
        let attribute = self.current_attr();
        if let Some(text) = attribute.current_part.take() {
            attribute.parts.push(AttrPart::Text(text));
        }
    }

    /// Adds text that was not read by the HTML tokenizer to the value.
    pub(super) fn append_text_to_attribute(&mut self, text: TextNode) {
        let source = self.source;
        let attribute = self.current_attr();
        match &mut attribute.current_part {
            Some(current) => {
                current.chars.push_str(&text.chars);
                current.loc = current.loc.extend(&text.loc, source);
            }
            None => attribute.current_part = Some(text),
        }
    }

    pub(super) fn append_dynamic_attribute_value_part(&mut self, part: MustacheStatement) {
        self.finalize_text_part();
        let attribute = self.current_attr();
        attribute.is_dynamic = true;
        attribute.parts.push(AttrPart::Mustache(Box::new(part)));
    }

    pub(super) fn finish_attribute_value_at(&mut self, tokenizer: &EventedTokenizer) -> Result {
        self.finalize_text_part();
        let position = self.offset(tokenizer);

        // When recovering, the attribute is left out.
        if self.current_tag_is_end_tag() {
            let start = self.current_tag_start();
            return self.report(
                "Invalid end tag: closing tag must not have attributes",
                start.until(&position, self.source),
            );
        }

        // Upstream keeps the attribute as it is once it is finished.
        let source = self.source;
        let attribute = self.current_attr();
        let name = attribute.name.clone();
        let parts = attribute.parts.clone();
        let start = attribute.start;
        let (is_quoted, is_dynamic) = (attribute.is_quoted, attribute.is_dynamic);
        let value_loc = attribute.value_span.with_end(position, source);

        // Be helpful with `<Hello |foo|>` rather than reading it as an
        // attribute. When recovering, it is kept as an attribute.
        if name.starts_with('|') && parts.is_empty() && !is_quoted && !is_dynamic {
            let end = start.move_by(name.len() as isize, self.source);
            self.report(
                "Invalid block parameters syntax: block parameters must be preceded by the `as` keyword",
                start.until(&end, self.source),
            )?;
        }

        let span = start.until(&position, self.source);
        let mut value =
            self.assemble_attribute_value(parts, is_quoted, is_dynamic, span.clone())?;
        set_value_loc(&mut value, value_loc);

        if let Some(tag) = self.current_start_tag() {
            tag.attributes.push(AttrNode {
                name,
                value,
                loc: span,
            });
        }
        Ok(())
    }

    fn assemble_attribute_value(
        &mut self,
        mut parts: Vec<AttrPart>,
        is_quoted: bool,
        is_dynamic: bool,
        span: SourceSpan,
    ) -> Result<AttrValue> {
        if is_dynamic {
            if is_quoted {
                return Ok(AttrValue::Concat(self.assemble_concatenated_value(parts)));
            }
            let only_head = match parts.get(1) {
                None => true,
                Some(AttrPart::Text(text)) => text.chars == "/",
                Some(AttrPart::Mustache(_)) => false,
            };
            if !only_head {
                // When recovering, the parts are joined as if they were quoted.
                self.report(
                    "An unquoted attribute value must be a string or a mustache, preceded by whitespace or a '=' character, and followed by whitespace, a '>' character, or '/>'",
                    span,
                )?;
                return Ok(AttrValue::Concat(self.assemble_concatenated_value(parts)));
            }
            return Ok(part_as_value(parts.swap_remove(0)));
        }
        if parts.is_empty() {
            Ok(AttrValue::Text(TextNode {
                chars: String::new(),
                loc: span,
            }))
        } else {
            Ok(part_as_value(parts.swap_remove(0)))
        }
    }

    fn assemble_concatenated_value(&self, parts: Vec<AttrPart>) -> ConcatStatement {
        let loc = match (parts.first(), parts.last()) {
            (Some(first), Some(last)) => first.loc().extend(last.loc(), self.source),
            _ => SourceSpan::non_existent(),
        };
        ConcatStatement { parts, loc }
    }
}

fn part_as_value(part: AttrPart) -> AttrValue {
    match part {
        AttrPart::Text(text) => AttrValue::Text(text),
        AttrPart::Mustache(mustache) => AttrValue::Mustache(mustache),
    }
}

/// Upstream sets the location of the value it assembled, which for a single
/// part is the location of that part.
fn set_value_loc(value: &mut AttrValue, loc: SourceSpan) {
    match value {
        AttrValue::Text(text) => text.loc = loc,
        AttrValue::Mustache(mustache) => mustache.loc = loc,
        AttrValue::Concat(concat) => concat.loc = loc,
    }
}
