//! What the tree builder does as the HTML tokenizer reads, the first half of
//! `lib/parser/tokenizer-event-handlers.ts`.

use crate::ast::*;
use crate::html::{EventedTokenizer, TokenizerDelegate};
use crate::source::{Position, SourceSpan};

use super::builder::{Builder, CurrentNode, Parent, Result, StartTag};
use super::{ParseError, SyntaxError};

/// Elements that have no end tag, `voidMap` upstream.
pub(super) const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "command", "embed", "hr", "img", "input", "keygen", "link",
    "meta", "param", "source", "track", "wbr",
];

impl TokenizerDelegate for Builder<'_> {
    type Error = ParseError;

    fn reset(&mut self) {
        self.current_node = None;
    }

    fn begin_comment(&mut self, _: &mut EventedTokenizer) -> Result {
        self.current_node = Some(CurrentNode::Comment {
            value: String::new(),
            start: self.tag_open_offset(),
        });
        Ok(())
    }

    fn append_to_comment_data(&mut self, _: &mut EventedTokenizer, text: &str) -> Result {
        if let Some(CurrentNode::Comment { value, .. }) = &mut self.current_node {
            value.push_str(text);
        }
        Ok(())
    }

    fn finish_comment(&mut self, tokenizer: &mut EventedTokenizer) -> Result {
        if let Some(CurrentNode::Comment { value, start }) = &self.current_node {
            let comment = CommentStatement {
                value: value.clone(),
                loc: start.until(&self.offset(tokenizer), self.source),
            };
            self.append_child(Statement::Comment(comment));
        }
        Ok(())
    }

    fn begin_data(&mut self, tokenizer: &mut EventedTokenizer) -> Result {
        self.current_node = Some(CurrentNode::Text {
            chars: String::new(),
            start: self.offset(tokenizer),
        });
        Ok(())
    }

    fn append_to_data(&mut self, _: &mut EventedTokenizer, text: &str) -> Result {
        if let Some(CurrentNode::Text { chars, .. }) = &mut self.current_node {
            chars.push_str(text);
        }
        Ok(())
    }

    fn finish_data(&mut self, tokenizer: &mut EventedTokenizer) -> Result {
        if let Some(CurrentNode::Text { chars, start }) = &self.current_node {
            let text = TextNode {
                chars: chars.clone(),
                loc: start.until(&self.offset(tokenizer), self.source),
            };
            self.append_child(Statement::Text(text));
        }
        Ok(())
    }

    fn tag_open(&mut self, tokenizer: &mut EventedTokenizer) -> Result {
        self.tag_open = Position {
            line: tokenizer.line,
            column: tokenizer.column,
        };
        Ok(())
    }

    fn begin_start_tag(&mut self, _: &mut EventedTokenizer) -> Result {
        self.current_node = Some(CurrentNode::StartTag(StartTag {
            name: String::new(),
            name_start: None,
            name_end: None,
            attributes: Vec::new(),
            modifiers: Vec::new(),
            comments: Vec::new(),
            params: Vec::new(),
            self_closing: false,
            start: self.tag_open_offset(),
        }));
        Ok(())
    }

    fn begin_end_tag(&mut self, _: &mut EventedTokenizer) -> Result {
        self.current_node = Some(CurrentNode::EndTag {
            name: String::new(),
            start: self.tag_open_offset(),
        });
        Ok(())
    }

    fn finish_tag(&mut self, tokenizer: &mut EventedTokenizer) -> Result {
        let offset = self.offset(tokenizer);
        match &self.current_node {
            Some(CurrentNode::StartTag(tag)) => {
                let name = tag.name.clone();
                let start = tag.start;
                let self_closing = tag.self_closing;
                self.finish_start_tag(tokenizer)?;
                if name == ":" {
                    // When recovering, the element is kept.
                    self.report(
                        "Invalid named block named detected, you may have created a named block without a name, or you may have began your name with a number. Named blocks must have names that are at least one character long, and begin with a lower case letter",
                        start.until(&offset, self.source),
                    )?;
                }
                if VOID_ELEMENTS.contains(&name.as_str()) || self_closing {
                    self.finish_end_tag(tokenizer, true)?;
                }
                Ok(())
            }
            Some(CurrentNode::EndTag { .. }) => self.finish_end_tag(tokenizer, false),
            _ => Ok(()),
        }
    }

    fn mark_tag_as_self_closing(&mut self, tokenizer: &mut EventedTokenizer) -> Result {
        let offset = self.offset(tokenizer);
        match &mut self.current_node {
            Some(CurrentNode::StartTag(tag)) => {
                tag.self_closing = true;
                Ok(())
            }
            _ => {
                let start = self.current_tag_start();
                self.report(
                    "Invalid end tag: closing tag must not be self-closing",
                    start.until(&offset, self.source),
                )
            }
        }
    }

    fn append_to_tag_name(&mut self, tokenizer: &mut EventedTokenizer, text: &str) -> Result {
        let offset = self.offset(tokenizer);
        let name_start = self.back_one_character(offset);
        match &mut self.current_node {
            Some(CurrentNode::StartTag(tag)) => {
                tag.name.push_str(text);
                if tag.name_start.is_none() {
                    // The tokenizer already consumed the character.
                    tag.name_start = Some(name_start);
                }
                tag.name_end = Some(offset);
            }
            Some(CurrentNode::EndTag { name, .. }) => name.push_str(text),
            _ => {}
        }
        Ok(())
    }

    fn begin_attribute(&mut self, tokenizer: &mut EventedTokenizer) -> Result {
        self.begin_attribute_at(tokenizer);
        Ok(())
    }

    fn append_to_attribute_name(&mut self, tokenizer: &mut EventedTokenizer, text: &str) -> Result {
        let attribute = self.current_attr();
        attribute.name.push_str(text);
        if attribute.name == "as" {
            self.parse_possible_block_params(tokenizer)?;
        }
        Ok(())
    }

    fn begin_attribute_value(&mut self, tokenizer: &mut EventedTokenizer, quoted: bool) -> Result {
        self.begin_attribute_value_at(tokenizer, quoted);
        Ok(())
    }

    fn append_to_attribute_value(
        &mut self,
        tokenizer: &mut EventedTokenizer,
        text: &str,
    ) -> Result {
        let offset = self.offset(tokenizer);
        let back = self.back_one_character(offset);
        let source = self.source;
        let attribute = self.current_attr();
        if let Some(current) = &mut attribute.current_part {
            current.chars.push_str(text);
            current.loc = current.loc.with_end(offset, source);
        } else {
            // The tokenizer has already moved past the character.
            let start = if text == "\n" {
                match attribute.parts.last() {
                    Some(last) => last.loc().end(),
                    None => attribute.value_span.start(),
                }
            } else {
                back
            };
            // Upstream reads an astral character as two halves, and the
            // second half moves the end of the part past the character.
            let astral_from_source = text.chars().count() == 1
                && text.chars().all(|c| c.len_utf16() == 2)
                && offset
                    .offset(source)
                    .is_some_and(|end| source.text()[..end].ends_with(text));
            let loc = if astral_from_source {
                start.until(&offset, source)
            } else {
                start.collapsed(source)
            };
            attribute.current_part = Some(TextNode {
                chars: text.to_owned(),
                loc,
            });
        }
        Ok(())
    }

    fn finish_attribute_value(&mut self, tokenizer: &mut EventedTokenizer) -> Result {
        self.finish_attribute_value_at(tokenizer)
    }

    fn report_syntax_error(&mut self, tokenizer: &mut EventedTokenizer, message: &str) -> Result {
        // The tokenizer carries on after reporting, so recovery can too.
        let offset = self.offset(tokenizer);
        self.report(message, offset.collapsed(self.source))
    }
}

