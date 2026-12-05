use glimmerust::{find_repairs, PLACEHOLDER};

// Inserts every repair `find_repairs` gives, and returns the result.
fn repaired(template: &str) -> String {
    let mut result = String::new();
    let mut last = 0;
    for repair in find_repairs(template) {
        result.push_str(&template[last..repair.offset]);
        result.push_str(&repair.text);
        last = repair.offset;
    }
    result.push_str(&template[last..]);
    result
}

#[test]
fn nothing_to_repair_in_a_complete_template() {
    for template in [
        "",
        "<p>hi</p>",
        "<Demo @name=\"one\" @foo={{this.x}} />",
        "{{#if x}}<b>{{this.y}}</b>{{/if}}",
        "{{!-- <Demo @na --}}<!-- <Demo @na -->",
        "<style>a < b</style>",
    ] {
        assert_eq!(find_repairs(template), [], "{template:?}");
    }
}

#[test]
fn unclosed_tag_at_the_end() {
    assert_eq!(repaired("<Demo @na\n"), "<Demo @na/>\n");
    assert_eq!(repaired("<Demo @"), "<Demo @/>");
    assert_eq!(repaired("<Demo"), "<Demo/>");
}

#[test]
fn unclosed_tag_before_more_content() {
    assert_eq!(
        repaired("<Demo @na\n<p>more</p>"),
        "<Demo @na\n/><p>more</p>"
    );
}

#[test]
fn unclosed_attribute_values() {
    assert_eq!(repaired("<Demo @name=\"on\n"), "<Demo @name=\"on\"/>\n");
    assert_eq!(
        repaired("<Demo @name=\"on\n  <p>more</p>"),
        "<Demo @name=\"on\"/>\n  <p>more</p>"
    );
    assert_eq!(repaired("<Demo @name='"), "<Demo @name=''/>");
    assert_eq!(repaired("<Demo @name="), "<Demo @name=\"\"/>");
}

#[test]
fn unclosed_end_tag() {
    assert_eq!(repaired("<p>a</p"), "<p>a</p>");
}

#[test]
fn unclosed_mustaches() {
    assert_eq!(repaired("{{this.na"), "{{this.na}}");
    assert_eq!(repaired("<p>{{this.na</p>"), "<p>{{this.na}}</p>");
    assert_eq!(repaired("{{{this.html"), "{{{this.html}}}");
    assert_eq!(repaired("{{t \"abc\n<p></p>"), "{{t \"abc\"\n}}<p></p>");
}

#[test]
fn unclosed_mustache_in_a_tag() {
    assert_eq!(
        repaired("<Demo @foo={{this.na\n<p>more</p>"),
        "<Demo @foo={{this.na\n}}/><p>more</p>"
    );
}

#[test]
fn unclosed_comments() {
    assert_eq!(repaired("a {{!-- b"), "a {{!-- b--}}");
    assert_eq!(repaired("a {{! b"), "a {{! b}}");
    assert_eq!(repaired("a <!-- b"), "a <!-- b-->");
}

#[test]
fn mustache_in_an_html_comment_is_still_a_mustache() {
    // The Handlebars lexer runs before the HTML tokenizer, as in
    // `@glimmer/syntax`, so `{{` starts a mustache inside `<!-- -->`. The
    // `>` of `-->` ends that mustache, and the comment is closed after it.
    assert_eq!(repaired("<!-- {{ -->"), "<!-- {{ --}}>-->");
}

#[test]
fn several_repairs() {
    assert_eq!(
        repaired("<Demo @na\n<p>{{this.x</p>\n<Other @a=\"b"),
        "<Demo @na\n/><p>{{this.x}}</p>\n<Other @a=\"b\"/>"
    );
}

// Each repair says what was left open, and where it starts.
fn described(template: &str) -> Vec<(&str, String)> {
    find_repairs(template)
        .into_iter()
        .map(|repair| (&template[repair.start..repair.offset], repair.message))
        .collect()
}

