use super::{InvisibleKind, Position, Source, SourceSpan, UNKNOWN_POSITION};

/// A single position in a template.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceOffset {
    /// A byte offset into the source.
    Char(usize),
    /// A line and column, as the Handlebars parser gives them. It is turned
    /// into a byte offset when one is needed, and may not be in the source.
    Hbs(Position),
    /// A position that is not in the source. It keeps whatever line and
    /// column it was given.
    Invisible(InvisibleKind, Position),
}

impl SourceOffset {
    pub fn broken(position: Position) -> SourceOffset {
        SourceOffset::Invisible(InvisibleKind::Broken, position)
    }

    /// The byte offset, if it can be found.
    pub fn offset(&self, source: &Source) -> Option<usize> {
        match *self {
            SourceOffset::Char(offset) => Some(offset),
            SourceOffset::Hbs(position) => source.offset_for_position(position),
            SourceOffset::Invisible(..) => None,
        }
    }

    /// The line and column. This is `toJSON` in `@glimmer/syntax`.
    pub fn position(&self, source: &Source) -> Position {
        match *self {
            SourceOffset::Char(offset) => source.position_for(offset).unwrap_or(UNKNOWN_POSITION),
            SourceOffset::Hbs(position) | SourceOffset::Invisible(_, position) => position,
        }
    }

    /// Whether two offsets are the same position. Two lines and columns are
    /// compared directly. Otherwise both must have a byte offset, and the byte
    /// offsets must be equal.
    pub fn eql(&self, other: &SourceOffset, source: &Source) -> bool {
        match (self, other) {
            (SourceOffset::Hbs(left), SourceOffset::Hbs(right)) => left == right,
            (SourceOffset::Char(left), SourceOffset::Char(right)) => left == right,
            (SourceOffset::Char(left), SourceOffset::Hbs(right))
            | (SourceOffset::Hbs(right), SourceOffset::Char(left)) => {
                source.offset_for_position(*right) == Some(*left)
            }
            _ => false,
        }
    }

    /// The span from this offset to `other`.
    pub fn until(&self, other: &SourceOffset, source: &Source) -> SourceSpan {
        SourceSpan::between(*self, *other, source)
    }

    /// The offset `by` bytes forward, or backward when `by` is negative. It is
    /// broken when this offset has no byte offset, or when the result is not
    /// in the source.
    pub fn move_by(&self, by: isize, source: &Source) -> SourceOffset {
        self.offset(source)
            .and_then(|offset| offset.checked_add_signed(by))
            .filter(|&offset| source.validate(offset))
            .map_or(SourceOffset::broken(UNKNOWN_POSITION), SourceOffset::Char)
    }

    /// An empty span at this offset.
    pub fn collapsed(&self, source: &Source) -> SourceSpan {
        SourceSpan::between(*self, *self, source)
    }
}
