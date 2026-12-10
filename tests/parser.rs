//! Tests for `glimmerust::parser`. The error cases are taken from the
//! `@glimmer/syntax` test files, and every template here was checked against
//! `@glimmer/syntax` while porting.

use glimmerust::ast::*;
use glimmerust::parser::{preprocess, Mode, ParseError, PreprocessOptions};
use glimmerust::source::Source;

fn parse(template: &str) -> Template {
    parse_with(template, Mode::Precompile)
}

fn parse_with(template: &str, mode: Mode) -> Template {
    let options = PreprocessOptions {
        mode,
        ..Default::default()
    };
    match preprocess(template, &options) {
        Ok(ast) => ast,
        Err(error) => panic!("{template:?} failed: {error}"),
    }
}

fn error_message(template: &str, module_name: Option<&str>) -> String {
    let options = PreprocessOptions {
        module_name: module_name.map(str::to_owned),
        ..Default::default()
    };
    match preprocess(template, &options) {
        Ok(_) => panic!("{template:?} did not fail"),
        Err(error) => error.message(),
    }
}

/// A short form of a tree, so a test can show its whole shape on a line.
fn outline(template: &Template) -> String {
    list(&template.body)
}

fn list(body: &[Statement]) -> String {
    body.iter().map(statement).collect::<Vec<_>>().join(" ")
}

fn statement(node: &Statement) -> String {
    match node {
        Statement::Text(text) => format!("{:?}", text.chars),
        Statement::Mustache(mustache) => mustache_outline(mustache),
        Statement::Comment(comment) => format!("<!--{}-->", comment.value),
        Statement::MustacheComment(comment) => format!("{{{{!{}}}}}", comment.value),
        Statement::Block(block) => {
            let mut out = format!(
                "{{{{#{}{}}}}}",
                call(&block.path, &block.params, &block.hash),
                params(&block.program.params)
            );
            out.push_str(&format!("[{}]", list(&block.program.body)));
            if let Some(inverse) = &block.inverse {
                let chained = if inverse.chained { " chained" } else { "" };
                out.push_str(&format!("{{{{else{chained}}}}}[{}]", list(&inverse.body)));
            }
            out + "{{/}}"
        }
        Statement::Element(element) => {
            let mut out = format!("<{}", element.path.original());
            for attribute in &element.attributes {
                out.push_str(&format!(
                    " {}={}",
                    attribute.name,
                    attr_value(&attribute.value)
                ));
            }
            for modifier in &element.modifiers {
                out.push_str(&format!(
                    " {{{{{}}}}}",
                    call(&modifier.path, &modifier.params, &modifier.hash)
                ));
            }
            for comment in &element.comments {
                out.push_str(&format!(" {{{{!{}}}}}", comment.value));
            }
            out.push_str(&params(&element.params));
            if element.self_closing {
                out + "/>"
            } else {
                format!("{out}>[{}]</>", list(&element.children))
            }
        }
    }
}

fn mustache_outline(mustache: &MustacheStatement) -> String {
    let inner = call(&mustache.path, &mustache.params, &mustache.hash);
    if mustache.trusting {
        format!("{{{{{{{inner}}}}}}}")
    } else {
        format!("{{{{{inner}}}}}")
    }
}

fn attr_value(value: &AttrValue) -> String {
    match value {
        AttrValue::Text(text) => format!("{:?}", text.chars),
        AttrValue::Mustache(mustache) => mustache_outline(mustache),
        AttrValue::Concat(concat) => {
            let parts: Vec<String> = concat
                .parts
                .iter()
                .map(|part| match part {
                    AttrPart::Text(text) => format!("{:?}", text.chars),
                    AttrPart::Mustache(mustache) => mustache_outline(mustache),
                })
                .collect();
            format!("concat({})", parts.join(" "))
        }
    }
}

fn params(names: &[VarHead]) -> String {
    if names.is_empty() {
        return String::new();
    }
    let names: Vec<&str> = names.iter().map(|name| name.name.as_str()).collect();
    format!(" as |{}|", names.join(" "))
}

fn call(path: &Expression, args: &[Expression], hash: &Hash) -> String {
    let mut out = expression(path);
    for arg in args {
        out.push(' ');
        out.push_str(&expression(arg));
    }
    for pair in &hash.pairs {
        out.push_str(&format!(" {}={}", pair.key, expression(&pair.value)));
    }
    out
}

fn expression(node: &Expression) -> String {
    match node {
        Expression::Path(path) => path.original(),
        Expression::SubExpression(sexpr) => {
            format!("({})", call(&sexpr.path, &sexpr.params, &sexpr.hash))
        }
        Expression::String(literal) => format!("{:?}", literal.value),
        Expression::Boolean(literal) => literal.value.to_string(),
        Expression::Number(literal) => literal.value.to_string(),
        Expression::Undefined(_) => "undefined".to_owned(),
        Expression::Null(_) => "null".to_owned(),
    }
}

/// The source text of a span and its lines and columns, as
/// `"text" line:column-line:column`.
fn located(template: &str, loc: &glimmerust::source::SourceSpan) -> String {
    let source = Source::new(template, None);
    let location = loc.loc(&source);
    format!(
        "{:?} {}:{}-{}:{}",
        loc.as_string(&source),
        location.start.line,
        location.start.column,
        location.end.line,
        location.end.column
    )
}

fn first(template: &Template) -> &Statement {
    &template.body[0]
}

fn first_element(template: &Template) -> &ElementNode {
    match first(template) {
        Statement::Element(element) => element,
        other => panic!("expected an element, got {other:?}"),
    }
}

fn first_block(template: &Template) -> &BlockStatement {
    match first(template) {
        Statement::Block(block) => block,
        other => panic!("expected a block, got {other:?}"),
    }
}

