//! Tests for `glimmerust::html`, ported from `tests/tokenizer-tests.ts` in
//! `simple-html-tokenizer` 1.0.0.

use std::convert::Infallible;

use glimmerust::html::*;
use glimmerust::source::{Location, Position};

fn tokens(input: &str) -> Vec<Token> {
    tokenize(input, TokenizeOptions::default()).unwrap()
}

fn tokens_with(input: &str, mode: Mode, loc: bool) -> Vec<Token> {
    tokenize(input, TokenizeOptions { mode, loc }).unwrap()
}

fn chars(text: &str) -> Token {
    Token::new(TokenKind::Chars { chars: text.into() })
}

fn comment(text: &str) -> Token {
    Token::new(TokenKind::Comment { chars: text.into() })
}

fn start_tag(name: &str) -> Token {
    start_tag_with(name, &[], false)
}

fn start_tag_with(name: &str, attributes: &[(&str, &str, bool)], self_closing: bool) -> Token {
    let attributes = attributes
        .iter()
        .map(|(name, value, quoted)| Attribute {
            name: (*name).into(),
            value: (*value).into(),
            quoted: *quoted,
        })
        .collect();
    Token::new(TokenKind::StartTag {
        tag_name: name.into(),
        attributes,
        self_closing,
    })
}

fn end_tag(name: &str) -> Token {
    Token::new(TokenKind::EndTag {
        tag_name: name.into(),
    })
}

fn doctype(public_identifier: Option<&str>, system_identifier: Option<&str>) -> Token {
    Token::new(TokenKind::Doctype {
        name: "html".into(),
        public_identifier: public_identifier.map(Into::into),
        system_identifier: system_identifier.map(Into::into),
    })
}

fn loc_info(
    mut token: Token,
    start_line: usize,
    start_column: usize,
    end_line: usize,
    end_column: usize,
) -> Token {
    token.loc = Some(Location {
        start: Position {
            line: start_line,
            column: start_column,
        },
        end: Position {
            line: end_line,
            column: end_column,
        },
    });
    token
}

fn with_syntax_error(message: &str, mut token: Token) -> Token {
    token.syntax_error = Some(message.into());
    token
}

/// Records each callback, for the delegate test.
#[derive(Default)]
struct Steps(Vec<String>);

impl Steps {
    fn push(&mut self, step: &str) -> Result<(), Infallible> {
        self.0.push(step.into());
        Ok(())
    }

    fn push_text(&mut self, step: &str, text: &str) -> Result<(), Infallible> {
        self.0.push(format!("{step} {text}"));
        Ok(())
    }
}

// The doctype callbacks are left to their defaults.
impl TokenizerDelegate for Steps {
    type Error = Infallible;

    fn reset(&mut self) {
        self.0.push("reset".into());
    }
    fn begin_data(&mut self, _: &mut EventedTokenizer) -> Result<(), Infallible> {
        self.push("beginData")
    }
    fn append_to_data(&mut self, _: &mut EventedTokenizer, text: &str) -> Result<(), Infallible> {
        self.push_text("appendToData", text)
    }
    fn finish_data(&mut self, _: &mut EventedTokenizer) -> Result<(), Infallible> {
        self.push("finishData")
    }
    fn begin_comment(&mut self, _: &mut EventedTokenizer) -> Result<(), Infallible> {
        self.push("beginComment")
    }
    fn append_to_comment_data(
        &mut self,
        _: &mut EventedTokenizer,
        text: &str,
    ) -> Result<(), Infallible> {
        self.push_text("appendToCommentData", text)
    }
    fn finish_comment(&mut self, _: &mut EventedTokenizer) -> Result<(), Infallible> {
        self.push("finishComment")
    }
    fn tag_open(&mut self, _: &mut EventedTokenizer) -> Result<(), Infallible> {
        self.push("tagOpen")
    }
    fn begin_start_tag(&mut self, _: &mut EventedTokenizer) -> Result<(), Infallible> {
        self.push("beginStartTag")
    }
    fn begin_end_tag(&mut self, _: &mut EventedTokenizer) -> Result<(), Infallible> {
        self.push("beginEndTag")
    }
    fn append_to_tag_name(
        &mut self,
        _: &mut EventedTokenizer,
        text: &str,
    ) -> Result<(), Infallible> {
        self.push_text("appendToTagName", text)
    }
    fn mark_tag_as_self_closing(&mut self, _: &mut EventedTokenizer) -> Result<(), Infallible> {
        self.push("markTagAsSelfClosing")
    }
    fn finish_tag(&mut self, _: &mut EventedTokenizer) -> Result<(), Infallible> {
        self.push("finishTag")
    }
    fn begin_attribute(&mut self, _: &mut EventedTokenizer) -> Result<(), Infallible> {
        self.push("beginAttribute")
    }
    fn append_to_attribute_name(
        &mut self,
        _: &mut EventedTokenizer,
        text: &str,
    ) -> Result<(), Infallible> {
        self.push_text("appendToAttributeName", text)
    }
    fn begin_attribute_value(
        &mut self,
        _: &mut EventedTokenizer,
        quoted: bool,
    ) -> Result<(), Infallible> {
        self.push_text("beginAttributeValue", &quoted.to_string())
    }
    fn append_to_attribute_value(
        &mut self,
        _: &mut EventedTokenizer,
        text: &str,
    ) -> Result<(), Infallible> {
        self.push_text("appendToAttributeValue", text)
    }
    fn finish_attribute_value(&mut self, _: &mut EventedTokenizer) -> Result<(), Infallible> {
        self.push("finishAttributeValue")
    }
    fn report_syntax_error(
        &mut self,
        _: &mut EventedTokenizer,
        message: &str,
    ) -> Result<(), Infallible> {
        self.push_text("reportSyntaxError", message)
    }
}

