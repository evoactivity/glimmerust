//! Finds where the content of a content tag such as `<template>` ends.
//!
//! The content is read the way `@glimmer/syntax` reads a template. The
//! Handlebars lexer runs first: every `{{` starts a mustache, a comment or a
//! raw block, which is read in full. The text between them is read by the
//! HTML tokenizer in `html.rs`. The content ends at the first end tag with
//! the content tag's name that is not inside any of those, and is not closing
//! a nested element with the same name.

mod bytes;
mod error;
mod html;
mod repair;
mod scanner;

pub use error::{ScanError, ScanErrorKind};
pub use repair::{find_repairs, Repair, PLACEHOLDER};

use html::Mode;
use scanner::Scanner;

/// Finds where the content of a content tag ends.
///
/// `src` is the source that follows the opening tag, such as everything after
/// `<template>`. `tag` is the name of the content tag, such as `template`.
///
/// Returns the length in bytes of the content, which is the offset of the `<`
/// of the matching closing tag.
///
/// ```
/// let src = "{{!-- </template> --}}<p>hi</p></template> rest";
/// assert_eq!(glimmerust::scan_content(src, "template"), Ok(31));
/// ```
pub fn scan_content(src: &str, tag: &str) -> Result<usize, ScanError> {
    let strict = Scanner::new(src.as_bytes(), tag.as_bytes(), Mode::Strict).run();
    let Err(error) = strict else {
        return strict;
    };
    // The template may be being typed, with a tag, an attribute value or a
    // mustache left open. Scanning again with the rules for that finds the
    // end in the common cases. Those rules only apply to text that
    // `@glimmer/syntax` would reject, so they never change the end of a
    // template it accepts.
    Scanner::new(src.as_bytes(), tag.as_bytes(), Mode::Recover)
        .run()
        // The strict error is usually the better one: it is where the template
        // stops being readable. But when the second scan gets past it and still
        // finds no closing tag, the strict scan only failed because it read on
        // into the code after the template, and the closing tag is what is
        // missing.
        .map_err(|recovered| {
            if recovered.kind == ScanErrorKind::MissingClosingTag {
                recovered
            } else {
                error
            }
        })
}