fn first_mustache(template: &Template) -> &MustacheStatement {
    match first(template) {
        Statement::Mustache(mustache) => mustache,
        other => panic!("expected a mustache, got {other:?}"),
    }
}

mod upstream_errors {
    //! Every error that the `@glimmer/syntax` parser tests check. `None`
    //! marks a test that only checks that the template fails.
    use super::*;

    const CASES: &[(&str, &str, Option<&str>, Option<&str>)] = &[
    ("disallowed quote in element space is rejected", "<img foo=\"bar\"\" >", Some("test-module"), Some("\" is not a valid character within attribute names: (error occurred in 'test-module' @ line 1 : column 14)")),
    ("disallowed equals sign in element space is rejected", "<img =foo >", Some("test-module"), Some("attribute name cannot start with equals sign: (error occurred in 'test-module' @ line 1 : column 5)")),
    ("attributes are not allowed as values", "{{...attributes}}", Some("test-module"), Some("Illegal use of ...attributes: \n\n|\n|  {{...attributes}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 0)")),
    ("attributes are not allowed as modifiers", "<div {{...attributes}}></div>", Some("test-module"), Some("Illegal use of ...attributes: \n\n|\n|  {{...attributes}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 5)")),
    ("attributes are not allowed as attribute values", "<div class={{...attributes}}></div>", Some("test-module"), Some("Illegal use of ...attributes: \n\n|\n|  {{...attributes}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 11)")),
    ("Awkward mustache in unquoted attribute value", "<div class=a{{foo}}></div>", Some("test-module"), Some("An unquoted attribute value must be a string or a mustache, preceded by whitespace or a '=' character, and followed by whitespace, a '>' character, or '/>': \n\n|\n|  class=a{{foo}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 5)")),
    ("Awkward mustache in unquoted attribute value", "<div class=a{{foo}}b></div>", Some("test-module"), Some("An unquoted attribute value must be a string or a mustache, preceded by whitespace or a '=' character, and followed by whitespace, a '>' character, or '/>': \n\n|\n|  class=a{{foo}}b\n|\n\n(error occurred in 'test-module' @ line 1 : column 5)")),
    ("Awkward mustache in unquoted attribute value", "<div class={{foo}}b></div>", Some("test-module"), Some("An unquoted attribute value must be a string or a mustache, preceded by whitespace or a '=' character, and followed by whitespace, a '>' character, or '/>': \n\n|\n|  class={{foo}}b\n|\n\n(error occurred in 'test-module' @ line 1 : column 5)")),
    ("a Handlebars comment in invalid element space", "\nbefore <div \n  a{{! some comment }} data-foo=\"bar\"></div> after", Some("test-module"), Some("Using a Handlebars comment when in the `attributeName` state is not supported: \n\n|\n|  {{! some comment }}\n|\n\n(error occurred in 'test-module' @ line 3 : column 3)")),
    ("a Handlebars comment in invalid element space", "\nbefore <div \n  a={{! some comment }} data-foo=\"bar\"></div> after", Some("test-module"), Some("Using a Handlebars comment when in the `beforeAttributeValue` state is not supported: \n\n|\n|  {{! some comment }}\n|\n\n(error occurred in 'test-module' @ line 3 : column 4)")),
    ("a Handlebars comment in invalid element space", "\nbefore <div \n  a=\"{{! some comment }}\" data-foo=\"bar\"></div> after", Some("test-module"), Some("Using a Handlebars comment when in the `attributeValueDoubleQuoted` state is not supported: \n\n|\n|  {{! some comment }}\n|\n\n(error occurred in 'test-module' @ line 3 : column 5)")),
    ("Handlebars partial should error", "{{> foo}}", Some("test-module"), Some("Handlebars partials are not supported: \n\n|\n|  {{> foo}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 0)")),
    ("Handlebars partial block should error", "{{#> foo}}{{/foo}}", Some("test-module"), Some("Handlebars partial blocks are not supported: \n\n|\n|  {{#> foo}}{{/foo}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 0)")),
    ("Handlebars decorator should error", "{{* foo}}", Some("test-module"), Some("Handlebars decorators are not supported: \n\n|\n|  {{* foo}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 0)")),
    ("Handlebars decorator block should error", "{{#* foo}}{{/foo}}", Some("test-module"), Some("Handlebars decorator blocks are not supported: \n\n|\n|  {{#* foo}}{{/foo}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 0)")),
    ("disallowed mustaches in the tagName space", "<{{\"asdf\"}}></{{\"asdf\"}}>", Some("test-module"), Some("Cannot use mustaches in an elements tagname: \n\n|\n|  {{\"asdf\"}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 1)")),
    ("disallowed mustaches in the tagName space", "<input{{bar}}>", Some("test-module"), Some("Cannot use mustaches in an elements tagname: \n\n|\n|  {{bar}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 6)")),
    ("path expression with \"dangling dot\" throws error", "{{if foo. bar baz}}", Some("test-module"), Some("'.' is not a supported path in Glimmer; check for a path with a trailing '.': \n\n|\n|  .\n|\n\n(error occurred in 'test-module' @ line 1 : column 8)")),
    ("string literal as path throws error", "{{(\"foo-baz\")}}", Some("test-module"), Some("StringLiteral \"foo-baz\" cannot be called as a sub-expression, replace (\"foo-baz\") with \"foo-baz\": \n\n|\n|  \"foo-baz\"\n|\n\n(error occurred in 'test-module' @ line 1 : column 3)")),
    ("boolean literal as path throws error", "{{(true)}}", Some("test-module"), Some("BooleanLiteral \"true\" cannot be called as a sub-expression, replace (true) with true: \n\n|\n|  true\n|\n\n(error occurred in 'test-module' @ line 1 : column 3)")),
    ("undefined literal as path throws error", "{{(undefined)}}", Some("test-module"), Some("UndefinedLiteral \"undefined\" cannot be called as a sub-expression, replace (undefined) with undefined: \n\n|\n|  undefined\n|\n\n(error occurred in 'test-module' @ line 1 : column 3)")),
    ("null literal as path throws error", "{{(null)}}", Some("test-module"), Some("NullLiteral \"null\" cannot be called as a sub-expression, replace (null) with null: \n\n|\n|  null\n|\n\n(error occurred in 'test-module' @ line 1 : column 3)")),
    ("number literal as path throws error", "{{(42)}}", Some("test-module"), Some("NumberLiteral \"42\" cannot be called as a sub-expression, replace (42) with 42: \n\n|\n|  42\n|\n\n(error occurred in 'test-module' @ line 1 : column 3)")),
    ("empty mustache {{}} is a parse error (invalid-3.hbs)", "<a>\n\n{{}}\n", None, None),
    ("unclosed mustache {{@name} is a parse error (invalid.hbs)", "<A >\nx, {{@name}\n", None, None),
    ("bare tilde mustache {{~}} is a parse error (tilde-comments-1.hbs)", "{{~}}\n", None, None),
    ("double tilde mustache {{~~}} is a parse error (tilde-comments-2.hbs)", "{{~~}}\n", None, None),
    ("mustache with bare @ is a parse error ({{@}})", "{{@}}", None, None),
    ("mustache with @<digit> is a parse error ({{@0}})", "{{@0}}", None, None),
    ("mustache with @<non-id-char> is a parse error ({{@@}}, {{@=}}, {{@!}})", "{{@@}}", None, None),
    ("mustache with @<non-id-char> is a parse error ({{@@}}, {{@=}}, {{@!}})", "{{@=}}", None, None),
    ("mustache with @<non-id-char> is a parse error ({{@@}}, {{@=}}, {{@!}})", "{{@!}}", None, None),
    ("inverse sections without {{else}}", "{{^foo}}x{{/foo}}", Some("test-module"), Some("Inverse sections (`{{^foo}}...{{/foo}}`) are not supported. Use `{{#unless foo}}...{{/unless}}` instead: \n\n|\n|  {{^foo}}x{{/foo}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 0)")),
    ("hash literals", "{{foo=bar}}", Some("test-module"), Some("Hash literals are not supported. Use named arguments (`{{helper foo=bar}}`) or the `hash` helper (`(hash foo=bar)`) instead: \n\n|\n|  {{foo=bar}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 0)")),
    ("hash literals", "{{foo =bar}}", Some("test-module"), Some("Hash literals are not supported. Use named arguments (`{{helper foo=bar}}`) or the `hash` helper (`(hash foo=bar)`) instead: \n\n|\n|  {{foo =bar}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 0)")),
    ("hash literals", "{{(foo=bar)}}", Some("test-module"), Some("Hash literals are not supported. Use named arguments (`{{helper foo=bar}}`) or the `hash` helper (`(hash foo=bar)`) instead: \n\n|\n|  (foo=bar)\n|\n\n(error occurred in 'test-module' @ line 1 : column 2)")),
    ("hash literals", "{{foo (a=b)}}", Some("test-module"), Some("Hash literals are not supported. Use named arguments (`{{helper foo=bar}}`) or the `hash` helper (`(hash foo=bar)`) instead: \n\n|\n|  (a=b)\n|\n\n(error occurred in 'test-module' @ line 1 : column 6)")),
    ("hash literals", "{{foo x=(a=b)}}", Some("test-module"), Some("Hash literals are not supported. Use named arguments (`{{helper foo=bar}}`) or the `hash` helper (`(hash foo=bar)`) instead: \n\n|\n|  (a=b)\n|\n\n(error occurred in 'test-module' @ line 1 : column 8)")),
    ("paths rooted in a sub-expression", "{{(foo).bar}}", Some("test-module"), Some("A path cannot start with a sub-expression. Use the `get` helper (`(get (foo) \"bar\")`) instead: \n\n|\n|  (foo).bar\n|\n\n(error occurred in 'test-module' @ line 1 : column 2)")),
    ("paths rooted in a sub-expression", "{{foo (bar).baz}}", Some("test-module"), Some("A path cannot start with a sub-expression. Use the `get` helper (`(get (foo) \"bar\")`) instead: \n\n|\n|  (bar).baz\n|\n\n(error occurred in 'test-module' @ line 1 : column 6)")),
    ("mustaches and comments inside an end tag", "<div></div {{x}}>", Some("test-module"), Some("Invalid end tag: closing tag must not contain mustaches: \n\n|\n|  {{x}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 11)")),
    ("mustaches and comments inside an end tag", "<div></div foo{{x}}>", Some("test-module"), Some("Invalid end tag: closing tag must not contain mustaches: \n\n|\n|  {{x}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 14)")),
    ("mustaches and comments inside an end tag", "<div></div/{{x}}>", Some("test-module"), Some("Invalid end tag: closing tag must not contain mustaches: \n\n|\n|  {{x}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 11)")),
    ("mustaches and comments inside an end tag", "<div></div {{! x}}>", Some("test-module"), Some("Invalid end tag: closing tag must not contain Handlebars comments: \n\n|\n|  {{! x}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 11)")),
    ("mustaches and comments inside an end tag", "<div></div{{x}}>", Some("test-module"), Some("Cannot use mustaches in an elements tagname: \n\n|\n|  {{x}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 10)")),
    ("mustaches and comments inside an end tag", "<div></{{x}}>", Some("test-module"), Some("Cannot use mustaches in an elements tagname: \n\n|\n|  {{x}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 7)")),
    ("mustaches in markup declarations", "<!-{{x}}-->", Some("test-module"), Some("Using a Handlebars mustache when in the `markupDeclarationOpen` state is not supported: \n\n|\n|  {{x}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 3)")),
    ("mustaches in markup declarations", "<!DOCTYPE {{x}}>", Some("test-module"), Some("Using a Handlebars mustache when in the `beforeDoctypeName` state is not supported: \n\n|\n|  {{x}}\n|\n\n(error occurred in 'test-module' @ line 1 : column 10)")),
    ("{{^foo}} without {{else}} is a syntax error", "{{^foo}}a{{/foo}}", None, None),
    ];

