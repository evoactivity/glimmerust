//! A small JSON writer for the transfer format.

use crate::source::{InvisibleKind, Location, SourceSpan};

/// Writes JSON into a string. Offsets are written as UTF-16 code units,
/// as JavaScript strings count them.
pub(super) struct Writer<'s> {
    pub(super) out: String,
    /// The UTF-16 offset of each byte offset, for sources that are not all
    /// ASCII. It is empty for ASCII sources, where the two are the same.
    utf16_offsets: Vec<u32>,
    source: &'s str,
}

impl<'s> Writer<'s> {
    pub(super) fn new(source: &'s str) -> Writer<'s> {
        let mut utf16_offsets = Vec::new();
        if !source.is_ascii() {
            utf16_offsets.reserve(source.len() + 1);
            let mut utf16 = 0;
            for c in source.chars() {
                for _ in 0..c.len_utf8() {
                    utf16_offsets.push(utf16);
                }
                utf16 += c.len_utf16() as u32;
            }
            utf16_offsets.push(utf16);
        }
        Writer {
            out: String::with_capacity(source.len() * 4),
            utf16_offsets,
            source,
        }
    }

    pub(super) fn raw(&mut self, text: &str) {
        self.out.push_str(text);
    }

    pub(super) fn bool(&mut self, value: bool) {
        self.out.push_str(if value { "true" } else { "false" });
    }

    pub(super) fn string(&mut self, text: &str) {
        self.out.push('"');
        for c in text.chars() {
            match c {
                '"' => self.out.push_str("\\\""),
                '\\' => self.out.push_str("\\\\"),
                '\n' => self.out.push_str("\\n"),
                '\r' => self.out.push_str("\\r"),
                '\t' => self.out.push_str("\\t"),
                c if (c as u32) < 0x20 => self.out.push_str(&format!("\\u{:04x}", c as u32)),
                c => self.out.push(c),
            }
        }
        self.out.push('"');
    }

    /// Writes each item with `write_item`, as a JSON array.
    pub(super) fn list<T>(&mut self, items: &[T], mut write_item: impl FnMut(&mut Self, &T)) {
        self.out.push('[');
        for (index, item) in items.iter().enumerate() {
            if index > 0 {
                self.out.push(',');
            }
            write_item(self, item);
        }
        self.out.push(']');
    }

    pub(super) fn utf16(&self, byte: usize) -> usize {
        if self.utf16_offsets.is_empty() {
            return byte;
        }
        let byte = byte.min(self.source.len());
        self.utf16_offsets[byte] as usize
    }

    /// A span is `[start, end]` for offsets, `[startLine, startColumn,
    /// endLine, endColumn]` for Handlebars positions, and `[kind,
    /// startLine, startColumn, endLine, endColumn, chars]` for a span that is
    /// not in the source.
    pub(super) fn span(&mut self, span: &SourceSpan) {
        match span {
            SourceSpan::Char { start, end } => {
                let (start, end) = (self.utf16(*start), self.utf16(*end));
                self.out.push_str(&format!("[{start},{end}]"));
            }
            SourceSpan::Hbs { start, end } => self.out.push_str(&format!(
                "[{},{},{},{}]",
                start.line, start.column, end.line, end.column
            )),
            SourceSpan::Invisible { kind, loc, chars } => {
                let kind = match kind {
                    InvisibleKind::Broken => "Broken",
                    InvisibleKind::InternalSynthetic => "InternalsSynthetic",
                    InvisibleKind::NonExistent => "NonExistent",
                };
                let Location { start, end } = loc;
                self.out.push_str(&format!(
                    "[\"{kind}\",{},{},{},{},",
                    start.line, start.column, end.line, end.column
                ));
                match chars {
                    Some(chars) => self.string(chars),
                    None => self.raw("null"),
                }
                self.out.push(']');
            }
        }
    }
}