impl Builder<'_> {
    pub(super) fn finish_start_tag(&mut self, tokenizer: &EventedTokenizer) -> Result {
        let offset = self.offset(tokenizer);
        let Some(CurrentNode::StartTag(tag)) = &mut self.current_node else {
            return Ok(());
        };
        let name_start = tag.name_start.unwrap_or(tag.start);
        let name_end = tag.name_end.unwrap_or(tag.start);
        let name_loc = name_start.until(&name_end, self.source);
        let mut segments = tag.name.split('.');
        let head = segments.next().unwrap_or_default();
        let tail = segments.map(str::to_owned).collect();
        let head_loc = name_loc.slice_start_chars(0, head.len(), self.source);
        let path = PathExpression {
            head: build_head(head, head_loc),
            tail,
            loc: name_loc,
        };
        let loc = tag.start.until(&offset, self.source);
        let element = ElementNode {
            path,
            self_closing: tag.self_closing,
            attributes: std::mem::take(&mut tag.attributes),
            params: std::mem::take(&mut tag.params),
            modifiers: std::mem::take(&mut tag.modifiers),
            comments: std::mem::take(&mut tag.comments),
            children: Vec::new(),
            open_tag: loc.clone(),
            close_tag: if tag.self_closing {
                None
            } else {
                Some(SourceSpan::broken(crate::source::BROKEN_LOCATION))
            },
            loc,
        };
        self.element_stack.push(Parent::Element(Box::new(element)));
        Ok(())
    }

    fn finish_end_tag(&mut self, tokenizer: &EventedTokenizer, is_void: bool) -> Result {
        let offset = self.offset(tokenizer);
        let (name, close_tag_start) = match &self.current_node {
            Some(CurrentNode::StartTag(tag)) => (tag.name.clone(), tag.start),
            Some(CurrentNode::EndTag { name, start }) => (name.clone(), *start),
            _ => return Ok(()),
        };
        let tag_loc = close_tag_start.until(&offset, self.source);

        // When recovering, each of these end tags is left out.
        if VOID_ELEMENTS.contains(&name.as_str()) && !is_void {
            return self.report(
                format!("<{name}> elements do not need end tags. You should remove it"),
                tag_loc,
            );
        }
        let Some(Parent::Element(last)) = self.element_stack.last() else {
            return self.report(
                format!("Closing tag </{name}> without an open tag"),
                tag_loc,
            );
        };
        let tag = last.path.original();
        if tag != name {
            let line = last.loc.loc(self.source).start.line;
            self.report(
                format!(
                    "Closing tag </{name}> did not match last open tag <{tag}> (on line {line})"
                ),
                tag_loc,
            )?;
            if !self.close_elements_until(&name) {
                return Ok(());
            }
        }
        let Some(Parent::Element(mut element)) = self.element_stack.pop() else {
            unreachable!("the element was found on the stack");
        };

        if is_void {
            element.close_tag = None;
        } else if !element.self_closing {
            element.close_tag = Some(close_tag_start.until(&offset, self.source));
        }
        element.loc = element.loc.with_end(offset, self.source);
        self.append_child(Statement::Element(*element));
        Ok(())
    }
}

