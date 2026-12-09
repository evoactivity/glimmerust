//! The Handlebars parser, a port of `@handlebars/parser`.
//!
//! It reads the Handlebars parts of a template, such as mustaches, blocks
//! and comments. Everything between them, including HTML, is content.

mod ast;
mod error;
mod lexer;
mod parser;
mod repeated_text;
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

/// Parses a template like [parse], but carries on after errors, so that it
/// always gives a program. Text that cannot be parsed becomes an
/// [InvalidStatement], and a block with no closing tag ends where the block
/// around it ends. The first error is the one that [parse] returns.
pub fn parse_recovering(source: &str, options: ParseOptions) -> (Program, Vec<Error>) {
    let (mut program, errors) = parse_without_processing_recovering(source, options);
    whitespace::strip_whitespace(&mut program, options.ignore_standalone);
    (program, errors)
}

/// [parse_without_processing], recovering from errors as [parse_recovering]
/// does.
pub fn parse_without_processing_recovering(
    source: &str,
    options: ParseOptions,
) -> (Program, Vec<Error>) {
    let mut parser = parser::Parser::new(source, options.square == SquareSyntax::Segment, true);
    let program = match parser.parse_root() {
        Ok(program) => program,
        // Recovery records every error it knows of. This keeps any other
        // error, with an empty program.
        Err(error) => {
            parser.errors.push(error);
            Program {
                body: Vec::new(),
                block_params: None,
                chained: false,
                loc: None,
            }
        }
    };
    (program, parser.errors)
}

/// Parses a template without whitespace control, so all content is kept
/// as it is. This is `parseWithoutProcessing` in `@handlebars/parser`.
pub fn parse_without_processing(source: &str, options: ParseOptions) -> Result<Program, Error> {
    parser::Parser::new(source, options.square == SquareSyntax::Segment, false).parse_root()
}