#[test]
fn does_not_fail_if_delegate_does_not_include_doctype_methods() {
    let mut steps = Steps::default();
    let mut tokenizer = EventedTokenizer::new(EntityParser::NumericOnly, Mode::Precompile);
    tokenizer
        .tokenize(
            "\n<!-- comment here --><!DOCTYPE HTML PUBLIC \"-//W3C//DTD HTML 4.01//EN\" \"http://www.w3.org/TR/html4/strict.dtd\">\n<!-- comment here -->",
            &mut steps,
        )
        .unwrap();
    let comment: Vec<String> = " comment here "
        .chars()
        .map(|c| format!("appendToCommentData {c}"))
        .collect();
    // Upstream also calls `reset` when the tokenizer is made, so it has two.
    let mut expected = vec![
        "reset",
        "beginData",
        "appendToData \n",
        "finishData",
        "tagOpen",
        "beginComment",
    ]
    .into_iter()
    .map(String::from)
    .collect::<Vec<_>>();
    expected.extend(comment.iter().cloned());
    expected.extend(
        [
            "finishComment",
            "tagOpen",
            "beginData",
            "appendToData \n",
            "finishData",
            "tagOpen",
            "beginComment",
        ]
        .map(String::from),
    );
    expected.extend(comment.iter().cloned());
    expected.push("finishComment".into());
    assert_eq!(steps.0, expected);
}

#[test]
fn doctypes() {
    assert_eq!(
        tokens("<!DOCTYPE HTML PUBLIC \"-//W3C//DTD HTML 4.01//EN\" \"http://www.w3.org/TR/html4/strict.dtd\">"),
        [doctype(Some("-//W3C//DTD HTML 4.01//EN"), Some("http://www.w3.org/TR/html4/strict.dtd"))],
        "Standard HTML 4.01 Strict doctype"
    );
    assert_eq!(
        tokens("<!DOCTYPE html><html><body></body></html>"),
        [
            doctype(None, None),
            start_tag("html"),
            start_tag("body"),
            end_tag("body"),
            end_tag("html")
        ],
        "DOCTYPE is included in tokens"
    );
    assert_eq!(
        tokens("<!-- comment --><!DOCTYPE html>"),
        [comment(" comment "), doctype(None, None)],
        "DOCTYPE after comments is valid"
    );
    assert_eq!(
        tokens("<!-- comment --><!DOCTYPE html PUBLIC >"),
        [comment(" comment "), doctype(None, None)],
        "DOCTYPE after comments is valid"
    );
}

#[test]
fn simple_content() {
    assert_eq!(tokens("hello"), [chars("hello")]);
}

#[test]
fn a_simple_tag() {
    assert_eq!(tokens("<div>"), [start_tag("div")]);
}

#[test]
fn a_simple_tag_with_leading_non_alpha_chars() {
    for name in [
        "_div", "$div", ":div", "@div", "üdiv", "€div", "div😀", "di😀v",
    ] {
        assert_eq!(tokens(&format!("<{name}>")), [start_tag(name)]);
    }
}

#[test]
fn a_simple_tag_with_trailing_spaces() {
    assert_eq!(tokens("<div   \t\n>"), [start_tag("div")]);
}

