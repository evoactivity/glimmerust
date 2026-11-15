//! Finds where the content of a content tag such as `<template>` ends.
//!
//! The content is read the way `@glimmer/syntax` reads a template. The
//! Handlebars lexer runs first: every `{{` starts a mustache, a comment or a
//! raw block, which is read in full. The text between them is read by the
//! HTML tokenizer in `html.rs`. The content ends at the first end tag with
//! the content tag's name that is not inside any of those, and is not closing
//! a nested element with the same name.

use std::fmt;

use crate::html::{State, Tokenizer};

/// Why the end of the content could not be found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanErrorKind {
    /// The input ended before the closing tag.
    MissingClosingTag,
    /// A nested element with the same name as the content tag was not closed
    /// before the input ended.
    UnclosedNestedTag,
    /// A mustache such as `{{x` was not closed.
    UnclosedMustache,
    /// A comment such as `{{!-- x` was not closed.
    UnclosedMustacheComment,
    /// A raw block such as `{{{{raw}}}} x` was not closed.
    UnclosedRawBlock,
    /// An HTML comment such as `<!-- x` was not closed.
    UnclosedHtmlComment,
    /// A quoted attribute value such as `title="x` was not closed.
    UnclosedAttributeValue,
}

/// The end of the content could not be found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScanError {
    pub kind: ScanErrorKind,
    /// The byte offset where the unclosed part starts. For
    /// `MissingClosingTag` it is the end of the input.
    pub offset: usize,
}

impl ScanError {
    /// Describes the error without its position. `tag` is the content tag's
    /// name, which a missing closing tag names.
    pub fn message(&self, tag: &str) -> String {
        match self.kind {
            ScanErrorKind::MissingClosingTag => format!("The closing `</{tag}>` tag is missing"),
            ScanErrorKind::UnclosedNestedTag => "This nested tag is not closed".into(),
            ScanErrorKind::UnclosedMustache => "This mustache is not closed".into(),
            ScanErrorKind::UnclosedMustacheComment => "This comment is not closed".into(),
            ScanErrorKind::UnclosedRawBlock => "This raw block is not closed".into(),
            ScanErrorKind::UnclosedHtmlComment => "This HTML comment is not closed".into(),
            ScanErrorKind::UnclosedAttributeValue => "This attribute value is not closed".into(),
        }
    }
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self.kind {
            ScanErrorKind::MissingClosingTag => "The closing tag is missing".into(),
            _ => self.message(""),
        };
        write!(f, "{message} (at byte {})", self.offset)
    }
}

impl std::error::Error for ScanError {}

/// Text to insert into a template, to close something that was left open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repair {
    /// The byte offset to insert `text` at.
    pub offset: usize,
    pub text: &'static str,
    /// The byte offset where the part that was left open starts, such as the
    /// `<` of a tag or the `{{` of a mustache.
    pub start: usize,
    /// Says what was left open, such as ``The `<Demo>` tag is not closed``.
    pub message: String,
}

/// Finds what a template that is being typed left open, and the text that
/// would close each part. Inserting every repair, in order, makes the template
/// readable as far as these repairs go. A template with nothing left open
/// needs none.
///
/// It closes a tag where a `<` interrupts it, or where a quoted attribute
/// value is interrupted by a new line and a tag. It closes a mustache where a
/// `<` interrupts it, and a string in a mustache at the end of its line. It
/// closes whatever is still open at the end of the template. A start tag is
/// closed as self-closing, such as `<Demo @na` with `/>`, so it needs no end
/// tag.
///
/// ```
/// let repairs = glimmerust::find_repairs("<Demo @na\n<p>more</p>");
/// assert_eq!(
///     repairs,
///     [glimmerust::Repair {
///         offset: 10,
///         text: "/>",
///         start: 0,
///         message: "The `<Demo>` tag is not closed".into(),
///     }]
/// );
/// ```
pub fn find_repairs(template: &str) -> Vec<Repair> {
    let mut scanner = Scanner {
        src: template.as_bytes(),
        // No end tag has an empty name, so the scan reads the whole template.
        tag: b"",
        html: Tokenizer::repairing(),
        nested: Vec::new(),
        recover: true,
        repairs: Some(Vec::new()),
    };
    let result = scanner.run();
    let end = template.trim_end().len();
    let mut repairs = scanner.repairs.take().unwrap_or_default();
    if let Err(error) = result {
        let open = &template.as_bytes()[error.offset..];
        let text = match error.kind {
            ScanErrorKind::UnclosedMustache => Some(mustache_closing(open)),
            ScanErrorKind::UnclosedMustacheComment
                if open.starts_with(b"{{!--") || open.starts_with(b"{{~!--") =>
            {
                Some("--}}")
            }
            ScanErrorKind::UnclosedMustacheComment => Some("}}"),
            _ => None,
        };
        if let Some(text) = text {
            repairs.push(Repair {
                offset: end,
                text,
                start: error.offset,
                message: error.message(""),
            });
        }
    }
    if let Some(repair) = scanner.html.repair(end) {
        repairs.push(repair);
    }
    // The tokenizer's repairs come after the scanner's at the same offset: a
    // mustache inside a tag closes before the tag does.
    repairs.extend(scanner.html.repairs.take().unwrap_or_default());
    repairs.sort_by_key(|repair| repair.offset);
    repairs
}

