//! The HTML part of a Glimmer template.
//!
//! This follows the states of `simple-html-tokenizer`, which `@glimmer/syntax`
//! uses for the text between mustaches. It only keeps what the boundary
//! scanner needs: the current state, and the name and position of the tag
//! being read. Character references are not decoded, because they can never
//! produce a tag.

use super::repair::{Repair, PLACEHOLDER};

/// How to read a template.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The way `@glimmer/syntax` reads it.
    Strict,
    /// As a template that is being typed, which can have a tag, an attribute
    /// value or a mustache left open. See the README for the rules.
    Recover,
    /// Like `Recover`, and the text that would close each part that was left
    /// open is recorded.
    Repair,
}

/// A state of the HTML tokenizer. The names match `simple-html-tokenizer`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    BeforeData,
    Data,
    TagOpen,
    MarkupDeclarationOpen,
    CommentStart,
    CommentStartDash,
    Comment,
    CommentEndDash,
    CommentEnd,
    // The doctype states of `simple-html-tokenizer` all end at `>`, so they
    // are read as one state.
    Doctype,
    TagName,
    EndTagOpen,
    EndTagName,
    BeforeAttributeName,
    AttributeName,
    AfterAttributeName,
    BeforeAttributeValue,
    AttributeValueDoubleQuoted,
    AttributeValueSingleQuoted,
    AttributeValueUnquoted,
    AfterAttributeValueQuoted,
    SelfClosingStartTag,
}

impl State {
    pub(crate) fn is_comment(self) -> bool {
        matches!(
            self,
            State::CommentStart
                | State::CommentStartDash
                | State::Comment
                | State::CommentEndDash
                | State::CommentEnd
        )
    }
}

/// A start or end tag that has just been read.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Tag {
    /// The offset of the `<` that starts the tag.
    pub start: usize,
    pub name: Vec<u8>,
    pub is_end: bool,
    pub self_closing: bool,
}

pub(crate) struct Tokenizer {
    pub state: State,
    // The name of the last start tag, which decides whether `<` starts a tag
    // inside `<title>`, `<style>` and `<script>`. It is cleared at the end of
    // an end tag. This is `tagNameBuffer` in `simple-html-tokenizer`.
    tag_name_buffer: Vec<u8>,
    // The tag being read.
    tag: Option<Tag>,
    /// The offset of the `<` of the HTML comment being read.
    pub comment_start: usize,
    /// The offset of the quote of the attribute value being read.
    pub quote_start: usize,
    mode: Mode,
    // The content tag's closing tag without its `>`, such as `</template`.
    // Empty when repairing, which reads a template and not a content tag.
    closing: Vec<u8>,
    /// When repairing, the text that would close each tag that was left open,
    /// and where.
    pub repairs: Vec<Repair>,
}

// `simple-html-tokenizer` replaces `\r\n` and `\r` with `\n` before reading,
// so `\r` counts as a space here.
fn is_space(c: u8) -> bool {
    matches!(c, b'\t' | b'\n' | b'\x0C' | b' ' | b'\r')
}

fn trim_end(src: &[u8]) -> &[u8] {
    let end = src.iter().rposition(|&c| !is_space(c)).map_or(0, |i| i + 1);
    &src[..end]
}

// Whether `rest` starts with the end tag for an element called `name`.
fn is_end_tag_for(rest: &[u8], name: &[u8]) -> bool {
    rest.strip_prefix(b"</")
        .and_then(|rest| rest.strip_prefix(name))
        .and_then(|rest| rest.first())
        .is_some_and(|&c| c == b'>' || c == b'/' || is_space(c))
}

impl Tokenizer {
    /// `closing` is the content tag's closing tag without its `>`, such as
    /// `</template`. It is empty when repairing.
    pub(crate) fn new(mode: Mode, closing: Vec<u8>) -> Self {
        Self {
            state: State::BeforeData,
            tag_name_buffer: Vec::new(),
            tag: None,
            comment_start: 0,
            quote_start: 0,
            mode,
            closing,
            repairs: Vec::new(),
        }
    }

