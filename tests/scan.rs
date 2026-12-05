use glimmerust::{scan_content, ScanError, ScanErrorKind};

// Scans `content` followed by a closing tag and more source, and checks that
// the whole of `content` is found.
fn assert_content(content: &str) {
    let src = format!("{content}</template> let rest = 1;");
    assert_eq!(
        scan_content(&src, "template"),
        Ok(content.len()),
        "content: {content:?}"
    );
}

fn scan_error(src: &str) -> ScanError {
    match scan_content(src, "template") {
        Ok(end) => panic!("expected an error for {src:?}, got the end at {end}"),
        Err(err) => err,
    }
}

mod plain_content {
    use super::*;

    #[test]
    fn empty() {
        assert_content("");
    }

    #[test]
    fn text_and_elements() {
        assert_content("Hello <p class=\"x\">{{this.name}}</p>");
    }

    #[test]
    fn ends_at_the_first_closing_tag() {
        assert_eq!(scan_content("a</template>b</template>", "template"), Ok(1));
    }

    #[test]
    fn closing_tag_with_space_before_the_end() {
        assert_eq!(scan_content("a</template >", "template"), Ok(1));
    }

    #[test]
    fn offsets_are_in_bytes() {
        assert_eq!(scan_content("💩</template>", "template"), Ok(4));
    }

    #[test]
    fn uses_the_given_tag_name() {
        assert_eq!(scan_content("a</template></jsx>", "jsx"), Ok(12));
    }
}

mod nested_tags {
    use super::*;

    #[test]
    fn nested_template_element() {
        assert_content("<table><template id=\"row\"><tr></tr></template></table>");
    }

    #[test]
    fn two_levels_and_siblings() {
        assert_content("<template><template>a</template></template><template>b</template>");
    }

    #[test]
    fn self_closing_tags_are_not_counted() {
        assert_content("<template/>a");
        assert_content("<template />a");
        assert_content("<template id=\"row\" />a");
    }

    #[test]
    fn tag_names_are_case_sensitive() {
        // `<Template>` is a component, not a nested `<template>`.
        assert_content("<Template>a");
        assert_content("<Template>a</Template>");
    }

    #[test]
    fn longer_names_are_not_counted() {
        assert_content("<templates>a<template-row>b");
    }

    #[test]
    fn nested_inside_a_block() {
        assert_content("{{#if x}}<template>a</template>{{else}}b{{/if}}");
    }
}

mod mustaches {
    use super::*;

    #[test]
    fn closing_tag_in_a_string() {
        assert_content("{{t \"</template>\"}}");
        assert_content("{{t '</template>'}}");
    }

    #[test]
    fn escaped_quote_in_a_string() {
        assert_content("{{t \"a\\\"</template>\"}}");
    }

    #[test]
    fn closing_braces_in_a_string() {
        assert_content("{{t \"}}</template>\"}}");
    }

    #[test]
    fn closing_tag_in_an_escaped_name() {
        assert_content("{{[</template>]}}");
    }

    #[test]
    fn triple_and_whitespace_control() {
        assert_content("{{{this.html}}}{{~this.x~}}");
    }

    #[test]
    fn in_attribute_values_and_as_modifiers() {
        assert_content("<div class={{if x \"</template>\"}} {{on \"click\" this.go}}>a</div>");
        assert_content("<div class=\"a {{b}} c\" title='{{t \"</template>\"}}'></div>");
    }

    #[test]
    fn subexpressions_and_hashes() {
        assert_content("{{my-helper (concat \"</template>\" @x) key=\"</template>\"}}");
    }
}

mod comments {
    use super::*;

    #[test]
    fn closing_tag_in_a_long_comment() {
        assert_content("{{!-- </template> --}}<p>hi</p>");
    }

    #[test]
    fn opening_tag_in_a_long_comment() {
        assert_content("{{!-- <template> --}}<p>hi</p>");
    }

    #[test]
    fn closing_braces_in_a_long_comment() {
        assert_content("{{!-- a }} </template> --}}");
    }

    #[test]
    fn empty_long_comment() {
        assert_content("{{!--}}a");
        assert_content("{{!----}}a");
    }

