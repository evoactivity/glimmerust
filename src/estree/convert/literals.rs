//! Literals.

use biome_js_syntax::numbers::{
    canonicalize_js_bigint_literal, parse_js_number_with_single_rounding,
};
use biome_js_syntax::{
    AnyJsLiteralExpression, AnyJsTemplateElement, JsSyntaxToken, JsTemplateExpression,
};
use biome_rowan::AstNode;

use super::Converter;
use crate::estree::nodes::*;
use crate::estree::values::{Span, Text};

impl Converter<'_> {
    pub(super) fn convert_literal(&self, literal: &AnyJsLiteralExpression) -> Expression {
        let Ok(token) = literal.value_token() else {
            return self.missing(literal.syntax(), 0);
        };
        let raw = self.token_text(&token);
        let span = self.token_span(&token);
        let text = token.text_trimmed();
        match literal {
            AnyJsLiteralExpression::JsStringLiteralExpression(_) => {
                Expression::String(Box::new(self.make_string_literal(&token)))
            }
            AnyJsLiteralExpression::JsNumberLiteralExpression(_) => {
                Expression::Numeric(Box::new(self.make_number_literal(&token)))
            }
            AnyJsLiteralExpression::JsBooleanLiteralExpression(_) => {
                Expression::Boolean(Box::new(BooleanLiteral {
                    value: text == "true",
                    raw,
                    span,
                }))
            }
            AnyJsLiteralExpression::JsNullLiteralExpression(_) => {
                Expression::Null(Box::new(NullLiteral { raw, span }))
            }
            AnyJsLiteralExpression::JsRegexLiteralExpression(_) => {
                // The pattern is between the first `/` and the last.
                let last_slash = text.rfind('/').unwrap_or(0).max(1);
                let start = span.start as usize;
                Expression::RegExp(Box::new(RegExpLiteral {
                    raw,
                    regex: RegExpValue {
                        pattern: Text::Source(Span::new(start + 1, start + last_slash)),
                        flags: Text::Source(Span::new(start + last_slash + 1, span.end as usize)),
                    },
                    span,
                }))
            }
            AnyJsLiteralExpression::JsBigintLiteralExpression(_) => {
                Expression::BigInt(Box::new(self.make_bigint_literal(&token)))
            }
        }
    }

    pub(super) fn make_number_literal(&self, token: &JsSyntaxToken) -> NumericLiteral {
        NumericLiteral {
            value: parse_js_number_with_single_rounding(token.text_trimmed()).unwrap_or(f64::NAN),
            raw: self.token_text(token),
            span: self.token_span(token),
        }
    }

    pub(super) fn make_bigint_literal(&self, token: &JsSyntaxToken) -> BigIntLiteral {
        let bigint = canonicalize_js_bigint_literal(token.text_trimmed())
            .map(|digits| digits.trim_end_matches('n').to_owned())
            .unwrap_or_default();
        BigIntLiteral {
            raw: self.token_text(token),
            bigint: Text::Owned(bigint),
            span: self.token_span(token),
        }
    }

    /// A template literal, or a tagged template when it has a tag.
    pub(super) fn convert_template_literal(&self, template: &JsTemplateExpression) -> Expression {
        let quasi = self.make_template_literal(template);
        match template.tag() {
            None => Expression::TemplateLiteral(Box::new(quasi)),
            Some(tag) => Expression::TaggedTemplate(Box::new(TaggedTemplateExpression {
                tag: self.convert_expression(&tag),
                type_arguments: template
                    .type_arguments()
                    .map(|arguments| self.convert_type_arguments(&arguments)),
                quasi,
                span: self.span(template.syntax()),
            })),
        }
    }

    /// The template literal from the `` ` `` to the end, without the tag.
    fn make_template_literal(&self, template: &JsTemplateExpression) -> TemplateLiteral {
        let template_span = self.span(template.syntax());
        let start = template
            .l_tick_token()
            .map_or(template_span.start, |token| self.token_span(&token).start);
        // The text before the first expression starts after the `` ` ``.
        let mut text_start = start as usize + 1;
        // The span of the text since the last expression, when it is not
        // empty. Biome can give it as more than one chunk.
        let mut text: Option<Span> = None;
        let mut quasis = Vec::new();
        let mut expressions = Vec::new();
        for element in template.elements() {
            match element {
                AnyJsTemplateElement::JsTemplateChunkElement(chunk) => {
                    let span = self.span(chunk.syntax());
                    text = Some(match text {
                        Some(text) => Span {
                            start: text.start,
                            end: span.end,
                        },
                        None => span,
                    });
                }
                AnyJsTemplateElement::JsTemplateElement(element) => {
                    let span = text.take().unwrap_or(Span::empty(text_start));
                    quasis.push(self.make_template_element(span, false));
                    expressions.push(self.convert_required_expression(
                        element.expression(),
                        element.syntax(),
                        1,
                    ));
                    text_start = self.span(element.syntax()).end as usize;
                }
            }
        }
        let span = text.unwrap_or(Span::empty(text_start));
        quasis.push(self.make_template_element(span, true));
        TemplateLiteral {
            quasis,
            expressions,
            span: Span {
                start,
                end: template_span.end,
            },
        }
    }

    /// The text of a template between its expressions, from its span
    /// without the delimiters.
    pub(super) fn make_template_element(&self, span: Span, tail: bool) -> TemplateElement {
        let text = &self.source[span.start as usize..span.end as usize];
        let raw = if text.contains('\r') {
            Text::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
        } else {
            Text::Source(span)
        };
        let cooked = if text.contains(['\\', '\r']) {
            cook_template(text).map(Text::Owned)
        } else {
            Some(Text::Source(span))
        };
        // typescript-estree's span takes in the `` ` `` or `}` before the
        // text, and the `${` or `` ` `` after it.
        let span = if self.is_ts {
            let end = span.end as usize + if tail { 1 } else { 2 };
            Span::new(
                (span.start as usize).saturating_sub(1),
                end.min(self.source.len()),
            )
        } else {
            span
        };
        TemplateElement {
            value: TemplateElementValue { raw, cooked },
            tail,
            span,
        }
    }

    /// A string literal from its token. The value is a slice of the file
    /// when it has no escapes.
    pub(super) fn make_string_literal(&self, token: &JsSyntaxToken) -> StringLiteral {
        let span = self.token_span(token);
        let text = token.text_trimmed();
        let inner = text
            .get(1..text.len().saturating_sub(1))
            .unwrap_or_default();
        let value = if inner.contains('\\') {
            Text::Owned(cook_string(inner))
        } else {
            Text::Source(Span::new(
                span.start as usize + 1,
                span.start as usize + 1 + inner.len(),
            ))
        };
        StringLiteral {
            value,
            raw: self.token_text(token),
            span,
        }
    }
}

