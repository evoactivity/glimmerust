//! The functions of `lib/helpers.js` that build nodes from what the grammar
//! rules read.

use super::Result;
use crate::handlebars::ast::*;
use crate::handlebars::error::{Error, ErrorKind};
use crate::source::Span;

/// What an opening tag holds, such as `{{#foo bar as |baz|}}`.
pub(super) struct OpenTag {
    /// The text of the opening token, such as `{{#*`.
    pub(super) open: String,
    pub(super) path: Expression,
    pub(super) params: Vec<Expression>,
    pub(super) hash: Option<Hash>,
    pub(super) block_params: Option<Vec<String>>,
    pub(super) strip: StripFlags,
    pub(super) start: usize,
}

/// The `{{else}}` part of a block, and what follows it.
pub(super) struct InverseAndProgram {
    pub(super) strip: StripFlags,
    pub(super) program: Program,
    pub(super) chain: bool,
}

/// A segment of a path, such as `bar` in `foo.bar`.
pub(super) struct Segment {
    pub(super) part: String,
    pub(super) original: String,
    pub(super) separator: Option<String>,
}

/// Takes the brackets off a segment such as `[foo bar]`.
pub(super) fn id(token: &str) -> &str {
    let is_bracketed = token.len() >= 2
        && token.starts_with('[')
        && token.ends_with(']')
        && !token.contains(['\n', '\r', '\u{2028}', '\u{2029}']);
    if is_bracketed {
        &token[1..token.len() - 1]
    } else {
        token
    }
}

pub(super) fn strip_flags(open: &str, close: &str) -> StripFlags {
    let bytes = close.as_bytes();
    StripFlags {
        open: open.as_bytes().get(2) == Some(&b'~'),
        close: bytes.len() >= 3 && bytes[bytes.len() - 3] == b'~',
    }
}

/// Takes `{{!`, `{{!--`, `--}}` and `}}` off a comment.
pub(super) fn strip_comment(comment: &str) -> String {
    let mut text = comment.strip_prefix("{{").unwrap_or(comment);
    text = text.strip_prefix('~').unwrap_or(text);
    text = text.strip_prefix('!').unwrap_or(text);
    for _ in 0..2 {
        text = text.strip_prefix('-').unwrap_or(text);
    }

    if let Some(rest) = text.strip_suffix("}}") {
        let mut rest = rest.strip_suffix('~').unwrap_or(rest);
        for _ in 0..2 {
            rest = rest.strip_suffix('-').unwrap_or(rest);
        }
        text = rest;
    }
    text.to_owned()
}

/// Checks that a block is closed with the name it was opened with. The
/// `original` values are compared the way JavaScript's `!==` does.
pub(super) fn validate_close(open: &Expression, close: Original, source: &str) -> Result<()> {
    let open_original = open.original();
    if open_original == close {
        return Ok(());
    }
    Err(Error::exception(
        ErrorKind::MismatchedClose,
        format!("{open_original} doesn't match {close}"),
        open.loc(),
        source,
    ))
}

pub(super) fn prepare_path(
    data: bool,
    sexpr: Option<Expression>,
    segments: Vec<Segment>,
    loc: Span,
    source: &str,
) -> Result<Expression> {
    let mut original = if data {
        "@".to_owned()
    } else if sexpr.is_some() {
        // A sub-expression has no `original`, so JavaScript writes
        // `undefined`.
        "undefined.".to_owned()
    } else {
        String::new()
    };

    let mut tail = Vec::new();
    let mut depth = 0;
    for segment in segments {
        let is_literal = segment.original != segment.part;
        let separator = segment.separator.unwrap_or_default();
        let prefix = if separator == ".#" { "#" } else { "" };
        original.push_str(&separator);
        original.push_str(&segment.part);

        if !is_literal && matches!(segment.part.as_str(), ".." | "." | "this") {
            if !tail.is_empty() {
                return Err(Error::exception(
                    ErrorKind::InvalidPath,
                    format!("Invalid path: {original}"),
                    loc,
                    source,
                ));
            } else if segment.part == ".." {
                depth += 1;
            }
        } else {
            tail.push(format!("{prefix}{}", segment.part));
        }
    }

    let head = match sexpr {
        Some(sexpr) => Some(PathHead::Expression(Box::new(sexpr))),
        None if tail.is_empty() => None,
        None => Some(PathHead::Name(tail.remove(0))),
    };

    Ok(Expression::Path(PathExpression {
        this: original.starts_with("this."),
        data,
        depth,
        head,
        tail,
        original,
        loc,
    }))
}

pub(super) fn prepare_mustache(
    path: Expression,
    params: Vec<Expression>,
    hash: Option<Hash>,
    open: &str,
    strip: StripFlags,
    loc: Span,
) -> Statement {
    let bytes = open.as_bytes();
    let escape_flag = bytes.get(3).or(bytes.get(2));
    Statement::Mustache(MustacheStatement {
        decorator: open.contains('*'),
        path,
        params,
        hash,
        escaped: !matches!(escape_flag, Some(b'{' | b'&')),
        strip,
        loc,
    })
}

/// `close` is the closing block's path and strip flags. In an `{{else if}}`
/// chain, it is the strip flags of the next `{{else}}` and has no path.
pub(super) fn prepare_block(
    open: OpenTag,
    mut program: Program,
    inverse_and_program: Option<InverseAndProgram>,
    close: Option<(Option<&Expression>, StripFlags)>,
    inverted: bool,
    loc: Span,
    source: &str,
) -> Result<BlockStatement> {
    if let Some((Some(close_path), _)) = close {
        validate_close(&open.path, close_path.original(), source)?;
    }

    // Only `{{#*` opens a decorator block. Jison gives the other opening
    // tags no `open`, so they never do.
    let decorator = open.open.contains("#*");
    let close_strip = close.map(|(_, strip)| strip);
    program.block_params = open.block_params;

    let mut inverse = None;
    let mut inverse_strip = None;
    if let Some(mut inverse_and_program) = inverse_and_program {
        if decorator {
            return Err(Error {
                kind: ErrorKind::InverseOnDecorator,
                message: "Unexpected inverse block on decorator".to_owned(),
                span: None,
            });
        }
        if inverse_and_program.chain {
            if let Some(Statement::Block(first)) = inverse_and_program.program.body.first_mut() {
                first.close_strip = close_strip;
            }
        }
        inverse_strip = Some(inverse_and_program.strip);
        inverse = Some(inverse_and_program.program);
    }

    let (program, inverse) = if inverted {
        (inverse, Some(program))
    } else {
        (Some(program), inverse)
    };

    Ok(BlockStatement {
        decorator,
        path: open.path,
        params: open.params,
        hash: open.hash,
        program,
        inverse,
        open_strip: open.strip,
        inverse_strip,
        close_strip,
        loc,
    })
}

pub(super) fn prepare_program(body: Vec<Statement>, loc: Option<Span>) -> Program {
    let loc = loc.or_else(|| match (body.first(), body.last()) {
        (Some(first), Some(last)) => Some(Span::new(first.loc().start, last.loc().end)),
        _ => None,
    });
    Program {
        body,
        block_params: None,
        chained: false,
        loc,
    }
}