    #[test]
    fn match_upstream() {
        for (test, template, module_name, expected) in CASES {
            let message = error_message(template, *module_name);
            if let Some(expected) = expected {
                assert_eq!(&message, expected, "{test}");
            }
        }
    }

    #[test]
    fn recover_with_the_same_first_error() {
        for (test, template, module_name, _) in CASES {
            let strict = error_message(template, *module_name);
            let options = PreprocessOptions {
                module_name: module_name.map(|name| (*name).to_owned()),
                recover: true,
                ..Default::default()
            };
            let ast =
                preprocess(template, &options).unwrap_or_else(|error| panic!("{test}: {error}"));
            let errors = ast.errors.unwrap_or_default();
            assert_eq!(
                errors.first().map(ParseError::message),
                Some(strict),
                "{test}"
            );
        }
    }
}

mod tree {
    use super::*;

    #[test]
    fn text_and_mustaches() {
        let ast = parse("a {{b}} {{{c}}} {{d.e 1 \"s\" true null undefined k=(f g)}}");
        assert_eq!(
            outline(&ast),
            r#""a " {{b}} " " {{{c}}} " " {{d.e 1 "s" true null undefined k=(f g)}}"#
        );
    }

    #[test]
    fn path_heads() {
        let ast = parse("{{this}}{{this.a.b}}{{@a.b}}{{a.b}}");
        let heads: Vec<String> = ast
            .body
            .iter()
            .map(|node| match node {
                Statement::Mustache(MustacheStatement {
                    path: Expression::Path(path),
                    ..
                }) => format!("{:?}/{:?}", path.head, path.tail),
                other => panic!("{other:?}"),
            })
            .map(|text| text.split(", loc").next().unwrap_or_default().to_owned())
            .collect();
        assert!(heads[0].starts_with("This("), "{}", heads[0]);
        assert!(heads[1].starts_with("This("), "{}", heads[1]);
        assert!(
            heads[2].starts_with("At(AtHead { name: \"@a\""),
            "{}",
            heads[2]
        );
        assert!(
            heads[3].starts_with("Var(VarHead { name: \"a\""),
            "{}",
            heads[3]
        );
    }

