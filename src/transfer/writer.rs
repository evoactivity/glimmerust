//! The buffer that the transfer is written into, and the values that are not
//! nodes.

use super::offsets::SourceOffsets;
use crate::ast::StripFlags;
use crate::source::{LineBreaks, Position, SourceSpan};

/// The string header that says the string is a slice of the source.
pub const SOURCE_SLICE: u32 = u32::MAX;

/// The strip flags of a raw block, which upstream gives as `{}`.
pub const EMPTY_STRIP_FLAGS: u8 = 4;

/// The inverse strip flags of a block with no inverse, which upstream gives
/// as `{ close: false, open: false }`, with the keys in that order.
pub const DEFAULT_STRIP_FLAGS: u8 = 5;

pub(super) struct Writer<'s> {
    buffer: Vec<u8>,
    offsets: SourceOffsets<'s>,
}

impl<'s> Writer<'s> {
    /// A writer whose lines and columns end lines by `line_breaks`.
    pub(super) fn new(source: &'s str, line_breaks: LineBreaks) -> Writer<'s> {
        Writer {
            buffer: Vec::with_capacity(source.len() * 2 + 64),
            offsets: SourceOffsets::new(source, line_breaks),
        }
    }

    pub(super) fn into_bytes(self) -> Vec<u8> {
        self.buffer
    }

    pub(super) fn write_u8(&mut self, value: u8) {
        self.buffer.push(value);
    }

    pub(super) fn write_u32(&mut self, value: u32) {
        self.buffer.extend_from_slice(&value.to_le_bytes());
    }

    /// Writes a length, line or column. They all fit in a `u32` in wasm32,
    /// where a `usize` is 32 bits.
    pub(super) fn write_usize(&mut self, value: usize) {
        self.write_u32(value as u32);
    }

    pub(super) fn write_length(&mut self, length: usize) {
        self.write_usize(length);
    }

    pub(super) fn write_bytes(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    pub(super) fn write_bool(&mut self, value: bool) {
        self.write_u8(value as u8);
    }

    pub(super) fn write_f64(&mut self, value: f64) {
        self.buffer.extend_from_slice(&value.to_le_bytes());
    }

    /// The UTF-16 offset of a byte offset into the source.
    pub(super) fn get_utf16_offset(&self, byte: usize) -> u32 {
        self.offsets.get_utf16_offset(byte)
    }

    /// The line and column of a byte offset into the source.
    pub(super) fn get_position(&self, byte: usize) -> Position {
        self.offsets.get_position(byte)
    }

    /// Writes a string as a slice of the source when it can be found near
    /// the start of `hint`, which is the span of the node that holds it.
    pub(super) fn write_string(&mut self, text: &str, hint: Option<&SourceSpan>) {
        match hint.and_then(|span| self.offsets.find_in_span(text, span)) {
            Some(start) => {
                self.write_u32(SOURCE_SLICE);
                self.write_u32(self.get_utf16_offset(start));
                self.write_u32(self.get_utf16_offset(start + text.len()));
            }
            None => self.write_plain_string(text),
        }
    }

    /// Writes a string as its UTF-8 bytes.
    pub(super) fn write_plain_string(&mut self, text: &str) {
        self.write_length(text.len());
        self.buffer.extend_from_slice(text.as_bytes());
    }

    pub(super) fn write_strip_flags(&mut self, flags: &StripFlags) {
        self.write_u8(flags.open as u8 | (flags.close as u8) << 1);
    }

    pub(super) fn write_empty_strip_flags(&mut self) {
        self.write_u8(EMPTY_STRIP_FLAGS);
    }

    pub(super) fn write_default_strip_flags(&mut self) {
        self.write_u8(DEFAULT_STRIP_FLAGS);
    }
}
