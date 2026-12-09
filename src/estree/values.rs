//! The values of the ESTree nodes that are not nodes. `src/transfer` writes
//! them by hand, and `js/estree/reader.js` reads them.

/// A range of the file, in UTF-8 bytes. The transfer gives it to JavaScript
/// as `start` and `end` in UTF-16 code units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Span {
        Span {
            start: start as u32,
            end: end as u32,
        }
    }

    /// An empty span at `offset`.
    pub fn empty(offset: usize) -> Span {
        Span::new(offset, offset)
    }
}

/// A range of the file, in UTF-8 bytes, for a Glimmer node. The transfer
/// gives it to JavaScript as `loc`, `range`, `start` and `end`, as
/// ember-estree gives them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GlimmerSpan(pub Span);

/// A range of the file, in UTF-8 bytes, that the transfer gives to
/// JavaScript as only a line and column location,
/// `{ start: { line, column }, end: { line, column } }`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Loc(pub Span);

/// A string, which is either a part of the file, written as its offsets,
/// or a string of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Text {
    Source(Span),
    Owned(String),
}

/// Strip flags as the transfer writes them for `readStripFlags` in
/// `js/parser/reader.js`: bit 0 is `open` and bit 1 is `close`, or one of
/// the special values of `src/transfer/writer.rs`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StripCode(pub u8);