    #[test]
    fn elements_and_attributes() {
        let ast = parse(
            r#"<div id="a" class={{b}} title="c {{d}} e" hidden {{on "click" f}} {{! g }}>x</div>"#,
        );
        assert_eq!(
            outline(&ast),
            r#"<div id="a" class={{b}} title=concat("c " {{d}} " e") hidden="" {{on "click" f}} {{! g }}>["x"]</>"#
        );
    }

    #[test]
    fn void_and_self_closing_elements() {
        let ast = parse("<br><input /><Foo />");
        assert_eq!(outline(&ast), "<br>[]</> <input/> <Foo/>");
        let br = first_element(&ast);
        assert_eq!(br.close_tag, None);
        assert!(!br.self_closing);
    }

    #[test]
    fn named_blocks_and_paths_as_tags() {
        let ast = parse("<Foo><:header>x</:header></Foo><foo.bar></foo.bar>");
        assert_eq!(
            outline(&ast),
            r#"<Foo>[<:header>["x"]</>]</> <foo.bar>[]</>"#
        );
        let Statement::Element(element) = &ast.body[1] else {
            panic!()
        };
        assert_eq!(element.path.tail, ["bar"]);
    }

    #[test]
    fn element_block_params() {
        let ast = parse("<Foo as |a b|>{{a}}</Foo>");
        assert_eq!(outline(&ast), "<Foo as |a b|>[{{a}}]</>");
        let element = first_element(&ast);
        let template = "<Foo as |a b|>{{a}}</Foo>";
        assert_eq!(located(template, &element.params[1].loc), "\"b\" 1:11-1:12");
    }

    #[test]
    fn blocks() {
        let ast = parse("{{#if a}}b{{else if c}}d{{else}}e{{/if}}");
        assert_eq!(
            outline(&ast),
            r#"{{#if a}}["b"]{{else chained}}[{{#if c}}["d"]{{else}}["e"]{{/}}]{{/}}"#
        );
        let ast = parse("{{#each xs as |x i|}}{{x}}{{/each}}");
        assert_eq!(outline(&ast), "{{#each xs as |x i|}}[{{x}}]{{/}}");
    }

    #[test]
    fn comments() {
        let ast = parse("<!-- a {{b}} -->{{! c }}{{!-- d --}}");
        // The value of a Handlebars comment leaves out the `--` marks.
        assert_eq!(outline(&ast), "<!-- a {{b}} --> {{! c }} {{! d }}");
    }

    #[test]
    fn entities_are_decoded_except_in_codemod_mode() {
        let template = r#"&amp;<div title="&lt;"></div>"#;
        assert_eq!(outline(&parse(template)), r#""&" <div title="<">[]</>"#);
        assert_eq!(
            outline(&parse_with(template, Mode::Codemod)),
            r#""&amp;" <div title="&lt;">[]</>"#
        );
    }

    #[test]
    fn whitespace_control_is_kept_in_codemod_mode() {
        let template = "  {{~a~}}  ";
        assert_eq!(outline(&parse(template)), "{{a}}");
        assert_eq!(
            outline(&parse_with(template, Mode::Codemod)),
            r#""  " {{a}} "  ""#
        );
    }

    #[test]
    fn locals_become_the_template_block_params() {
        let options = PreprocessOptions {
            locals: vec!["a".to_owned()],
            ..Default::default()
        };
        let ast = preprocess("{{a}}", &options).unwrap();
        assert_eq!(ast.block_params, ["a"]);
    }
}

mod locations {
    use super::*;