#[test]
fn a_simple_closing_tag() {
    assert_eq!(tokens("</div>"), [end_tag("div")]);
}

#[test]
fn a_simple_closing_tag_with_leading_non_alpha_chars() {
    for name in [
        "_div", "$div", ":div", "@div", "üdiv", "€div", "di😀v", "div😀",
    ] {
        assert_eq!(tokens(&format!("</{name}>")), [end_tag(name)]);
    }
}

#[test]
fn a_simple_closing_tag_with_trailing_spaces() {
    assert_eq!(tokens("</div   \t\n>"), [end_tag("div")]);
}

#[test]
fn a_pair_of_hyphenated_tags() {
    assert_eq!(
        tokens("<x-foo></x-foo>"),
        [start_tag("x-foo"), end_tag("x-foo")]
    );
}

/// An attribute as upstream writes it: name, value and whether it is quoted.
type AttributeCase<'a> = (&'a str, &'a str, bool);

#[test]
fn attributes() {
    let cases: &[(&str, &[AttributeCase])] = &[
        ("<div id='foo'>", &[("id", "foo", true)]),
        ("<div id=\"foo\">", &[("id", "foo", true)]),
        ("<div id=\"\">", &[("id", "", true)]),
        ("<div id=foo>", &[("id", "foo", false)]),
        ("<div foo bar>", &[("foo", "", false), ("bar", "", false)]),
        (
            "<div id=foo class=\"bar baz\" href='bat'>",
            &[
                ("id", "foo", false),
                ("class", "bar baz", true),
                ("href", "bat", true),
            ],
        ),
        ("<svg viewBox=\"0 0 0 0\">", &[("viewBox", "0 0 0 0", true)]),
    ];
    for (input, attributes) in cases {
        let name = if input.starts_with("<svg") {
            "svg"
        } else {
            "div"
        };
        assert_eq!(
            tokens(input),
            [start_tag_with(name, attributes, false)],
            "{input}"
        );
    }
}

#[test]
fn missing_attribute_name() {
    assert_eq!(
        tokens("<div =foo>"),
        [with_syntax_error(
            "attribute name cannot start with equals sign",
            start_tag_with("div", &[("=foo", "", false)], false)
        )]
    );
}

#[test]
fn invalid_character_in_attribute_name() {
    assert_eq!(
        tokens("<div \">"),
        [with_syntax_error(
            "\" is not a valid character within attribute names",
            start_tag_with("div", &[("\"", "", false)], false)
        )]
    );
}

#[test]
fn a_tag_with_capitalization_in_the_tag() {
    assert_eq!(tokens("<linearGradient>"), [start_tag("linearGradient")]);
}

#[test]
fn self_closing_tags() {
    assert_eq!(tokens("<img />"), [start_tag_with("img", &[], true)]);
    assert_eq!(
        tokens("<input disabled />"),
        [start_tag_with("input", &[("disabled", "", false)], true)]
    );
    assert_eq!(
        tokens("<input disabled/>"),
        [start_tag_with("input", &[("disabled", "", false)], true)]
    );
    assert_eq!(
        tokens("<input data-foo=bar/>"),
        [start_tag_with("input", &[("data-foo", "bar", false)], true)]
    );
}

#[test]
fn a_tag_with_a_slash_in_the_middle() {
    assert_eq!(
        tokens("<img / src=\"foo.png\">"),
        [start_tag_with("img", &[("src", "foo.png", true)], false)]
    );
}

#[test]
fn an_opening_and_closing_tag_with_some_content() {
    assert_eq!(
        tokens("<div id='foo' class='{{bar}} baz'>Some content</div>"),
        [
            start_tag_with(
                "div",
                &[("id", "foo", true), ("class", "{{bar}} baz", true)],
                false
            ),
            chars("Some content"),
            end_tag("div"),
        ]
    );
}

#[test]
fn comments() {
    assert_eq!(tokens("<!-- hello -->"), [comment(" hello ")]);
    assert_eq!(
        tokens("<!-->"),
        [comment("")],
        "A (buggy) comment with no ending --"
    );
    assert_eq!(tokens("<!---->"), [comment("")]);
    assert_eq!(
        tokens("<!-- A perfectly legal - appears -->"),
        [comment(" A perfectly legal - appears ")]
    );
    assert_eq!(
        tokens("<!-- A questionable -- appears -->"),
        [comment(" A questionable -- appears ")]
    );
}