#[test]
fn repairs_say_what_was_left_open() {
    assert_eq!(
        described("<Demo @na\n<p>more</p>"),
        [("<Demo @na\n", "The `Demo` tag is not closed".into())]
    );
    assert_eq!(
        described("<Demo @name=\"on\n<p>more</p>"),
        [("\"on", "This attribute value is not closed".into())]
    );
    assert_eq!(
        described("<p>a</p"),
        [("</p", "The `p` end tag is not closed".into())]
    );
    assert_eq!(
        described("<p>{{this.na</p>"),
        [("{{this.na", "This mustache is not closed".into())]
    );
    assert_eq!(
        described("{{t \"abc\n<p></p>"),
        [
            ("\"abc", "This string is not closed".into()),
            ("{{t \"abc\n", "This mustache is not closed".into()),
        ]
    );
    assert_eq!(
        described("a {{!-- b"),
        [("{{!-- b", "This comment is not closed".into())]
    );
    assert_eq!(
        described("a <!-- b"),
        [("<!-- b", "This HTML comment is not closed".into())]
    );
}

#[test]
fn unclosed_elements_at_the_end() {
    assert_eq!(repaired("<p>a"), "<p>a</p>");
    assert_eq!(repaired("<div><p>a\n"), "<div><p>a</p></div>\n");
    // Glimmer does not close a `<p>` when another one starts, so the second is
    // a child of the first.
    assert_eq!(
        repaired("<p>\n\n<p>after</p>\n"),
        "<p>\n\n<p>after</p></p>\n"
    );
}

#[test]
fn unclosed_element_inside_another() {
    assert_eq!(repaired("<div><p></div>"), "<div><p></p></div>");
    assert_eq!(
        repaired("<div><span><p></div>"),
        "<div><span><p></p></span></div>"
    );
}

#[test]
fn elements_that_need_no_end_tag() {
    for template in ["<br><input><img src=\"a\">", "<p/>", "<Demo />", "<p></p>"] {
        assert_eq!(find_repairs(template), [], "{template:?}");
    }
}

#[test]
fn an_end_tag_being_typed_closes_its_element() {
    assert_eq!(
        repaired("<div><p>a</p\n<span></span></div>"),
        "<div><p>a</p\n><span></span></div>"
    );
}

#[test]
fn an_end_tag_with_no_element_to_close_becomes_a_comment() {
    assert_eq!(repaired("<p>a</p></span>"), "<p>a</p><!--</span>-->");
    assert_eq!(
        repaired("a\n</Demo>\n<p>b</p>"),
        "a\n<!--</Demo>-->\n<p>b</p>"
    );
    // The element that is open stays open until its own end tag.
    assert_eq!(
        repaired("<div></span>a</div>"),
        "<div><!--</span>-->a</div>"
    );
    // An end tag that is still being typed.
    assert_eq!(repaired("<div>a</di"), "<div>a<!--</di>--></div>");
}

#[test]
fn the_error_for_an_end_tag_with_no_element_covers_the_end_tag() {
    let template = "a </Demo> b";
    let repairs = find_repairs(template);
    assert_eq!(repairs.len(), 2);
    for repair in &repairs {
        assert_eq!(&template[repair.start..repair.end], "</Demo>");
        assert_eq!(repair.message, "The `Demo` end tag has no element to close");
    }
}

#[test]
fn an_end_tag_with_no_element_does_not_stop_other_repairs() {
    assert_eq!(
        repaired("{{#if 1}}\n</Demo>\n<Demo @name={{@name />\n<p>\n<p>after</p>\n"),
        "{{#if 1}}\n<!--</Demo>-->\n<Demo @name={{@name }}/>\n<p>\n<p>after</p></p>{{/if}}\n"
    );
}

#[test]
fn elements_close_after_what_is_open_inside_them() {
    assert_eq!(repaired("<div><Demo @na"), "<div><Demo @na/></div>");
    assert_eq!(repaired("<p>{{this.x"), "<p>{{this.x}}</p>");
    assert_eq!(
        repaired("<div><p><Demo @na\n</div>"),
        "<div><p><Demo @na\n/></p></div>"
    );
}