    #[test]
    fn template_and_statements() {
        let template = "a\n<div>{{b}}</div>";
        let ast = parse(template);
        assert_eq!(
            located(template, &ast.loc),
            "\"a\\n<div>{{b}}</div>\" 1:0-2:16"
        );
        assert_eq!(located(template, ast.body[0].loc()), "\"a\\n\" 1:0-2:0");
    }

    #[test]
    fn element_tags() {
        let template = "<div class=\"a\">x</div>";
        let ast = parse(template);
        let element = first_element(&ast);
        assert_eq!(
            located(template, &element.open_tag),
            "\"<div class=\\\"a\\\">\" 1:0-1:15"
        );
        let close_tag = element.close_tag.as_ref().unwrap();
        assert_eq!(located(template, close_tag), "\"</div>\" 1:16-1:22");
        assert_eq!(located(template, &element.path.loc), "\"div\" 1:1-1:4");
        let attribute = &element.attributes[0];
        assert_eq!(
            located(template, &attribute.loc),
            "\"class=\\\"a\\\"\" 1:5-1:14"
        );
        let AttrValue::Text(value) = &attribute.value else {
            panic!()
        };
        assert_eq!(located(template, &value.loc), "\"\\\"a\\\"\" 1:11-1:14");
    }

    #[test]
    fn concat_parts() {
        let template = "<div a=\"b {{c}}\"></div>";
        let ast = parse(template);
        let element = first_element(&ast);
        let AttrValue::Concat(concat) = &element.attributes[0].value else {
            panic!()
        };
        assert_eq!(
            located(template, &concat.loc),
            "\"\\\"b {{c}}\\\"\" 1:7-1:16"
        );
        assert_eq!(located(template, concat.parts[0].loc()), "\"b \" 1:8-1:10");
        assert_eq!(
            located(template, concat.parts[1].loc()),
            "\"{{c}}\" 1:10-1:15"
        );
    }

    #[test]
    fn astral_characters_in_attribute_values() {
        // Upstream reads "😀" as two UTF-16 code units, and the part's end
        // moves past the second one.
        let template = "<div a=\"😀{{b}}\"></div>";
        let ast = parse(template);
        let element = first_element(&ast);
        let AttrValue::Concat(concat) = &element.attributes[0].value else {
            panic!()
        };
        assert_eq!(located(template, concat.parts[0].loc()), "\"😀\" 1:8-1:10");
    }

    /// The source of each part of the first attribute's concatenation.
    fn concat_part_sources(template: &str, options: &PreprocessOptions) -> Vec<String> {
        let ast = preprocess(template, options)
            .unwrap_or_else(|error| panic!("{template:?} failed: {error}"));
        let element = first_element(&ast);
        let AttrValue::Concat(concat) = &element.attributes[0].value else {
            panic!("{template:?} has no concatenation")
        };
        let source = Source::new(template, None);
        concat
            .parts
            .iter()
            .map(|part| part.loc().as_string(&source).to_owned())
            .collect()
    }

    // Upstream gives a text part that one piece of text makes, such as one
    // character, an empty range. It also starts a part that begins with a
    // character reference one character before the reference ends, and a
    // part that begins a quoted value with a line break at the quote.
    #[test]
    fn each_text_part_covers_its_source() {
        let cases: &[(&str, &[&str])] = &[
            ("<p a=\"{{a}}-\"></p>", &["{{a}}", "-"]),
            ("<p a=\"{{a}}-{{b}}\"></p>", &["{{a}}", "-", "{{b}}"]),
            ("<p a=\"-{{a}}\"></p>", &["-", "{{a}}"]),
            ("<p a='{{a}}-'></p>", &["{{a}}", "-"]),
            ("<p a=\"{{a}}-x\"></p>", &["{{a}}", "-x"]),
            ("<p a=\"{{a}}\n\"></p>", &["{{a}}", "\n"]),
            ("<p a=\"{{a}}\r\n\"></p>", &["{{a}}", "\r\n"]),
            ("<p a=\"\nx{{a}}\"></p>", &["\nx", "{{a}}"]),
            ("<p a=\"{{a}}😀\"></p>", &["{{a}}", "😀"]),
            ("<p a=\"{{a}}&amp;\"></p>", &["{{a}}", "&amp;"]),
            ("<p a=\"{{a}}&amp;x\"></p>", &["{{a}}", "&amp;x"]),
            ("<p a=\"{{a}}&#x41;\"></p>", &["{{a}}", "&#x41;"]),
            ("<p a=\"{{a}}&\"></p>", &["{{a}}", "&"]),
            ("<p a=\"{{a~}}  -\"></p>", &["{{a~}}", "-"]),
        ];
        for mode in [Mode::Precompile, Mode::Codemod] {
            for recover in [false, true] {
                let options = PreprocessOptions {
                    mode,
                    recover,
                    ..Default::default()
                };
                for (template, expected) in cases {
                    // Codemod mode keeps whitespace control's spaces.
                    let expected: Vec<&str> = if mode == Mode::Codemod && template.contains('~') {
                        vec!["{{a~}}", "  -"]
                    } else {
                        expected.to_vec()
                    };
                    assert_eq!(
                        concat_part_sources(template, &options),
                        expected,
                        "{template:?} {mode:?} recover {recover}"
                    );
                }
            }
        }
    }

    #[test]
    fn an_awkward_unquoted_value_keeps_its_text_part() {
        let options = PreprocessOptions {
            recover: true,
            ..Default::default()
        };
        assert_eq!(
            concat_part_sources("<p a={{a}}-></p>", &options),
            ["{{a}}", "-"]
        );
    }

