use glimmerust::find_repairs;

// Inserts every repair `find_repairs` gives, and returns the result.
fn repaired(template: &str) -> String {
    let mut result = String::new();
    let mut last = 0;
    for repair in find_repairs(template) {
        result.push_str(&template[last..repair.offset]);
        result.push_str(repair.text);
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
    // `@glimmer/syntax`, so `{{` starts a mustache inside `<!-- -->`.
    assert_eq!(repaired("<!-- {{ -->"), "<!-- {{ -->}}-->");
}

#[test]
fn several_repairs() {
    assert_eq!(
        repaired("<Demo @na\n<p>{{this.x</p>\n<Other @a=\"b"),
        "<Demo @na\n/><p>{{this.x}}</p>\n<Other @a=\"b\"/>"
    );
}
