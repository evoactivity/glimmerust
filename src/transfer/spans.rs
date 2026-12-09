//! Writes spans, in the forms that `@glimmer/syntax` builds them from.

use super::writer::Writer;
use crate::source::{InvisibleKind, Location, SourceSpan};

/// The byte that starts a span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanForm {
    /// The UTF-16 offsets of the start and end follow.
    Offsets = 0,
    /// The start line and column and the end line and column follow, as
    /// the Handlebars parser gives them.
    LinesAndColumns = 1,
    /// A span that is not in the source. Its [InvisibleKind] follows as a
    /// byte (0 for Broken, 1 for InternalsSynthetic, 2 for NonExistent),
    /// then its location as for [SpanForm::LinesAndColumns], then its
    /// `chars` as an `Option` of a string.
    Invisible = 2,
}

impl Writer<'_> {
    pub(super) fn write_span(&mut self, span: &SourceSpan) {
        match span {
            SourceSpan::Char { start, end } => {
                self.write_u8(SpanForm::Offsets as u8);
                self.write_u32(self.get_utf16_offset(*start));
                self.write_u32(self.get_utf16_offset(*end));
            }
            SourceSpan::Hbs { start, end } => {
                self.write_u8(SpanForm::LinesAndColumns as u8);
                self.write_location(&Location {
                    start: *start,
                    end: *end,
                });
            }
            SourceSpan::Invisible { kind, loc, chars } => {
                self.write_u8(SpanForm::Invisible as u8);
                self.write_u8(match kind {
                    InvisibleKind::Broken => 0,
                    InvisibleKind::InternalSynthetic => 1,
                    InvisibleKind::NonExistent => 2,
                });
                self.write_location(loc);
                match chars {
                    Some(chars) => {
                        self.write_u8(1);
                        self.write_plain_string(chars);
                    }
                    None => self.write_u8(0),
                }
            }
        }
    }

    fn write_location(&mut self, location: &Location) {
        self.write_usize(location.start.line);
        self.write_usize(location.start.column);
        self.write_usize(location.end.line);
        self.write_usize(location.end.column);
    }
}