#[test]
fn character_references_are_expanded() {
    assert_eq!(
        tokens("&quot;Foo &amp; Bar&quot; &lt; &#60;&#x3c; &#x3C; &LT; &NotGreaterFullEqual; &Borksnorlax; &nleqq;"),
        [chars("\"Foo & Bar\" < << < < ≧̸ &Borksnorlax; ≦̸")]
    );
    assert_eq!(
        tokens("<div title='&quot;Foo &amp; Bar&quot; &blk12; &lt; &#60;&#x3c; &#x3C; &LT; &NotGreaterFullEqual; &Borksnorlax; &nleqq;'>"),
        [start_tag_with("div", &[("title", "\"Foo & Bar\" ▒ < << < < ≧̸ &Borksnorlax; ≦̸", true)], false)]
    );
}

#[test]
fn numeric_character_references() {
    let cases = [
        ("&#65;", "A", "decimal BMP code point"),
        ("&#x41;", "A", "hex BMP code point"),
        ("&#X41;", "A", "uppercase X hex prefix"),
        ("&#128512;", "\u{1F600}", "decimal astral code point"),
        ("&#x1F600;", "\u{1F600}", "hex astral code point"),
        ("&#x10000;", "\u{10000}", "minimum astral code point"),
        ("&#x10FFFF;", "\u{10FFFF}", "maximum code point"),
        ("&#0;", "\u{FFFD}", "NUL is replaced"),
        ("&#xD800;", "\u{FFFD}", "lone high surrogate is replaced"),
        ("&#xDFFF;", "\u{FFFD}", "lone low surrogate is replaced"),
        (
            "&#x110000;",
            "\u{FFFD}",
            "code point beyond Unicode range is replaced",
        ),
        (
            "&#x110041;",
            "\u{FFFD}",
            "out-of-range code point does not wrap",
        ),
        (
            "&#99999999999999999999;",
            "\u{FFFD}",
            "absurdly large code point is replaced",
        ),
        ("&#128;", "\u{20AC}", "C1 0x80 is remapped to euro sign"),
        (
            "&#146;",
            "\u{2019}",
            "C1 0x92 is remapped to right single quote",
        ),
        ("&#150;", "\u{2013}", "C1 0x96 is remapped to en dash"),
        ("&#x9F;", "\u{0178}", "C1 0x9F is remapped"),
        (
            "&#x81;",
            "\u{0081}",
            "C1 code point without a Windows-1252 mapping is kept",
        ),
        ("&#x7F;", "\u{007F}", "DEL is kept"),
    ];
    for (source, expected, description) in cases {
        assert_eq!(tokens(source), [chars(expected)], "in text: {description}");
        assert_eq!(
            tokens(&format!("<div title=\"{source}\">")),
            [start_tag_with("div", &[("title", expected, true)], false)],
            "in attribute: {description}"
        );
    }
}

#[test]
fn numeric_character_references_mix_with_surrounding_text() {
    assert_eq!(
        tokens("Don&#146;t miss the 9&#150;5 shift &#x1F600;"),
        [chars("Don\u{2019}t miss the 9\u{2013}5 shift \u{1F600}")]
    );
}

#[test]
fn a_newline_after_pre_or_textarea_is_stripped() {
    assert_eq!(
        tokens("<pre>\nhello</pre>"),
        [start_tag("pre"), chars("hello"), end_tag("pre")]
    );
    assert_eq!(
        tokens("\n<pre>\nhello</pre>\n"),
        [
            chars("\n"),
            start_tag("pre"),
            chars("hello"),
            end_tag("pre"),
            chars("\n")
        ]
    );
    assert_eq!(
        tokens("<PRE>\nhello</PRE>"),
        [start_tag("PRE"), chars("hello"), end_tag("PRE")]
    );
    assert_eq!(
        tokens("<textarea>\nhello</textarea>"),
        [start_tag("textarea"), chars("hello"), end_tag("textarea")]
    );
}

#[test]
fn codemod_keeps_the_newline_after_pre_or_textarea() {
    let codemod = |input| tokens_with(input, Mode::Codemod, false);
    assert_eq!(
        codemod("<pre>\nhello</pre>"),
        [start_tag("pre"), chars("\nhello"), end_tag("pre")]
    );
    assert_eq!(
        codemod("\n<pre>\nhello</pre>\n"),
        [
            chars("\n"),
            start_tag("pre"),
            chars("\nhello"),
            end_tag("pre"),
            chars("\n")
        ]
    );
    assert_eq!(
        codemod("<PRE>\nhello</PRE>"),
        [start_tag("PRE"), chars("\nhello"), end_tag("PRE")]
    );
    assert_eq!(
        codemod("<textarea>\nhello</textarea>"),
        [start_tag("textarea"), chars("\nhello"), end_tag("textarea")]
    );
}

