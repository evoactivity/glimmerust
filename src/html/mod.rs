//! The HTML tokenizer, a port of `simple-html-tokenizer` 1.0.0, which
//! `@glimmer/syntax` uses for the text between mustaches.
//!
//! [EventedTokenizer] reads HTML and calls a [TokenizerDelegate] for each
//! part of it. [tokenize] collects the parts into a list of [Token]s.

mod delegate;
mod doctype;
mod entities;
mod evented;
mod named_entities;
mod state;
mod states;
mod tokenizer;

pub use delegate::{TokenizerDelegate, TokenizerError};
pub use entities::EntityParser;
pub use evented::{EventedTokenizer, Mode};
pub use state::State;
pub use tokenizer::{
    tokenize, Attribute, Token, TokenKind, TokenizeError, TokenizeOptions, Tokenizer,
};
