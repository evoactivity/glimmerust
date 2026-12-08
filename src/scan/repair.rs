//! Finding the text that closes what a template left open.

use super::html::{Mode, Tag};
use super::scanner::{Block, Scanner};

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
pub(super) const VOID_ELEMENTS: &[&[u8]] = &[
    b"area", b"base", b"br", b"col", b"command", b"embed", b"hr", b"img", b"input", b"keygen",
    b"link", b"meta", b"param", b"source", b"track", b"wbr",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PartKind {
    Element,
    Block,
}

// An element whose start tag has been read and whose end tag has not, or a
// block such as `{{#if x}}` whose `{{/if}}` has not been read.
pub(super) struct OpenPart {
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
pub(super) struct OpenParts {
    open: Vec<OpenPart>,
    pub(super) repairs: Vec<Repair>,
}

impl OpenParts {
    // Records a tag that was read in full, which ends just before `end`.
    pub(super) fn tag(&mut self, tag: &Tag, end: usize) {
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
    pub(super) fn block(&mut self, block: Block, start: usize, end: usize) {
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
    pub(super) fn close(&mut self, kind: PartKind, name: &[u8], offset: usize, end: usize) {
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
    pub(super) fn close_all(&mut self, offset: usize) {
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
