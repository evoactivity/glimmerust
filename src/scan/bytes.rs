//! Byte search helpers for the scanner.

pub(super) fn find(src: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    src.get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|i| i + from)
}

// Returns the offset just after the first of `a` or `b` found from `from`.
pub(super) fn find_either(src: &[u8], a: &[u8], b: &[u8], from: usize) -> Option<usize> {
    let a = find(src, a, from).map(|i| i + a.len());
    let b = find(src, b, from).map(|i| i + b.len());
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

// Counts the backslashes, up to two, just before `i` and not before `from`.
pub(super) fn backslashes_before(src: &[u8], i: usize, from: usize) -> usize {
    let available = &src[from..i];
    if available.ends_with(b"\\\\") {
        2
    } else if available.ends_with(b"\\") {
        1
    } else {
        0
    }
}

pub(super) fn trim_end(src: &[u8]) -> &[u8] {
    let end = src
        .iter()
        .rposition(|c| !c.is_ascii_whitespace())
        .map_or(0, |i| i + 1);
    &src[..end]
}

pub(super) fn trim_start(src: &[u8]) -> &[u8] {
    let start = src
        .iter()
        .position(|c| !c.is_ascii_whitespace())
        .unwrap_or(src.len());
    &src[start..]
}

// Finds the end of a string such as `"a\"b"`, or an escaped name such as
// `[a\]b]`, that opens at `i`. Returns the offset just after it.
//
// The Handlebars lexer matches these with a regular expression like
// `"(\\"|[^"])*"`. A backslash before the closing character usually escapes
// it. But if no unescaped closing character follows, the expression matches
// up to the last escaped one instead, so that is where it ends.
pub(super) fn quoted_end(src: &[u8], i: usize, open: u8, close: u8) -> Option<usize> {
    debug_assert_eq!(src[i], open);
    let mut last_escaped = None;
    let mut j = i + 1;
    while j < src.len() {
        if src[j] == b'\\' && src.get(j + 1) == Some(&close) {
            last_escaped = Some(j + 1);
            j += 2;
        } else if src[j] == close {
            return Some(j + 1);
        } else {
            j += 1;
        }
    }
    last_escaped.map(|j| j + 1)
}

// The Handlebars lexer closes a raw block with `{{{{/name}}}}`, where the
// name is made of identifier characters and `}}}}` follows it at once.
// Returns the offset just after it.
pub(super) fn raw_close_end(src: &[u8], quad: usize) -> Option<usize> {
    let name_start = quad + 5;
    let name_len = src[name_start..]
        .iter()
        .take_while(|&&c| is_identifier(c))
        .count();
    if name_len == 0 {
        return None;
    }
    let close = name_start + name_len;
    src[close..].starts_with(b"}}}}").then_some(close + 4)
}

// The characters the Handlebars lexer allows in an identifier: anything
// except whitespace and `!"#%&'()*+,./;<=>@[\]^`{|}~`.
pub(super) fn is_identifier(c: u8) -> bool {
    !c.is_ascii_whitespace()
        && !matches!(
            c,
            b'!' | b'"'
                | b'#'
                | b'%'
                | b'&'
                | b'\''
                | b'('
                | b')'
                | b'*'
                | b'+'
                | b','
                | b'.'
                | b'/'
                | b';'
                | b'<'
                | b'='
                | b'>'
                | b'@'
                | b'['
                | b'\\'
                | b']'
                | b'^'
                | b'`'
                | b'{'
                | b'|'
                | b'}'
                | b'~'
        )
}
