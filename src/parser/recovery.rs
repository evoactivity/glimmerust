//! Recovery from errors, for `recover: true`. The errors are recorded on the
//! template, and the tree is built from what could be read.

use crate::ast::*;
use crate::handlebars as hbs;
use crate::html::State as TokenizerState;

use crate::html::TokenizerDelegate;

use super::builder::{Parent, Result};
use super::statements::Parser;

impl Parser<'_> {
    /// Places text that the Handlebars parser could not read. It is a text
    /// node where text can go, and part of the value in an attribute value.
    /// Inside a tag it is left out. Its error is already recorded.
    pub(super) fn invalid_statement(&mut self, invalid: hbs::InvalidStatement) -> Result {
        if self.append_to_html_comment(invalid.loc)? {
            return Ok(());
        }
        let text = TextNode {
            chars: invalid.text,
            loc: self.span(invalid.loc),
        };
        use TokenizerState as S;
        match self.tokenizer.state {
            S::BeforeData | S::Data => self.builder.append_child(Statement::Text(text)),
            S::BeforeAttributeValue => {
                self.builder
                    .begin_attribute_value_at(&self.tokenizer, false);
                self.builder.append_text_to_attribute(text);
                self.tokenizer.transition_to(S::AttributeValueUnquoted);
            }
            S::AttributeValueDoubleQuoted
            | S::AttributeValueSingleQuoted
            | S::AttributeValueUnquoted => {
                self.builder.append_text_to_attribute(text);
            }
            _ => {}
        }
        Ok(())
    }
}

impl Parser<'_> {
    /// Ends a tag or comment that the end of the template left unfinished,
    /// such as `<div class="a`. Upstream leaves these out without an error.
    /// Only recovery does this: it reports an error, and keeps a start tag
    /// as an element that ends at the end of the template.
    pub(super) fn finish_at_end(&mut self, template: Template) -> Result<Template> {
        use TokenizerState as S;
        let state = self.tokenizer.state;
        if matches!(state, S::BeforeData | S::Data) {
            return Ok(template);
        }
        let source = self.builder.source;
        let end = self.builder.offset(&self.tokenizer);
        let loc = self.builder.current_tag_start().until(&end, source);
        self.builder.element_stack.push(Parent::Template(template));

        match state {
            S::CommentStart
            | S::CommentStartDash
            | S::Comment
            | S::CommentEndDash
            | S::CommentEnd => {
                self.builder
                    .report("The comment is not closed with `-->`", loc)?;
                let Parser { tokenizer, builder } = self;
                TokenizerDelegate::finish_comment(builder, tokenizer)?;
            }
            _ if self.builder.current_start_tag().is_some() => {
                if matches!(
                    state,
                    S::AttributeName | S::AfterAttributeName | S::BeforeAttributeValue
                ) {
                    self.builder
                        .begin_attribute_value_at(&self.tokenizer, false);
                }
                if matches!(
                    state,
                    S::AttributeName
                        | S::AfterAttributeName
                        | S::BeforeAttributeValue
                        | S::AttributeValueDoubleQuoted
                        | S::AttributeValueSingleQuoted
                        | S::AttributeValueUnquoted
                ) {
                    self.builder.finish_attribute_value_at(&self.tokenizer)?;
                }
                let name = self
                    .builder
                    .current_start_tag()
                    .map(|tag| tag.name.clone())
                    .unwrap_or_default();
                self.builder.report(
                    format!("The start tag of `{name}` is not closed with `>`"),
                    loc,
                )?;
                self.builder.finish_start_tag(&self.tokenizer)?;
                if let Some(Parent::Element(element)) = self.builder.element_stack.pop() {
                    self.builder.close_unclosed_element(*element);
                }
            }
            _ if self.builder.current_tag_is_end_tag() => {
                self.builder
                    .report("The end tag is not closed with `>`", loc)?;
            }
            _ => {
                self.builder.report("The template ends inside a tag", loc)?;
            }
        }

        match self.builder.element_stack.pop() {
            Some(Parent::Template(template)) => Ok(template),
            _ => unreachable!("the template was pushed above"),
        }
    }
}
