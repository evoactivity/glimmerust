/// The line breaks of a text and its characters outside ASCII, found once so
/// that lines, columns and byte offsets convert without reading the text
/// again. Columns count UTF-16 code units.
#[derive(Clone, Debug)]
pub struct LineIndex {
    /// The byte offset of the character that ends each line, which is a
    /// `\n`, or a `\r` that no `\n` follows.
    newline_offsets: Vec<usize>,
    /// Every character outside ASCII, in order. The text between two of them
    /// is ASCII, where a byte is one UTF-16 code unit.
    wide_chars: Vec<WideChar>,
    text_length: usize,
}

/// Where a character outside ASCII starts and ends, in bytes and in UTF-16
/// code units from the start of the text.
#[derive(Clone, Copy, Debug)]
struct WideChar {
    byte_start: usize,
    byte_end: usize,
    unit_start: usize,
    unit_end: usize,
}

impl LineIndex {
    pub fn new(text: &str) -> LineIndex {
        LineIndex {
            newline_offsets: line_end_offsets(text),
            wide_chars: wide_chars(text),
            text_length: text.len(),
        }
    }

    /// The number of lines, which is one more than the number of breaks.
    pub fn line_count(&self) -> usize {
        self.newline_offsets.len() + 1
    }

    /// The index, from 0, of the line that holds `offset`. An offset on a
    /// line break belongs to the line the break ends.
    pub fn line_index(&self, offset: usize) -> usize {
        self.newline_offsets
            .partition_point(|&newline| newline < offset)
    }

    /// The byte offset where a line starts.
    pub fn line_start(&self, line_index: usize) -> usize {
        match line_index {
            0 => 0,
            _ => self.newline_offsets[line_index - 1] + 1,
        }
    }

    /// The byte offset of the break that ends a line, or the end of the text
    /// for the last line.
    pub fn line_end(&self, line_index: usize) -> usize {
        self.newline_offsets
            .get(line_index)
            .copied()
            .unwrap_or(self.text_length)
    }

    /// The UTF-16 code units in the text before `offset`, which must be
    /// between two characters.
    pub fn utf16_offset(&self, offset: usize) -> usize {
        let before = self
            .wide_chars
            .partition_point(|wide| wide.byte_end <= offset);
        match before {
            0 => offset,
            _ => {
                let last = self.wide_chars[before - 1];
                last.unit_end + (offset - last.byte_end)
            }
        }
    }

    /// The byte offset where the character that holds UTF-16 code unit
    /// `units` starts. Past the end of the text, it is the end of the text.
    pub fn byte_offset(&self, units: usize) -> usize {
        let before = self
            .wide_chars
            .partition_point(|wide| wide.unit_end <= units);
        if let Some(wide) = self.wide_chars.get(before) {
            if wide.unit_start <= units {
                return wide.byte_start;
            }
        }
        let byte = match before {
            0 => units,
            _ => {
                let last = self.wide_chars[before - 1];
                last.byte_end.saturating_add(units - last.unit_end)
            }
        };
        byte.min(self.text_length)
    }
}

/// The byte offsets of the line breaks in `text`. A lone `\r` is a line
/// break, as it is for the Handlebars parser and the HTML tokenizer. Upstream
/// `Source` only counts `\n`, which makes its locations disagree with theirs
/// after a lone `\r`.
fn line_end_offsets(text: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    bytes
        .iter()
        .enumerate()
        .filter(|&(index, &byte)| {
            byte == b'\n' || (byte == b'\r' && bytes.get(index + 1) != Some(&b'\n'))
        })
        .map(|(index, _)| index)
        .collect()
}

fn wide_chars(text: &str) -> Vec<WideChar> {
    if text.is_ascii() {
        return Vec::new();
    }
    let mut units = 0;
    let mut previous_end = 0;
    let mut found = Vec::new();
    for (byte_start, character) in text.char_indices() {
        if character.is_ascii() {
            continue;
        }
        units += byte_start - previous_end;
        let byte_end = byte_start + character.len_utf8();
        found.push(WideChar {
            byte_start,
            byte_end,
            unit_start: units,
            unit_end: units + character.len_utf16(),
        });
        units += character.len_utf16();
        previous_end = byte_end;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_offsets_match_counting_from_the_start() {
        let text = "a\u{e9}b\u{1f600}\r\ncd\u{2028}\re";
        let index = LineIndex::new(text);
        for (offset, _) in text.char_indices().chain([(text.len(), ' ')]) {
            let expected = text[..offset].encode_utf16().count();
            assert_eq!(index.utf16_offset(offset), expected, "offset {offset}");
            assert_eq!(index.byte_offset(expected), offset, "units {expected}");
        }
    }

    #[test]
    fn a_unit_inside_a_character_gives_its_start() {
        let index = LineIndex::new("a\u{1f600}b");
        assert_eq!(index.byte_offset(2), 1);
        assert_eq!(index.byte_offset(3), 5);
        assert_eq!(index.byte_offset(99), 6);
    }

    #[test]
    fn lines_end_at_each_break() {
        let index = LineIndex::new("ab\r\ncd\ref\ng");
        assert_eq!(index.line_count(), 4);
        assert_eq!(index.line_index(3), 0);
        assert_eq!(index.line_index(4), 1);
        assert_eq!(index.line_start(2), 7);
        assert_eq!(index.line_end(2), 9);
        assert_eq!(index.line_end(3), 11);
    }
}
