//! The Handlebars parser, a port of `@handlebars/parser`.
//!
//! It reads the Handlebars parts of a template, such as mustaches, blocks
//! and comments. Everything between them, including HTML, is content.

mod ast;
mod error;
mod lexer;
mod parser;
mod whitespace;

pub use ast::*;
pub use error::{Error, ErrorKind};

/// How `[foo]` in a mustache is read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SquareSyntax {
    /// As a segment of a path, so `[foo bar]` is the name `foo bar`.
    #[default]
    Segment,
    /// As an array literal.
    Node,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParseOptions {
    /// Keep the whitespace around blocks, comments and partials that are
    /// alone on their line.
    pub ignore_standalone: bool,
    pub square: SquareSyntax,
}

/// Parses a template and applies whitespace control. This is `parse` in
/// `@handlebars/parser`.
pub fn parse(source: &str, options: ParseOptions) -> Result<Program, Error> {
    let mut program = parse_without_processing(source, options)?;
    whitespace::strip_whitespace(&mut program, options.ignore_standalone);
    Ok(program)
}

/// Parses a template without whitespace control, so all content is kept
/// as it is. This is `parseWithoutProcessing` in `@handlebars/parser`.
pub fn parse_without_processing(source: &str, options: ParseOptions) -> Result<Program, Error> {
    parser::Parser::new(source, options.square == SquareSyntax::Segment).parse_root()
}