impl Builder<'_> {
    /// When an end tag names an element that is open further out, ends the
    /// elements inside it without end tags and returns `true`. The search
    /// stops at the block or template the end tag is in. Only recovery
    /// does this, after reporting the end tag that did not match.
    fn close_elements_until(&mut self, name: &str) -> bool {
        let matching = self
            .element_stack
            .iter()
            .rev()
            .take_while(|parent| matches!(parent, Parent::Element(_)))
            .position(|parent| matches!(parent, Parent::Element(element) if element.path.original() == name));
        let Some(inner) = matching else {
            return false;
        };
        for index in 0..inner {
            let Some(Parent::Element(element)) = self.element_stack.pop() else {
                unreachable!("only elements are above the matching element");
            };
            // The first was reported as the end tag that did not match.
            if index > 0 {
                let tag = element.path.original();
                self.errors.push(
                    SyntaxError::new(
                        format!("Unclosed element `{tag}`"),
                        element.loc.clone(),
                        self.source,
                    )
                    .into(),
                );
            }
            self.close_unclosed_element(*element);
        }
        true
    }
}

/// `b.head` upstream, which turns a name into a path head.
pub(super) fn build_head(original: &str, loc: SourceSpan) -> PathHead {
    if original == "this" {
        PathHead::This(ThisHead { loc })
    } else if original.starts_with('@') {
        PathHead::At(AtHead {
            name: original.to_owned(),
            loc,
        })
    } else {
        PathHead::Var(VarHead {
            name: original.to_owned(),
            loc,
        })
    }
}