#[test]
fn the_error_for_an_element_covers_its_start_tag() {
    let template = "<div class=\"a\">\n<p>after</p>\n";
    let [repair] = find_repairs(template).try_into().unwrap();
    assert_eq!(&template[repair.start..repair.end], "<div class=\"a\">");
    assert_eq!(repair.message, "The `div` element is not closed");
}

#[test]
fn the_error_for_anything_else_ends_where_the_text_goes_without_whitespace() {
    let template = "<Demo @na\n\n<p>after</p>";
    let [repair] = find_repairs(template).try_into().unwrap();
    assert_eq!(&template[repair.start..repair.end], "<Demo @na");
}

#[test]
fn unclosed_blocks_at_the_end() {
    assert_eq!(repaired("{{#if x}}a"), "{{#if x}}a{{/if}}");
    assert_eq!(
        repaired("{{#each this.items as |item|}}\n  {{item}}\n"),
        "{{#each this.items as |item|}}\n  {{item}}{{/each}}\n"
    );
    assert_eq!(
        repaired("{{#if x}}a{{else}}b"),
        "{{#if x}}a{{else}}b{{/if}}"
    );
    assert_eq!(repaired("{{~#if x~}}a"), "{{~#if x~}}a{{/if}}");
}

#[test]
fn unclosed_block_inside_an_element_or_block() {
    assert_eq!(
        repaired("<div>{{#if x}}a</div>"),
        "<div>{{#if x}}a{{/if}}</div>"
    );
    assert_eq!(repaired("{{#if x}}<p>a{{/if}}"), "{{#if x}}<p>a</p>{{/if}}");
    assert_eq!(
        repaired("{{#let 1 as |a|}}{{#if a}}b{{/let}}"),
        "{{#let 1 as |a|}}{{#if a}}b{{/if}}{{/let}}"
    );
}

#[test]
fn an_opening_mustache_being_typed_gets_its_block_closed() {
    assert_eq!(repaired("{{#if x"), "{{#if x}}{{/if}}");
    assert_eq!(
        repaired("<div>{{#if x\n<p>a</p></div>"),
        "<div>{{#if x\n}}<p>a</p>{{/if}}</div>"
    );
}

#[test]
fn closed_blocks_need_nothing() {
    for template in [
        "{{#if x}}a{{else if y}}b{{else}}c{{/if}}",
        "{{#each xs as |x|}}<p>{{x}}</p>{{/each}}",
        "<div class=\"{{#if x}}a{{/if}}\"></div>",
        "{{!-- {{#if x}} --}}",
        "{{#if x}}<!-- {{/if}} -->",
        "<!-- {{#if x}} -->{{/if}}",
    ] {
        assert_eq!(find_repairs(template), [], "{template:?}");
    }
}

#[test]
fn a_closing_mustache_with_no_block_to_close_becomes_a_comment() {
    assert_eq!(repaired("a{{/if}}b"), "a{{!--{{/if}}--}}b");
    // A closing mustache that is still being typed.
    assert_eq!(
        repaired("{{#each xs as |x|}}a{{/ea"),
        "{{#each xs as |x|}}a{{!--{{/ea}}--}}{{/each}}"
    );
    let template = "a{{/if}}b";
    for repair in find_repairs(template) {
        assert_eq!(&template[repair.start..repair.end], "{{/if}}");
        assert_eq!(
            repair.message,
            "The `{{/if}}` mustache has no block to close"
        );
    }
}

#[test]
fn the_error_for_a_block_covers_its_opening_mustache() {
    let template = "{{#if this.x}}\n<p>a</p>\n";
    let [repair] = find_repairs(template).try_into().unwrap();
    assert_eq!(&template[repair.start..repair.end], "{{#if this.x}}");
    assert_eq!(repair.message, "The `if` block is not closed");
}

#[test]
fn a_mustache_left_open_before_the_end_of_a_tag() {
    assert_eq!(
        repaired("<Demo @name={{@name />\n<p>a</p>"),
        "<Demo @name={{@name }}/>\n<p>a</p>"
    );
    assert_eq!(
        repaired("<div class={{this.x>a</div>"),
        "<div class={{this.x}}>a</div>"
    );
}

