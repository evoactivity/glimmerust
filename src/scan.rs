//! Finds where the content of a content tag such as `<template>` ends.
//!
//! The content is read the way `@glimmer/syntax` reads a template. The
//! Handlebars lexer runs first: every `{{` starts a mustache, a comment or a
//! raw block, which is read in full. The text between them is read by the
//! HTML tokenizer in `html.rs`. The content ends at the first end tag with
//! the content tag's name that is not inside any of those, and is not closing
//! a nested element with the same name.

use std::fmt;

use crate::html::{Mode, State, Tag, Tokenizer};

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

impl ScanErrorKind {
    /// A fixed name for the kind, which the JavaScript error has as `code`.
    pub fn code(self) -> &'static str {
        match self {
            Self::MissingClosingTag => "missing-closing-tag",
            Self::UnclosedNestedTag => "unclosed-nested-tag",
            Self::UnclosedMustache => "unclosed-mustache",
            Self::UnclosedMustacheComment => "unclosed-mustache-comment",
            Self::UnclosedRawBlock => "unclosed-raw-block",
            Self::UnclosedHtmlComment => "unclosed-html-comment",
            Self::UnclosedAttributeValue => "unclosed-attribute-value",
        }
    }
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
    pub text: String,
    /// The byte offset where the part that was left open starts, such as the
    /// `<` of a tag or the `{{` of a mustache.
    pub start: usize,
    /// The byte offset where the part that was left open ends, without any
    /// whitespace at its end. For an element it is the end of its start tag,
    /// such as the `>` of `<p>`, and for anything else it is where `text` is
    /// inserted.
    pub end: usize,
    /// Says what was left open, such as ``The `Demo` tag is not closed``.
    pub message: String,
    /// Whether `text` is [PLACEHOLDER], which stands for a name or a value
    /// that was not typed yet, as after the dot of `{{this.`.
    pub placeholder: bool,
}

/// The name that is inserted where a name or a value is missing, such as
/// after the dot of `{{this.`. It is a letter that the Handlebars lexer and
/// JavaScript both accept in a name, and that is unlikely to be typed.
pub const PLACEHOLDER: &str = "\u{275}";

/// Finds what a template that is being typed left open, and the text that
/// would close each part. Inserting every repair, in order, makes the template
/// readable as far as these repairs go.
///
/// This is for a template that `@glimmer/syntax` rejects. A valid template
/// can contain text that is read here as left open, such as a `<` on a new
/// line inside a quoted attribute value, so parse the template first and only
/// repair it when that fails.
///
/// It closes a tag where a `<` interrupts it, or where a quoted attribute
/// value is interrupted by a new line and a tag. It closes a mustache where a
/// `<` interrupts it, and a string in a mustache at the end of its line. It
/// closes whatever is still open at the end of the template. A start tag is
/// closed as self-closing, such as `<Demo @na` with `/>`, so it needs no end
/// tag.
///
/// An element whose end tag is missing, such as `<p>`, is closed just before
/// the end tag of an element that contains it, or else at the end of the
/// template. A void element such as `<br>` needs no end tag. A block whose
/// `{{/name}}` is missing, such as `{{#if x}}`, is closed in the same way.
///
/// An end tag with no element to close, such as a `</p>` with no `<p>` before
/// it, is turned into a comment. It gets two repairs with the same `start`,
/// `end` and `message`: `<!--` before it and `-->` after it. A `{{/name}}`
/// with no block to close gets `{{!--` and `--}}`.
///
/// A mustache with nothing in it yet, such as `{{` or `{{#`, is turned into a
/// comment in the same way, or into text with a `\` before it when it is in
/// an attribute value. A `<` or `</` with no tag name is turned into a
/// comment.
///
/// Where a name or a value is missing, [PLACEHOLDER] is inserted, and the
/// repair has `placeholder` set. That is after a `.` or an `@` that ends a
/// path, after the `=` of a hash pair, in a `()` and in block params with no
/// name. An open `(` and open block params are closed.
///
/// ```
/// let repairs = glimmerust::find_repairs("<Demo @na\n<p>more</p>");
/// assert_eq!(
///     repairs,
///     [glimmerust::Repair {
///         offset: 10,
///         text: "/>".into(),
///         start: 0,
///         end: 9,
///         message: "The `Demo` tag is not closed".into(),
///         placeholder: false,
///     }]
/// );
/// ```
pub fn find_repairs(template: &str) -> Vec<Repair> {
    // No end tag has an empty name, so the scan reads the whole template.
    let mut scanner = Scanner::new(template.as_bytes(), b"", Mode::Repair);
    let result = scanner.run();
    let mut repairs = scanner.finish(result.err());
    let mut previous = None;
    for repair in &mut repairs {
        repair.end = repair.start + template[repair.start..repair.end].trim_end().len();
        // A `{` or a `\` just before an inserted mustache would change how
        // the mustache is read, as `{` and `{{/if}}` make `{{{/if}}`. An
        // empty HTML comment keeps them apart.
        let first_at_offset = previous != Some(repair.offset);
        previous = Some(repair.offset);
        let before = template.as_bytes()[..repair.offset].last();
        if first_at_offset && repair.text.starts_with("{{") && matches!(before, Some(b'{' | b'\\'))
        {
            repair.text.insert_str(0, "<!---->");
        }
    }
    repairs
}

