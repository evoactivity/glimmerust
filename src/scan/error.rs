//! The errors of [super::scan_content].

use std::fmt;

/// Why the end of the content could not be found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanErrorKind {
    /// The input ended before the closing tag.
    MissingClosingTag,
    /// A nested element with the same name as the content tag was not closed
    /// before the input ended.
    UnclosedNestedTag,
    /// A mustache such as `{{x` was not closed.
    UnclosedMustache,
    /// A comment such as `{{!-- x` was not closed.
    UnclosedMustacheComment,
    /// A raw block such as `{{{{raw}}}} x` was not closed.
    UnclosedRawBlock,
    /// An HTML comment such as `<!-- x` was not closed.
    UnclosedHtmlComment,
    /// A quoted attribute value such as `title="x` was not closed.
    UnclosedAttributeValue,
}

impl ScanErrorKind {
    /// A fixed name for the kind, which the JavaScript error has as `code`.
    pub fn code(self) -> &'static str {
        match self {
            Self::MissingClosingTag => "missing-closing-tag",
            Self::UnclosedNestedTag => "unclosed-nested-tag",
            Self::UnclosedMustache => "unclosed-mustache",
            Self::UnclosedMustacheComment => "unclosed-mustache-comment",
            Self::UnclosedRawBlock => "unclosed-raw-block",
            Self::UnclosedHtmlComment => "unclosed-html-comment",
            Self::UnclosedAttributeValue => "unclosed-attribute-value",
        }
    }
}

/// The end of the content could not be found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScanError {
    pub kind: ScanErrorKind,
    /// The byte offset where the unclosed part starts. For
    /// `MissingClosingTag` it is the end of the input.
    pub offset: usize,
}

impl ScanError {
    /// Describes the error without its position. `tag` is the content tag's
    /// name, which a missing closing tag names.
    pub fn message(&self, tag: &str) -> String {
        match self.kind {
            ScanErrorKind::MissingClosingTag => format!("The closing `</{tag}>` tag is missing"),
            ScanErrorKind::UnclosedNestedTag => "This nested tag is not closed".into(),
            ScanErrorKind::UnclosedMustache => "This mustache is not closed".into(),
            ScanErrorKind::UnclosedMustacheComment => "This comment is not closed".into(),
            ScanErrorKind::UnclosedRawBlock => "This raw block is not closed".into(),
            ScanErrorKind::UnclosedHtmlComment => "This HTML comment is not closed".into(),
            ScanErrorKind::UnclosedAttributeValue => "This attribute value is not closed".into(),
        }
    }
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self.kind {
            ScanErrorKind::MissingClosingTag => "The closing tag is missing".into(),
            _ => self.message(""),
        };
        write!(f, "{message} (at byte {})", self.offset)
    }
}

impl std::error::Error for ScanError {}

pub(super) fn error(kind: ScanErrorKind, offset: usize) -> ScanError {
    ScanError { kind, offset }
}

pub(super) fn unclosed(open: usize) -> ScanError {
    error(ScanErrorKind::UnclosedMustache, open)
}
