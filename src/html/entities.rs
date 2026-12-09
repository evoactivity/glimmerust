//! Decoding character references such as `&amp;` and `&#60;`. This is a port
//! of `src/entity-parser.ts` in `simple-html-tokenizer`.

use super::named_entities::NAMED_ENTITIES;

/// Which character references the tokenizer decodes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EntityParser {
    /// Numeric references and the named references of HTML. This is
    /// `new EntityParser(HTML5NamedCharRefs)` upstream.
    #[default]
    Html5,
    /// Numeric references only. This is `new EntityParser({})` upstream.
    NumericOnly,
    /// None, so `&amp;` stays as it is. `@glimmer/syntax` uses this in
    /// codemod mode, as `CodemodEntityParser`.
    None,
}

/// The code points 128 to 159 that HTML maps to the characters of
/// Windows-1252.
const C1_REPLACEMENTS: &[(u32, u32)] = &[
    (128, 8364),
    (130, 8218),
    (131, 402),
    (132, 8222),
    (133, 8230),
    (134, 8224),
    (135, 8225),
    (136, 710),
    (137, 8240),
    (138, 352),
    (139, 8249),
    (140, 338),
    (142, 381),
    (145, 8216),
    (146, 8217),
    (147, 8220),
    (148, 8221),
    (149, 8226),
    (150, 8211),
    (151, 8212),
    (152, 732),
    (153, 8482),
    (154, 353),
    (155, 8250),
    (156, 339),
    (158, 382),
    (159, 376),
];

/// Names that upstream finds on `Object.prototype` when it looks a name up
/// in its table, which is a plain JavaScript object, even an empty one. It
/// decodes them to the text of the function.
const INHERITED_NAMES: &[(&str, &str)] = &[
    ("constructor", "function Object() { [native code] }"),
    (
        "hasOwnProperty",
        "function hasOwnProperty() { [native code] }",
    ),
    (
        "isPrototypeOf",
        "function isPrototypeOf() { [native code] }",
    ),
    (
        "propertyIsEnumerable",
        "function propertyIsEnumerable() { [native code] }",
    ),
    (
        "toLocaleString",
        "function toLocaleString() { [native code] }",
    ),
    ("toString", "function toString() { [native code] }"),
    ("valueOf", "function valueOf() { [native code] }"),
];

impl EntityParser {
    /// Decodes the text between `&` and `;`, such as `amp`, `#60` or `#x3c`.
    pub fn parse(self, entity: &str) -> Option<String> {
        if self == EntityParser::None || entity.is_empty() {
            return None;
        }
        if let Some(digits) = entity
            .strip_prefix("#x")
            .or_else(|| entity.strip_prefix("#X"))
        {
            return parse_code_point(digits, 16).map(decode_numeric_char_ref);
        }
        if let Some(digits) = entity.strip_prefix('#') {
            return parse_code_point(digits, 10).map(decode_numeric_char_ref);
        }
        if !entity.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return None;
        }
        let named = match self {
            EntityParser::Html5 => NAMED_ENTITIES,
            _ => &[],
        };
        let found = named
            .binary_search_by(|(name, _)| (*name).cmp(entity))
            .ok()
            .map(|index| named[index].1)
            .or_else(|| {
                INHERITED_NAMES
                    .iter()
                    .find(|(name, _)| *name == entity)
                    .map(|(_, text)| *text)
            });
        found.map(str::to_owned)
    }
}

/// Reads the digits of a numeric reference. A value past the last code
/// point is kept as `0x110000`, which decodes the same way.
fn parse_code_point(digits: &str, radix: u32) -> Option<u32> {
    if digits.is_empty() {
        return None;
    }
    digits.chars().try_fold(0u32, |value, c| {
        let digit = c.to_digit(radix)?;
        Some((value * radix + digit).min(0x110000))
    })
}

fn decode_numeric_char_ref(code_point: u32) -> String {
    let code_point = C1_REPLACEMENTS
        .iter()
        .find(|(from, _)| *from == code_point)
        .map_or(code_point, |(_, to)| *to);
    // `char::from_u32` rejects surrogates and values past the last code point.
    let decoded = if code_point == 0 {
        None
    } else {
        char::from_u32(code_point)
    };
    decoded.unwrap_or('\u{FFFD}').to_string()
}
