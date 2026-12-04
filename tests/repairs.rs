use glimmerust::find_repairs;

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