    /// The repair that closes the tag or comment being read, if any, with its
    /// text inserted at `offset`. A start tag is closed as self-closing, so it
    /// needs no end tag.
    pub(crate) fn repair(&self, src: &[u8], offset: usize) -> Option<Repair> {
        let text = self.closing_text(src, offset)?;
        let tag = self.tag.as_ref();
        let (start, message) = if self.state == State::MarkupDeclarationOpen {
            (tag?.start, "This HTML comment is not closed".to_string())
        } else if self.state.is_comment() {
            (
                self.comment_start,
                "This HTML comment is not closed".to_string(),
            )
        } else if matches!(
            self.state,
            State::AttributeValueDoubleQuoted | State::AttributeValueSingleQuoted
        ) {
            (
                self.quote_start,
                "This attribute value is not closed".to_string(),
            )
        } else {
            let tag = tag?;
            let name = String::from_utf8_lossy(&tag.name);
            // The name is not written as `<name>`, because a message shown as
            // markdown would drop it as an HTML tag.
            let kind = if tag.is_end { "end tag" } else { "tag" };
            (tag.start, format!("The `{name}` {kind} is not closed"))
        };
        Some(Repair {
            offset,
            text: text.into(),
            start,
            end: offset,
            message,
            placeholder: false,
        })
    }

    /// The repairs that turn a `<` or `</` with no tag name into a comment,
    /// when that is what is being read. It ends before `offset`.
    pub(crate) fn bare_tag_repairs(&self, src: &[u8], offset: usize) -> Option<[Repair; 2]> {
        let sigil = match self.state {
            State::TagOpen => "<",
            State::EndTagOpen => "</",
            _ => return None,
        };
        let start = self.tag.as_ref()?.start;
        let end = start + trim_end(&src[start..offset]).len();
        Some(
            [(start, "<!--"), (end, "-->")].map(|(offset, text)| Repair {
                offset,
                text: text.into(),
                start,
                end,
                message: format!("This `{sigil}` has no tag name"),
                placeholder: false,
            }),
        )
    }

    /// The repairs for block params that the start tag being read left
    /// unfinished, such as `<Foo as |` or `<Foo as |item`. The tag ends before
    /// `offset`. Block params with no name get a placeholder, and ones that
    /// are not closed get their `|`.
    pub(crate) fn block_param_repairs(&self, src: &[u8], offset: usize) -> Vec<Repair> {
        let in_attributes = matches!(
            self.state,
            State::BeforeAttributeName | State::AttributeName | State::AfterAttributeName
        );
        let Some(tag) = self.tag.as_ref().filter(|tag| in_attributes && !tag.is_end) else {
            return Vec::new();
        };
        let text = trim_end(&src[tag.start..offset]);
        let Some(last) = text.iter().rposition(|&c| c == b'|') else {
            return Vec::new();
        };
        // The offset in `text` of the `as` that the text ends with, if it
        // does.
        let as_at = |text: &[u8]| {
            let text = trim_end(text);
            let start = text.strip_suffix(b"as")?.len();
            text[..start]
                .last()
                .is_some_and(|&c| is_space(c))
                .then_some(start)
        };
        let end = tag.start + text.len();
        let missing = |offset: usize, start: usize| Repair {
            offset,
            text: PLACEHOLDER.into(),
            start,
            end,
            message: "A name is missing in these block params".into(),
            placeholder: true,
        };
        if let Some(start) = as_at(&text[..last]) {
            // The last `|` opens the block params.
            let start = tag.start + start;
            let empty = last + 1 == text.len();
            let close = Repair {
                offset: end,
                text: "|".into(),
                start,
                end,
                message: "These block params are not closed".into(),
                placeholder: false,
            };
            return if empty {
                vec![missing(end, start), close]
            } else {
                vec![close]
            };
        }
        // `as ||` has no name.
        if last + 1 == text.len() {
            let first = text[..last].iter().rposition(|&c| c == b'|');
            if let Some(first) = first.filter(|&first| trim_end(&text[first + 1..last]).is_empty())
            {
                if let Some(start) = as_at(&text[..first]) {
                    return vec![missing(tag.start + first + 1, tag.start + start)];
                }
            }
        }
        Vec::new()
    }

    /// The tag being read, as it is once [Tokenizer::repair] closes it. A
    /// start tag is closed as self-closing. Returns `None` in a comment.
    pub(crate) fn repaired_tag(&self) -> Option<Tag> {
        if self.state.is_comment() || self.state == State::MarkupDeclarationOpen {
            return None;
        }
        let tag = self.tag.as_ref()?;
        Some(Tag {
            start: tag.start,
            name: tag.name.clone(),
            is_end: tag.is_end,
            self_closing: !tag.is_end,
        })
    }