#[test]
fn a_partial_is_not_ended_by_its_sigil() {
    assert_eq!(find_repairs("{{>partial}}"), []);
    assert_eq!(find_repairs("{{~> partial}}"), []);
}

#[test]
fn a_block_opened_in_an_html_comment_is_closed() {
    // Handlebars pairs blocks before the HTML is read, so the comment does
    // not hide the block.
    assert_eq!(repaired("<!-- {{#if x}} -->"), "<!-- {{#if x}} -->{{/if}}");
}

#[test]
fn a_closing_brace_that_was_typed_is_not_repeated() {
    assert_eq!(repaired("<p>{{foo}</p>"), "<p>{{foo}}</p>");
    assert_eq!(repaired("<p>{{foo} </p>"), "<p>{{foo}} </p>");
    assert_eq!(repaired("{{{foo}"), "{{{foo}}}");
    assert_eq!(repaired("{{{foo}}<p></p>"), "{{{foo}}}<p></p>");
    assert_eq!(repaired("{{foo}"), "{{foo}}");
}

#[test]
fn a_mustache_left_open_in_an_attribute_at_the_end() {
    assert_eq!(repaired("<Demo @a={{foo"), "<Demo @a={{foo}}/>");
    assert_eq!(repaired("<Demo @a={{foo  \n"), "<Demo @a={{foo}}/>  \n");
}

#[test]
fn a_string_left_open_before_whitespace_at_the_end() {
    assert_eq!(repaired("{{foo \"bar  "), "{{foo \"bar\"}}  ");
    assert_eq!(
        repaired("{{foo \"bar  \n<p></p>"),
        "{{foo \"bar\"  \n}}<p></p>"
    );
}

#[test]
fn an_html_comment_being_typed_keeps_the_dashes_it_has() {
    assert_eq!(repaired("a<!"), "a<!---->");
    assert_eq!(repaired("a<!-"), "a<!---->");
    assert_eq!(repaired("a<!--"), "a<!---->");
    assert_eq!(repaired("a<!-- b"), "a<!-- b-->");
    assert_eq!(repaired("a<!-- b -"), "a<!-- b -->");
    assert_eq!(repaired("a<!-- b --"), "a<!-- b -->");
}

#[test]
fn a_start_tag_before_its_own_end_tag_only_gets_its_closing_bracket() {
    assert_eq!(repaired("<Foo </Foo>"), "<Foo ></Foo>");
    assert_eq!(repaired("<Foo @a=\"x\n</Foo>"), "<Foo @a=\"x\">\n</Foo>");
    assert_eq!(repaired("<Foo @a=</Foo>"), "<Foo @a=\"\"></Foo>");
    assert_eq!(find_repairs("<Foo </Foo>").len(), 1);
    // The end tag of another element does not do this.
    assert_eq!(repaired("<div><Foo </div>"), "<div><Foo /></div>");
    assert_eq!(repaired("<Foo </Foobar>"), "<Foo /><!--</Foobar>-->");
}

#[test]
fn a_name_missing_after_a_dot_gets_a_placeholder() {
    assert_eq!(PLACEHOLDER, "ɵ");
    assert_eq!(repaired("{{this."), "{{this.ɵ}}");
    assert_eq!(repaired("{{this.foo."), "{{this.foo.ɵ}}");
    assert_eq!(repaired("{{@arg."), "{{@arg.ɵ}}");
    assert_eq!(repaired("<p>{{this.</p>"), "<p>{{this.ɵ}}</p>");
    assert_eq!(repaired("{{foo this."), "{{foo this.ɵ}}");
    assert_eq!(repaired("{{foo a=this."), "{{foo a=this.ɵ}}");
    assert_eq!(repaired("<Foo @a={{this."), "<Foo @a={{this.ɵ}}/>");
    assert_eq!(repaired("<Foo @a={{this. />"), "<Foo @a={{this.ɵ }}/>");
    assert_eq!(
        repaired("<div class=\"{{this."),
        "<div class=\"{{this.ɵ}}\"/>"
    );
    assert_eq!(
        repaired("<div {{on \"click\" this."),
        "<div {{on \"click\" this.ɵ}}/>"
    );
    assert_eq!(repaired("{{#if this."), "{{#if this.ɵ}}{{/if}}");
    // A mustache that is closed can also be missing a name.
    assert_eq!(repaired("{{#if this.}}x{{/if}}"), "{{#if this.ɵ}}x{{/if}}");
    assert_eq!(repaired("{{foo this. bar}}"), "{{foo this.ɵ bar}}");
}