    #[test]
    fn block_programs_and_params() {
        let template = "{{#each xs as |x i|}}{{x}}{{else}}y{{/each}}";
        let ast = parse(template);
        let block = first_block(&ast);
        assert_eq!(located(template, &block.program.loc), "\"{{x}}\" 1:21-1:26");
        assert_eq!(
            located(template, &block.program.params[0].loc),
            "\"x\" 1:15-1:16"
        );
        assert_eq!(
            located(template, &block.program.params[1].loc),
            "\"i\" 1:17-1:18"
        );
        let inverse = block.inverse.as_ref().unwrap();
        assert_eq!(located(template, &inverse.loc), "\"y\" 1:34-1:35");
    }

    #[test]
    fn path_heads_and_empty_hashes() {
        let template = "{{this.a b}}";
        let ast = parse(template);
        let mustache = first_mustache(&ast);
        let Expression::Path(path) = &mustache.path else {
            panic!()
        };
        assert_eq!(located(template, path.head.loc()), "\"this\" 1:2-1:6");
        // Without a hash, an empty one is placed after the last param.
        assert_eq!(located(template, &mustache.hash.loc), "\"\" 1:10-1:10");
    }
}

mod details {
    //! Behaviour that the `@glimmer/syntax` tests do not cover, checked
    //! against it while porting.
    use super::*;

    #[test]
    fn a_lone_carriage_return_ends_a_line() {
        // Upstream gives this mustache line 2 but the element line 1, as its
        // `Source` does not count a lone `\r`. The port counts it everywhere.
        let template = "<p>\r{{a}}</p>";
        let ast = parse(template);
        let element = first_element(&ast);
        assert_eq!(
            located(template, &element.loc),
            "\"<p>\\r{{a}}</p>\" 1:0-2:9"
        );
        assert_eq!(
            located(template, element.children[1].loc()),
            "\"{{a}}\" 2:0-2:5"
        );
        assert_eq!(located(template, &ast.loc), "\"<p>\\r{{a}}</p>\" 1:0-2:9");
    }

    #[test]
    fn a_syntax_error_message_can_quote_another_position() {
        let template = "x\n  <div>";
        let options = PreprocessOptions::default();
        let Err(ParseError::Syntax(error)) = preprocess(template, &options) else {
            panic!("{template:?} did not give a syntax error")
        };
        assert!(error.message.ends_with("@ line 2 : column 2)"));
        let source = Source::new(template, None);
        assert_eq!(
            error.message_at(&source, 7, 30),
            error
                .message
                .replace("@ line 2 : column 2)", "@ line 7 : column 30)")
        );
    }

    #[test]
    fn block_params_in_an_end_tag_fail() {
        // `as |a|` is read as attributes, as @glimmer/syntax did before 0.89.
        // From 0.89 to 0.97 it fails with a TypeError.
        assert_eq!(
            error_message("<div></div as |a|>", None),
            "Invalid end tag: closing tag must not have attributes: \n\n|\n|  </div as \n|\n\n(error occurred in 'an unknown module' @ line 1 : column 5)"
        );
        assert_eq!(
            error_message("<div></div as|a|>", None),
            "Invalid end tag: closing tag must not have attributes: \n\n|\n|  </div as|a|\n|\n\n(error occurred in 'an unknown module' @ line 1 : column 5)"
        );
    }

    #[test]
    fn bracketed_block_params_in_a_block_fail() {
        // Upstream fails with a TypeError on one bracketed name, and keeps
        // the names as written when there are more.
        assert_eq!(
            error_message("{{#each list as |[x]|}}{{/each}}", None),
            "Invalid block parameters syntax: invalid identifier name `[x]`: \n\n|\n|  [x]\n|\n\n(error occurred in 'an unknown module' @ line 1 : column 17)"
        );
        assert_eq!(
            error_message("{{#each list as |y [x]|}}{{/each}}", None),
            "Invalid block parameters syntax: invalid identifier name `[x]`: \n\n|\n|  [x]\n|\n\n(error occurred in 'an unknown module' @ line 1 : column 19)"
        );
        // The same error as the angle bracket form.
        assert_eq!(
            error_message("<Foo as |[x]|></Foo>", None),
            "Invalid block parameters syntax: invalid identifier name `[x]`: \n\n|\n|  [x]\n|\n\n(error occurred in 'an unknown module' @ line 1 : column 9)"
        );
    }

    #[test]
    fn an_empty_head_fails_with_or_without_a_tail() {
        // Upstream gives these errors for an empty head on its own, and reads
        // `{{[].foo}}` as `{{foo}}`, `{{this.[].foo}}` as `{{this.foo}}`,
        // `{{@[].foo}}` as `{{@foo}}` and `{{[]/foo}}` as `{{foo}}`.
        let name = "Attempted to parse a path expression, but it was not valid. Paths must start with a-z or A-Z.";
        let at = "Attempted to parse a path expression, but it was not valid. Paths beginning with @ must start with a-z.";
        for (template, message, code, column) in [
            ("{{[]}}", name, "[]", 2),
            ("{{this.[]}}", name, "this.[]", 2),
            ("{{foo []}}", name, "[]", 6),
            ("{{foo k=[]}}", name, "[]", 8),
            ("{{@[]}}", at, "@[]", 2),
            ("{{[].foo}}", name, "[].foo", 2),
            ("{{[].foo.bar}}", name, "[].foo.bar", 2),
            ("{{this.[].foo}}", name, "this.[].foo", 2),
            ("{{[]/foo}}", name, "[]/foo", 2),
            ("{{@[].foo}}", at, "@[].foo", 2),
        ] {
            assert_eq!(
                error_message(template, Some("test-module")),
                format!("{message}: \n\n|\n|  {code}\n|\n\n(error occurred in 'test-module' @ line 1 : column {column})"),
                "{template}"
            );
        }
    }