// Void elements, which need no end tag, as `@glimmer/syntax` lists them in
// `voidMap`.
const VOID_ELEMENTS: &[&[u8]] = &[
    b"area", b"base", b"br", b"col", b"command", b"embed", b"hr", b"img", b"input", b"keygen",
    b"link", b"meta", b"param", b"source", b"track", b"wbr",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum PartKind {
    Element,
    Block,
}

// An element whose start tag has been read and whose end tag has not, or a
// block such as `{{#if x}}` whose `{{/if}}` has not been read.
struct OpenPart {
    kind: PartKind,
    name: Vec<u8>,
    start: usize,
    // The offset just after its start tag or opening mustache.
    end: usize,
}

// When collecting repairs, the elements and blocks that are open, and the
// text that would close the ones that were left open. They are kept in one
// stack because Glimmer requires them to nest inside each other.
#[derive(Default)]
struct OpenParts {
    open: Vec<OpenPart>,
    repairs: Vec<Repair>,
}

impl OpenParts {
    // Records a tag that was read in full, which ends just before `end`.
    fn tag(&mut self, tag: &Tag, end: usize) {
        if !tag.is_end {
            if !tag.self_closing && !VOID_ELEMENTS.contains(&tag.name.as_slice()) {
                self.open.push(OpenPart {
                    kind: PartKind::Element,
                    name: tag.name.clone(),
                    start: tag.start,
                    end,
                });
            }
            return;
        }
        self.close(PartKind::Element, &tag.name, tag.start, end);
    }

    // Records a mustache from `start` to `end` that opens or closes a block.
    fn block(&mut self, block: Block, start: usize, end: usize) {
        match block {
            Block::Open(name) => self.open.push(OpenPart {
                kind: PartKind::Block,
                name,
                start,
                end,
            }),
            Block::Close(name) => self.close(PartKind::Block, &name, start, end),
        }
    }

    // Closes the open part with this kind and name that is nearest the top.
    // Its end tag or `{{/name}}` is from `offset` to `end`. The parts above it
    // are closed first.
    //
    // One that matches no open part is turned into a comment, by inserting
    // the start of a comment before it and the end of one after it. Nothing
    // that is inserted could make it close something.
    fn close(&mut self, kind: PartKind, name: &[u8], offset: usize, end: usize) {
        let Some(index) = self
            .open
            .iter()
            .rposition(|open| open.kind == kind && open.name == name)
        else {
            let name = String::from_utf8_lossy(name);
            let (open, close, message) = match kind {
                PartKind::Element => (
                    "<!--",
                    "-->",
                    format!("The `{name}` end tag has no element to close"),
                ),
                PartKind::Block => (
                    "{{!--",
                    "--}}",
                    format!("The `{{{{/{name}}}}}` mustache has no block to close"),
                ),
            };
            for (at, text) in [(offset, open), (end, close)] {
                self.repairs.push(Repair {
                    offset: at,
                    text: text.into(),
                    start: offset,
                    end,
                    message: message.clone(),
                    placeholder: false,
                });
            }
            return;
        };
        self.close_above(index + 1, offset);
        self.open.pop();
    }

    // Closes every open part.
    fn close_all(&mut self, offset: usize) {
        self.close_above(0, offset);
    }

    // Closes the open parts from `index` up, innermost first, by inserting
    // the text that closes each one at `offset`.
    fn close_above(&mut self, index: usize, offset: usize) {
        for open in self.open.drain(index..).rev() {
            let name = String::from_utf8_lossy(&open.name);
            let (text, message) = match open.kind {
                PartKind::Element => (
                    format!("</{name}>"),
                    format!("The `{name}` element is not closed"),
                ),
                PartKind::Block => (
                    format!("{{{{/{name}}}}}"),
                    format!("The `{name}` block is not closed"),
                ),
            };
            self.repairs.push(Repair {
                offset,
                text,
                start: open.start,
                end: open.end,
                message,
                placeholder: false,
            });
        }
    }
}

// A mustache that opens or closes a block, with the block's name.
enum Block {
    Open(Vec<u8>),
    Close(Vec<u8>),
}

// Reads the block that the mustache at `open` opens or closes, if any, such
// as `{{#if x}}`, `{{^if x}}` or `{{~/if}}`.
fn block_at(src: &[u8], open: usize) -> Option<Block> {
    let mut i = open + 2;
    if src.get(i) == Some(&b'~') {
        i += 1;
    }
    let sigil = *src.get(i)?;
    if !matches!(sigil, b'#' | b'^' | b'/') {
        return None;
    }
    let rest = trim_start(&src[i + 1..]);
    let length = rest
        .iter()
        .position(|&c| c.is_ascii_whitespace() || matches!(c, b'}' | b'~' | b'<'))
        .unwrap_or(rest.len());
    if length == 0 {
        return None;
    }
    let name = rest[..length].to_vec();
    Some(if sigil == b'/' {
        Block::Close(name)
    } else {
        Block::Open(name)
    })
}

// The text that closes the mustache that starts at `open` and was left open
// at `end`, and where to insert it. A closing brace that was already typed,
// as in `{{foo}`, is not repeated.
fn mustache_closing(src: &[u8], open: usize, end: usize) -> (usize, &'static str) {
    let braces = if src[open..].starts_with(b"{{{") {
        "}}}"
    } else {
        "}}"
    };
    let typed_end = open + trim_end(&src[open..end]).len();
    let typed = src[open + braces.len()..typed_end]
        .iter()
        .rev()
        .take_while(|&&c| c == b'}')
        .count()
        .min(braces.len() - 1);
    if typed == 0 {
        (end, braces)
    } else {
        (typed_end, &braces[typed..])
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
    let strict = Scanner::new(src.as_bytes(), tag.as_bytes(), Mode::Strict).run();
    let Err(error) = strict else {
        return strict;
    };
    // The template may be being typed, with a tag, an attribute value or a
    // mustache left open. Scanning again with the rules for that finds the
    // end in the common cases. Those rules only apply to text that
    // `@glimmer/syntax` would reject, so they never change the end of a
    // template it accepts.
    Scanner::new(src.as_bytes(), tag.as_bytes(), Mode::Recover)
        .run()
        // The strict error is usually the better one: it is where the template
        // stops being readable. But when the second scan gets past it and still
        // finds no closing tag, the strict scan only failed because it read on
        // into the code after the template, and the closing tag is what is
        // missing.
        .map_err(|recovered| {
            if recovered.kind == ScanErrorKind::MissingClosingTag {
                recovered
            } else {
                error
            }
        })
}

struct Scanner<'a> {
    src: &'a [u8],
    tag: &'a [u8],
    html: Tokenizer,
    // The offsets of the nested start tags with the content tag's name that
    // are still open.
    nested: Vec<usize>,
    mode: Mode,
    // When repairing, the text that would close each mustache that was left
    // open, and where. See [find_repairs].
    repairs: Vec<Repair>,
    // When repairing, the elements and blocks that are open.
    parts: OpenParts,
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

// Where a mustache ends.
struct MustacheEnd {
    // The offset just after the mustache.
    end: usize,
    // The offset where its content ends, which is where its closing braces
    // start.
    content_end: usize,
    // Whether it ended with `}}}}`.
    starts_raw_block: bool,
    // Whether it was left open, and ends where a tag interrupts it.
    left_open: bool,
}

// What a mustache with nothing in it was turned into.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Wrap {
    // The mustache has content, so it was left as a mustache.
    None,
    Comment,
    // Text, by a `\` before it.
    Escape,
}

// What to do after reading a mustache, comment or raw block.
enum Next {
    // Carry on reading from this offset.
    Continue(usize),
    // The closing tag was found at this offset.
    End(usize),
}

impl<'a> Scanner<'a> {
    fn new(src: &'a [u8], tag: &'a [u8], mode: Mode) -> Self {
        let closing = match mode {
            Mode::Repair => Vec::new(),
            _ => [b"</", tag].concat(),
        };
        Self {
            src,
            tag,
            html: Tokenizer::new(mode, closing),
            nested: Vec::new(),
            mode,
            repairs: Vec::new(),
            parts: OpenParts::default(),
        }
    }

    // After `run` when repairing, closes whatever is still open at the end of
    // the template, and returns every repair in the order to insert them.
    // `error` is the error from `run`.
    fn finish(mut self, error: Option<ScanError>) -> Vec<Repair> {
        let src = self.src;
        let end = trim_end(src).len();
        let wrap = match error {
            Some(error) if error.kind == ScanErrorKind::UnclosedMustache => {
                self.complete_mustache(error.offset, end, end)
            }
            _ => Wrap::None,
        };
        let mut repairs = std::mem::take(&mut self.repairs);
        if let Some(error) = error.filter(|_| wrap != Wrap::Comment) {
            let open = &src[error.offset..];
            let closing = match error.kind {
                ScanErrorKind::UnclosedMustache if wrap == Wrap::Escape => None,
                ScanErrorKind::UnclosedMustache => Some(mustache_closing(src, error.offset, end)),
                ScanErrorKind::UnclosedMustacheComment
                    if open.starts_with(b"{{!--") || open.starts_with(b"{{~!--") =>
                {
                    Some((end, "--}}"))
                }
                ScanErrorKind::UnclosedMustacheComment => Some((end, "}}")),
                _ => None,
            };
            if let Some((offset, text)) = closing {
                repairs.push(Repair {
                    offset,
                    text: text.into(),
                    start: error.offset,
                    end,
                    message: error.message(""),
                    placeholder: false,
                });
            }
            if error.kind == ScanErrorKind::UnclosedMustache {
                if self.html.in_text() {
                    // A block's opening mustache that is still open, such as
                    // `{{#if x`, also needs its `{{/if}}`.
                    if let Some(block) = block_at(src, error.offset) {
                        self.parts.block(block, error.offset, end);
                    }
                } else if !self.html.state.is_comment() {
                    // The mustache is in a tag, as in `<Demo @a={{foo`. It
                    // changes the HTML state as a closed one does.
                    self.html.mustache();
                }
            }
        }
        if let Some(bare) = self.html.bare_tag_repairs(src, end) {
            repairs.extend(bare);
        } else if let Some(repair) = self.html.repair(src, end) {
            repairs.extend(self.html.block_param_repairs(src, end));
            repairs.push(repair);
            if let Some(tag) = self.html.repaired_tag() {
                self.parts.tag(&tag, end);
            }
        }
        // The tokenizer's repairs come after the scanner's at the same offset:
        // a mustache inside a tag closes before the tag does.
        repairs.append(&mut self.html.repairs);
        // Elements and blocks close last at the same offset, after any tag or
        // mustache inside them.
        self.parts.close_all(end);
        repairs.append(&mut self.parts.repairs);
        repairs.sort_by_key(|repair| repair.offset);
        repairs
    }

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
            if self.mode == Mode::Repair {
                self.parts.tag(&tag, pos);
            }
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
        let found = self.mustache_end(open, i)?;
        let end = found.end;
        let wrap = self.complete_mustache(open, found.content_end, end);
        if found.left_open && wrap == Wrap::None {
            self.close_mustache(open, end);
        }
        if found.starts_raw_block {
            // A mustache that ends with `}}}}` starts raw content, as it does
            // in the Handlebars lexer.
            return self.raw_content(open, end);
        }
        if wrap == Wrap::Comment {
            return Ok(Next::Continue(end));
        }
        // A mustache that became text changes the HTML state as a value does.
        if (kind == Mustache::Value || wrap == Wrap::Escape) && !self.html.state.is_comment() {
            self.html.mustache();
        }
        // Handlebars pairs blocks before the HTML is read, so a `{{/if}}` in
        // an HTML comment still closes its block.
        if self.mode == Mode::Repair && (self.html.in_text() || self.html.state.is_comment()) {
            if let Some(block) = block_at(src, open) {
                self.parts.block(block, open, end);
            }
        }
        Ok(Next::Continue(end))
    }

    // Finds the end of a mustache whose tokens start at `i`.
    fn mustache_end(&mut self, open: usize, mut i: usize) -> Result<MustacheEnd, ScanError> {
        let closed = |content_end: usize, length: usize| MustacheEnd {
            end: content_end + length,
            content_end,
            starts_raw_block: false,
            left_open: false,
        };
        let left_open = |end: usize| MustacheEnd {
            end,
            content_end: end,
            starts_raw_block: false,
            left_open: true,
        };
        let src = self.src;
        let tokens_start = i;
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
                b'}' if rest.starts_with(b"}}}}") => {
                    return Ok(MustacheEnd {
                        starts_raw_block: true,
                        ..closed(i, 4)
                    })
                }
                b'}' if rest.starts_with(b"}~}}") => return Ok(closed(i, 4)),
                b'}' if rest.starts_with(b"}}}") => return Ok(closed(i, 3)),
                b'}' if rest.starts_with(b"}}") => {
                    // `{{{foo}}` is missing its last brace.
                    if self.mode == Mode::Repair && src[open..].starts_with(b"{{{") {
                        self.repairs.push(Repair {
                            offset: i + 2,
                            text: "}".into(),
                            start: open,
                            end: i + 2,
                            message: "This mustache is not closed".into(),
                            placeholder: false,
                        });
                    }
                    return Ok(closed(i, 2));
                }
                b'~' if rest.starts_with(b"~}}") => return Ok(closed(i, 3)),
                b'<' if self.mode != Mode::Strict => return Ok(left_open(i)),
                // A `>` is only valid as the partial sigil, as in
                // `{{>name}}`. Anywhere else it ends a mustache that was left
                // open in a tag, such as `<Demo @name={{@name />`, together
                // with a `/` just before it.
                b'>' if self.mode != Mode::Strict && i != tokens_start => {
                    let end = if src[i - 1] == b'/' { i - 1 } else { i };
                    return Ok(left_open(end));
                }
                _ => i += 1,
            }
        }
        Err(unclosed(open))
    }

    // When repairing, records the text that closes the mustache at `open`,
    // which was left open and ends at `end`.
    fn close_mustache(&mut self, open: usize, end: usize) {
        if self.mode == Mode::Repair {
            let (offset, text) = mustache_closing(self.src, open, end);
            self.repairs.push(Repair {
                offset,
                text: text.into(),
                start: open,
                end,
                message: "This mustache is not closed".into(),
                placeholder: false,
            });
        }
    }

    // When repairing, records what makes the mustache at `open` readable
    // apart from its closing braces. Its content ends at `content_end`, and
    // the mustache ends at `end`.
    //
    // A mustache with nothing in it yet, such as `{{` or `{{#`, cannot be
    // read however it is closed, so it is turned into a comment or into text.
    // Any other mustache gets a placeholder where a name or a value is
    // missing.
    fn complete_mustache(&mut self, open: usize, content_end: usize, end: usize) -> Wrap {
        let src = self.src;
        if self.mode != Mode::Repair || src[open..].starts_with(b"{{{{") {
            return Wrap::None;
        }
        let mut start = open + 2;
        if src.get(start) == Some(&b'{') {
            start += 1;
        }
        if src.get(start) == Some(&b'~') {
            start += 1;
        }
        if matches!(src.get(start), Some(b'#' | b'/' | b'^' | b'>' | b'&')) {
            start += 1;
        }
        let start = start.min(content_end);
        // Closing braces that were already typed, as in `{{foo}`, are not
        // content.
        let mut content = trim_end(&src[start..content_end]);
        while let [rest @ .., b'}' | b'~'] = content {
            content = trim_end(rest);
        }
        if trim_start(content).is_empty() {
            return self.wrap_mustache(open, end);
        }
        self.complete_expression(start, start + content.len());
        Wrap::None
    }

    // Turns the mustache from `open` to `end`, which has nothing in it, into
    // a comment. `@glimmer/syntax` rejects a comment in an attribute value,
    // so there a `\` before the mustache turns it into text.
    fn wrap_mustache(&mut self, open: usize, end: usize) -> Wrap {
        let state = self.html.state;
        let comment = self.html.in_text()
            || state.is_comment()
            || matches!(
                state,
                State::BeforeAttributeName | State::AfterAttributeName
            );
        let end = open + trim_end(&self.src[open..end]).len();
        let texts: &[(usize, &str)] = if comment {
            &[(open, "{{!--"), (end, "--}}")]
        } else {
            &[(open, "\\")]
        };
        for &(offset, text) in texts {
            self.repairs.push(Repair {
                offset,
                text: text.into(),
                start: open,
                end,
                message: "This mustache is empty".into(),
                placeholder: false,
            });
        }
        if comment {
            Wrap::Comment
        } else {
            Wrap::Escape
        }
    }

    // Records a placeholder at `offset`. `start`, `end` and `message`
    // describe what is missing there.
    fn placeholder(&mut self, offset: usize, start: usize, end: usize, message: &str) {
        self.repairs.push(Repair {
            offset,
            text: PLACEHOLDER.into(),
            start,
            end,
            message: message.into(),
            placeholder: true,
        });
    }

    // Reads the params of a mustache from `start` to `end`, and records a
    // placeholder for each name or value that is missing, and the text that
    // closes what is open.
    fn complete_expression(&mut self, start: usize, end: usize) {
        let src = self.src;
        // The offset of each `(` that is open, and whether a hash pair such
        // as `a=1` was read inside it. The first entry is the mustache.
        let mut open = vec![(start, false)];
        let mut after_equals = false;
        let mut i = start;
        while i < end {
            let c = src[i];
            if c.is_ascii_whitespace() {
                i += 1;
                continue;
            }
            match c {
                b'"' | b'\'' => {
                    // A string that was left open ends at the end of its
                    // line, as in `repair_quote`.
                    i = quoted_end(&src[..end], i, c, c).unwrap_or_else(|| {
                        src[i..end]
                            .iter()
                            .position(|&c| c == b'\n' || c == b'<')
                            .map_or(end, |length| i + length)
                    });
                    after_equals = false;
                }
                b'(' => {
                    open.push((i, false));
                    after_equals = false;
                    i += 1;
                    let rest = trim_start(&src[i..end]);
                    if rest.is_empty() || rest[0] == b')' {
                        self.placeholder(i, i - 1, i, "This subexpression is empty");
                    }
                }
                b')' => {
                    if open.len() > 1 {
                        open.pop();
                    }
                    after_equals = false;
                    i += 1;
                }
                _ => {
                    let path = i;
                    i = self.complete_path(path, end);
                    if i == path {
                        i += 1;
                        continue;
                    }
                    let next = end - trim_start(&src[i..end]).len();
                    if &src[path..i] == b"as" && src[next..end].starts_with(b"|") {
                        i = self.complete_block_params(path, next, end);
                    } else if src[i..end].starts_with(b"=") {
                        i += 1;
                        if let Some(top) = open.last_mut() {
                            top.1 = true;
                        }
                        let rest = &src[i..end];
                        if rest.is_empty() || rest[0].is_ascii_whitespace() || rest[0] == b')' {
                            self.placeholder(i, path, i, "A value is missing after `=`");
                        } else {
                            after_equals = true;
                        }
                    } else {
                        // Only hash pairs can follow a hash pair, so a name
                        // after one is a pair whose `=` was not typed yet.
                        if !after_equals && open.last().is_some_and(|top| top.1) {
                            let message = "A value is missing for this name";
                            self.repairs.push(Repair {
                                offset: i,
                                text: "=".into(),
                                start: path,
                                end: i,
                                message: message.into(),
                                placeholder: false,
                            });
                            self.placeholder(i, path, i, message);
                        }
                        after_equals = false;
                    }
                }
            }
        }
        for &(paren, _) in open[1..].iter().rev() {
            self.repairs.push(Repair {
                offset: end,
                text: ")".into(),
                start: paren,
                end,
                message: "This `(` is not closed".into(),
                placeholder: false,
            });
        }
    }

    // Reads a path such as `this.foo`, `@arg` or `foo.[a b]` that starts at
    // `start`, and records a placeholder after a `.` or an `@` that no name
    // follows. Returns the offset just after the path, which is `start` when
    // no path starts there.
    fn complete_path(&mut self, start: usize, end: usize) -> usize {
        let src = self.src;
        let mut i = start;
        while i < end {
            let c = src[i];
            if c == b'[' {
                i = quoted_end(&src[..end], i, b'[', b']').unwrap_or(end);
            } else if c == b'@' {
                i += 1;
                if !src[i..end].first().is_some_and(|&c| is_identifier(c)) {
                    self.placeholder(i, i - 1, i, "A name is missing after `@`");
                }
            } else if c == b'.' {
                let after_name = i > start && (is_identifier(src[i - 1]) || src[i - 1] == b']');
                i += 1;
                let name_follows = src[i..end]
                    .first()
                    .is_some_and(|&c| is_identifier(c) || c == b'[');
                if after_name && !name_follows {
                    self.placeholder(i, start, i, "A name is missing after `.`");
                }
            } else if c == b'/' || is_identifier(c) {
                i += 1;
            } else {
                break;
            }
        }
        i
    }

    // Reads the block params whose `as` is at `start` and whose first `|` is
    // at `pipe`. Records a placeholder when they have no name, and a `|`
    // when they are not closed. Returns the offset just after them.
    fn complete_block_params(&mut self, start: usize, pipe: usize, end: usize) -> usize {
        let src = self.src;
        let names = pipe + 1;
        let missing = "A name is missing in these block params";
        match src[names..end].iter().position(|&c| c == b'|') {
            Some(length) => {
                let close = names + length;
                if trim_start(&src[names..close]).is_empty() {
                    self.placeholder(names, start, close + 1, missing);
                }
                close + 1
            }
            None => {
                let empty = trim_start(&src[names..end]).is_empty();
                if empty {
                    self.placeholder(names, start, end, missing);
                }
                self.repairs.push(Repair {
                    offset: if empty { names } else { end },
                    text: "|".into(),
                    start,
                    end,
                    message: "These block params are not closed".into(),
                    placeholder: false,
                });
                end
            }
        }
    }

    // Ends a string in a mustache that was left open, at the end of its line
    // or at a `<`, without the whitespace before that. When repairing,
    // records the quote that closes it. Returns where to carry on, or `None`
    // when reading strictly.
    fn repair_quote(&mut self, quote: usize, close: u8) -> Option<usize> {
        if self.mode == Mode::Strict {
            return None;
        }
        let src = self.src;
        let line_end = src[quote..]
            .iter()
            .position(|&c| c == b'\n' || c == b'<')
            .map_or(src.len(), |i| quote + i);
        let end = quote + trim_end(&src[quote..line_end]).len();
        if self.mode == Mode::Repair {
            let text = match close {
                b'"' => "\"",
                b'\'' => "'",
                _ => "]",
            };
            self.repairs.push(Repair {
                offset: end,
                text: text.into(),
                start: quote,
                end,
                message: "This string is not closed".into(),
                placeholder: false,
            });
        }
        Some(end)
    }

    // Reads `{{{{name}}}} ... {{{{/name}}}}`.
    fn raw_block(&mut self, open: usize) -> Result<Next, ScanError> {
        let found = self.mustache_end(open, open + 4)?;
        if found.left_open {
            self.close_mustache(open, found.end);
        }
        self.raw_content(open, found.end)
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

fn trim_end(src: &[u8]) -> &[u8] {
    let end = src
        .iter()
        .rposition(|c| !c.is_ascii_whitespace())
        .map_or(0, |i| i + 1);
    &src[..end]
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