// The text that closes the mustache that `open` starts.
fn mustache_closing(open: &[u8]) -> &'static str {
    if open.starts_with(b"{{{") {
        "}}}"
    } else {
        "}}"
    }
}

/// Finds where the content of a content tag ends.
///
/// `src` is the source that follows the opening tag, such as everything after
/// `<template>`. `tag` is the name of the content tag, such as `template`.
/// Returns the length in bytes of the content, which is the offset of the `<`
/// of the matching closing tag.
///
/// ```
/// let src = "{{!-- </template> --}}<p>hi</p></template> rest";
/// assert_eq!(glimmerust::scan_content(src, "template"), Ok(31));
/// ```
pub fn scan_content(src: &str, tag: &str) -> Result<usize, ScanError> {
    let strict = Scanner {
        src: src.as_bytes(),
        tag: tag.as_bytes(),
        html: Tokenizer::new(),
        nested: Vec::new(),
        recover: false,
        repairs: None,
    }
    .run();
    let Err(error) = strict else {
        return strict;
    };
    // The template may be being typed, with a tag, an attribute value or a
    // mustache left open. Scanning again with the rules for that finds the
    // end in the common cases. Those rules only apply to text that
    // `@glimmer/syntax` would reject, so they never change the end of a
    // template it accepts.
    let closing = format!("</{tag}").into_bytes();
    Scanner {
        src: src.as_bytes(),
        tag: tag.as_bytes(),
        html: Tokenizer::recovering(closing),
        nested: Vec::new(),
        recover: true,
        repairs: None,
    }
    .run()
    .map_err(|_| error)
}

struct Scanner<'a> {
    src: &'a [u8],
    tag: &'a [u8],
    html: Tokenizer,
    // The offsets of the nested start tags with the content tag's name that
    // are still open.
    nested: Vec<usize>,
    // Read a template that is being typed. A `<` outside a string ends a
    // mustache that was left open.
    recover: bool,
    // When collecting repairs, the text that would close each mustache that
    // was left open, and where. See [find_repairs].
    repairs: Option<Vec<Repair>>,
}

// What kind of mustache was read, which decides whether it changes the HTML
// state.
#[derive(PartialEq, Eq)]
enum Mustache {
    // `{{x}}`, `{{{x}}}` or `{{&x}}`.
    Value,
    // A block such as `{{#if x}}`, `{{else}}` or `{{/if}}`, or a comment.
    Other,
}

// What to do after reading a mustache, comment or raw block.
enum Next {
    // Carry on reading from this offset.
    Continue(usize),
    // The closing tag was found at this offset.
    End(usize),
}

