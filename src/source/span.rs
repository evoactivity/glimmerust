use super::{
    InvisibleKind, Location, Position, Source, SourceOffset, SourceSlice, Span, BROKEN_LOCATION,
};

/// A part of a template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceSpan {
    /// Byte offsets into the source.
    Char { start: usize, end: usize },
    /// Lines and columns, as the Handlebars parser gives them. They are
    /// turned into byte offsets when needed, and may not be in the source.
    Hbs { start: Position, end: Position },
    /// A span that is not in the source. A synthetic span keeps the text it
    /// stands for in `chars`.
    Invisible {
        kind: InvisibleKind,
        loc: Location,
        chars: Option<String>,
    },
}

/// A compact form of a span, as `@glimmer/syntax` serialises it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SerializedSpan {
    /// An empty span at a byte offset.
    Collapsed(usize),
    /// A start and an end byte offset.
    Range(usize, usize),
    /// The text of a synthetic span.
    Synthetic(String),
    NonExistent,
    Broken,
}

impl From<Span> for SourceSpan {
    fn from(span: Span) -> SourceSpan {
        SourceSpan::Char {
            start: span.start,
            end: span.end,
        }
    }
}

impl SourceSpan {
    pub fn non_existent() -> SourceSpan {
        SourceSpan::invisible(InvisibleKind::NonExistent, None)
    }

    pub fn synthetic(chars: &str) -> SourceSpan {
        SourceSpan::invisible(InvisibleKind::InternalSynthetic, Some(chars.to_owned()))
    }

    pub fn broken(loc: Location) -> SourceSpan {
        SourceSpan::Invisible {
            kind: InvisibleKind::Broken,
            loc,
            chars: None,
        }
    }

    pub fn for_hbs_location(location: Location) -> SourceSpan {
        SourceSpan::Hbs {
            start: location.start,
            end: location.end,
        }
    }

    pub fn for_char_positions(start: usize, end: usize) -> SourceSpan {
        SourceSpan::Char { start, end }
    }

    pub fn load(serialized: SerializedSpan) -> SourceSpan {
        match serialized {
            SerializedSpan::Collapsed(offset) => SourceSpan::Char {
                start: offset,
                end: offset,
            },
            SerializedSpan::Range(start, end) => SourceSpan::Char { start, end },
            SerializedSpan::Synthetic(chars) => SourceSpan::synthetic(&chars),
            SerializedSpan::NonExistent => SourceSpan::non_existent(),
            SerializedSpan::Broken => SourceSpan::broken(BROKEN_LOCATION),
        }
    }

    /// The span from `start` to `end`. When one is a byte offset and the
    /// other a line and column, both are turned into byte offsets. When
    /// either has no position in the source, neither does the span.
    pub fn between(start: SourceOffset, end: SourceOffset, source: &Source) -> SourceSpan {
        use SourceOffset::*;
        match (start, end) {
            (Hbs(start), Hbs(end)) => SourceSpan::Hbs { start, end },
            (Char(start), Char(end)) => SourceSpan::Char { start, end },
            (Char(start), Hbs(end)) => match source.offset_for_position(end) {
                Some(end) => SourceSpan::Char { start, end },
                None => SourceSpan::broken(BROKEN_LOCATION),
            },
            (Hbs(start), Char(end)) => match source.offset_for_position(start) {
                Some(start) => SourceSpan::Char { start, end },
                None => SourceSpan::broken(BROKEN_LOCATION),
            },
            (Invisible(kind, _), _) | (_, Invisible(kind, _)) => SourceSpan::Invisible {
                kind,
                loc: BROKEN_LOCATION,
                chars: None,
            },
        }
    }

    /// The span from the first span's start to the last span's end, or
    /// `fallback` when there are no spans. This is `SpanList.range` in
    /// `@glimmer/syntax`.
    pub fn range(spans: &[SourceSpan], fallback: SourceSpan, source: &Source) -> SourceSpan {
        match (spans.first(), spans.last()) {
            (Some(first), Some(last)) => first.extend(last, source),
            _ => fallback,
        }
    }

    pub fn is_invisible(&self) -> bool {
        matches!(self, SourceSpan::Invisible { .. })
    }

    pub fn start(&self) -> SourceOffset {
        match self {
            SourceSpan::Char { start, .. } => SourceOffset::Char(*start),
            SourceSpan::Hbs { start, .. } => SourceOffset::Hbs(*start),
            SourceSpan::Invisible { kind, loc, .. } => SourceOffset::Invisible(*kind, loc.start),
        }
    }

    pub fn end(&self) -> SourceOffset {
        match self {
            SourceSpan::Char { end, .. } => SourceOffset::Char(*end),
            SourceSpan::Hbs { end, .. } => SourceOffset::Hbs(*end),
            SourceSpan::Invisible { kind, loc, .. } => SourceOffset::Invisible(*kind, loc.end),
        }
    }