#[test]
fn the_title_element_content_is_always_text() {
    assert_eq!(
        tokens("<title>&quot;hey <b>there</b><!-- comment --></title>"),
        [
            start_tag("title"),
            chars("\"hey <b>there</b><!-- comment -->"),
            end_tag("title")
        ]
    );
    // https://github.com/emberjs/ember.js/issues/18530
    assert_eq!(
        tokens("<Title><!-- hello --></Title>"),
        [start_tag("Title"), comment(" hello "), end_tag("Title")]
    );
}

#[test]
fn the_style_and_script_element_content_is_always_text() {
    assert_eq!(
        tokens("<style>&quot;hey <b>there</b><!-- comment --></style>"),
        [
            start_tag("style"),
            chars("&quot;hey <b>there</b><!-- comment -->"),
            end_tag("style")
        ]
    );
    assert_eq!(
        tokens("<script>&quot;hey <b>there</b><!-- comment --></script>"),
        [
            start_tag("script"),
            chars("&quot;hey <b>there</b><!-- comment -->"),
            end_tag("script")
        ]
    );
    assert_eq!(
        tokens("<script><!-- comment --></script> <script>second</script>"),
        [
            start_tag("script"),
            chars("<!-- comment -->"),
            end_tag("script"),
            chars(" "),
            start_tag("script"),
            chars("second"),
            end_tag("script"),
        ]
    );
}

#[test]
fn an_emberish_named_arg_invocation() {
    assert_eq!(
        tokens("<@foo></@foo>"),
        [start_tag("@foo"), end_tag("@foo")]
    );
}

#[test]
fn parsing_scripts_out_of_a_complex_html_document() {
    let input = "<!DOCTYPE html><html><head><script src=\"/foo.js\"></script><script src=\"/bar.js\"></script><script src=\"/baz.js\"></script></head></html>";
    let script = |src| start_tag_with("script", &[("src", src, true)], false);
    assert_eq!(
        tokens(input),
        [
            doctype(None, None),
            start_tag("html"),
            start_tag("head"),
            script("/foo.js"),
            end_tag("script"),
            script("/bar.js"),
            end_tag("script"),
            script("/baz.js"),
            end_tag("script"),
            end_tag("head"),
            end_tag("html"),
        ]
    );
}

#[test]
fn carriage_returns_are_replaced_with_line_feeds() {
    assert_eq!(tokens("\r\r\n\r\r\n\n"), [chars("\n\n\n\n\n")]);
}

mod location_info {
    use super::*;

    fn located(input: &str) -> Vec<Token> {
        tokens_with(input, Mode::Precompile, true)
    }

    #[test]
    fn lines_are_counted_correctly() {
        assert_eq!(
            located("\r\r\n\r\r\n\n"),
            [loc_info(super::chars("\n\n\n\n\n"), 1, 0, 6, 0)]
        );
    }

    #[test]
    fn chars() {
        assert_eq!(
            located("Chars"),
            [loc_info(super::chars("Chars"), 1, 0, 1, 5)]
        );
    }

    #[test]
    fn chars_start_tag_chars() {
        assert_eq!(
            located("Chars<div>Chars"),
            [
                loc_info(super::chars("Chars"), 1, 0, 1, 5),
                loc_info(start_tag("div"), 1, 5, 1, 10),
                loc_info(super::chars("Chars"), 1, 10, 1, 15),
            ]
        );
    }

    #[test]
    fn start_tag_start_tag() {
        assert_eq!(
            located("<div><div>"),
            [
                loc_info(start_tag("div"), 1, 0, 1, 5),
                loc_info(start_tag("div"), 1, 5, 1, 10)
            ]
        );
    }

    #[test]
    fn html_char_ref_start_tag() {
        assert_eq!(
            located("&gt;<div>"),
            [
                loc_info(super::chars(">"), 1, 0, 1, 4),
                loc_info(start_tag("div"), 1, 4, 1, 9)
            ]
        );
    }

    #[test]
    fn chars_start_tag_chars_start_tag() {
        assert_eq!(
            located("Chars\n<div>Chars\n<div>"),
            [
                loc_info(super::chars("Chars\n"), 1, 0, 2, 0),
                loc_info(start_tag("div"), 2, 0, 2, 5),
                loc_info(super::chars("Chars\n"), 2, 5, 3, 0),
                loc_info(start_tag("div"), 3, 0, 3, 5),
            ]
        );
    }