impl Scanner<'_> {
    fn run(&mut self) -> Result<usize, ScanError> {
        let src = self.src;
        let mut pos = 0;
        // Where the current piece of Handlebars content started. Backslashes
        // before `{{` are only looked for after this point.
        let mut content_start = 0;
        loop {
            let Some(open) = find(src, b"{{", pos) else {
                if let Some(end) = self.text(pos, src.len()) {
                    return Ok(end);
                }
                return Err(self.end_of_input());
            };
            let backslashes = backslashes_before(src, open, content_start);
            if backslashes == 1 {
                // `\{{` is not a mustache. The backslash is dropped, and the
                // text runs from the `{{` to the next possible mustache.
                if let Some(end) = self.text(pos, open - 1) {
                    return Ok(end);
                }
                let text_end = match find(src, b"{{", open + 2) {
                    Some(next) => next - backslashes_before(src, next, open + 2),
                    None => src.len(),
                };
                if let Some(end) = self.text(open, text_end) {
                    return Ok(end);
                }
                pos = text_end;
                content_start = text_end;
                continue;
            }
            // `\\{{` is a backslash followed by a mustache. One backslash is
            // dropped.
            let text_end = if backslashes == 2 { open - 1 } else { open };
            if let Some(end) = self.text(pos, text_end) {
                return Ok(end);
            }
            match self.handlebars(open)? {
                Next::Continue(next) => pos = next,
                Next::End(end) => return Ok(end),
            }
            content_start = pos;
        }
    }

    // Reads the text from `start` to `end` with the HTML tokenizer. Returns
    // the offset of the closing tag if it is found.
    fn text(&mut self, start: usize, end: usize) -> Option<usize> {
        let mut pos = start;
        while let Some(tag) = self.html.next_tag(self.src, &mut pos, end) {
            if tag.name != self.tag {
                continue;
            }
            if tag.is_end {
                if self.nested.pop().is_none() {
                    return Some(tag.start);
                }
            } else if !tag.self_closing {
                self.nested.push(tag.start);
            }
        }
        self.html.end_of_text();
        None
    }

    // Reads the mustache, comment or raw block that starts at `open`.
    fn handlebars(&mut self, open: usize) -> Result<Next, ScanError> {
        let src = self.src;
        if src[open..].starts_with(b"{{{{") {
            return self.raw_block(open);
        }
        let mut i = open + 2;
        if src.get(i) == Some(&b'~') {
            i += 1;
        }
        let rest = &src[i..];
        if rest.starts_with(b"!--") {
            // The `--` that opens the comment can also close it, as in
            // `{{!--}}`.
            return match find_either(src, b"--}}", b"--~}}", open) {
                Some(end) => Ok(Next::Continue(end)),
                None => Err(error(ScanErrorKind::UnclosedMustacheComment, open)),
            };
        }
        if rest.starts_with(b"!") {
            return match find(src, b"}}", i + 1) {
                Some(close) => Ok(Next::Continue(close + 2)),
                None => Err(error(ScanErrorKind::UnclosedMustacheComment, open)),
            };
        }
        let kind = if matches!(rest.first(), Some(b'#' | b'/' | b'^' | b'>'))
            || trim_start(rest).starts_with(b"else")
        {
            Mustache::Other
        } else {
            Mustache::Value
        };
        let (end, starts_raw_block) = self.mustache_end(open, i)?;
        if starts_raw_block {
            // A mustache that ends with `}}}}` starts raw content, as it does
            // in the Handlebars lexer.
            return self.raw_content(open, end);
        }
        if kind == Mustache::Value && !self.html.state.is_comment() {
            self.html.mustache();
        }
        Ok(Next::Continue(end))
    }

    // Finds the end of a mustache whose tokens start at `i`. Returns the
    // offset just after it, and whether it ended with `}}}}`.
    fn mustache_end(&mut self, open: usize, mut i: usize) -> Result<(usize, bool), ScanError> {
        let src = self.src;
        while i < src.len() {
            let rest = &src[i..];
            match src[i] {
                b'"' | b'\'' | b'[' => {
                    let close = if src[i] == b'[' { b']' } else { src[i] };
                    i = match quoted_end(src, i, src[i], close) {
                        Some(end) => end,
                        None => self.repair_quote(i, close).ok_or(unclosed(open))?,
                    };
                }
                b'}' if rest.starts_with(b"}}}}") => return Ok((i + 4, true)),
                b'}' if rest.starts_with(b"}~}}") => return Ok((i + 4, false)),
                b'}' if rest.starts_with(b"}}}") => return Ok((i + 3, false)),
                b'}' if rest.starts_with(b"}}") => return Ok((i + 2, false)),
                b'~' if rest.starts_with(b"~}}") => return Ok((i + 3, false)),
                b'<' if self.recover => {
                    if let Some(repairs) = &mut self.repairs {
                        repairs.push(Repair {
                            offset: i,
                            text: mustache_closing(&src[open..]),
                            start: open,
                            message: "This mustache is not closed".into(),
                        });
                    }
                    return Ok((i, false));
                }
                _ => i += 1,
            }
        }
        Err(unclosed(open))
    }

    // When collecting repairs, closes a string in a mustache that was left
    // open at the end of its line, and returns where to carry on. Otherwise
    // returns `None`.
    fn repair_quote(&mut self, quote: usize, close: u8) -> Option<usize> {
        let repairs = self.repairs.as_mut()?;
        let src = self.src;
        let line_end = src[quote..]
            .iter()
            .position(|&c| c == b'\n' || c == b'<')
            .map_or(src.len(), |i| quote + i);
        let text = match close {
            b'"' => "\"",
            b'\'' => "'",
            _ => "]",
        };
        repairs.push(Repair {
            offset: line_end,
            text,
            start: quote,
            message: "This string is not closed".into(),
        });
        Some(line_end)
    }

    // Reads `{{{{name}}}} ... {{{{/name}}}}`.
    fn raw_block(&mut self, open: usize) -> Result<Next, ScanError> {
        let (end, _) = self.mustache_end(open, open + 4)?;
        self.raw_content(open, end)
    }

    // Reads raw content from `start` up to the `{{{{/name}}}}` that closes
    // it. Nested raw blocks are counted. Mustaches inside are plain text, but
    // the text is still read as HTML, as it is in `@glimmer/syntax`, so a
    // closing tag inside it ends the content.
    fn raw_content(&mut self, open: usize, start: usize) -> Result<Next, ScanError> {
        let src = self.src;
        let mut depth = 1;
        let mut i = start;
        while let Some(quad) = find(src, b"{{{{", i) {
            if src.get(quad + 4) != Some(&b'/') {
                depth += 1;
                i = quad + 4;
                continue;
            }
            let Some(close_end) = raw_close_end(src, quad) else {
                i = quad + 4;
                continue;
            };
            depth -= 1;
            if depth == 0 {
                return Ok(match self.text(start, quad) {
                    Some(end) => Next::End(end),
                    None => Next::Continue(close_end),
                });
            }
            i = close_end;
        }
        Err(error(ScanErrorKind::UnclosedRawBlock, open))
    }

    fn end_of_input(&self) -> ScanError {
        let state = self.html.state;
        if state.is_comment() {
            error(ScanErrorKind::UnclosedHtmlComment, self.html.comment_start)
        } else if matches!(
            state,
            State::AttributeValueDoubleQuoted | State::AttributeValueSingleQuoted
        ) {
            error(ScanErrorKind::UnclosedAttributeValue, self.html.quote_start)
        } else if let Some(&nested) = self.nested.last() {
            error(ScanErrorKind::UnclosedNestedTag, nested)
        } else {
            error(ScanErrorKind::MissingClosingTag, self.src.len())
        }
    }
}

