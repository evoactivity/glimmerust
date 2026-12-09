//! TypeScript nodes.

use super::Unconverted;
use crate::estree::values::Span;

/// A type annotation, such as `: number`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeAnnotation"))]
pub struct TsTypeAnnotation {
    pub type_annotation: TsPlaceholder,
    pub span: Span,
}

/// Any TypeScript node, until the TypeScript nodes are converted.
#[derive(Clone, Debug, PartialEq)]
pub enum TsPlaceholder {
    Unconverted(Box<Unconverted>),
}