    #[test]
    fn comment_start_tag_chars_end_tag() {
        assert_eq!(
            located("<!-- multline\ncomment --><div foo=bar>Chars\n</div>"),
            [
                loc_info(comment(" multline\ncomment "), 1, 0, 2, 11),
                loc_info(
                    start_tag_with("div", &[("foo", "bar", false)], false),
                    2,
                    11,
                    2,
                    24
                ),
                loc_info(super::chars("Chars\n"), 2, 24, 3, 0),
                loc_info(end_tag("div"), 3, 0, 3, 6),
            ]
        );
    }
}

/// Behaviour of `simple-html-tokenizer` that its own tests do not cover,
/// checked against it while porting.
mod details {
    use super::*;

    #[test]
    fn columns_count_utf16_code_units() {
        assert_eq!(located_end("😀"), Position { line: 1, column: 2 });
    }

    fn located_end(input: &str) -> Position {
        tokens_with(input, Mode::Precompile, true)[0]
            .loc
            .unwrap()
            .end
    }

    #[test]
    fn end_tags_cannot_have_attributes_or_close_themselves() {
        for input in ["</div foo>", "</div/>"] {
            let error = tokenize(input, TokenizeOptions::default()).unwrap_err();
            assert_eq!(
                error.to_string(),
                "token type was unexpectedly EndTag",
                "{input}"
            );
        }
    }

    #[test]
    fn codemod_entity_parser_decodes_nothing() {
        let mut tokenizer = Tokenizer::new(EntityParser::None, TokenizeOptions::default());
        assert_eq!(
            tokenizer.tokenize("&amp;&#60;").unwrap(),
            [chars("&amp;&#60;")]
        );
    }

    #[test]
    fn a_reference_needs_a_semicolon() {
        assert_eq!(tokens("&amp &amp"), [chars("&amp &amp")]);
    }

    #[test]
    fn the_doctype_keyword_is_case_insensitive() {
        assert_eq!(tokens("<!doctype HTML>"), [doctype(None, None)]);
    }
}

/// Bugs in `simple-html-tokenizer` that this port fixes, following the HTML
/// standard. Reported in https://github.com/emberjs/simple-html-tokenizer/pull/127
/// to https://github.com/emberjs/simple-html-tokenizer/pull/131.
mod upstream_fixes {
    use super::*;

    #[test]
    fn the_character_after_a_comment_start_dash_is_kept() {
        assert_eq!(tokens("<!---x-->"), [comment("-x")]);
        assert_eq!(tokens("<!--- x -->"), [comment("- x ")]);
    }

    /// The names that a JavaScript object inherits from `Object.prototype`.
    const OBJECT_PROTOTYPE_NAMES: [&str; 7] = [
        "constructor",
        "hasOwnProperty",
        "isPrototypeOf",
        "propertyIsEnumerable",
        "toLocaleString",
        "toString",
        "valueOf",
    ];

    #[test]
    fn object_prototype_names_are_not_character_references() {
        for name in OBJECT_PROTOTYPE_NAMES {
            let reference = format!("&{name};");
            assert_eq!(
                tokens(&format!("a{reference}b")),
                [chars(&format!("a{reference}b"))],
                "in text: {name}"
            );
            assert_eq!(
                tokens(&format!("<div title=\"{reference}\">")),
                [start_tag_with("div", &[("title", &reference, true)], false)],
                "in attribute: {name}"
            );
        }
    }

    #[test]
    fn the_numeric_only_parser_decodes_no_names() {
        let mut tokenizer = Tokenizer::new(EntityParser::NumericOnly, TokenizeOptions::default());
        for name in OBJECT_PROTOTYPE_NAMES {
            let input = format!("&amp;&{name};&#60;");
            assert_eq!(
                tokenizer.tokenize(&input).unwrap(),
                [chars(&format!("&amp;&{name};<"))],
                "{name}"
            );
        }
    }

