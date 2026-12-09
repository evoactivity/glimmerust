//! Reading the block params of an element, such as `as |item index|` in
//! `<Foo as |item index|>`. This is `parsePossibleBlockParams` upstream. It
//! starts once an attribute named `as` has been read, and reads ahead with the
//! HTML tokenizer.

use crate::ast::VarHead;
use crate::html::{EventedTokenizer, State as TokenizerState};
use crate::source::SourceOffset;

use super::builder::{Builder, PendingError, Result};

/// Characters that a block param name cannot have, from the Handlebars
/// rules for an identifier.
const INVALID_NAME_CHARACTERS: &str = "!\"#%&'()*+./;<=>@[\\]^`{|}~";

/// HTML whitespace.
fn is_space(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\x0C' | ' ')
}

enum State {
    PossibleAs,
    BeforeStartPipe,
    BeforeBlockParamName,
    BlockParamName {
        name: String,
        start: SourceOffset,
    },
    AfterEndPipe,
    Error {
        message: &'static str,
        start: SourceOffset,
    },
    Done,
}

const CLOSE_AFTER_PARAMS: &str =
    "Invalid block parameters syntax: expecting the tag to be closed with \">\" or \"/>\" after parameters list";

impl Builder<'_> {
    pub(super) fn parse_possible_block_params(
        &mut self,
        tokenizer: &mut EventedTokenizer,
    ) -> Result {
        let attribute_start = self.current_attr().start;
        let mut state = State::PossibleAs;

        loop {
            let next = tokenizer.peek();
            let offset = self.offset(tokenizer);
            state = match state {
                State::PossibleAs => match next {
                    Some(c) if is_space(c) => {
                        // " as ..."
                        tokenizer.transition_to(TokenizerState::AfterAttributeName);
                        tokenizer.consume();
                        State::BeforeStartPipe
                    }
                    Some('|') => {
                        // " as|...", where Handlebars requires a space.
                        return self.error(
                            "Invalid block parameters syntax: expecting at least one space character between \"as\" and \"|\"",
                            self.span_to_next(attribute_start, offset, next),
                        );
                    }
                    // " as{{...", " async...", " as=...", " as>...", " as/>...",
                    // which the tokenizer reads as usual.
                    _ => State::Done,
                },
                State::BeforeStartPipe => match next {
                    Some(c) if is_space(c) => {
                        tokenizer.consume();
                        State::BeforeStartPipe
                    }
                    Some('|') => {
                        tokenizer.transition_to(TokenizerState::BeforeAttributeName);
                        tokenizer.consume();
                        State::BeforeBlockParamName
                    }
                    _ => State::Done,
                },
                State::BeforeBlockParamName => match next {
                    Some(c) if is_space(c) => {
                        tokenizer.consume();
                        State::BeforeBlockParamName
                    }
                    None => {
                        // The HTML ran out, at a mustache or the end of the template.
                        self.pending_error = Some(PendingError::InsideParams { attribute_start });
                        State::Done
                    }
                    Some('|') => {
                        self.reject_end_tag(offset)?;
                        let has_params = self
                            .current_start_tag()
                            .is_some_and(|tag| !tag.params.is_empty());
                        if !has_params {
                            return self.error(
                                "Invalid block parameters syntax: empty parameters list, expecting at least one identifier",
                                self.span_to_next(attribute_start, offset, next),
                            );
                        }
                        tokenizer.consume();
                        State::AfterEndPipe
                    }
                    Some('>' | '/') => {
                        return self.error(
                            "Invalid block parameters syntax: incomplete parameters list, expecting \"|\" but the tag was closed prematurely",
                            self.span_to_next(attribute_start, offset, next),
                        );
                    }
                    Some(c) => {
                        tokenizer.consume();
                        State::BlockParamName {
                            name: c.to_string(),
                            start: offset,
                        }
                    }
                },
                State::BlockParamName { mut name, start } => match next {
                    None => {
                        self.pending_error = Some(PendingError::InsideParams { attribute_start });
                        State::Done
                    }
                    Some(c) if c == '|' || is_space(c) => {
                        let loc = start.until(&offset, self.source);
                        if name == "this" || name.contains(|c| INVALID_NAME_CHARACTERS.contains(c))
                        {
                            return self.error(
                                format!("Invalid block parameters syntax: invalid identifier name `{name}`"),
                                loc,
                            );
                        }
                        self.reject_end_tag(offset)?;
                        if let Some(tag) = self.current_start_tag() {
                            tag.params.push(VarHead { name, loc });
                        }
                        tokenizer.consume();
                        if c == '|' {
                            State::AfterEndPipe
                        } else {
                            State::BeforeBlockParamName
                        }
                    }
                    Some('>' | '/') => {
                        return self.error(
                            "Invalid block parameters syntax: expecting \"|\" but the tag was closed prematurely",
                            self.span_to_next(attribute_start, offset, next),
                        );
                    }
                    Some(c) => {
                        name.push(c);
                        tokenizer.consume();
                        State::BlockParamName { name, start }
                    }
                },
                State::AfterEndPipe => match next {
                    Some(c) if is_space(c) => {
                        tokenizer.consume();
                        State::AfterEndPipe
                    }
                    None => {
                        self.pending_error = Some(PendingError::AfterParams { attribute_start });
                        State::Done
                    }
                    Some('>' | '/') => State::Done,
                    Some(_) => {
                        // Read the next word, for the error's location.
                        tokenizer.consume();
                        State::Error {
                            message: CLOSE_AFTER_PARAMS,
                            start: offset,
                        }
                    }
                },
                State::Error { message, start } => match next {
                    None | Some('/' | '>') => {
                        return self.error(message, start.until(&offset, self.source))
                    }
                    Some(c) if is_space(c) => {
                        return self.error(message, start.until(&offset, self.source))
                    }
                    Some(_) => {
                        tokenizer.consume();
                        State::Error { message, start }
                    }
                },
                State::Done => unreachable!("the loop ends at Done"),
            };
            if matches!(state, State::Done) || next.is_none() {
                return Ok(());
            }
        }
    }

    /// Upstream fails with a `TypeError` when it reads block params into an
    /// end tag, such as `</div as |a|>`, which has no params. This fails at
    /// the same point with the error for an end tag with attributes.
    fn reject_end_tag(&self, offset: SourceOffset) -> Result {
        if !self.current_tag_is_end_tag() {
            return Ok(());
        }
        self.error(
            "Invalid end tag: closing tag must not have attributes",
            self.current_tag_start().until(&offset, self.source),
        )
    }

    /// The span from the start of the `as` attribute to just after the next
    /// character, which is `as.start.until(this.offset().move(1))` upstream.
    fn span_to_next(
        &self,
        attribute_start: SourceOffset,
        offset: SourceOffset,
        next: Option<char>,
    ) -> crate::source::SourceSpan {
        attribute_start.until(&self.forward_one_character(offset, next), self.source)
    }

    /// Reports the error that the block params reader left for the next
    /// mustache, at that mustache.
    pub(super) fn report_pending_error_at_mustache(
        &self,
        loc: crate::source::SourceSpan,
    ) -> Result {
        match self.pending_error {
            None => Ok(()),
            Some(PendingError::InsideParams { .. }) => self.error(
                "Invalid block parameters syntax: mustaches cannot be used inside parameters list",
                loc,
            ),
            Some(PendingError::AfterParams { .. }) => self.error(
                "Invalid block parameters syntax: modifiers cannot follow parameters list",
                loc,
            ),
        }
    }

    /// Reports the error that the block params reader left, at the end of
    /// the template.
    pub(super) fn report_pending_error_at_end(&self, end: SourceOffset) -> Result {
        match self.pending_error {
            None => Ok(()),
            Some(
                PendingError::InsideParams { attribute_start }
                | PendingError::AfterParams { attribute_start },
            ) => self.error(CLOSE_AFTER_PARAMS, attribute_start.until(&end, self.source)),
        }
    }
}
