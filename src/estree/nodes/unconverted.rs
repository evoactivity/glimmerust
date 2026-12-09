//! The placeholder for Biome nodes that have no conversion yet.

use crate::estree::values::{Span, Text};

/// A Biome node that the converter does not handle yet. `biomeKind` is the
/// Biome syntax kind, such as `JS_ARROW_FUNCTION_EXPRESSION`. It keeps the
/// tree whole, so the comparison with ember-estree can count what is left.
#[derive(Clone, Debug, PartialEq)]
pub struct Unconverted {
    pub biome_kind: Text,
    pub span: Span,
}