fn error(kind: ScanErrorKind, offset: usize) -> ScanError {
    ScanError { kind, offset }
}

fn unclosed(open: usize) -> ScanError {
    error(ScanErrorKind::UnclosedMustache, open)
}

fn find(src: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    src.get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|i| i + from)
}

// Returns the offset just after the first of `a` or `b` found from `from`.
fn find_either(src: &[u8], a: &[u8], b: &[u8], from: usize) -> Option<usize> {
    let a = find(src, a, from).map(|i| i + a.len());
    let b = find(src, b, from).map(|i| i + b.len());
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

// Counts the backslashes, up to two, just before `i` and not before `from`.
fn backslashes_before(src: &[u8], i: usize, from: usize) -> usize {
    let available = &src[from..i];
    if available.ends_with(b"\\\\") {
        2
    } else if available.ends_with(b"\\") {
        1
    } else {
        0
    }
}

fn trim_start(src: &[u8]) -> &[u8] {
    let start = src
        .iter()
        .position(|c| !c.is_ascii_whitespace())
        .unwrap_or(src.len());
    &src[start..]
}

// Finds the end of a string such as `"a\"b"`, or an escaped name such as
// `[a\]b]`, that opens at `i`. Returns the offset just after it.
//
// The Handlebars lexer matches these with a regular expression like
// `"(\\"|[^"])*"`. A backslash before the closing character usually escapes
// it. But if no unescaped closing character follows, the expression matches
// up to the last escaped one instead, so that is where it ends.
fn quoted_end(src: &[u8], i: usize, open: u8, close: u8) -> Option<usize> {
    debug_assert_eq!(src[i], open);
    let mut last_escaped = None;
    let mut j = i + 1;
    while j < src.len() {
        if src[j] == b'\\' && src.get(j + 1) == Some(&close) {
            last_escaped = Some(j + 1);
            j += 2;
        } else if src[j] == close {
            return Some(j + 1);
        } else {
            j += 1;
        }
    }
    last_escaped.map(|j| j + 1)
}

// The Handlebars lexer closes a raw block with `{{{{/name}}}}`, where the
// name is made of identifier characters and `}}}}` follows it at once.
// Returns the offset just after it.
fn raw_close_end(src: &[u8], quad: usize) -> Option<usize> {
    let name_start = quad + 5;
    let name_len = src[name_start..]
        .iter()
        .take_while(|&&c| is_identifier(c))
        .count();
    if name_len == 0 {
        return None;
    }
    let close = name_start + name_len;
    src[close..].starts_with(b"}}}}").then_some(close + 4)
}

// The characters the Handlebars lexer allows in an identifier: anything
// except whitespace and `!"#%&'()*+,./;<=>@[\]^`{|}~`.
fn is_identifier(c: u8) -> bool {
    !c.is_ascii_whitespace()
        && !matches!(
            c,
            b'!' | b'"'
                | b'#'
                | b'%'
                | b'&'
                | b'\''
                | b'('
                | b')'
                | b'*'
                | b'+'
                | b','
                | b'.'
                | b'/'
                | b';'
                | b'<'
                | b'='
                | b'>'
                | b'@'
                | b'['
                | b'\\'
                | b']'
                | b'^'
                | b'`'
                | b'{'
                | b'|'
                | b'}'
                | b'~'
        )
}