/// The value of a string literal's text between its quotes, with escapes
/// decoded. An escape for half of a surrogate pair, which a Rust string
/// cannot hold, becomes U+FFFD.
pub(super) fn cook_string(inner: &str) -> String {
    decode_escapes(inner, EscapeRules::String).unwrap_or_default()
}

/// The cooked value of a template's text: escapes decoded and line endings
/// made `\n`. `None` when an escape is not valid, which a tagged template
/// allows.
fn cook_template(text: &str) -> Option<String> {
    decode_escapes(text, EscapeRules::Template)
}

/// Which escapes are valid.
#[derive(Clone, Copy, PartialEq, Eq)]
enum EscapeRules {
    /// A string allows legacy octal escapes such as `\101`, and `\8` and
    /// `\9` stand for the digit. An escape that is not valid, which Biome
    /// reports, becomes U+FFFD.
    String,
    /// A template has no octal escapes. An escape that is not valid makes
    /// the whole value `None`.
    Template,
}

/// Builds a decoded value. JavaScript strings are UTF-16, so the escapes of
/// a surrogate pair, such as `\ud83d\ude00`, give one character. A lone
/// surrogate becomes U+FFFD.
struct DecodedText {
    value: String,
    high_surrogate: Option<u32>,
}

impl DecodedText {
    fn push_char(&mut self, character: char) {
        self.flush_surrogate();
        self.value.push(character);
    }

