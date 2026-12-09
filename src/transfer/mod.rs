//! Writes a template tree, or the error that stopped parsing, into a flat
//! binary buffer for the JavaScript API. `js/parser/reader.js` and
//! `js/parser/read-nodes.js` read it.
//!
//! The buffer is a sequence of values with no gaps between them. Numbers are
//! little-endian. The values are:
//!
//! - A bool or an enum variant index is one byte. A count, an offset, a line
//!   or a column is a `u32`. A number literal is an `f64`.
//! - A struct is its fields in the order they are declared in
//!   `src/ast/nodes.rs`. An enum is the index of its variant, then the
//!   variant's value. An `Option` is 0 for `None`, or 1 and then the value.
//!   A `Vec` is its length, then its items.
//! - A string starts with a `u32`. When that is [SOURCE_SLICE], the string
//!   is a part of the source, and the UTF-16 offsets of its start and end
//!   follow. Otherwise it is the length of the string in UTF-8 bytes, and the
//!   bytes follow.
//! - A span starts with a byte that says its form, which is one of
//!   [SpanForm]. Offsets are UTF-16 code units, as JavaScript counts them.
//! - Strip flags are one byte. Bit 0 is `open` and bit 1 is `close`.
//!   [EMPTY_STRIP_FLAGS] and [DEFAULT_STRIP_FLAGS] stand for upstream's
//!   special cases.
//! - An error is 0 for a syntax error, followed by its message, code and
//!   location, or 1 for a plain error, followed by its message.
//!
//! A buffer starts with 0 when a template follows, or 1 when an error does.
//!
//! `write_nodes.rs` is generated from the AST types by `pnpm codegen`. The
//! rest is written by hand.

mod errors;
mod offsets;
mod spans;
mod write_nodes;
mod writer;

use crate::ast::Template;
use crate::parser::ParseError;
use writer::Writer;

pub use spans::SpanForm;
pub use writer::{DEFAULT_STRIP_FLAGS, EMPTY_STRIP_FLAGS, SOURCE_SLICE};

/// Writes the result of parsing `source` into a new buffer.
pub fn encode_result(result: &Result<Template, ParseError>, source: &str) -> Vec<u8> {
    let mut writer = Writer::new(source);
    match result {
        Ok(template) => {
            writer.write_u8(0);
            write_nodes::write_template(&mut writer, template);
        }
        Err(error) => {
            writer.write_u8(1);
            writer.write_parse_error(error);
        }
    }
    writer.into_bytes()
}