#[test]
fn a_dot_that_does_not_end_a_name_gets_no_placeholder() {
    for template in ["{{../foo}}", "{{foo.[a b]}}", "{{this.a.b}}"] {
        assert_eq!(find_repairs(template), [], "{template:?}");
    }
}

#[test]
fn a_name_missing_after_an_at_sign_gets_a_placeholder() {
    assert_eq!(repaired("{{@"), "{{@ɵ}}");
    assert_eq!(repaired("{{foo @"), "{{foo @ɵ}}");
    assert_eq!(repaired("<Foo @a={{@ />"), "<Foo @a={{@ɵ }}/>");
}

#[test]
fn a_value_missing_in_a_hash_pair_gets_a_placeholder() {
    assert_eq!(repaired("{{foo a="), "{{foo a=ɵ}}");
    assert_eq!(repaired("{{foo a= b=1}}"), "{{foo a=ɵ b=1}}");
    assert_eq!(repaired("{{foo (bar a=)}}"), "{{foo (bar a=ɵ)}}");
    // Only hash pairs can follow a hash pair, so a name after one is a pair
    // whose `=` was not typed yet.
    assert_eq!(repaired("{{foo a=1 b"), "{{foo a=1 b=ɵ}}");
    assert_eq!(repaired("{{foo a=(bar 1) b}}"), "{{foo a=(bar 1) b=ɵ}}");
    // A name inside a subexpression is a param of that subexpression.
    assert_eq!(find_repairs("{{foo a=(bar b)}}"), []);
    assert_eq!(find_repairs("{{#each xs key=\"id\" as |x|}}{{/each}}"), []);
}

#[test]
fn an_open_subexpression_is_closed() {
    assert_eq!(repaired("{{foo (bar 1"), "{{foo (bar 1)}}");
    assert_eq!(repaired("{{foo (bar (baz 1"), "{{foo (bar (baz 1))}}");
    assert_eq!(repaired("{{foo (bar this."), "{{foo (bar this.ɵ)}}");
    assert_eq!(repaired("<p>{{foo (bar 1</p>"), "<p>{{foo (bar 1)}}</p>");
    // One with nothing in it gets a placeholder.
    assert_eq!(repaired("{{foo ("), "{{foo (ɵ)}}");
    assert_eq!(repaired("{{foo ()}}"), "{{foo (ɵ)}}");
    // A paren in a string is not counted.
    assert_eq!(repaired("{{foo \"(\" 1"), "{{foo \"(\" 1}}");
}

#[test]
fn block_params_being_typed_are_closed() {
    assert_eq!(repaired("{{#each xs as |"), "{{#each xs as |ɵ|}}{{/each}}");
    assert_eq!(repaired("{{#each xs as |x"), "{{#each xs as |x|}}{{/each}}");
    assert_eq!(
        repaired("{{#each xs as |x i"),
        "{{#each xs as |x i|}}{{/each}}"
    );
    assert_eq!(
        repaired("{{#each xs as ||}}{{/each}}"),
        "{{#each xs as |ɵ|}}{{/each}}"
    );
    assert_eq!(repaired("<Foo as |"), "<Foo as |ɵ|/>");
    assert_eq!(repaired("<Foo as |x"), "<Foo as |x|/>");
    assert_eq!(repaired("<Foo as ||"), "<Foo as |ɵ|/>");
    assert_eq!(repaired("<Foo as |\n<p></p>"), "<Foo as |ɵ|\n/><p></p>");
    // A `|` in an attribute value does not open block params.
    assert_eq!(repaired("<Foo @a=\"as |\""), "<Foo @a=\"as |\"/>");
}