    #[test]
    fn a_system_identifier_without_a_public_identifier() {
        assert_eq!(
            tokens("<!DOCTYPE html SYSTEM \"about:legacy-compat\">"),
            [doctype(None, Some("about:legacy-compat"))]
        );
        assert_eq!(
            tokens("<!DOCTYPE html system  'about:legacy-compat'>"),
            [doctype(None, Some("about:legacy-compat"))]
        );
        assert_eq!(
            tokens("<!DOCTYPE html SYSTEM\"x\">"),
            [doctype(None, Some("x"))]
        );
        assert_eq!(tokens("<!DOCTYPE html SYSTEM>"), [doctype(None, None)]);
        assert_eq!(tokens("<!DOCTYPE html SYSTEM >"), [doctype(None, None)]);
    }

    #[test]
    fn spaces_before_a_public_identifier() {
        assert_eq!(
            tokens("<!DOCTYPE html PUBLIC \"x\">"),
            [doctype(Some("x"), None)]
        );
        assert_eq!(
            tokens("<!DOCTYPE html PUBLIC  \"x\">"),
            [doctype(Some("x"), None)]
        );
        assert_eq!(
            tokens("<!DOCTYPE html PUBLIC \n\t'x'>"),
            [doctype(Some("x"), None)]
        );
        assert_eq!(tokens("<!DOCTYPE html PUBLIC  >"), [doctype(None, None)]);
    }

    #[test]
    fn a_quote_just_after_the_keyword() {
        assert_eq!(
            tokens("<!DOCTYPE html PUBLIC\"x\">"),
            [doctype(Some("x"), None)]
        );
        assert_eq!(
            tokens("<!DOCTYPE html PUBLIC'x' 'y'>"),
            [doctype(Some("x"), Some("y"))]
        );
    }

    #[test]
    fn a_doctype_that_cannot_be_read_is_skipped_up_to_its_end() {
        for input in [
            "<!DOCTYPE html PUBLIC x>",
            "<!DOCTYPE html PUBLIC  x \"y\">",
            "<!DOCTYPE html SYSTEM x>",
            "<!DOCTYPE html SYSTEM  x 'y'>",
        ] {
            assert_eq!(
                tokens(&format!("{input}<p>a</p>")),
                [
                    doctype(None, None),
                    start_tag("p"),
                    chars("a"),
                    end_tag("p")
                ],
                "{input}"
            );
        }
        assert_eq!(
            tokens_with("<!DOCTYPE html PUBLIC x>\n<p>", Mode::Precompile, true),
            [
                loc_info(doctype(None, None), 1, 0, 1, 24),
                loc_info(chars("\n"), 1, 24, 2, 0),
                loc_info(start_tag("p"), 2, 0, 2, 3),
            ]
        );
    }

    #[test]
    fn a_keyword_followed_by_an_astral_character() {
        for input in [
            "<!doctype html public😀>",
            "<!doctype html system😀>",
            "<!doctype html public 😀>",
            "<!doctype html system 😀>",
        ] {
            assert_eq!(tokens(input), [doctype(None, None)], "{input}");
        }
        assert_eq!(
            tokens("<!doctype html public😀 \"x\">a"),
            [doctype(None, None), chars("a")]
        );
    }

    /// Records each callback, the doctype callbacks too, with the line and
    /// column of the tokenizer when it is called.
    #[derive(Default)]
    struct LocatedSteps(Vec<String>);

    impl LocatedSteps {
        fn push(&mut self, tokenizer: &EventedTokenizer, step: &str) -> Result<(), Infallible> {
            self.0
                .push(format!("{step} at {}:{}", tokenizer.line, tokenizer.column));
            Ok(())
        }
    }

    macro_rules! located_steps {
        (
            steps: [$($method:ident => $step:literal),*],
            text_steps: [$($text_method:ident => $text_step:literal),*]
        ) => {
            impl TokenizerDelegate for LocatedSteps {
                type Error = Infallible;

                fn reset(&mut self) {
                    self.0.push("reset".into());
                }
                fn begin_attribute_value(
                    &mut self,
                    tokenizer: &mut EventedTokenizer,
                    quoted: bool,
                ) -> Result<(), Infallible> {
                    self.push(tokenizer, &format!("beginAttributeValue {quoted}"))
                }
                $(
                    fn $method(
                        &mut self,
                        tokenizer: &mut EventedTokenizer,
                    ) -> Result<(), Infallible> {
                        self.push(tokenizer, $step)
                    }
                )*
                $(
                    fn $text_method(
                        &mut self,
                        tokenizer: &mut EventedTokenizer,
                        text: &str,
                    ) -> Result<(), Infallible> {
                        self.push(tokenizer, &format!("{} {text:?}", $text_step))
                    }
                )*
            }
        };
    }