    // The text that would close the tag or comment being read, if any, when
    // it is inserted at `offset`. The dashes of a comment that were already
    // typed are not repeated.
    fn closing_text(&self, src: &[u8], offset: usize) -> Option<&'static str> {
        let end_tag = self.tag.as_ref().is_some_and(|tag| tag.is_end);
        Some(match self.state {
            State::AttributeValueDoubleQuoted if end_tag => "\">",
            State::AttributeValueDoubleQuoted => "\"/>",
            State::AttributeValueSingleQuoted if end_tag => "'>",
            State::AttributeValueSingleQuoted => "'/>",
            State::BeforeAttributeValue if end_tag => "\"\">",
            State::BeforeAttributeValue => "\"\"/>",
            State::EndTagName | State::SelfClosingStartTag => ">",
            State::TagName
            | State::BeforeAttributeName
            | State::AttributeName
            | State::AfterAttributeName
            | State::AttributeValueUnquoted
            | State::AfterAttributeValueQuoted
                if end_tag =>
            {
                ">"
            }
            State::TagName
            | State::BeforeAttributeName
            | State::AttributeName
            | State::AfterAttributeName
            | State::AttributeValueUnquoted
            | State::AfterAttributeValueQuoted => "/>",
            // `<!` or `<!-`, which becomes an empty comment.
            State::MarkupDeclarationOpen if src[..offset].ends_with(b"-") => "--->",
            State::MarkupDeclarationOpen => "---->",
            State::CommentStartDash | State::CommentEndDash => "->",
            State::CommentEnd => ">",
            State::CommentStart | State::Comment => "-->",
            _ => return None,
        })
    }

    /// Whether text is being read, outside any tag or comment.
    pub(crate) fn in_text(&self) -> bool {
        matches!(self.state, State::BeforeData | State::Data)
    }

    fn in_tag(&self) -> bool {
        matches!(
            self.state,
            State::TagName
                | State::EndTagName
                | State::BeforeAttributeName
                | State::AttributeName
                | State::AfterAttributeName
                | State::BeforeAttributeValue
                | State::AttributeValueUnquoted
                | State::AfterAttributeValueQuoted
                | State::SelfClosingStartTag
        )
    }

    // Drops the tag being read, which was left open, and reads on from the
    // next character as text.
    fn abandon_tag(&mut self) {
        self.state = State::BeforeData;
        self.tag = None;
        self.tag_name_buffer.clear();
    }

    // Whether the text at `i` ends the tag being read, which was left open.
    // Returns where to carry on reading.
    //
    // - In a quoted attribute value, the content tag's closing tag ends the
    //   tag. This applies when reading strictly too, so the end of a content
    //   tag does not depend on the code that follows it.
    // - When recovering or repairing, a `<` inside a tag, outside quotes, ends
    //   the tag. `@glimmer/syntax` rejects a `<` there, so this changes
    //   nothing for a template it accepts.
    // - When recovering or repairing, a `<` just after a `<` or `</` with no
    //   tag name starts a new tag. `@glimmer/syntax` reads it as the tag's
    //   name.
    // - When repairing, any tag after a new line ends a quoted attribute
    //   value.
    fn recovery_point(&self, src: &[u8], i: usize, end: usize) -> Option<usize> {
        let c = src[i];
        let quoted = matches!(
            self.state,
            State::AttributeValueDoubleQuoted | State::AttributeValueSingleQuoted
        );
        if quoted && c == b'<' && self.is_closing_tag(&src[i..end]) {
            return Some(i);
        }
        if self.mode == Mode::Strict {
            return None;
        }
        if c == b'<' && (self.in_tag() || matches!(self.state, State::TagOpen | State::EndTagOpen))
        {
            return Some(i);
        }
        if self.mode == Mode::Repair && quoted && c == b'\n' {
            let next = i
                + 1
                + src[i + 1..end]
                    .iter()
                    .take_while(|&&c| c == b' ' || c == b'\t')
                    .count();
            if src[next..end].starts_with(b"<") {
                return Some(next);
            }
        }
        None
    }

    // Whether `rest` starts with the content tag's closing tag, such as
    // `</template>`.
    fn is_closing_tag(&self, rest: &[u8]) -> bool {
        !self.closing.is_empty()
            && rest.starts_with(&self.closing)
            && rest
                .get(self.closing.len())
                .is_some_and(|&c| c == b'>' || c == b'/' || is_space(c))
    }

    /// Reads `src` from `*pos` up to `end`, which is the end of the current
    /// piece of text between mustaches. Returns the next tag that is read in
    /// full, with `*pos` just after it, or `None` when `end` is reached.
    pub(crate) fn next_tag(&mut self, src: &[u8], pos: &mut usize, end: usize) -> Option<Tag> {
        while *pos < end {
            let i = *pos;
            let c = src[i];
            if let Some(next) = self.recovery_point(src, i, end) {
                let mut repaired = None;
                if self.mode == Mode::Repair {
                    if let Some(bare) = self.bare_tag_repairs(src, i) {
                        self.repairs.extend(bare);
                    } else if let Some(mut repair) = self.repair(src, i) {
                        let block_params = self.block_param_repairs(src, i);
                        self.repairs.extend(block_params);
                        repaired = self.repaired_tag();
                        // A start tag that its own end tag interrupts, as in
                        // `<p </p>`, is only missing its `>`. Closing it as
                        // self-closing would leave the end tag with no
                        // element to close.
                        if let Some(tag) = &mut repaired {
                            if !tag.is_end && is_end_tag_for(&src[next..end], &tag.name) {
                                repair.text = repair.text.replace("/>", ">");
                                tag.self_closing = false;
                            }
                        }
                        self.repairs.push(repair);
                    }
                }
                self.abandon_tag();
                *pos = next;
                // With the repair inserted, the tag is read in full.
                if repaired.is_some() {
                    return repaired;
                }
                continue;
            }
            // Each arm either consumes `c` by moving `*pos` on, or moves to a
            // state that reads `c` again.
            match self.state {
                State::BeforeData | State::Data => {
                    if c == b'<' && !self.is_ignored_end_tag(src, i, end) {
                        self.state = State::TagOpen;
                        self.tag = Some(Tag {
                            start: i,
                            name: Vec::new(),
                            is_end: false,
                            self_closing: false,
                        });
                        *pos += 1;
                    } else if self.state == State::BeforeData {
                        self.state = State::Data;
                    } else {
                        *pos += 1;
                    }
                }
                State::TagOpen => {
                    *pos += 1;
                    if c == b'!' {
                        self.state = State::MarkupDeclarationOpen;
                    } else if c == b'/' {
                        self.state = State::EndTagOpen;
                    } else if !is_space(c) {
                        self.state = State::TagName;
                        self.tag_name_buffer.clear();
                        self.tag_name_buffer.push(c);
                        self.push_to_tag_name(c);
                    }
                }
                State::MarkupDeclarationOpen => {
                    *pos += 1;
                    if c == b'-' && src.get(i + 1) == Some(&b'-') && i + 1 < end {
                        *pos += 1;
                        self.state = State::CommentStart;
                        self.comment_start = self.tag.as_ref().map_or(i, |tag| tag.start);
                    } else if src[i..end.min(i + 7)].eq_ignore_ascii_case(b"DOCTYPE") {
                        *pos += 6;
                        self.state = State::Doctype;
                    }
                }
                State::CommentStart | State::CommentStartDash => {
                    *pos += 1;
                    self.state = match c {
                        b'-' if self.state == State::CommentStart => State::CommentStartDash,
                        b'-' => State::CommentEnd,
                        b'>' => State::BeforeData,
                        _ => State::Comment,
                    };
                }
                State::Comment => {
                    *pos += 1;
                    if c == b'-' {
                        self.state = State::CommentEndDash;
                    }
                }
                State::CommentEndDash => {
                    *pos += 1;
                    self.state = if c == b'-' {
                        State::CommentEnd
                    } else {
                        State::Comment
                    };
                }
                State::CommentEnd => {
                    *pos += 1;
                    self.state = if c == b'>' {
                        State::BeforeData
                    } else {
                        State::Comment
                    };
                }
                State::Doctype => {
                    *pos += 1;
                    if c == b'>' {
                        self.state = State::BeforeData;
                    }
                }
                State::TagName => {
                    *pos += 1;
                    if is_space(c) {
                        self.state = State::BeforeAttributeName;
                    } else if c == b'/' {
                        self.state = State::SelfClosingStartTag;
                    } else if c == b'>' {
                        return self.finish_tag();
                    } else {
                        self.tag_name_buffer.push(c);
                        self.push_to_tag_name(c);
                    }
                }
                State::EndTagOpen => {
                    *pos += 1;
                    if !is_space(c) {
                        self.state = State::EndTagName;
                        self.tag_name_buffer.clear();
                        self.tag_name_buffer.push(c);
                        if let Some(tag) = &mut self.tag {
                            tag.is_end = true;
                        }
                        self.push_to_tag_name(c);
                    }
                }
                State::EndTagName => {
                    *pos += 1;
                    if is_space(c) {
                        self.state = State::BeforeAttributeName;
                        self.tag_name_buffer.clear();
                    } else if c == b'/' {
                        self.state = State::SelfClosingStartTag;
                        self.tag_name_buffer.clear();
                    } else if c == b'>' {
                        self.tag_name_buffer.clear();
                        return self.finish_tag();
                    } else {
                        self.tag_name_buffer.push(c);
                        self.push_to_tag_name(c);
                    }
                }
                State::BeforeAttributeName => {
                    if is_space(c) {
                        *pos += 1;
                    } else if c == b'/' {
                        *pos += 1;
                        self.state = State::SelfClosingStartTag;
                    } else if c == b'>' {
                        *pos += 1;
                        return self.finish_tag();
                    } else if c == b'=' {
                        *pos += 1;
                        self.state = State::AttributeName;
                    } else {
                        self.state = State::AttributeName;
                    }
                }
                State::AttributeName | State::AfterAttributeName => {
                    *pos += 1;
                    if is_space(c) {
                        self.state = State::AfterAttributeName;
                    } else if c == b'/' {
                        self.state = State::SelfClosingStartTag;
                    } else if c == b'=' {
                        self.state = State::BeforeAttributeValue;
                    } else if c == b'>' {
                        return self.finish_tag();
                    } else {
                        self.state = State::AttributeName;
                    }
                }
                State::BeforeAttributeValue => {
                    *pos += 1;
                    if is_space(c) {
                    } else if c == b'"' {
                        self.state = State::AttributeValueDoubleQuoted;
                        self.quote_start = i;
                    } else if c == b'\'' {
                        self.state = State::AttributeValueSingleQuoted;
                        self.quote_start = i;
                    } else if c == b'>' {
                        return self.finish_tag();
                    } else {
                        self.state = State::AttributeValueUnquoted;
                    }
                }
                State::AttributeValueDoubleQuoted | State::AttributeValueSingleQuoted => {
                    *pos += 1;
                    let quote = if self.state == State::AttributeValueDoubleQuoted {
                        b'"'
                    } else {
                        b'\''
                    };
                    if c == quote {
                        self.state = State::AfterAttributeValueQuoted;
                    }
                }
                State::AttributeValueUnquoted => {
                    *pos += 1;
                    if is_space(c) {
                        self.state = State::BeforeAttributeName;
                    } else if c == b'/' {
                        self.state = State::SelfClosingStartTag;
                    } else if c == b'>' {
                        return self.finish_tag();
                    }
                }
                State::AfterAttributeValueQuoted => {
                    if is_space(c) {
                        *pos += 1;
                        self.state = State::BeforeAttributeName;
                    } else if c == b'/' {
                        *pos += 1;
                        self.state = State::SelfClosingStartTag;
                    } else if c == b'>' {
                        *pos += 1;
                        return self.finish_tag();
                    } else {
                        self.state = State::BeforeAttributeName;
                    }
                }
                State::SelfClosingStartTag => {
                    if c == b'>' {
                        *pos += 1;
                        if let Some(tag) = &mut self.tag {
                            tag.self_closing = true;
                        }
                        return self.finish_tag();
                    } else {
                        self.state = State::BeforeAttributeName;
                    }
                }
            }
        }
        None
    }

    /// Called at the end of each piece of text between mustaches, as
    /// `@glimmer/syntax` calls `flushData`.
    pub(crate) fn end_of_text(&mut self) {
        if self.state == State::Data {
            self.state = State::BeforeData;
        }
    }

    /// Called for a mustache such as `{{x}}`, but not for blocks or
    /// comments. A mustache inside a tag changes the state the same way it
    /// does in `@glimmer/syntax`.
    pub(crate) fn mustache(&mut self) {
        self.state = match self.state {
            State::AttributeName | State::AfterAttributeName | State::AfterAttributeValueQuoted => {
                State::BeforeAttributeName
            }
            State::BeforeAttributeValue => State::AttributeValueUnquoted,
            state => state,
        };
    }

    fn push_to_tag_name(&mut self, c: u8) {
        if let Some(tag) = &mut self.tag {
            tag.name.push(c);
        }
    }

    fn finish_tag(&mut self) -> Option<Tag> {
        self.state = State::BeforeData;
        self.tag.take()
    }

    // Inside `<title>`, `<style>` and `<script>`, `<` only starts a tag when
    // it starts the matching end tag. Like `simple-html-tokenizer`, this only
    // looks within the current piece of text.
    fn is_ignored_end_tag(&self, src: &[u8], i: usize, end: usize) -> bool {
        let rest = &src[i..end];
        match self.tag_name_buffer.as_slice() {
            b"title" => !rest.starts_with(b"</title>"),
            b"style" => !rest.starts_with(b"</style>"),
            b"script" => !rest.starts_with(b"</script>"),
            _ => false,
        }
    }
}
