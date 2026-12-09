//! Converts byte offsets into a whole file to what JavaScript counts.

use crate::source::{LineBreaks, LineIndex};

pub struct FileOffsets {
    lines: LineIndex,
    /// The byte offset of each character that is more than one byte, and
    /// the bytes past one per character up to its end, for counting
    /// characters. It is empty for ASCII text.
    wide_char_starts: Vec<(usize, usize)>,
}

impl FileOffsets {
    pub fn new(text: &str) -> FileOffsets {
        let wide_char_starts = if text.is_ascii() {
            Vec::new()
        } else {
            let mut extra_bytes = 0;
            text.char_indices()
                .filter(|(_, character)| !character.is_ascii())
                .map(|(start, character)| {
                    extra_bytes += character.len_utf8() - 1;
                    (start, extra_bytes)
                })
                .collect()
        };
        FileOffsets {
            lines: LineIndex::with_breaks(text, LineBreaks::JavaScript),
            wide_char_starts,
        }
    }

    /// The UTF-16 code units before a byte offset.
    pub fn utf16(&self, byte: usize) -> u32 {
        self.lines.utf16_offset(byte) as u32
    }

    /// The characters (Unicode scalar values) before a byte offset.
    pub fn chars(&self, byte: usize) -> u32 {
        let before = self
            .wide_char_starts
            .partition_point(|&(start, _)| start < byte);
        let extra_bytes = match before {
            0 => 0,
            _ => self.wide_char_starts[before - 1].1,
        };
        (byte - extra_bytes) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_utf16_units_and_characters() {
        let text = "a\u{e9}\u{1f600}b";
        let offsets = FileOffsets::new(text);
        assert_eq!(offsets.utf16(3), 2);
        assert_eq!(offsets.chars(3), 2);
        assert_eq!(offsets.utf16(7), 4);
        assert_eq!(offsets.chars(7), 3);
        assert_eq!(offsets.chars(8), 4);
    }
}