    #[test]
    fn short_comment() {
        assert_content("{{! </template> }}");
    }

    #[test]
    fn short_comment_ends_at_the_first_closing_braces() {
        assert_eq!(scan_content("{{! a }}</template>", "template"), Ok(8));
    }

    #[test]
    fn whitespace_control_in_comments() {
        assert_content("{{~!-- </template> --~}}{{~! </template> ~}}");
    }

    #[test]
    fn html_comments() {
        assert_content("<!-- </template> -->");
        assert_content("<!-- <template> -->");
        assert_content("<!-- {{t \"-->\"}} </template> -->");
    }
}

mod html {
    use super::*;

    #[test]
    fn closing_tag_in_a_quoted_attribute_value_ends_the_content() {
        // The quote may have been left open while typing, and the code after
        // the content tag cannot tell us, so the content ends here.
        for src in [
            "<div title=\"</template>\"></div></template>",
            "<div title='</template>'></div></template>",
            "<div title=\"a\n</template>\"></div></template>",
            "<div title=\"</template >\"></div></template>",
        ] {
            assert_eq!(
                scan_content(src, "template"),
                Ok(src.find("</template").unwrap())
            );
        }
    }

    #[test]
    fn a_longer_name_in_a_quoted_attribute_value_does_not_end_the_content() {
        assert_content("<div title=\"</templates>\"></div>");
        assert_content("<div title=\"</template\"></div>");
    }

    #[test]
    fn a_closing_tag_in_a_mustache_in_an_attribute_value_does_not_end_the_content() {
        assert_content("<div title=\"{{t '</template>'}}\"></div>");
    }

    #[test]
    fn an_open_attribute_value_does_not_read_into_a_later_content_tag() {
        let src =
            "<Demo @a=\"x\n</template>\nconst s = \"y\";\nexport const B = <template>hi</template>";
        assert_eq!(scan_content(src, "template"), Ok(12));
    }

    #[test]
    fn closing_tag_in_raw_text_elements() {
        assert_content("<style></template></style>");
        assert_content("<script>\"</template>\"</script>");
        assert_content("<title></template></title>");
    }

    #[test]
    fn other_elements_are_not_raw_text() {
        assert_eq!(
            scan_content("<textarea></template></textarea>", "template"),
            Ok(10)
        );
    }

    #[test]
    fn doctype() {
        assert_content("<!DOCTYPE html>a");
    }
}

mod escapes {
    use super::*;

    #[test]
    fn escaped_mustache_is_text() {
        // `\{{` is text, so a closing tag after it is a real closing tag.
        assert_eq!(scan_content("\\{{ x </template> }}", "template"), Ok(6));
    }

    #[test]
    fn escaped_mustache_followed_by_a_mustache() {
        assert_content("\\{{x}} {{t \"</template>\"}}");
    }

    #[test]
    fn double_backslash_is_a_backslash_and_a_mustache() {
        assert_content("\\\\{{t \"</template>\"}}");
    }
}

mod raw_blocks {
    use super::*;

    #[test]
    fn mustaches_in_raw_blocks_are_text() {
        assert_content("{{{{raw}}}}{{x \"}}{{{{/raw}}}}");
    }

    #[test]
    fn closing_tag_in_a_raw_block_is_a_closing_tag() {
        assert_eq!(
            scan_content("{{{{raw}}}}a</template>{{{{/raw}}}}", "template"),
            Ok(12)
        );
    }

    #[test]
    fn nested_raw_blocks() {
        assert_content("{{{{raw}}}}{{{{raw}}}}a{{{{/raw}}}}b{{{{/raw}}}}");
    }
}

mod errors {
    use super::*;

    #[test]
    fn missing_closing_tag() {
        assert_eq!(
            scan_error("<p>hi</p>"),
            ScanError {
                kind: ScanErrorKind::MissingClosingTag,
                offset: 9
            }
        );
    }

    // When a nested tag is closed, the closing tag that is missing is the
    // outer one.
    #[test]
    fn closed_nested_tag_and_missing_closing_tag() {
        assert_eq!(
            scan_error("a<template>b</template>").kind,
            ScanErrorKind::MissingClosingTag
        );
    }