    fn push_code_point(&mut self, code_point: u32) {
        if let Some(high) = self.high_surrogate.take() {
            if (0xdc00..0xe000).contains(&code_point) {
                let combined = 0x10000 + ((high - 0xd800) << 10) + (code_point - 0xdc00);
                self.value
                    .push(char::from_u32(combined).unwrap_or('\u{fffd}'));
                return;
            }
            self.value.push('\u{fffd}');
        }
        if (0xd800..0xdc00).contains(&code_point) {
            self.high_surrogate = Some(code_point);
            return;
        }
        self.value
            .push(char::from_u32(code_point).unwrap_or('\u{fffd}'));
    }

    fn flush_surrogate(&mut self) {
        if self.high_surrogate.take().is_some() {
            self.value.push('\u{fffd}');
        }
    }
}

fn decode_escapes(text: &str, rules: EscapeRules) -> Option<String> {
    let mut decoded = DecodedText {
        value: String::with_capacity(text.len()),
        high_surrogate: None,
    };
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if character == '\r' {
            // A line ending in a template is `\n`. A string cannot hold a
            // bare `\r`.
            if characters.peek() == Some(&'\n') {
                characters.next();
            }
            decoded.push_char('\n');
            continue;
        }
        if character != '\\' {
            decoded.push_char(character);
            continue;
        }
        let Some(escaped) = characters.next() else {
            break;
        };
        let code_point = match escaped {
            'n' => Some('\n' as u32),
            't' => Some('\t' as u32),
            'r' => Some('\r' as u32),
            'b' => Some(0x8),
            'f' => Some(0xc),
            'v' => Some(0xb),
            // A line continuation adds nothing.
            '\r' => {
                if characters.peek() == Some(&'\n') {
                    characters.next();
                }
                continue;
            }
            '\n' | '\u{2028}' | '\u{2029}' => continue,
            'x' => read_hex_digits(&mut characters, 2),
            'u' => read_unicode_escape(&mut characters),
            '0'..='9' if rules == EscapeRules::Template => {
                let is_digit_next = characters.peek().is_some_and(char::is_ascii_digit);
                (escaped == '0' && !is_digit_next).then_some(0)
            }
            '0'..='7' => Some(read_legacy_octal(escaped, &mut characters)),
            other => Some(other as u32),
        };
        match code_point {
            Some(code_point) => decoded.push_code_point(code_point),
            None if rules == EscapeRules::Template => return None,
            None => decoded.push_char('\u{fffd}'),
        }
    }
    decoded.flush_surrogate();
    Some(decoded.value)
}

type Characters<'a> = std::iter::Peekable<std::str::Chars<'a>>;

/// Reads exactly `count` hex digits, or gives `None`.
fn read_hex_digits(characters: &mut Characters, count: usize) -> Option<u32> {
    let mut value = 0;
    for _ in 0..count {
        let digit = characters.peek()?.to_digit(16)?;
        characters.next();
        value = value * 16 + digit;
    }
    Some(value)
}

/// Reads what follows `\u`: four hex digits, or hex digits in braces up to
/// U+10FFFF.
fn read_unicode_escape(characters: &mut Characters) -> Option<u32> {
    if characters.peek() != Some(&'{') {
        return read_hex_digits(characters, 4);
    }
    characters.next();
    let mut value: u32 = 0;
    let mut digit_count = 0;
    loop {
        let character = characters.next()?;
        if character == '}' {
            break;
        }
        value = value * 16 + character.to_digit(16)?;
        digit_count += 1;
        if value > 0x10ffff {
            return None;
        }
    }
    (digit_count > 0).then_some(value)
}

/// Reads a legacy octal escape after its first digit. It has up to three
/// digits, and a value up to 0o377.
fn read_legacy_octal(first: char, characters: &mut Characters) -> u32 {
    let mut value = first.to_digit(8).unwrap_or(0);
    let max_digits = if first <= '3' { 2 } else { 1 };
    for _ in 0..max_digits {
        match characters
            .peek()
            .and_then(|character| character.to_digit(8))
        {
            Some(digit) => {
                value = value * 8 + digit;
                characters.next();
            }
            None => break,
        }
    }
    value
}

