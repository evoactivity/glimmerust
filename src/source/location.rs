/// A line and column in a template. Lines start at 1 and columns at 0.
/// Columns count UTF-16 code units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

/// The start and end byte offsets of a part of a template.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Span {
        Span { start, end }
    }
}

/// The start and end of a part of a template, as lines and columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location {
    pub start: Position,
    pub end: Position,
}

/// The position given to anything that has no position in the source.
pub const UNKNOWN_POSITION: Position = Position { line: 1, column: 0 };

/// The location of a span that is not in the source, or whose position in
/// the source could not be found.
pub const BROKEN_LOCATION: Location = Location {
    start: UNKNOWN_POSITION,
    end: UNKNOWN_POSITION,
};

/// Why an offset or a span has no position in the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvisibleKind {
    /// A position was given that is not in the source.
    Broken,
    /// The parser made a node that has no text in the source, such as the
    /// name `default` of a default block.
    InternalSynthetic,
    /// The node stands for nothing in the source, such as empty arguments.
    NonExistent,
}