#[test]
fn a_mustache_with_nothing_in_it_becomes_a_comment() {
    assert_eq!(repaired("{{"), "{{!--{{--}}");
    assert_eq!(repaired("{{{"), "{{!--{{{--}}");
    assert_eq!(repaired("{{#"), "{{!--{{#--}}");
    assert_eq!(repaired("{{/"), "{{!--{{/--}}");
    assert_eq!(repaired("{{}"), "{{!--{{}--}}");
    assert_eq!(repaired("{{}}"), "{{!--{{}}--}}");
    assert_eq!(repaired("<p>{{</p>"), "<p>{{!--{{--}}</p>");
    assert_eq!(repaired("<p>{{ \n</p>"), "<p>{{!--{{--}} \n</p>");
    assert_eq!(repaired("{{#if x}}{{"), "{{#if x}}{{!--{{--}}{{/if}}");
    assert_eq!(repaired("<div {{"), "<div {{!--{{--}}/>");
    assert_eq!(repaired("<div {{ ></div>"), "<div {{!--{{--}} ></div>");
}

#[test]
fn a_mustache_with_nothing_in_it_becomes_text_in_an_attribute_value() {
    // `@glimmer/syntax` rejects a comment in an attribute value.
    assert_eq!(repaired("<div class=\"a {{"), "<div class=\"a \\{{\"/>");
    assert_eq!(repaired("<Foo @a={{"), "<Foo @a=\\{{/>");
    assert_eq!(repaired("<Foo @a={{ />"), "<Foo @a=\\{{ />");
}

#[test]
fn a_tag_with_no_name_becomes_a_comment() {
    assert_eq!(repaired("<"), "<!--<-->");
    assert_eq!(repaired("</"), "<!--</-->");
    assert_eq!(repaired("<p>a <"), "<p>a <!--<--></p>");
    assert_eq!(repaired("<p>a</"), "<p>a<!--</--></p>");
    assert_eq!(repaired("<p>a <</p>"), "<p>a <!--<--></p>");
    assert_eq!(repaired("<p>a </</p>"), "<p>a <!--</--></p>");
    assert_eq!(
        repaired("<p>a <\n  <b>c</b></p>"),
        "<p>a <!--<-->\n  <b>c</b></p>"
    );
}

#[test]
fn an_inserted_mustache_is_kept_apart_from_a_brace_before_it() {
    // Without the empty comment, `{` and `{{/if}}` would make `{{{/if}}`.
    assert_eq!(repaired("{{#if x}}{"), "{{#if x}}{<!---->{{/if}}");
    assert_eq!(repaired("{{#if x}}a\\"), "{{#if x}}a\\<!---->{{/if}}");
}

#[test]
fn only_a_placeholder_repair_is_marked_as_one() {
    let repairs = find_repairs("{{foo (bar this.");
    let marked: Vec<_> = repairs
        .iter()
        .map(|repair| (repair.text.as_str(), repair.placeholder))
        .collect();
    assert_eq!(marked, [("ɵ", true), (")", false), ("}}", false)]);
}

#[test]
fn placeholder_repairs_say_what_is_missing() {
    assert_eq!(
        described("{{foo this."),
        [
            ("this.", "A name is missing after `.`".into()),
            ("{{foo this.", "This mustache is not closed".into()),
        ]
    );
    assert_eq!(
        described("{{@}}"),
        [("@", "A name is missing after `@`".into())]
    );
    assert_eq!(
        described("{{foo a=}}"),
        [("a=", "A value is missing after `=`".into())]
    );
    assert_eq!(
        described("{{foo a=1 b}}"),
        [
            ("b", "A value is missing for this name".into()),
            ("b", "A value is missing for this name".into()),
        ]
    );
    assert_eq!(
        described("{{foo (bar 1}}"),
        [("(bar 1", "This `(` is not closed".into())]
    );
    assert_eq!(
        described("<p>{{</p>"),
        [
            ("", "This mustache is empty".into()),
            ("{{", "This mustache is empty".into()),
        ]
    );
    assert_eq!(
        described("<p>a <</p>"),
        [
            ("", "This `<` has no tag name".into()),
            ("<", "This `<` has no tag name".into()),
        ]
    );
}
