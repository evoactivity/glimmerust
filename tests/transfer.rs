//! The binary buffer that the JavaScript API reads the tree from.

use glimmerust::handlebars::{ParseOptions, SquareSyntax};
use glimmerust::parser::{preprocess, PreprocessOptions};
use glimmerust::transfer::{
    encode_result, ErrorForm, HandlebarsErrorForm, SpanForm, DEFAULT_STRIP_FLAGS,
    EMPTY_STRIP_FLAGS, SOURCE_SLICE,
};

fn encode(template: &str, options: &PreprocessOptions) -> Vec<u8> {
    encode_result(&preprocess(template, options), template)
}

fn encode_default(template: &str) -> Vec<u8> {
    encode(template, &PreprocessOptions::default())
}

/// Reads values from the start of a buffer.
struct Cursor<'b> {
    bytes: &'b [u8],
    position: usize,
}

impl Cursor<'_> {
    fn u8(&mut self) -> u8 {
        self.position += 1;
        self.bytes[self.position - 1]
    }

    fn u32(&mut self) -> u32 {
        let bytes = &self.bytes[self.position..self.position + 4];
        self.position += 4;
        u32::from_le_bytes(bytes.try_into().expect("four bytes"))
    }

    fn string_bytes(&mut self, length: u32) -> String {
        let end = self.position + length as usize;
        let text = std::str::from_utf8(&self.bytes[self.position..end]).expect("UTF-8");
        self.position = end;
        text.to_owned()
    }
}

fn contains(buffer: &[u8], part: &[u8]) -> bool {
    buffer.windows(part.len()).any(|window| window == part)
}

