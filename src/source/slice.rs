use super::{SerializedSpan, Source, SourceSpan};

/// A piece of text from a template, and the span it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceSlice {
    pub chars: String,
    pub loc: SourceSpan,
}

impl SourceSlice {
    /// A piece of text that is not in the source.
    pub fn synthetic(chars: &str) -> SourceSlice {
        SourceSlice {
            chars: chars.to_owned(),
            loc: SourceSpan::synthetic(chars),
        }
    }

    pub fn load(chars: &str, span: SerializedSpan) -> SourceSlice {
        SourceSlice {
            chars: chars.to_owned(),
            loc: SourceSpan::load(span),
        }
    }

    pub fn serialize(&self, source: &Source) -> (String, SerializedSpan) {
        (self.chars.clone(), self.loc.serialize(source))
    }
}