    located_steps! {
        steps: [
            begin_data => "beginData",
            finish_data => "finishData",
            begin_comment => "beginComment",
            finish_comment => "finishComment",
            tag_open => "tagOpen",
            begin_start_tag => "beginStartTag",
            begin_end_tag => "beginEndTag",
            mark_tag_as_self_closing => "markTagAsSelfClosing",
            finish_tag => "finishTag",
            begin_attribute => "beginAttribute",
            finish_attribute_value => "finishAttributeValue",
            begin_doctype => "beginDoctype",
            end_doctype => "endDoctype"
        ],
        text_steps: [
            append_to_data => "appendToData",
            append_to_comment_data => "appendToCommentData",
            append_to_tag_name => "appendToTagName",
            append_to_attribute_name => "appendToAttributeName",
            append_to_attribute_value => "appendToAttributeValue",
            report_syntax_error => "reportSyntaxError",
            append_to_doctype_name => "appendToDoctypeName",
            append_to_doctype_public_identifier => "appendToDoctypePublicIdentifier",
            append_to_doctype_system_identifier => "appendToDoctypeSystemIdentifier"
        ]
    }

    /// The steps for `parts` read one after the other with
    /// [EventedTokenizer::tokenize_part], and where the tokenizer ends.
    fn located_steps_of_parts(parts: &[&str]) -> (Vec<String>, Position) {
        let mut steps = LocatedSteps::default();
        let mut tokenizer = EventedTokenizer::new(EntityParser::Html5, Mode::Precompile);
        for part in parts {
            tokenizer.tokenize_part(part, &mut steps).unwrap();
        }
        tokenizer.tokenize_eof(&mut steps).unwrap();
        let end = Position {
            line: tokenizer.line,
            column: tokenizer.column,
        };
        (steps.0, end)
    }

    #[test]
    fn a_keyword_at_the_end_of_a_part() {
        let (_, end) = located_steps_of_parts(&["<!DOCTYPE html PUBLIC"]);
        assert_eq!(
            end,
            Position {
                line: 1,
                column: 21
            }
        );
        let joined = located_steps_of_parts(&["<!DOCTYPE html PUBLIC\n\"x\">"]);
        assert_eq!(
            located_steps_of_parts(&["<!DOCTYPE html PUBLIC", "\n\"x\">"]),
            joined
        );
        assert!(joined
            .0
            .contains(&"appendToDoctypePublicIdentifier \"x\" at 2:2".to_string()));
        assert_eq!(joined.1, Position { line: 2, column: 4 });
        assert_eq!(
            tokens_with("<!DOCTYPE html PUBLIC\n\"x\">", Mode::Precompile, true),
            [loc_info(doctype(Some("x"), None), 1, 0, 2, 4)]
        );
        assert_eq!(
            located_steps_of_parts(&["<!doctype html system", "😀>a"]),
            located_steps_of_parts(&["<!doctype html system😀>a"])
        );
    }

    #[test]
    fn consuming_at_the_end_of_the_input_stays_there() {
        let mut steps = Steps::default();
        let mut tokenizer = EventedTokenizer::new(EntityParser::Html5, Mode::Precompile);
        tokenizer.tokenize_part("a\n", &mut steps).unwrap();
        assert_eq!(tokenizer.consume(), None);
        assert_eq!(tokenizer.consume(), None);
        assert_eq!((tokenizer.line, tokenizer.column), (2, 0));
        tokenizer.tokenize_part("bc", &mut steps).unwrap();
        assert_eq!((tokenizer.line, tokenizer.column), (2, 2));
        assert_eq!(
            steps.0,
            [
                "beginData",
                "appendToData a",
                "appendToData \n",
                "appendToData b",
                "appendToData c"
            ]
        );
    }

    #[test]
    fn a_doctype_with_no_name_ends_at_its_greater_than_sign() {
        let unnamed_doctype = Token::new(TokenKind::Doctype {
            name: String::new(),
            public_identifier: None,
            system_identifier: None,
        });
        assert_eq!(
            tokens("<!DOCTYPE><p>hello world</p>"),
            [
                unnamed_doctype.clone(),
                start_tag("p"),
                chars("hello world"),
                end_tag("p")
            ]
        );
        assert_eq!(tokens("<!DOCTYPE ><p>"), [unnamed_doctype, start_tag("p")]);
    }

    #[test]
    fn a_doctype_with_no_space_before_its_name_keeps_the_name() {
        assert_eq!(
            tokens("<!DOCTYPEhtml><p>"),
            [doctype(None, None), start_tag("p")]
        );
    }
}