fn u32_bytes(values: &[u32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

#[test]
fn writes_a_text_node_as_a_slice_of_the_source() {
    let buffer = encode_default("ab");
    let mut cursor = Cursor {
        bytes: &buffer,
        position: 0,
    };
    assert_eq!(cursor.u8(), 0, "a template follows");
    assert_eq!(cursor.u32(), 1, "the body has one statement");
    assert_eq!(cursor.u8(), 5, "the statement is a text node");
    assert_eq!(cursor.u32(), SOURCE_SLICE);
    assert_eq!((cursor.u32(), cursor.u32()), (0, 2));
    assert_eq!(cursor.u8(), SpanForm::LinesAndColumns as u8);
    assert_eq!(
        (cursor.u32(), cursor.u32(), cursor.u32(), cursor.u32()),
        (1, 0, 1, 2)
    );
    assert_eq!(cursor.u32(), 0, "there are no block params");
}

#[test]
fn writes_strings_that_are_not_in_the_source_as_bytes() {
    let options = PreprocessOptions {
        locals: vec!["outside".into()],
        ..Default::default()
    };
    let buffer = encode("x", &options);
    let mut expected = u32_bytes(&[1, 7]);
    expected.extend_from_slice(b"outside");
    assert!(contains(&buffer, &expected), "{buffer:?}");
}

#[test]
fn writes_offsets_in_utf16_code_units() {
    // The tag name `b` is at bytes 5 to 6, and code units 3 to 4.
    let buffer = encode_default("😀<b></b>");
    assert!(
        contains(&buffer, &u32_bytes(&[SOURCE_SLICE, 3, 4])),
        "{buffer:?}"
    );
}

#[test]
fn writes_raw_block_and_default_inverse_strip_flags() {
    // The inverse is `None`, then the three strip flags follow.
    let empty = EMPTY_STRIP_FLAGS;
    let raw = encode_default("{{{{a}}}}x{{{{/a}}}}");
    assert!(contains(&raw, &[0, empty, empty, empty]), "{raw:?}");
    let block = encode_default("{{#a}}x{{/a~}}");
    assert!(
        contains(&block, &[0, 0, DEFAULT_STRIP_FLAGS, 2]),
        "{block:?}"
    );
}

#[test]
fn writes_number_literals_as_f64() {
    let buffer = encode_default("{{a 1.5}}");
    assert!(contains(&buffer, &1.5f64.to_le_bytes()), "{buffer:?}");
}

#[test]
fn writes_errors_when_recovering() {
    let options = PreprocessOptions {
        recover: true,
        ..Default::default()
    };
    let buffer = encode("<div>", &options);
    let message = "Unclosed element `div`";
    let start = buffer
        .windows(message.len())
        .position(|window| window == message.as_bytes())
        .expect("the message is in the buffer");
    // The `Some` of the errors, their count, the syntax error kind and the
    // message length come before the message.
    assert_eq!(buffer[start - 10..start - 4], [1, 1, 0, 0, 0, 0]);
}

#[test]
fn writes_a_failure_as_a_plain_error() {
    let options = PreprocessOptions {
        parse_options: ParseOptions {
            square: SquareSyntax::Node,
            ..Default::default()
        },
        ..Default::default()
    };
    let buffer = encode("{{foo [1]}}", &options);
    let mut cursor = Cursor {
        bytes: &buffer,
        position: 0,
    };
    assert_eq!(cursor.u8(), 1, "an error follows");
    assert_eq!(cursor.u8(), ErrorForm::Plain as u8);
    let length = cursor.u32();
    cursor.string_bytes(length);
    assert_eq!(cursor.position, buffer.len());
}

/// The UTF-16 offsets of a Handlebars error's span, then its start and end
/// lines and columns.
type HandlebarsErrorPosition = ((u32, u32), [u32; 4]);

/// Reads the start of a failure that is a Handlebars error, up to its
/// [HandlebarsErrorForm]. Gives the message, the position and the form.
fn read_handlebars_failure(cursor: &mut Cursor) -> (String, Option<HandlebarsErrorPosition>, u8) {
    assert_eq!(cursor.u8(), 1, "an error follows");
    assert_eq!(cursor.u8(), ErrorForm::Handlebars as u8);
    let length = cursor.u32();
    let message = cursor.string_bytes(length);
    let position = (cursor.u8() == 1).then(|| {
        assert_eq!(cursor.u8(), SpanForm::Offsets as u8);
        let span = (cursor.u32(), cursor.u32());
        let lines_and_columns = [cursor.u32(), cursor.u32(), cursor.u32(), cursor.u32()];
        (span, lines_and_columns)
    });
    (message, position, cursor.u8())
}

#[test]
fn writes_a_handlebars_parse_error_with_its_token_and_position() {
    // The next token is `}}`, at code units 5 to 7 because of the emoji.
    let buffer = encode_default("😀\n{{a b=}}");
    let mut cursor = Cursor {
        bytes: &buffer,
        position: 0,
    };
    let (message, position, form) = read_handlebars_failure(&mut cursor);
    assert!(message.starts_with("Parse error on line 2:"), "{message}");
    assert_eq!(position, Some(((9, 11), [2, 6, 2, 8])));
    assert_eq!(form, HandlebarsErrorForm::Parse as u8);
    let length = cursor.u32();
    assert_eq!(cursor.string_bytes(length), "CLOSE");
    assert_eq!(cursor.position, buffer.len());
}

#[test]
fn writes_a_handlebars_lexical_error_with_its_position() {
    let buffer = encode_default("a\r\n{{foo.[bar}}");
    let mut cursor = Cursor {
        bytes: &buffer,
        position: 0,
    };
    let (message, position, form) = read_handlebars_failure(&mut cursor);
    assert!(message.starts_with("Lexical error on line 2."), "{message}");
    assert_eq!(position, Some(((9, 9), [2, 6, 2, 6])));
    assert_eq!(form, HandlebarsErrorForm::Lexical as u8);
    assert_eq!(cursor.position, buffer.len());
}

#[test]
fn writes_a_handlebars_exception_with_the_position_of_its_node() {
    let buffer = encode_default("{{#foo}}\n{{/bar}}");
    let mut cursor = Cursor {
        bytes: &buffer,
        position: 0,
    };
    let (message, position, form) = read_handlebars_failure(&mut cursor);
    assert_eq!(message, "foo doesn't match bar - 1:3");
    assert_eq!(position, Some(((3, 6), [1, 3, 1, 6])));
    assert_eq!(form, HandlebarsErrorForm::Exception as u8);
    assert_eq!(cursor.position, buffer.len());
}

#[test]
fn writes_a_handlebars_exception_with_no_position() {
    let buffer = encode_default("{{#*inline \"x\"}}a{{else}}b{{/inline}}");
    let mut cursor = Cursor {
        bytes: &buffer,
        position: 0,
    };
    let (message, position, form) = read_handlebars_failure(&mut cursor);
    assert_eq!(message, "Unexpected inverse block on decorator");
    assert_eq!(position, None);
    assert_eq!(form, HandlebarsErrorForm::Exception as u8);
    assert_eq!(cursor.position, buffer.len());
}

#[test]
fn writes_handlebars_errors_when_recovering() {
    let options = PreprocessOptions {
        recover: true,
        ..Default::default()
    };
    let buffer = encode("{{#foo}}{{/bar}}", &options);
    let message = "foo doesn't match bar - 1:3";
    let start = buffer
        .windows(message.len())
        .position(|window| window == message.as_bytes())
        .expect("the message is in the buffer");
    assert_eq!(buffer[start - 5], ErrorForm::Handlebars as u8);
    let mut expected = vec![1, SpanForm::Offsets as u8];
    expected.extend(u32_bytes(&[3, 6, 1, 3, 1, 6]));
    expected.push(HandlebarsErrorForm::Exception as u8);
    let end = start + message.len();
    assert_eq!(buffer[end..end + expected.len()], expected);
}
