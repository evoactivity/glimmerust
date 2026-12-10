//! The handlers for text, comments, tags and attributes. Each one reads one
//! or more characters in its state, as `states` does in
//! `src/evented-tokenizer.ts`.

use super::evented::is_space;
use super::{EventedTokenizer, Mode, State, TokenizerDelegate};

type Result<E> = std::result::Result<(), E>;

/// Passes one character to a callback that takes text.
macro_rules! text {
    ($c:expr) => {
        $c.encode_utf8(&mut [0; 4])
    };
}

impl EventedTokenizer {
    pub(super) fn before_data<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.peek();
        if c == Some('<') && !self.is_ignored_end_tag() {
            self.transition_to(State::TagOpen);
            self.mark_tag_start(delegate)?;
            self.consume();
        } else {
            if self.mode() == Mode::Precompile && c == Some('\n') {
                let tag = self.tag_name_buffer().to_lowercase();
                if tag == "pre" || tag == "textarea" {
                    self.consume();
                }
            }
            self.transition_to(State::Data);
            delegate.begin_data(self)?;
        }
        Ok(())
    }

    pub(super) fn data<D: TokenizerDelegate>(&mut self, delegate: &mut D) -> Result<D::Error> {
        let c = self.peek().unwrap_or_default();
        let tag = self.tag_name_buffer();
        if c == '<' && !self.is_ignored_end_tag() {
            delegate.finish_data(self)?;
            self.transition_to(State::TagOpen);
            self.mark_tag_start(delegate)?;
            self.consume();
        } else if c == '&' && tag != "script" && tag != "style" {
            self.consume();
            let text = self.consume_char_ref();
            delegate.append_to_data(self, text.as_deref().unwrap_or("&"))?;
        } else {
            self.consume();
            delegate.append_to_data(self, text!(c))?;
        }
        Ok(())
    }

    pub(super) fn tag_open<D: TokenizerDelegate>(&mut self, delegate: &mut D) -> Result<D::Error> {
        let c = self.consume_char();
        if c == '!' {
            self.transition_to(State::MarkupDeclarationOpen);
        } else if c == '/' {
            self.transition_to(State::EndTagOpen);
        } else if !is_space(c) {
            self.transition_to(State::TagName);
            self.clear_tag_name_buffer();
            delegate.begin_start_tag(self)?;
            self.append_to_tag_name(delegate, c)?;
        }
        Ok(())
    }

    pub(super) fn markup_declaration_open<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.consume_char();
        if c == '-' && self.peek() == Some('-') {
            self.consume();
            self.transition_to(State::CommentStart);
            delegate.begin_comment(self)?;
        } else if self.next_upper_case_is(c, 6, "DOCTYPE") {
            for _ in 0..6 {
                self.consume();
            }
            self.transition_to(State::Doctype);
            delegate.begin_doctype(self)?;
        }
        Ok(())
    }

    pub(super) fn comment_start<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.consume_char();
        if c == '-' {
            self.transition_to(State::CommentStartDash);
        } else if c == '>' {
            delegate.finish_comment(self)?;
            self.transition_to(State::BeforeData);
        } else {
            delegate.append_to_comment_data(self, text!(c))?;
            self.transition_to(State::Comment);
        }
        Ok(())
    }

    pub(super) fn comment_start_dash<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.consume_char();
        if c == '-' {
            self.transition_to(State::CommentEnd);
        } else if c == '>' {
            delegate.finish_comment(self)?;
            self.transition_to(State::BeforeData);
        } else {
            // Keeps `c` after the `-`. Matches simple-html-tokenizer 1.0.1,
            // which fixed this in
            // https://github.com/emberjs/simple-html-tokenizer/pull/127
            delegate.append_to_comment_data(self, &format!("-{c}"))?;
            self.transition_to(State::Comment);
        }
        Ok(())
    }

    pub(super) fn comment<D: TokenizerDelegate>(&mut self, delegate: &mut D) -> Result<D::Error> {
        let c = self.consume_char();
        if c == '-' {
            self.transition_to(State::CommentEndDash);
        } else {
            delegate.append_to_comment_data(self, text!(c))?;
        }
        Ok(())
    }

    pub(super) fn comment_end_dash<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.consume_char();
        if c == '-' {
            self.transition_to(State::CommentEnd);
        } else {
            delegate.append_to_comment_data(self, &format!("-{c}"))?;
            self.transition_to(State::Comment);
        }
        Ok(())
    }

    pub(super) fn comment_end<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.consume_char();
        if c == '>' {
            delegate.finish_comment(self)?;
            self.transition_to(State::BeforeData);
        } else {
            delegate.append_to_comment_data(self, &format!("--{c}"))?;
            self.transition_to(State::Comment);
        }
        Ok(())
    }

    pub(super) fn tag_name<D: TokenizerDelegate>(&mut self, delegate: &mut D) -> Result<D::Error> {
        let c = self.consume_char();
        if is_space(c) {
            self.transition_to(State::BeforeAttributeName);
        } else if c == '/' {
            self.transition_to(State::SelfClosingStartTag);
        } else if c == '>' {
            delegate.finish_tag(self)?;
            self.transition_to(State::BeforeData);
        } else {
            self.append_to_tag_name(delegate, c)?;
        }
        Ok(())
    }

    pub(super) fn end_tag_name<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.consume_char();
        if is_space(c) {
            self.transition_to(State::BeforeAttributeName);
            self.clear_tag_name_buffer();
        } else if c == '/' {
            self.transition_to(State::SelfClosingStartTag);
            self.clear_tag_name_buffer();
        } else if c == '>' {
            delegate.finish_tag(self)?;
            self.transition_to(State::BeforeData);
            self.clear_tag_name_buffer();
        } else {
            self.append_to_tag_name(delegate, c)?;
        }
        Ok(())
    }

    pub(super) fn before_attribute_name<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.peek().unwrap_or_default();
        if is_space(c) {
            self.consume();
        } else if c == '/' {
            self.transition_to(State::SelfClosingStartTag);
            self.consume();
        } else if c == '>' {
            self.consume();
            delegate.finish_tag(self)?;
            self.transition_to(State::BeforeData);
        } else if c == '=' {
            delegate.report_syntax_error(self, "attribute name cannot start with equals sign")?;
            self.transition_to(State::AttributeName);
            delegate.begin_attribute(self)?;
            self.consume();
            delegate.append_to_attribute_name(self, text!(c))?;
        } else {
            self.transition_to(State::AttributeName);
            delegate.begin_attribute(self)?;
        }
        Ok(())
    }

    pub(super) fn attribute_name<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.peek().unwrap_or_default();
        if is_space(c) {
            self.transition_to(State::AfterAttributeName);
            self.consume();
        } else if c == '/' {
            delegate.begin_attribute_value(self, false)?;
            delegate.finish_attribute_value(self)?;
            self.consume();
            self.transition_to(State::SelfClosingStartTag);
        } else if c == '=' {
            self.transition_to(State::BeforeAttributeValue);
            self.consume();
        } else if c == '>' {
            delegate.begin_attribute_value(self, false)?;
            delegate.finish_attribute_value(self)?;
            self.consume();
            delegate.finish_tag(self)?;
            self.transition_to(State::BeforeData);
        } else if c == '"' || c == '\'' || c == '<' {
            let message = format!("{c} is not a valid character within attribute names");
            delegate.report_syntax_error(self, &message)?;
            self.consume();
            delegate.append_to_attribute_name(self, text!(c))?;
        } else {
            self.consume();
            delegate.append_to_attribute_name(self, text!(c))?;
        }
        Ok(())
    }

    pub(super) fn after_attribute_name<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.peek().unwrap_or_default();
        if is_space(c) {
            self.consume();
        } else if c == '/' {
            delegate.begin_attribute_value(self, false)?;
            delegate.finish_attribute_value(self)?;
            self.consume();
            self.transition_to(State::SelfClosingStartTag);
        } else if c == '=' {
            self.consume();
            self.transition_to(State::BeforeAttributeValue);
        } else if c == '>' {
            delegate.begin_attribute_value(self, false)?;
            delegate.finish_attribute_value(self)?;
            self.consume();
            delegate.finish_tag(self)?;
            self.transition_to(State::BeforeData);
        } else {
            delegate.begin_attribute_value(self, false)?;
            delegate.finish_attribute_value(self)?;
            self.transition_to(State::AttributeName);
            delegate.begin_attribute(self)?;
            self.consume();
            delegate.append_to_attribute_name(self, text!(c))?;
        }
        Ok(())
    }

    pub(super) fn before_attribute_value<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.peek().unwrap_or_default();
        if is_space(c) {
            self.consume();
        } else if c == '"' {
            self.transition_to(State::AttributeValueDoubleQuoted);
            delegate.begin_attribute_value(self, true)?;
            self.consume();
        } else if c == '\'' {
            self.transition_to(State::AttributeValueSingleQuoted);
            delegate.begin_attribute_value(self, true)?;
            self.consume();
        } else if c == '>' {
            delegate.begin_attribute_value(self, false)?;
            delegate.finish_attribute_value(self)?;
            self.consume();
            delegate.finish_tag(self)?;
            self.transition_to(State::BeforeData);
        } else {
            self.transition_to(State::AttributeValueUnquoted);
            delegate.begin_attribute_value(self, false)?;
            self.consume();
            delegate.append_to_attribute_value(self, text!(c))?;
        }
        Ok(())
    }

    /// `attributeValueDoubleQuoted` and `attributeValueSingleQuoted`.
    pub(super) fn attribute_value_quoted<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
        quote: char,
    ) -> Result<D::Error> {
        let c = self.consume_char();
        if c == quote {
            delegate.finish_attribute_value(self)?;
            self.transition_to(State::AfterAttributeValueQuoted);
        } else if c == '&' {
            let text = self.consume_char_ref();
            delegate.append_to_attribute_value(self, text.as_deref().unwrap_or("&"))?;
        } else {
            delegate.append_to_attribute_value(self, text!(c))?;
        }
        Ok(())
    }

    pub(super) fn attribute_value_unquoted<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.peek().unwrap_or_default();
        if is_space(c) {
            delegate.finish_attribute_value(self)?;
            self.consume();
            self.transition_to(State::BeforeAttributeName);
        } else if c == '/' {
            delegate.finish_attribute_value(self)?;
            self.consume();
            self.transition_to(State::SelfClosingStartTag);
        } else if c == '&' {
            self.consume();
            let text = self.consume_char_ref();
            delegate.append_to_attribute_value(self, text.as_deref().unwrap_or("&"))?;
        } else if c == '>' {
            delegate.finish_attribute_value(self)?;
            self.consume();
            delegate.finish_tag(self)?;
            self.transition_to(State::BeforeData);
        } else {
            self.consume();
            delegate.append_to_attribute_value(self, text!(c))?;
        }
        Ok(())
    }

    pub(super) fn after_attribute_value_quoted<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.peek().unwrap_or_default();
        if is_space(c) {
            self.consume();
            self.transition_to(State::BeforeAttributeName);
        } else if c == '/' {
            self.consume();
            self.transition_to(State::SelfClosingStartTag);
        } else if c == '>' {
            self.consume();
            delegate.finish_tag(self)?;
            self.transition_to(State::BeforeData);
        } else {
            self.transition_to(State::BeforeAttributeName);
        }
        Ok(())
    }

    pub(super) fn self_closing_start_tag<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        if self.peek() == Some('>') {
            self.consume();
            delegate.mark_tag_as_self_closing(self)?;
            delegate.finish_tag(self)?;
            self.transition_to(State::BeforeData);
        } else {
            self.transition_to(State::BeforeAttributeName);
        }
        Ok(())
    }

    pub(super) fn end_tag_open<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.consume_char();
        if !is_space(c) {
            self.transition_to(State::EndTagName);
            self.clear_tag_name_buffer();
            delegate.begin_end_tag(self)?;
            self.append_to_tag_name(delegate, c)?;
        }
        Ok(())
    }
}
