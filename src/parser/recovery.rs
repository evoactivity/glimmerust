//! Recovery from errors, for `recover: true`. The errors are recorded on the
//! template, and the tree is built from what could be read.

use crate::ast::*;
use crate::handlebars as hbs;
use crate::html::State as TokenizerState;

use super::builder::Result;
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
