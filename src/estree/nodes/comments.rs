//! Comments, which `File.comments` lists in source order.

use crate::estree::values::{Span, Text};

#[derive(Clone, Debug, PartialEq)]
pub enum Comment {
    Line(Box<LineComment>),
    Block(Box<BlockComment>),
}

/// A `//` comment. Its value is the text after `//`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "Line"))]
pub struct LineComment {
    pub value: Text,
    pub span: Span,
}

/// A `/* */` comment. Its value is the text between `/*` and `*/`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "Block"))]
pub struct BlockComment {
    pub value: Text,
    pub span: Span,
}