    #[test]
    fn unclosed_nested_tag() {
        assert_eq!(
            scan_error("a<template id=\"row\">b"),
            ScanError {
                kind: ScanErrorKind::UnclosedNestedTag,
                offset: 1
            }
        );
    }

    #[test]
    fn unclosed_mustache() {
        // The string is not closed, so it runs to the end, and nothing
        // after it ends the mustache.
        assert_eq!(
            scan_error("a{{t \"x}}"),
            ScanError {
                kind: ScanErrorKind::UnclosedMustache,
                offset: 1
            }
        );
    }

    #[test]
    fn unclosed_mustache_comments() {
        assert_eq!(
            scan_error("a{{!-- </template>").kind,
            ScanErrorKind::UnclosedMustacheComment
        );
        assert_eq!(
            scan_error("a{{! </template>").kind,
            ScanErrorKind::UnclosedMustacheComment
        );
    }

    #[test]
    fn unclosed_html_comment() {
        assert_eq!(
            scan_error("a<!-- </template>"),
            ScanError {
                kind: ScanErrorKind::UnclosedHtmlComment,
                offset: 1
            }
        );
    }

    #[test]
    fn unclosed_attribute_value() {
        assert_eq!(
            scan_error("<div title=\"x"),
            ScanError {
                kind: ScanErrorKind::UnclosedAttributeValue,
                offset: 11
            }
        );
    }

    #[test]
    fn unclosed_raw_block() {
        assert_eq!(
            scan_error("{{{{raw}}}}</template>"),
            ScanError {
                kind: ScanErrorKind::UnclosedRawBlock,
                offset: 0
            }
        );
    }

    #[test]
    fn error_message() {
        assert_eq!(
            scan_error("a<!-- x").to_string(),
            "This HTML comment is not closed (at byte 1)"
        );
    }
}

mod messages {
    use super::*;

    #[test]
    fn message_names_the_tag_and_has_no_position() {
        assert_eq!(
            scan_error("a").message("template"),
            "The closing `</template>` tag is missing"
        );
        assert_eq!(
            scan_error("a<!-- x").message("template"),
            "This HTML comment is not closed"
        );
    }
}

// A template that is being typed can have a tag, an attribute value or a
// mustache left open. When the strict scan cannot find the end, the scanner
// tries again with rules for those cases.
mod recovery {
    use super::*;

    #[test]
    fn unclosed_component_tag() {
        assert_content("<p>after</p>\n  <Demo @foo=\"</template\" @na\n");
    }

    #[test]
    fn tag_with_no_name_straight_before_the_closing_tag() {
        assert_content("<p>a</p> <");
        assert_content("<p>a</");
    }

    #[test]
    fn unclosed_tag_with_a_bare_at() {
        assert_content("<Demo @\n  ");
    }

    #[test]
    fn unclosed_tag_straight_before_the_closing_tag() {
        assert_content("<Demo @na");
    }

    #[test]
    fn unclosed_attribute_value() {
        assert_content("<Demo @name=\"on\n");
        assert_content("<Demo @name='\n  ");
    }

    #[test]
    fn unclosed_mustache() {
        assert_content("{{this.na\n");
        assert_content("<p>{{this.na");
    }

    #[test]
    fn unclosed_nested_template_tag_is_not_counted() {
        assert_content("<template id=\"row\"\n");
    }

    #[test]
    fn reports_a_missing_closing_tag_when_recovery_reads_to_the_end() {
        // The class's template has no closing tag, so the scan reads on into
        // the next template, whose `{{@name />` fails the strict scan.
        let src = "{{this.x}}\n}\nconst Row = <template>\n  <Demo @name={{@name />\n</template>;\n";
        assert_eq!(scan_error(src).kind, ScanErrorKind::MissingClosingTag);
    }

    #[test]
    fn a_string_left_open_in_a_mustache_ends_at_the_end_of_its_line() {
        assert_content("{{foo \"bar\n");
        assert_content("a{{t \"x}}");
    }

    #[test]
    fn keeps_the_strict_error_when_recovery_also_fails() {
        assert_eq!(
            scan_error("a{{!-- </template>").kind,
            ScanErrorKind::UnclosedMustacheComment
        );
    }
}
