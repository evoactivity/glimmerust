//! Builds the Glimmer template tree from a template, `preprocess` in
//! `@glimmer/syntax`. The Handlebars parser reads the mustaches, and the
//! HTML tokenizer reads the content between them.

mod attributes;
mod block_params;
mod builder;
mod error;
mod expressions;
mod html_events;
mod statements;

use crate::ast::Template;
use crate::handlebars;
use crate::html::{EntityParser, EventedTokenizer, Mode as TokenizerMode};
use crate::source::Source;

pub use error::{ParseError, SyntaxError};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Whitespace control is applied and character references are decoded.
    #[default]
    Precompile,
    /// The template is kept as it is written, for tools that print it back.
    Codemod,
}

#[derive(Clone, Debug, Default)]
pub struct PreprocessOptions {
    pub mode: Mode,
    /// The name of the module, for error messages.
    pub module_name: Option<String>,
    /// The names that are in scope in the template.
    pub locals: Vec<String>,
    pub parse_options: handlebars::ParseOptions,
}

pub fn preprocess(input: &str, options: &PreprocessOptions) -> Result<Template, ParseError> {
    let source = Source::new(input, options.module_name.as_deref());
    let program = match options.mode {
        Mode::Precompile => handlebars::parse(input, options.parse_options)?,
        Mode::Codemod => handlebars::parse_without_processing(input, options.parse_options)?,
    };
    let (entity_parser, tokenizer_mode) = match options.mode {
        Mode::Precompile => (EntityParser::Html5, TokenizerMode::Precompile),
        Mode::Codemod => (EntityParser::None, TokenizerMode::Codemod),
    };
    let parser = statements::Parser {
        tokenizer: EventedTokenizer::new(entity_parser, tokenizer_mode),
        builder: builder::Builder::new(&source),
    };
    parser.parse(program, options.locals.clone())
}
