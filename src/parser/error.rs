//! The errors of [super::preprocess].

use std::fmt;

use crate::handlebars;
use crate::html::TokenizerError;
use crate::source::{Source, SourceSpan};

/// A template that `@glimmer/syntax` rejects. This is the error that
/// `generateSyntaxError` makes upstream.
#[derive(Clone, Debug, PartialEq)]
pub struct SyntaxError {
    /// What is wrong, such as ``Unclosed element `div` ``.
    pub description: String,
    /// The full message, which quotes the code and gives its position, as
    /// upstream's `error.message`.
    pub message: String,
    /// The code the error is about, which upstream has as `error.code`.
    pub code: String,
    pub location: SourceSpan,
}

impl SyntaxError {
    pub fn new(description: impl Into<String>, location: SourceSpan, source: &Source) -> Self {
        let description = description.into();
        let code = location.as_string(source).to_owned();
        let start = location.loc(source).start;
        let message = format_message(
            &description,
            &code,
            location.module(source),
            start.line,
            start.column,
        );
        SyntaxError {
            description,
            message,
            code,
            location,
        }
    }

    /// The message with `line` and `column` in place of the start of the
    /// location, for a template that starts part-way through a larger file.
    pub fn message_at(&self, source: &Source, line: usize, column: usize) -> String {
        format_message(
            &self.description,
            &self.code,
            self.location.module(source),
            line,
            column,
        )
    }
}

/// The message of a syntax error, which quotes the code and its position.
fn format_message(
    description: &str,
    code: &str,
    module: &str,
    line: usize,
    column: usize,
) -> String {
    let quoted_code = if code.is_empty() {
        String::new()
    } else {
        format!(
            "\n\n|\n|  {}\n|\n\n",
            code.split('\n').collect::<Vec<_>>().join("\n|  ")
        )
    };
    format!("{description}: {quoted_code}(error occurred in '{module}' @ line {line} : column {column})")
}

/// Why a template could not be parsed.
#[derive(Clone, Debug, PartialEq)]
pub enum ParseError {
    /// The Handlebars parser rejected it. Upstream throws a plain `Error`
    /// with the same message.
    Handlebars(handlebars::Error),
    /// The Glimmer rules rejected it.
    Syntax(Box<SyntaxError>),
    /// The HTML tokenizer stopped. See [TokenizerError].
    Tokenizer(TokenizerError),
    /// Upstream fails with a `TypeError` here, as for an array literal, which
    /// only the `square: node` Handlebars option allows.
    Unsupported(String),
}

impl ParseError {
    pub fn message(&self) -> String {
        match self {
            ParseError::Handlebars(error) => error.message.clone(),
            ParseError::Syntax(error) => error.message.clone(),
            ParseError::Tokenizer(error) => error.to_string(),
            ParseError::Unsupported(message) => message.clone(),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for ParseError {}

impl From<TokenizerError> for ParseError {
    fn from(error: TokenizerError) -> Self {
        ParseError::Tokenizer(error)
    }
}

impl From<SyntaxError> for ParseError {
    fn from(error: SyntaxError) -> Self {
        ParseError::Syntax(Box::new(error))
    }
}

impl From<handlebars::Error> for ParseError {
    fn from(error: handlebars::Error) -> Self {
        ParseError::Handlebars(error)
    }
}
