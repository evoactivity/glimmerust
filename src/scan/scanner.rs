//! The scanner that reads a template the way `@glimmer/syntax` does.

use super::bytes::*;
use super::error::*;
use super::html::{Mode, State, Tokenizer};
use super::repair::*;

// A mustache that opens or closes a block, with the block's name.
pub(super) enum Block {
    Open(Vec<u8>),
    Close(Vec<u8>),
}

// Reads the block that the mustache at `open` opens or closes, if any, such
// as `{{#if x}}`, `{{^if x}}` or `{{~/if}}`.
pub(super) fn block_at(src: &[u8], open: usize) -> Option<Block> {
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
pub(super) fn mustache_closing(src: &[u8], open: usize, end: usize) -> (usize, &'static str) {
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

pub(super) struct Scanner<'a> {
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
pub(super) enum Mustache {
    // `{{x}}`, `{{{x}}}` or `{{&x}}`.
    Value,
    // A block such as `{{#if x}}`, `{{else}}` or `{{/if}}`, or a comment.
    Other,
}

// Where a mustache ends.
pub(super) struct MustacheEnd {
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
pub(super) enum Wrap {
    // The mustache has content, so it was left as a mustache.
    None,
    Comment,
    // Text, by a `\` before it.
    Escape,
}

// What to do after reading a mustache, comment or raw block.
pub(super) enum Next {
    // Carry on reading from this offset.
    Continue(usize),
    // The closing tag was found at this offset.
    End(usize),
}

impl<'a> Scanner<'a> {
    pub(super) fn new(src: &'a [u8], tag: &'a [u8], mode: Mode) -> Self {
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
    pub(super) fn finish(mut self, error: Option<ScanError>) -> Vec<Repair> {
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

    pub(super) fn run(&mut self) -> Result<usize, ScanError> {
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