#[cfg(test)]
mod tests {
    use biome_js_syntax::{AnyJsExpression, JsExpressionStatement};
    use biome_rowan::AstNode;

    use super::super::Converter;
    use super::{cook_string, cook_template};
    use crate::estree::nodes::*;
    use crate::estree::values::{Span, Text};
    use crate::gjs::{parse_file, FileKind};

    fn get_text<'a>(source: &'a str, text: &'a Text) -> &'a str {
        match text {
            Text::Source(span) => &source[span.start as usize..span.end as usize],
            Text::Owned(text) => text,
        }
    }

    /// Converts the expression of each expression statement in `source`.
    fn convert_statements(source: &str, file_kind: FileKind) -> Vec<Expression> {
        let file = parse_file(source, file_kind);
        let converter = Converter {
            file: &file,
            source,
            is_ts: file_kind == FileKind::Gts,
            file_lines: std::cell::OnceCell::new(),
        };
        file.root
            .syntax()
            .descendants()
            .filter_map(JsExpressionStatement::cast)
            .filter_map(|statement| statement.expression().ok())
            .map(|expression: AnyJsExpression| converter.convert_expression(&expression))
            .collect()
    }

    #[test]
    fn decodes_escapes() {
        assert_eq!(cook_string(r"a\nb\t\x41B\u{43}"), "a\nb\tABC");
        assert_eq!(cook_string(r"😀"), "\u{1f600}");
        assert_eq!(cook_string("a\\\nb"), "ab");
        assert_eq!(cook_string("a\\\r\nb"), "ab");
        assert_eq!(cook_string(r"\101\0\'"), "A\0'");
        assert_eq!(cook_string(r"\08\8\9"), "\08\u{38}9");
        assert_eq!(cook_string(r"\ud800"), "\u{fffd}");
        assert_eq!(cook_string(r"😀"), "\u{1f600}");
        assert_eq!(cook_string(r"\u{d83d}\u{de00}"), "\u{1f600}");
        assert_eq!(cook_string(r"\ud83dx"), "\u{fffd}x");
    }

    #[test]
    fn decodes_template_escapes() {
        assert_eq!(
            cook_template(r"a\nb\x41B\u{43}").as_deref(),
            Some("a\nbABC")
        );
        assert_eq!(cook_template(r"\0").as_deref(), Some("\0"));
        assert_eq!(cook_template("a\r\nb\rc").as_deref(), Some("a\nb\nc"));
        assert_eq!(cook_template("\\\r\n").as_deref(), Some(""));
        assert_eq!(cook_template(r"\`\$\{").as_deref(), Some("`${"));
        // Escapes that only a tagged template allows.
        for text in [
            r"\x",
            r"\x4",
            r"\u",
            r"\u{}",
            r"\u{110000}",
            r"\01",
            r"\1",
            r"\8",
        ] {
            assert_eq!(cook_template(text), None, "{text}");
        }
    }

    #[test]
    fn converts_template_literals() {
        let source = "`a${b}c\\n${d}`;";
        let [Expression::TemplateLiteral(template)] =
            &convert_statements(source, FileKind::Gjs)[..]
        else {
            panic!("expected a template literal");
        };
        assert_eq!(template.span, Span::new(0, 14));
        assert_eq!(template.expressions.len(), 2);
        let quasis: Vec<(&str, Option<&str>, bool, Span)> = template
            .quasis
            .iter()
            .map(|quasi| {
                (
                    get_text(source, &quasi.value.raw),
                    quasi
                        .value
                        .cooked
                        .as_ref()
                        .map(|cooked| get_text(source, cooked)),
                    quasi.tail,
                    quasi.span,
                )
            })
            .collect();
        assert_eq!(
            quasis,
            vec![
                ("a", Some("a"), false, Span::new(1, 2)),
                ("c\\n", Some("c\n"), false, Span::new(6, 9)),
                ("", Some(""), true, Span::new(13, 13)),
            ]
        );
    }

