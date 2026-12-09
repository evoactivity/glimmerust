//! The callbacks that [EventedTokenizer] calls as it reads HTML. This is
//! `TokenizerDelegate` in `simple-html-tokenizer`.

use super::{EventedTokenizer, State};

/// Why the tokenizer stopped in a state where upstream fails or hangs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenizerError {
    /// Upstream has no handler for the state, and throws "unhandled state".
    /// See [State::AfterDoctypeSystemKeyword].
    UnhandledState(State),
    /// Upstream would read the same character in the same state forever,
    /// as after `PUBLIC` in `<!DOCTYPE html PUBLIC x>`. The port stops instead.
    Stuck(State),
}

impl std::fmt::Display for TokenizerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TokenizerError::UnhandledState(state) => {
                write!(f, "unhandled state {}", state.as_str())
            }
            TokenizerError::Stuck(state) => {
                write!(
                    f,
                    "the tokenizer cannot move past this character in state {}",
                    state.as_str()
                )
            }
        }
    }
}

impl std::error::Error for TokenizerError {}

type Result<E> = std::result::Result<(), E>;

/// Receives what [EventedTokenizer] reads.
///
/// Each callback gets the tokenizer, so it can read its position or read
/// ahead with [EventedTokenizer::peek] and [EventedTokenizer::consume], as
/// `@glimmer/syntax` does. A callback that returns an error stops
/// tokenizing, which is how upstream callbacks throw.
///
/// Text is passed as `&str`, because some callbacks get more than one
/// character, such as the `--x` of `<!-- a --x -->`.
pub trait TokenizerDelegate {
    type Error: From<TokenizerError>;

    fn reset(&mut self);

    fn begin_data(&mut self, tokenizer: &mut EventedTokenizer) -> Result<Self::Error>;
    fn append_to_data(
        &mut self,
        tokenizer: &mut EventedTokenizer,
        text: &str,
    ) -> Result<Self::Error>;
    fn finish_data(&mut self, tokenizer: &mut EventedTokenizer) -> Result<Self::Error>;

    fn begin_comment(&mut self, tokenizer: &mut EventedTokenizer) -> Result<Self::Error>;
    fn append_to_comment_data(
        &mut self,
        tokenizer: &mut EventedTokenizer,
        text: &str,
    ) -> Result<Self::Error>;
    fn finish_comment(&mut self, tokenizer: &mut EventedTokenizer) -> Result<Self::Error>;

    /// Called at each `<` that starts a tag, a comment or a doctype, before
    /// it is consumed.
    fn tag_open(&mut self, tokenizer: &mut EventedTokenizer) -> Result<Self::Error>;
    fn begin_start_tag(&mut self, tokenizer: &mut EventedTokenizer) -> Result<Self::Error>;
    fn begin_end_tag(&mut self, tokenizer: &mut EventedTokenizer) -> Result<Self::Error>;
    fn append_to_tag_name(
        &mut self,
        tokenizer: &mut EventedTokenizer,
        text: &str,
    ) -> Result<Self::Error>;
    fn mark_tag_as_self_closing(&mut self, tokenizer: &mut EventedTokenizer)
        -> Result<Self::Error>;
    fn finish_tag(&mut self, tokenizer: &mut EventedTokenizer) -> Result<Self::Error>;

    fn begin_attribute(&mut self, tokenizer: &mut EventedTokenizer) -> Result<Self::Error>;
    fn append_to_attribute_name(
        &mut self,
        tokenizer: &mut EventedTokenizer,
        text: &str,
    ) -> Result<Self::Error>;
    fn begin_attribute_value(
        &mut self,
        tokenizer: &mut EventedTokenizer,
        quoted: bool,
    ) -> Result<Self::Error>;
    fn append_to_attribute_value(
        &mut self,
        tokenizer: &mut EventedTokenizer,
        text: &str,
    ) -> Result<Self::Error>;
    fn finish_attribute_value(&mut self, tokenizer: &mut EventedTokenizer) -> Result<Self::Error>;

    fn report_syntax_error(
        &mut self,
        tokenizer: &mut EventedTokenizer,
        message: &str,
    ) -> Result<Self::Error>;

    // The doctype callbacks are optional upstream.

    fn begin_doctype(&mut self, _tokenizer: &mut EventedTokenizer) -> Result<Self::Error> {
        Ok(())
    }
    fn append_to_doctype_name(
        &mut self,
        _tokenizer: &mut EventedTokenizer,
        _text: &str,
    ) -> Result<Self::Error> {
        Ok(())
    }
    fn append_to_doctype_public_identifier(
        &mut self,
        _tokenizer: &mut EventedTokenizer,
        _text: &str,
    ) -> Result<Self::Error> {
        Ok(())
    }
    fn append_to_doctype_system_identifier(
        &mut self,
        _tokenizer: &mut EventedTokenizer,
        _text: &str,
    ) -> Result<Self::Error> {
        Ok(())
    }
    fn end_doctype(&mut self, _tokenizer: &mut EventedTokenizer) -> Result<Self::Error> {
        Ok(())
    }
}