    /// The lines and columns of the span. A span with no position in the
    /// source gives `BROKEN_LOCATION`.
    pub fn loc(&self, source: &Source) -> Location {
        match self {
            SourceSpan::Char { start, end } => {
                match (source.position_for(*start), source.position_for(*end)) {
                    (Some(start), Some(end)) => Location { start, end },
                    _ => BROKEN_LOCATION,
                }
            }
            SourceSpan::Hbs { start, end } => Location {
                start: *start,
                end: *end,
            },
            SourceSpan::Invisible { .. } => BROKEN_LOCATION,
        }
    }

    /// The byte offsets of the span, if both can be found.
    pub fn offsets(&self, source: &Source) -> Option<(usize, usize)> {
        Some((self.start().offset(source)?, self.end().offset(source)?))
    }

    pub fn module<'source>(&self, source: &'source Source) -> &'source str {
        match self {
            SourceSpan::Invisible { .. } => "an unknown module",
            _ => source.module(),
        }
    }

    /// The text of the span. It is empty when the span has no position in
    /// the source, unless the span is synthetic.
    pub fn as_string<'a>(&'a self, source: &'a Source) -> &'a str {
        match self {
            SourceSpan::Invisible { chars, .. } => chars.as_deref().unwrap_or(""),
            _ => self
                .offsets(source)
                .map_or("", |(start, end)| source.slice(start, end)),
        }
    }

    /// The span and its text. When `expected` is given, it is used as the
    /// text, and in debug builds it must match the text of the span.
    pub fn to_slice(&self, expected: Option<&str>, source: &Source) -> SourceSlice {
        let chars = self.as_string(source);
        debug_assert!(
            expected.is_none_or(|expected| expected == chars),
            "unexpectedly found {chars:?} when slicing source, but expected {expected:?}"
        );
        SourceSlice {
            chars: expected.unwrap_or(chars).to_owned(),
            loc: self.clone(),
        }
    }

    pub fn with_start(&self, start: SourceOffset, source: &Source) -> SourceSpan {
        SourceSpan::between(start, self.end(), source)
    }

    pub fn with_end(&self, end: SourceOffset, source: &Source) -> SourceSpan {
        SourceSpan::between(self.start(), end, source)
    }

    /// The span from this span's start to `other`'s end.
    pub fn extend(&self, other: &SourceSpan, source: &Source) -> SourceSpan {
        SourceSpan::between(self.start(), other.end(), source)
    }

    pub fn collapse_to_start(&self, source: &Source) -> SourceSpan {
        self.start().collapsed(source)
    }

    pub fn collapse_to_end(&self, source: &Source) -> SourceSpan {
        self.end().collapsed(source)
    }

    /// The span with `skip_start` bytes taken off its start and `skip_end`
    /// bytes taken off its end.
    pub fn slice(&self, skip_start: usize, skip_end: usize, source: &Source) -> SourceSpan {
        SourceSpan::between(
            self.start().move_by(skip_start as isize, source),
            self.end().move_by(-(skip_end as isize), source),
            source,
        )
    }

    /// The `chars` bytes that follow the first `skip_start` bytes of the span.
    pub fn slice_start_chars(
        &self,
        skip_start: usize,
        chars: usize,
        source: &Source,
    ) -> SourceSpan {
        SourceSpan::between(
            self.start().move_by(skip_start as isize, source),
            self.start().move_by((skip_start + chars) as isize, source),
            source,
        )
    }

    /// This matches `sliceEndChars` in `@glimmer/syntax`, including its end,
    /// which is measured back from the span's start and not from its end.
    pub fn slice_end_chars(&self, skip_end: usize, chars: usize, source: &Source) -> SourceSpan {
        SourceSpan::between(
            self.end()
                .move_by(skip_end as isize - chars as isize, source),
            self.start().move_by(-(skip_end as isize), source),
            source,
        )
    }

    pub fn serialize(&self, source: &Source) -> SerializedSpan {
        match self {
            SourceSpan::Invisible { kind, chars, .. } => match kind {
                InvisibleKind::Broken => SerializedSpan::Broken,
                InvisibleKind::NonExistent => SerializedSpan::NonExistent,
                InvisibleKind::InternalSynthetic => {
                    SerializedSpan::Synthetic(chars.clone().unwrap_or_default())
                }
            },
            _ => match self.offsets(source) {
                Some((start, end)) if start == end => SerializedSpan::Collapsed(start),
                Some((start, end)) => SerializedSpan::Range(start, end),
                None => SerializedSpan::Broken,
            },
        }
    }

    fn invisible(kind: InvisibleKind, chars: Option<String>) -> SourceSpan {
        SourceSpan::Invisible {
            kind,
            loc: BROKEN_LOCATION,
            chars,
        }
    }
}