    #[test]
    fn widens_template_elements_in_typescript() {
        let source = "`a${b}`; `${c}`;";
        let expressions = convert_statements(source, FileKind::Gts);
        let spans: Vec<Vec<Span>> = expressions
            .iter()
            .map(|expression| match expression {
                Expression::TemplateLiteral(template) => {
                    template.quasis.iter().map(|quasi| quasi.span).collect()
                }
                other => panic!("expected a template literal, got {other:?}"),
            })
            .collect();
        assert_eq!(
            spans,
            vec![
                vec![Span::new(0, 4), Span::new(5, 7)],
                vec![Span::new(9, 12), Span::new(13, 15)],
            ]
        );
    }

    #[test]
    fn normalises_line_endings_in_raw_text() {
        let source = "`a\r\nb\rc`;";
        let [Expression::TemplateLiteral(template)] =
            &convert_statements(source, FileKind::Gjs)[..]
        else {
            panic!("expected a template literal");
        };
        let value = &template.quasis[0].value;
        assert_eq!(get_text(source, &value.raw), "a\nb\nc");
        assert_eq!(
            value.cooked.as_ref().map(|cooked| get_text(source, cooked)),
            Some("a\nb\nc")
        );
        assert_eq!(template.quasis[0].span, Span::new(1, 7));
    }

    #[test]
    fn converts_tagged_templates() {
        let source = "html`\\unicode`; f<T>`x`;";
        let expressions = convert_statements(source, FileKind::Gts);
        let Expression::TaggedTemplate(tagged) = &expressions[0] else {
            panic!("expected a tagged template");
        };
        assert_eq!(tagged.span, Span::new(0, 14));
        assert_eq!(tagged.quasi.span, Span::new(4, 14));
        assert!(tagged.type_arguments.is_none());
        let value = &tagged.quasi.quasis[0].value;
        assert_eq!(get_text(source, &value.raw), "\\unicode");
        assert_eq!(value.cooked, None);
        let Expression::TaggedTemplate(tagged) = &expressions[1] else {
            panic!("expected a tagged template");
        };
        assert!(tagged.type_arguments.is_some());
    }

    #[test]
    fn converts_number_values() {
        let source = "0b101; 0o17; 017; 08; 0x1F; 1e3; .5; 5.; 1_000.5e-3; 0.1;";
        let values: Vec<f64> = convert_statements(source, FileKind::Gjs)
            .iter()
            .map(|expression| match expression {
                Expression::Numeric(number) => number.value,
                other => panic!("expected a number, got {other:?}"),
            })
            .collect();
        assert_eq!(
            values,
            vec![5.0, 15.0, 15.0, 8.0, 31.0, 1000.0, 0.5, 5.0, 1.0005, 0.1]
        );
    }

    #[test]
    fn converts_bigint_values() {
        let source = "1_000n; 0x1Fn; 0b11n; 0n;";
        let values: Vec<String> = convert_statements(source, FileKind::Gjs)
            .iter()
            .map(|expression| match expression {
                Expression::BigInt(bigint) => get_text(source, &bigint.bigint).to_owned(),
                other => panic!("expected a BigInt, got {other:?}"),
            })
            .collect();
        assert_eq!(values, vec!["1000", "31", "3", "0"]);
    }

    #[test]
    fn converts_strings_and_regular_expressions() {
        // A string at the start would be a directive.
        let source = r#"0; 'a\'b'; "c"; /a[/]b/gi; /x/;"#;
        let expressions = convert_statements(source, FileKind::Gjs);
        let Expression::String(escaped) = &expressions[1] else {
            panic!("expected a string");
        };
        assert_eq!(get_text(source, &escaped.value), "a'b");
        let Expression::String(plain) = &expressions[2] else {
            panic!("expected a string");
        };
        assert_eq!(plain.value, Text::Source(Span::new(12, 13)));
        let patterns: Vec<(&str, &str)> = expressions[3..]
            .iter()
            .map(|expression| match expression {
                Expression::RegExp(regex) => (
                    get_text(source, &regex.regex.pattern),
                    get_text(source, &regex.regex.flags),
                ),
                other => panic!("expected a regular expression, got {other:?}"),
            })
            .collect();
        assert_eq!(patterns, vec![("a[/]b", "gi"), ("x", "")]);
    }
}
