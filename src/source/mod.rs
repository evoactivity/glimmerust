//! Positions and spans in a template's source.
//!
//! This is a port of `lib/source` in `@glimmer/syntax`. Offsets are byte
//! offsets into the source, so a span can slice the source directly. Columns
//! count UTF-16 code units, as in `@glimmer/syntax`, so that a line and column
//! are the same in Rust and in JavaScript.

mod lines;
mod location;
mod offset;
mod slice;
#[allow(clippy::module_inception)]
mod source;
mod span;

pub(crate) use lines::{LineBreaks, LineIndex};
pub use location::{InvisibleKind, Location, Position, Span, BROKEN_LOCATION, UNKNOWN_POSITION};
pub use offset::SourceOffset;
pub use slice::SourceSlice;
pub use source::Source;
pub use span::{SerializedSpan, SourceSpan};