    #[test]
    fn an_empty_tail_segment_is_kept() {
        let ast = parse("{{foo.[].bar}} {{foo.[]}}");
        let tails: Vec<Vec<String>> = ast
            .body
            .iter()
            .filter_map(|statement| match statement {
                Statement::Mustache(mustache) => match &mustache.path {
                    Expression::Path(path) => Some(path.tail.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        assert_eq!(tails, [vec!["", "bar"], vec![""]]);
    }

    #[test]
    fn mustaches_in_html_comments_are_comment_text() {
        let ast = parse("<!-- -{{x}} --{{y}} -->");
        assert_eq!(outline(&ast), "<!-- -{{x}} --{{y}} -->");
    }

    #[test]
    fn an_unclosed_start_tag_at_the_end_is_dropped() {
        // The tokenizer is left inside the tag, and upstream does not check.
        assert_eq!(outline(&parse("a<div")), r#""a""#);
    }

    #[test]
    fn array_literals_are_unsupported() {
        let options = PreprocessOptions {
            parse_options: glimmerust::handlebars::ParseOptions {
                square: glimmerust::handlebars::SquareSyntax::Node,
                ..Default::default()
            },
            ..Default::default()
        };
        let error = preprocess("{{foo [1]}}", &options).unwrap_err();
        assert!(matches!(error, ParseError::Unsupported(_)), "{error:?}");
    }
}

mod recovery {
    //! Templates with errors, read with `recover: true`.
    use super::*;

    fn recover(template: &str) -> (Template, Vec<String>) {
        let (ast, messages) = recover_messages(template);
        let errors = messages
            .iter()
            .map(|message| message.split(':').next().unwrap_or_default().to_owned())
            .collect();
        (ast, errors)
    }

    /// The recovered tree and the whole message of each error.
    fn recover_messages(template: &str) -> (Template, Vec<String>) {
        let options = PreprocessOptions {
            recover: true,
            ..Default::default()
        };
        let mut ast = preprocess(template, &options)
            .unwrap_or_else(|error| panic!("{template:?} failed: {error}"));
        let messages = ast
            .errors
            .take()
            .unwrap_or_default()
            .iter()
            .map(|error| error.message())
            .collect();
        (ast, messages)
    }

    /// Checks the outline of the recovered tree and the start of each error.
    fn recovers(template: &str, expected: &str, errors: &[&str]) {
        let (ast, found) = recover(template);
        assert_eq!(outline(&ast), expected, "{template:?}");
        assert_eq!(found, errors, "{template:?}");
    }

    #[test]
    fn a_valid_template_has_an_empty_error_list() {
        let (ast, errors) = recover("<div>{{foo}}</div>");
        assert_eq!(outline(&ast), "<div>[{{foo}}]</>");
        assert!(errors.is_empty());
    }

    #[test]
    fn strict_parsing_has_no_error_list() {
        assert_eq!(parse("<div></div>").errors, None);
    }

    #[test]
    fn an_unclosed_element_ends_with_the_template() {
        recovers("<div>a", r#"<div>["a"]</>"#, &["Unclosed element `div`"]);
        let (ast, _) = recover("<div>a");
        let div = first_element(&ast);
        assert_eq!(located("<div>a", &div.loc), "\"<div>a\" 1:0-1:6");
        assert_eq!(div.close_tag, None);
    }

    #[test]
    fn an_unclosed_element_ends_with_its_block() {
        recovers(
            "{{#if a}}<div>{{/if}}",
            "{{#if a}}[<div>[]</>]{{/}}",
            &["Unclosed element `div`"],
        );
    }

    #[test]
    fn nested_unclosed_elements_are_each_reported() {
        recovers(
            "<a><b>",
            "<a>[<b>[]</>]</>",
            &["Unclosed element `b`", "Unclosed element `a`"],
        );
    }

    #[test]
    fn a_mismatched_end_tag_closes_the_element_with_its_name() {
        recovers(
            "<a><b><c></a>x",
            r#"<a>[<b>[<c>[]</>]</>]</> "x""#,
            &[
                "Closing tag </a> did not match last open tag <c> (on line 1)",
                "Unclosed element `b`",
            ],
        );
    }

    #[test]
    fn an_end_tag_with_no_open_element_is_dropped() {
        recovers(
            "a</div>b",
            r#""a" "b""#,
            &["Closing tag </div> without an open tag"],
        );
        recovers(
            "<p>a</div>b</p>",
            r#"<p>["a" "b"]</>"#,
            &["Closing tag </div> did not match last open tag <p> (on line 1)"],
        );
    }

    #[test]
    fn an_end_tag_for_a_void_element_is_dropped() {
        recovers(
            "<input></input>",
            "<input>[]</>",
            &["<input> elements do not need end tags. You should remove it"],
        );
    }

    #[test]
    fn a_tag_unfinished_at_the_end_is_kept() {
        recovers(
            r#"<div class="a"#,
            r#"<div class="a">[]</>"#,
            &["The start tag of `div` is not closed with `>`"],
        );
        recovers(
            r#"<div {{on "click"}}"#,
            r#"<div {{on "click"}}>[]</>"#,
            &["The start tag of `div` is not closed with `>`"],
        );
        // The template's errors come before those found at its end.
        recovers(
            "<div>a</di",
            r#"<div>["a"]</>"#,
            &[
                "Unclosed element `div`",
                "The end tag is not closed with `>`",
            ],
        );
    }

    #[test]
    fn a_comment_unfinished_at_the_end_is_kept() {
        recovers(
            "<!-- a",
            "<!-- a-->",
            &["The comment is not closed with `-->`"],
        );
    }

    #[test]
    fn an_unsupported_path_becomes_the_nearest_supported_one() {
        recovers(
            "{{../foo/bar}}",
            "{{foo.bar}}",
            &["Changing context using \"../\" is not supported in Glimmer"],
        );
        recovers(
            "{{(foo).bar}}",
            "{{(foo)}}",
            &["A path cannot start with a sub-expression. Use the `get` helper (`(get (foo) \"bar\")`) instead"],
        );
        recovers(
            "{{if foo. bar}}",
            "{{if foo this bar}}",
            &["'.' is not a supported path in Glimmer; check for a path with a trailing '.'"],
        );
    }

    #[test]
    fn an_empty_head_becomes_this_or_at() {
        let name = "Attempted to parse a path expression, but it was not valid. Paths must start with a-z or A-Z.";
        let at = "Attempted to parse a path expression, but it was not valid. Paths beginning with @ must start with a-z.";
        recovers("{{[]}}", "{{this}}", &[name]);
        recovers("{{[].foo.bar}}", "{{this.foo.bar}}", &[name]);
        recovers("{{this.[].foo}}", "{{this.foo}}", &[name]);
        recovers("{{@[].foo}}", "{{@.foo}}", &[at]);
        recovers("{{x [].foo y}}", "{{x this.foo y}}", &[name]);
    }

    #[test]
    fn a_literal_called_as_a_helper_is_kept_as_the_path() {
        recovers(
            "{{(true)}}",
            "{{(true)}}",
            &[
                r#"BooleanLiteral "true" cannot be called as a sub-expression, replace (true) with true"#,
            ],
        );
    }

    #[test]
    fn hash_literals_become_hash_helper_calls() {
        let (ast, errors) = recover("{{foo (a=b)}}");
        assert_eq!(outline(&ast), "{{foo (hash a=b)}}");
        assert_eq!(errors.len(), 1);
        let Expression::SubExpression(hash) = &first_mustache(&ast).params[0] else {
            panic!("expected a sub-expression");
        };
        assert!(
            hash.path.loc().is_invisible(),
            "the invented path has no source"
        );
    }

    #[test]
    fn unsupported_handlebars_features_become_normal_nodes() {
        recovers(
            "{{> foo}}",
            "{{foo}}",
            &["Handlebars partials are not supported"],
        );
        recovers(
            "{{#> foo}}a{{/foo}}",
            r#"{{#foo}}["a"]{{/}}"#,
            &["Handlebars partial blocks are not supported"],
        );
        recovers(
            "{{* foo}}",
            "{{foo}}",
            &["Handlebars decorators are not supported"],
        );
        recovers(
            "{{^foo}}a{{/foo}}",
            r#"{{#foo}}[]{{else}}["a"]{{/}}"#,
            &["Inverse sections (`{{^foo}}...{{/foo}}`) are not supported. Use `{{#unless foo}}...{{/unless}}` instead"],
        );
    }

    #[test]
    fn misplaced_mustaches_are_left_out() {
        recovers(
            r#"<div {{"x"}}></div>"#,
            "<div>[]</>",
            &[r#"In <div ... {{"x"}} ..., {{"x"}} is not a valid modifier"#],
        );
        recovers("<div></div {{x}}>", "<div>[]</>", &["Invalid end tag"]);
    }

    #[test]
    fn a_block_inside_an_attribute_becomes_text() {
        recovers(
            r#"<div class="{{#if a}}x{{/if}}"></div>"#,
            r#"<div class="{{#if a}}x{{/if}}">[]</>"#,
            &["A block may only be used inside an HTML element or another block."],
        );
    }

    #[test]
    fn an_awkward_unquoted_value_becomes_a_concatenation() {
        recovers(
            "<div class=a{{b}}></div>",
            r#"<div class=concat("a" {{b}})>[]</>"#,
            &["An unquoted attribute value must be a string or a mustache, preceded by whitespace or a '=' character, and followed by whitespace, a '>' character, or '/>'"],
        );
    }

    #[test]
    fn block_params_errors_keep_the_valid_params() {
        recovers(
            "<Foo as |a b></Foo>",
            "<Foo as |a b|>[]</>",
            &["Invalid block parameters syntax"],
        );
        recovers(
            "<Foo as|a|></Foo>",
            "<Foo as |a|>[]</>",
            &["Invalid block parameters syntax"],
        );
        recovers(
            "<Foo as |a this|></Foo>",
            "<Foo as |a|>[]</>",
            &["Invalid block parameters syntax"],
        );
    }

    #[test]
    fn bracketed_block_params_in_a_block_are_left_out() {
        recovers(
            "{{#each list as |[x] y|}}{{y}}{{/each}}",
            "{{#each list as |y|}}[{{y}}]{{/}}",
            &["Invalid block parameters syntax"],
        );
        recovers(
            "{{#each list as |[x]|}}a{{/each}}",
            r#"{{#each list}}["a"]{{/}}"#,
            &["Invalid block parameters syntax"],
        );
        let template = "{{#each list as |[x] y|}}{{y}}{{/each}}";
        let (ast, _) = recover(template);
        let params = &first_block(&ast).program.params;
        assert_eq!(located(template, &params[0].loc), "\"y\" 1:21-1:22");
    }

    #[test]
    fn block_params_in_an_end_tag_are_left_out_as_attributes() {
        // Each of `as`, `|a` and `b|` is an attribute, reported and left out
        // as other attributes on an end tag are.
        recovers(
            "<div></div as |a b|>",
            "<div>[]</>",
            &["Invalid end tag", "Invalid end tag", "Invalid end tag"],
        );
        let (_, messages) = recover_messages("<div></div as |a|>");
        assert!(
            messages.iter().all(|message| message
                .starts_with("Invalid end tag: closing tag must not have attributes")),
            "{messages:?}"
        );
    }

    #[test]
    fn a_broken_mustache_inside_an_element_becomes_text() {
        recovers(
            "<p>{{foo bar=}}</p>",
            r#"<p>["{{foo bar=}}"]</>"#,
            &["Parse error on line 1"],
        );
    }
}
