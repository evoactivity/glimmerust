//! Literals.

use biome_js_syntax::numbers::{
    canonicalize_js_bigint_literal, parse_js_number_with_single_rounding,
};
use biome_js_syntax::{AnyJsLiteralExpression, JsSyntaxToken, JsTemplateExpression};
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
        Expression::Unconverted(self.unconverted(template.syntax()))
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
    let mut value = String::with_capacity(inner.len());
    let mut characters = inner.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '\\' {
            value.push(character);
            continue;
        }
        let Some(escaped) = characters.next() else {
            break;
        };
        match escaped {
            'n' => value.push('\n'),
            't' => value.push('\t'),
            'r' => value.push('\r'),
            'b' => value.push('\u{8}'),
            'f' => value.push('\u{c}'),
            'v' => value.push('\u{b}'),
            // A line continuation adds nothing.
            '\r' => {
                if characters.peek() == Some(&'\n') {
                    characters.next();
                }
            }
            '\n' | '\u{2028}' | '\u{2029}' => {}
            'x' => {
                let digits: String = characters.by_ref().take(2).collect();
                push_code_point(&mut value, u32::from_str_radix(&digits, 16).ok());
            }
            'u' => {
                let code_point = if characters.peek() == Some(&'{') {
                    characters.next();
                    let digits: String = characters.by_ref().take_while(|c| *c != '}').collect();
                    u32::from_str_radix(&digits, 16).ok()
                } else {
                    let digits: String = characters.by_ref().take(4).collect();
                    let first = u32::from_str_radix(&digits, 16).ok();
                    combine_surrogates(first, &mut characters)
                };
                push_code_point(&mut value, code_point);
            }
            '0'..='7' => {
                // A legacy octal escape has up to three digits, and a value
                // up to 0o377.
                let mut code = escaped.to_digit(8).unwrap_or(0);
                let max_digits = if escaped <= '3' { 2 } else { 1 };
                for _ in 0..max_digits {
                    match characters.peek().and_then(|c| c.to_digit(8)) {
                        Some(digit) => {
                            code = code * 8 + digit;
                            characters.next();
                        }
                        None => break,
                    }
                }
                push_code_point(&mut value, Some(code));
            }
            other => value.push(other),
        }
    }
    value
}

/// Joins a `\uXXXX` high surrogate with a `\uXXXX` low surrogate after it.
fn combine_surrogates(
    first: Option<u32>,
    characters: &mut std::iter::Peekable<std::str::Chars>,
) -> Option<u32> {
    let high = first?;
    if !(0xd800..0xdc00).contains(&high) {
        return Some(high);
    }
    let rest = characters.clone().take(6).collect::<String>();
    let low = rest
        .strip_prefix("\\u")
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .filter(|low| (0xdc00..0xe000).contains(low));
    match low {
        Some(low) => {
            for _ in 0..6 {
                characters.next();
            }
            Some(0x10000 + ((high - 0xd800) << 10) + (low - 0xdc00))
        }
        None => Some(high),
    }
}

fn push_code_point(value: &mut String, code_point: Option<u32>) {
    value.push(code_point.and_then(char::from_u32).unwrap_or('\u{fffd}'));
}

#[cfg(test)]
mod tests {
    use super::cook_string;

    #[test]
    fn decodes_escapes() {
        assert_eq!(cook_string(r"a\nb\t\x41B\u{43}"), "a\nb\tABC");
        assert_eq!(cook_string(r"😀"), "\u{1f600}");
        assert_eq!(cook_string("a\\\nb"), "ab");
        assert_eq!(cook_string(r"\101\0\'"), "A\0'");
        assert_eq!(cook_string(r"\ud800"), "\u{fffd}");
    }
}
