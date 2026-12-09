//! Tests for `glimmerust::handlebars`, ported from `spec/parser.js` and
//! `spec/ast.js` in `@handlebars/parser`. The cases that pass JavaScript
//! functions as options are left out.

use glimmerust::handlebars::*;

fn ast_for(template: &str) -> String {
    match parse(template, ParseOptions::default()) {
        Ok(program) => Printer::default().program(&program),
        Err(error) => panic!("{template:?} failed to parse: {error}"),
    }
}

#[track_caller]
fn equals_ast(template: &str, expected: &str) {
    assert_eq!(
        ast_for(template),
        format!("{expected}\n"),
        "source: {template:?}"
    );
}

#[track_caller]
fn equals_ast_with(template: &str, options: ParseOptions, expected: &str) {
    let program = parse(template, options).unwrap();
    assert_eq!(
        Printer::default().program(&program),
        format!("{expected}\n"),
        "source: {template:?}"
    );
}

#[track_caller]
fn should_throw(template: &str, message: &str) {
    match parse(template, ParseOptions::default()) {
        Ok(_) => panic!("{template:?} did not fail"),
        Err(error) => assert!(
            error.message.contains(message),
            "{template:?} failed with {:?}, which does not contain {message:?}",
            error.message
        ),
    }
}

fn first(program: &Program) -> &Statement {
    &program.body[0]
}

fn content_value(statement: &Statement) -> &str {
    match statement {
        Statement::Content(content) => &content.value,
        other => panic!("expected content, got {other:?}"),
    }
}

fn block(statement: &Statement) -> &BlockStatement {
    match statement {
        Statement::Block(block) => block,
        other => panic!("expected a block, got {other:?}"),
    }
}

fn path(statement: &Statement) -> &PathExpression {
    match statement {
        Statement::Mustache(MustacheStatement {
            path: Expression::Path(path),
            ..
        }) => path,
        other => panic!("expected a mustache with a path, got {other:?}"),
    }
}

/// A port of `lib/printer.js` in `@handlebars/parser`, including how its
/// padding goes below zero after each program.
#[derive(Default)]
struct Printer {
    padding: i32,
}

impl Printer {
    fn pad(&self, text: &str) -> String {
        format!("{}{text}\n", "  ".repeat(self.padding.max(0) as usize))
    }

    fn program(&mut self, program: &Program) -> String {
        let mut out = String::new();
        if let Some(params) = &program.block_params {
            let names: String = params.iter().map(|name| format!(" {name}")).collect();
            out += &self.pad(&format!("BLOCK PARAMS: [{names} ]"));
        }
        for statement in &program.body {
            out += &self.statement(statement);
        }
        self.padding -= 1;
        out
    }

    fn statement(&mut self, statement: &Statement) -> String {
        match statement {
            Statement::Mustache(mustache) if mustache.decorator => {
                let body = self.call_body(&mustache.path, &mustache.params, mustache.hash.as_ref());
                self.pad(&format!("{{{{ DIRECTIVE {body} }}}}"))
            }
            Statement::Mustache(mustache) => {
                let body = if mustache.params.is_empty() && mustache.hash.is_none() {
                    self.expression(&mustache.path)
                } else {
                    self.call_body(&mustache.path, &mustache.params, mustache.hash.as_ref())
                };
                self.pad(&format!("{{{{ {body} }}}}"))
            }
            Statement::Block(block) => {
                let mut out = self.pad(if block.decorator {
                    "DIRECTIVE BLOCK:"
                } else {
                    "BLOCK:"
                });
                self.padding += 1;
                let body = self.call_body(&block.path, &block.params, block.hash.as_ref());
                out += &self.pad(&body);
                if let Some(program) = &block.program {
                    out += &self.pad("PROGRAM:");
                    self.padding += 1;
                    out += &self.program(program);
                    self.padding -= 1;
                }
                if let Some(inverse) = &block.inverse {
                    if block.program.is_some() {
                        self.padding += 1;
                    }
                    out += &self.pad("{{^}}");
                    self.padding += 1;
                    out += &self.program(inverse);
                    self.padding -= 1;
                    if block.program.is_some() {
                        self.padding -= 1;
                    }
                }
                self.padding -= 1;
                out
            }
            Statement::Partial(partial) => {
                let mut content = format!("PARTIAL:{}", partial.name.original());
                if let Some(param) = partial.params.first() {
                    content += &format!(" {}", self.expression(param));
                }
                if let Some(hash) = &partial.hash {
                    content += &format!(" {}", self.hash(hash));
                }
                self.pad(&format!("{{{{> {content} }}}}"))
            }
            Statement::PartialBlock(partial) => {
                let mut content = format!("PARTIAL BLOCK:{}", partial.name.original());
                if let Some(param) = partial.params.first() {
                    content += &format!(" {}", self.expression(param));
                }
                if let Some(hash) = &partial.hash {
                    content += &format!(" {}", self.hash(hash));
                }
                content += &format!(" {}", self.pad("PROGRAM:"));
                self.padding += 1;
                content += &self.program(&partial.program);
                self.padding -= 1;
                self.pad(&format!("{{{{> {content} }}}}"))
            }
            Statement::Content(content) => self.pad(&format!("CONTENT[ '{}' ]", content.value)),
            Statement::Comment(comment) => self.pad(&format!("{{{{! '{}' }}}}", comment.value)),
            Statement::Invalid(invalid) => self.pad(&format!("INVALID[ '{}' ]", invalid.text)),
        }
    }

    fn call_body(
        &mut self,
        path: &Expression,
        params: &[Expression],
        hash: Option<&Hash>,
    ) -> String {
        let mut out = self.expression(path);
        if !params.is_empty() {
            let params: Vec<String> = params.iter().map(|param| self.expression(param)).collect();
            out += &format!(" [{}]", params.join(", "));
        }
        if let Some(hash) = hash {
            out += &format!(" {}", self.hash(hash));
        }
        out
    }

    fn hash(&mut self, hash: &Hash) -> String {
        format!("HASH{{{}}}", self.pairs(&hash.pairs))
    }

    fn pairs(&mut self, pairs: &[HashPair]) -> String {
        let pairs: Vec<String> = pairs
            .iter()
            .map(|pair| format!("{}={}", pair.key, self.expression(&pair.value)))
            .collect();
        pairs.join(" ")
    }

    fn expression(&mut self, expression: &Expression) -> String {
        match expression {
            Expression::Path(path) => {
                let head = match &path.head {
                    Some(PathHead::Name(name)) => name.clone(),
                    Some(PathHead::Expression(head)) => format!("[{}]", self.expression(head)),
                    None => String::new(),
                };
                let mut segments = vec![head];
                segments.extend(path.tail.iter().cloned());
                let prefix = if path.data {
                    "@"
                } else if path.this {
                    "this."
                } else {
                    ""
                };
                format!("p%{prefix}{}", segments.join("/"))
            }
            Expression::SubExpression(sexpr) => {
                format!(
                    "({})",
                    self.call_body(&sexpr.path, &sexpr.params, sexpr.hash.as_ref())
                )
            }
            Expression::String(literal) => format!("\"{}\"", literal.value),
            Expression::Number(_) => format!("n%{}", expression.original()),
            Expression::Boolean(literal) => format!("b%{}", literal.value),
            Expression::Undefined(_) => "UNDEFINED".to_owned(),
            Expression::Null(_) => "NULL".to_owned(),
            Expression::HashLiteral(literal) => format!("Hash{{{}}}", self.pairs(&literal.pairs)),
            Expression::ArrayLiteral(literal) => {
                let items: Vec<String> = literal
                    .items
                    .iter()
                    .map(|item| self.expression(item))
                    .collect();
                format!("Array[{}]", items.join(", "))
            }
        }
    }
}

mod parser {
    use super::*;

    #[test]
    fn parses_simple_mustaches() {
        equals_ast("{{123}}", "{{ n%123 }}");
        equals_ast("{{\"foo\"}}", "{{ \"foo\" }}");
        equals_ast("{{false}}", "{{ b%false }}");
        equals_ast("{{true}}", "{{ b%true }}");
        equals_ast("{{foo}}", "{{ p%foo }}");
        equals_ast("{{foo?}}", "{{ p%foo? }}");
        equals_ast("{{foo_}}", "{{ p%foo_ }}");
        equals_ast("{{foo-}}", "{{ p%foo- }}");
        equals_ast("{{foo:}}", "{{ p%foo: }}");
    }

    #[test]
    fn parses_simple_mustaches_with_data() {
        equals_ast("{{@foo}}", "{{ p%@foo }}");
    }

    #[test]
    fn parses_simple_mustaches_with_data_paths() {
        equals_ast("{{@../foo}}", "{{ p%@foo }}");
    }

    #[test]
    fn parses_mustaches_with_paths() {
        equals_ast("{{foo/bar}}", "{{ p%foo/bar }}");
        equals_ast("{{foo.bar}}", "{{ p%foo/bar }}");
        equals_ast("{{foo.#bar}}", "{{ p%foo/#bar }}");
        equals_ast("{{@foo.#bar}}", "{{ p%@foo/#bar }}");
        equals_ast("{{this/foo}}", "{{ p%foo }}");
        equals_ast("{{this.foo}}", "{{ p%this.foo }}");
        equals_ast("{{this.#foo}}", "{{ p%this.#foo }}");
    }

    #[test]
    fn parses_mustaches_with_a_dash_in_a_path() {
        equals_ast("{{foo-bar}}", "{{ p%foo-bar }}");
    }

    #[test]
    fn parses_mustaches_with_escaped_brackets_in_a_path() {
        equals_ast("{{[foo[\\]]}}", "{{ p%foo[] }}");
    }

    #[test]
    fn parses_an_escaped_backslash_in_a_path() {
        equals_ast("{{[foo\\\\]}}", "{{ p%foo\\ }}");
    }

    #[test]
    fn parses_hash_literals() {
        equals_ast("{{(foo=bar)}}", "{{ Hash{foo=p%bar} }}");
    }

    #[test]
    fn parses_array_literals() {
        let options = ParseOptions {
            square: SquareSyntax::Node,
            ..ParseOptions::default()
        };
        equals_ast_with("{{[foo bar]}}", options, "{{ Array[p%foo, p%bar] }}");
        equals_ast_with(
            "{{[foo bar].baz}}",
            options,
            "{{ p%[Array[p%foo, p%bar]]/baz }}",
        );
    }

    #[test]
    fn parses_mustaches_that_are_hash_literals() {
        equals_ast("{{foo=bar}}", "{{ Hash{foo=p%bar} }}");
    }

    #[test]
    fn parses_mustaches_with_parameters() {
        equals_ast("{{foo bar}}", "{{ p%foo [p%bar] }}");
        equals_ast("{{this.foo bar}}", "{{ p%this.foo [p%bar] }}");
        equals_ast("{{this.foo this.bar}}", "{{ p%this.foo [p%this.bar] }}");
        equals_ast("{{this.#foo this.#bar}}", "{{ p%this.#foo [p%this.#bar] }}");
        equals_ast("{{foo.#bar foo.#baz}}", "{{ p%foo/#bar [p%foo/#baz] }}");
        equals_ast("{{@foo.#bar @foo.#baz}}", "{{ p%@foo/#bar [p%@foo/#baz] }}");
    }

    #[test]
    fn parses_mustaches_with_string_parameters() {
        equals_ast("{{foo bar \"baz\" }}", "{{ p%foo [p%bar, \"baz\"] }}");
        equals_ast(
            "{{this.foo bar \"baz\" }}",
            "{{ p%this.foo [p%bar, \"baz\"] }}",
        );
        equals_ast(
            "{{this.#foo bar \"baz\" }}",
            "{{ p%this.#foo [p%bar, \"baz\"] }}",
        );
        equals_ast(
            "{{@item.#foo bar \"baz\" }}",
            "{{ p%@item/#foo [p%bar, \"baz\"] }}",
        );
    }

    #[test]
    fn parses_mustaches_with_number_parameters() {
        equals_ast("{{foo 1}}", "{{ p%foo [n%1] }}");
        equals_ast("{{this.foo 1}}", "{{ p%this.foo [n%1] }}");
        equals_ast("{{this.#foo 1}}", "{{ p%this.#foo [n%1] }}");
    }

    #[test]
    fn parses_mustaches_with_boolean_parameters() {
        equals_ast("{{foo true}}", "{{ p%foo [b%true] }}");
        equals_ast("{{foo false}}", "{{ p%foo [b%false] }}");
    }

    #[test]
    fn parses_mustaches_with_undefined_and_null_paths() {
        equals_ast("{{undefined}}", "{{ UNDEFINED }}");
        equals_ast("{{null}}", "{{ NULL }}");
    }

    #[test]
    fn parses_mustaches_with_undefined_and_null_parameters() {
        equals_ast("{{foo undefined null}}", "{{ p%foo [UNDEFINED, NULL] }}");
    }

    #[test]
    fn parses_mustaches_with_data_parameters() {
        equals_ast("{{foo @bar}}", "{{ p%foo [p%@bar] }}");
    }

    #[test]
    fn parses_mustaches_with_hash_arguments() {
        equals_ast("{{foo bar=baz}}", "{{ p%foo HASH{bar=p%baz} }}");
        equals_ast("{{foo bar=1}}", "{{ p%foo HASH{bar=n%1} }}");
        equals_ast("{{foo bar=true}}", "{{ p%foo HASH{bar=b%true} }}");
        equals_ast("{{foo bar=false}}", "{{ p%foo HASH{bar=b%false} }}");
        equals_ast("{{foo bar=@baz}}", "{{ p%foo HASH{bar=p%@baz} }}");
        equals_ast(
            "{{foo bar=baz bat=bam}}",
            "{{ p%foo HASH{bar=p%baz bat=p%bam} }}",
        );
        equals_ast(
            "{{foo bar=baz bat=\"bam\"}}",
            "{{ p%foo HASH{bar=p%baz bat=\"bam\"} }}",
        );
        equals_ast("{{foo bat='bam'}}", "{{ p%foo HASH{bat=\"bam\"} }}");
        equals_ast(
            "{{foo omg bar=baz bat=\"bam\"}}",
            "{{ p%foo [p%omg] HASH{bar=p%baz bat=\"bam\"} }}",
        );
        equals_ast(
            "{{foo omg bar=baz bat=\"bam\" baz=1}}",
            "{{ p%foo [p%omg] HASH{bar=p%baz bat=\"bam\" baz=n%1} }}",
        );
        equals_ast(
            "{{foo omg bar=baz bat=\"bam\" baz=true}}",
            "{{ p%foo [p%omg] HASH{bar=p%baz bat=\"bam\" baz=b%true} }}",
        );
        equals_ast(
            "{{foo omg bar=baz bat=\"bam\" baz=false}}",
            "{{ p%foo [p%omg] HASH{bar=p%baz bat=\"bam\" baz=b%false} }}",
        );
    }

    #[test]
    fn parses_contents_followed_by_a_mustache() {
        equals_ast("foo bar {{baz}}", "CONTENT[ 'foo bar ' ]\n{{ p%baz }}");
    }

    #[test]
    fn parses_a_partial() {
        equals_ast("{{> foo }}", "{{> PARTIAL:foo }}");
        equals_ast("{{> \"foo\" }}", "{{> PARTIAL:foo }}");
        equals_ast("{{> 1 }}", "{{> PARTIAL:1 }}");
    }

    #[test]
    fn parses_a_partial_with_context() {
        equals_ast("{{> foo bar}}", "{{> PARTIAL:foo p%bar }}");
    }

    #[test]
    fn parses_a_partial_with_hash() {
        equals_ast("{{> foo bar=bat}}", "{{> PARTIAL:foo HASH{bar=p%bat} }}");
    }

    #[test]
    fn parses_a_partial_with_context_and_hash() {
        equals_ast(
            "{{> foo bar bat=baz}}",
            "{{> PARTIAL:foo p%bar HASH{bat=p%baz} }}",
        );
    }

    #[test]
    fn parses_a_partial_with_a_complex_name() {
        equals_ast(
            "{{> shared/partial?.bar}}",
            "{{> PARTIAL:shared/partial?.bar }}",
        );
    }

    #[test]
    fn parses_partial_blocks() {
        equals_ast(
            "{{#> foo}}bar{{/foo}}",
            "{{> PARTIAL BLOCK:foo PROGRAM:\n  CONTENT[ 'bar' ]\n }}",
        );
    }

    #[test]
    fn handles_a_partial_block_mismatch() {
        should_throw(
            "{{#> goodbyes}}{{/hellos}}",
            "goodbyes doesn't match hellos",
        );
    }

    #[test]
    fn parses_partial_blocks_with_arguments() {
        equals_ast(
            "{{#> foo context hash=value}}bar{{/foo}}",
            "{{> PARTIAL BLOCK:foo p%context HASH{hash=p%value} PROGRAM:\n  CONTENT[ 'bar' ]\n }}",
        );
    }

    #[test]
    fn parses_a_comment() {
        equals_ast("{{! this is a comment }}", "{{! ' this is a comment ' }}");
    }

    #[test]
    fn parses_a_multi_line_comment() {
        equals_ast(
            "{{!\nthis is a multi-line comment\n}}",
            "{{! '\nthis is a multi-line comment\n' }}",
        );
    }

    #[test]
    fn parses_an_inverse_section() {
        equals_ast(
            "{{#foo}} bar {{^}} baz {{/foo}}",
            "BLOCK:\n  p%foo\n  PROGRAM:\n    CONTENT[ ' bar ' ]\n  {{^}}\n    CONTENT[ ' baz ' ]",
        );
    }

    #[test]
    fn parses_an_else_style_inverse_section() {
        equals_ast(
            "{{#foo}} bar {{else}} baz {{/foo}}",
            "BLOCK:\n  p%foo\n  PROGRAM:\n    CONTENT[ ' bar ' ]\n  {{^}}\n    CONTENT[ ' baz ' ]",
        );
    }

    #[test]
    fn parses_multiple_inverse_sections() {
        equals_ast(
            "{{#foo}} bar {{else if bar}}{{else}} baz {{/foo}}",
            "BLOCK:\n  p%foo\n  PROGRAM:\n    CONTENT[ ' bar ' ]\n  {{^}}\n    BLOCK:\n      p%if [p%bar]\n      PROGRAM:\n      {{^}}\n        CONTENT[ ' baz ' ]",
        );
    }

    #[test]
    fn parses_empty_blocks() {
        equals_ast("{{#foo}}{{/foo}}", "BLOCK:\n  p%foo\n  PROGRAM:");
    }

    #[test]
    fn parses_empty_blocks_with_empty_inverse_sections() {
        equals_ast(
            "{{#foo}}{{^}}{{/foo}}",
            "BLOCK:\n  p%foo\n  PROGRAM:\n  {{^}}",
        );
        equals_ast(
            "{{#foo}}{{else}}{{/foo}}",
            "BLOCK:\n  p%foo\n  PROGRAM:\n  {{^}}",
        );
    }

    #[test]
    fn parses_non_empty_blocks_with_empty_inverse_sections() {
        equals_ast(
            "{{#foo}} bar {{^}}{{/foo}}",
            "BLOCK:\n  p%foo\n  PROGRAM:\n    CONTENT[ ' bar ' ]\n  {{^}}",
        );
        equals_ast(
            "{{#foo}} bar {{else}}{{/foo}}",
            "BLOCK:\n  p%foo\n  PROGRAM:\n    CONTENT[ ' bar ' ]\n  {{^}}",
        );
    }

    #[test]
    fn parses_empty_blocks_with_non_empty_inverse_sections() {
        equals_ast(
            "{{#foo}}{{^}} bar {{/foo}}",
            "BLOCK:\n  p%foo\n  PROGRAM:\n  {{^}}\n    CONTENT[ ' bar ' ]",
        );
        equals_ast(
            "{{#foo}}{{else}} bar {{/foo}}",
            "BLOCK:\n  p%foo\n  PROGRAM:\n  {{^}}\n    CONTENT[ ' bar ' ]",
        );
    }

    #[test]
    fn parses_a_standalone_inverse_section() {
        equals_ast(
            "{{^foo}}bar{{/foo}}",
            "BLOCK:\n  p%foo\n  {{^}}\n    CONTENT[ 'bar' ]",
        );
    }

    #[test]
    fn throws_on_an_old_inverse_section() {
        should_throw("{{else foo}}bar{{/foo}}", "Parse error on line 1");
    }

    #[test]
    fn parses_a_block_with_block_params() {
        equals_ast(
            "{{#foo as |bar baz|}}content{{/foo}}",
            "BLOCK:\n  p%foo\n  PROGRAM:\n    BLOCK PARAMS: [ bar baz ]\n    CONTENT[ 'content' ]",
        );
    }

    #[test]
    fn parses_sub_expressions_as_callables() {
        equals_ast("{{(my-helper foo)}}", "{{ (p%my-helper [p%foo]) }}");
        equals_ast(
            "{{(my-helper foo) bar}}",
            "{{ (p%my-helper [p%foo]) [p%bar] }}",
        );
        equals_ast("{{((my-helper foo))}}", "{{ ((p%my-helper [p%foo])) }}");
        equals_ast(
            "{{((my-helper foo) bar)}}",
            "{{ ((p%my-helper [p%foo]) [p%bar]) }}",
        );
        equals_ast(
            "{{my-helper ((foo) bar) baz=((foo bar))}}",
            "{{ p%my-helper [((p%foo) [p%bar])] HASH{baz=((p%foo [p%bar]))} }}",
        );
    }

    #[test]
    fn parses_paths_with_sub_expressions_as_the_root() {
        equals_ast(
            "{{(my-helper foo).bar}}",
            "{{ p%[(p%my-helper [p%foo])]/bar }}",
        );
        equals_ast(
            "{{((my-helper foo).bar baz)}}",
            "{{ (p%[(p%my-helper [p%foo])]/bar [p%baz]) }}",
        );
        equals_ast(
            "{{(foo (my-helper bar).baz)}}",
            "{{ (p%foo [p%[(p%my-helper [p%bar])]/baz]) }}",
        );
        equals_ast(
            "{{(foo bar=(my-helper baz).qux)}}",
            "{{ (p%foo HASH{bar=p%[(p%my-helper [p%baz])]/qux}) }}",
        );
    }

    #[test]
    fn parses_inverse_blocks_with_block_params() {
        equals_ast(
            "{{^foo as |bar baz|}}content{{/foo}}",
            "BLOCK:\n  p%foo\n  {{^}}\n    BLOCK PARAMS: [ bar baz ]\n    CONTENT[ 'content' ]",
        );
        equals_ast(
            "{{#foo}}{{else foo as |bar baz|}}content{{/foo}}",
            "BLOCK:\n  p%foo\n  PROGRAM:\n  {{^}}\n    BLOCK:\n      p%foo\n      PROGRAM:\n        BLOCK PARAMS: [ bar baz ]\n        CONTENT[ 'content' ]",
        );
    }

    #[test]
    fn raises_parse_errors() {
        should_throw("foo{{^}}bar", "Parse error on line 1");
        should_throw("{{foo}", "Parse error on line 1");
        should_throw("{{foo &}}", "Parse error on line 1");
        should_throw("{{#goodbyes}}{{/hellos}}", "goodbyes doesn't match hellos");
        should_throw(
            "{{{{goodbyes}}}} {{{{/hellos}}}}",
            "goodbyes doesn't match hellos",
        );
    }

    #[test]
    fn handles_invalid_paths() {
        should_throw("{{foo/../bar}}", "Invalid path: foo/.. - 1:2");
        should_throw("{{foo/./bar}}", "Invalid path: foo/. - 1:2");
        should_throw("{{foo/this/bar}}", "Invalid path: foo/this - 1:2");
    }

    #[test]
    fn reports_the_line_number_of_errors() {
        should_throw("hello\nmy\n{{foo}", "Parse error on line 3");
        should_throw("hello\n\nmy\n\n{{foo}", "Parse error on line 5");
        should_throw("\n\nhello\n\nmy\n\n{{foo}", "Parse error on line 7");
    }

    #[test]
    fn parses_directives() {
        equals_ast(
            "{{#* foo}}{{/foo}}",
            "DIRECTIVE BLOCK:\n  p%foo\n  PROGRAM:",
        );
        equals_ast("{{* foo}}", "{{ DIRECTIVE p%foo }}");
        should_throw("{{#* foo}}{{^}}{{/foo}}", "Unexpected inverse");
    }

    #[test]
    fn tracks_program_locations() {
        // GH1024
        let source =
            "\n  {{#if foo}}\n    {{bar}}\n       {{else}}    {{baz}}\n\n     {{/if}}\n    ";
        let program = parse(source, ParseOptions::default()).unwrap();
        let block = block(&program.body[1]);
        let program_loc = block.program.as_ref().unwrap().loc.unwrap();
        let inverse_loc = block.inverse.as_ref().unwrap().loc.unwrap();
        // Lines 2:13 to 4:7, and 4:15 to 6:5.
        assert_eq!(&source[..program_loc.start], "\n  {{#if foo}}");
        assert_eq!(&source[program_loc.end..program_loc.end + 8], "{{else}}");
        assert_eq!(
            &source[inverse_loc.start - 8..inverse_loc.start],
            "{{else}}"
        );
        assert_eq!(&source[inverse_loc.end..], "{{/if}}\n    ");
    }
}

mod ast {
    use super::*;

    fn raw(template: &str) -> Program {
        parse_without_processing(template, ParseOptions::default()).unwrap()
    }

    fn processed(template: &str) -> Program {
        parse(template, ParseOptions::default()).unwrap()
    }

    #[test]
    fn whitespace_control_with_parse() {
        let ast = processed("  {{~comment~}} ");
        assert_eq!(content_value(&ast.body[0]), "");
        assert_eq!(content_value(&ast.body[2]), "");

        let ast = processed(" {{# comment~}} \nfoo\n {{~/comment}}");
        assert_eq!(content_value(&ast.body[0]), "");
        let program = block(&ast.body[1]).program.as_ref().unwrap();
        assert_eq!(content_value(first(program)), "foo");
    }

    #[test]
    fn whitespace_control_with_parse_without_processing() {
        let ast = raw("  {{~comment~}} ");
        assert_eq!(content_value(&ast.body[0]), "  ");
        assert_eq!(content_value(&ast.body[2]), " ");

        let ast = raw(" {{# comment~}} \nfoo\n {{~/comment}}");
        assert_eq!(content_value(&ast.body[0]), " ");
        let program = block(&ast.body[1]).program.as_ref().unwrap();
        assert_eq!(content_value(first(program)), " \nfoo\n ");
    }

    #[test]
    fn path_details() {
        let path = path(first(&processed("{{this}}"))).clone();
        assert_eq!(path.original, "this");
        assert_eq!(path.head, None);
        assert!(path.tail.is_empty());
        assert!(path.parts().is_empty());

        let path = path_of("{{this.bar}}");
        assert_eq!(path.original, "this.bar");
        assert_eq!(path.head, Some(PathHead::Name("bar".into())));
        assert!(path.tail.is_empty());
        assert_eq!(path.parts(), ["bar"]);

        let path = path_of("{{this.#bar}}");
        assert_eq!(path.original, "this.#bar");
        assert_eq!(path.head, Some(PathHead::Name("#bar".into())));
        assert_eq!(path.parts(), ["#bar"]);

        let path = path_of("{{foo.bar}}");
        assert_eq!(path.original, "foo.bar");
        assert_eq!(path.head, Some(PathHead::Name("foo".into())));
        assert_eq!(path.tail, ["bar"]);
        assert_eq!(path.parts(), ["foo", "bar"]);

        let path = path_of("{{foo.#bar}}");
        assert_eq!(path.original, "foo.#bar");
        assert_eq!(path.tail, ["#bar"]);
        assert_eq!(path.parts(), ["foo", "#bar"]);
    }

    fn path_of(template: &str) -> PathExpression {
        path(first(&processed(template))).clone()
    }

    #[test]
    fn does_not_mark_mustaches_as_standalone() {
        let ast = processed("  {{comment}} ");
        assert!(!content_value(&ast.body[0]).is_empty());
        assert!(!content_value(&ast.body[2]).is_empty());
    }

    #[test]
    fn blocks_without_processing() {
        let ast = raw(" {{# comment}} \nfoo\n {{else}} \n  bar \n  {{/comment}} ");
        let outer = block(&ast.body[1]);
        assert_eq!(content_value(&ast.body[0]), " ");
        assert_eq!(
            content_value(first(outer.program.as_ref().unwrap())),
            " \nfoo\n "
        );
        assert_eq!(
            content_value(first(outer.inverse.as_ref().unwrap())),
            " \n  bar \n  "
        );
        assert_eq!(content_value(&ast.body[2]), " ");

        let ast = raw("{{# comment}} \nfoo\n {{/comment}}");
        assert_eq!(
            content_value(first(block_program(&ast.body[0]))),
            " \nfoo\n "
        );

        let ast = raw("{{# comment}} \n{{foo}}\n {{/comment}}");
        let program = block_program(&ast.body[0]);
        assert_eq!(content_value(&program.body[0]), " \n");
        assert_eq!(path(&program.body[1]).original, "foo");
        assert_eq!(content_value(&program.body[2]), "\n ");

        let ast =
            raw("{{#foo}} \n{{# comment}} \nfoo\n {{else}} \n  bar \n  {{/comment}} \n{{/foo}}");
        let body = &block_program(&ast.body[0]).body;
        assert_eq!(content_value(&body[0]), " \n");
        let inner = block(&body[1]);
        assert_eq!(
            content_value(first(inner.program.as_ref().unwrap())),
            " \nfoo\n "
        );
        assert_eq!(
            content_value(first(inner.inverse.as_ref().unwrap())),
            " \n  bar \n  "
        );

        let ast = raw("test\n{{# comment}} \nfoo\n {{else}} \n  bar \n  {{/comment}} ");
        let inner = block(&ast.body[1]);
        assert_eq!(
            content_value(first(inner.program.as_ref().unwrap())),
            " \nfoo\n "
        );
        assert_eq!(
            content_value(first(inner.inverse.as_ref().unwrap())),
            " \n  bar \n  "
        );
        assert_eq!(content_value(&ast.body[2]), " ");
    }

    fn block_program(statement: &Statement) -> &Program {
        block(statement).program.as_ref().unwrap()
    }

    #[test]
    fn marks_block_mustaches_as_standalone() {
        let ast = processed(" {{# comment}} \nfoo\n {{else}} \n  bar \n  {{/comment}} ");
        let inner = block(&ast.body[1]);
        assert_eq!(content_value(&ast.body[0]), "");
        assert_eq!(
            content_value(first(inner.program.as_ref().unwrap())),
            "foo\n"
        );
        assert_eq!(
            content_value(first(inner.inverse.as_ref().unwrap())),
            "  bar \n"
        );
        assert_eq!(content_value(&ast.body[2]), "");

        let ast = processed("{{# comment}} \nfoo\n {{/comment}}");
        assert_eq!(content_value(first(block_program(&ast.body[0]))), "foo\n");

        let ast = processed("{{# comment}} \n{{foo}}\n {{/comment}}");
        let program = block_program(&ast.body[0]);
        assert_eq!(content_value(&program.body[0]), "");
        assert_eq!(path(&program.body[1]).original, "foo");
        assert_eq!(content_value(&program.body[2]), "\n");
    }

    #[test]
    fn marks_nested_block_mustaches_as_standalone() {
        let ast = processed(
            "{{#foo}} \n{{# comment}} \nfoo\n {{else}} \n  bar \n  {{/comment}} \n{{/foo}}",
        );
        let body = &block_program(&ast.body[0]).body;
        let inner = block(&body[1]);
        assert_eq!(content_value(&body[0]), "");
        assert_eq!(
            content_value(first(inner.program.as_ref().unwrap())),
            "foo\n"
        );
        assert_eq!(
            content_value(first(inner.inverse.as_ref().unwrap())),
            "  bar \n"
        );
    }

    #[test]
    fn does_not_mark_nested_block_mustaches_as_standalone() {
        let ast =
            processed("{{#foo}} {{# comment}} \nfoo\n {{else}} \n  bar \n  {{/comment}} {{/foo}}");
        let body = &block_program(&ast.body[0]).body;
        let inner = block(&body[1]);
        assert_eq!(
            content_value(first(inner.program.as_ref().unwrap())),
            " \nfoo\n"
        );
        assert_eq!(
            content_value(first(inner.inverse.as_ref().unwrap())),
            "  bar \n  "
        );

        let ast =
            processed("{{#foo}}{{# comment}} \nfoo\n {{else}} \n  bar \n  {{/comment}}{{/foo}}");
        let body = &block_program(&ast.body[0]).body;
        let inner = block(&body[0]);
        assert_eq!(
            content_value(first(inner.program.as_ref().unwrap())),
            " \nfoo\n"
        );
        assert_eq!(
            content_value(first(inner.inverse.as_ref().unwrap())),
            "  bar \n  "
        );
    }

    #[test]
    fn marks_column_0_block_mustaches_as_standalone() {
        let ast = processed("test\n{{# comment}} \nfoo\n {{else}} \n  bar \n  {{/comment}} ");
        let inner = block(&ast.body[1]);
        assert_eq!(
            content_value(first(inner.program.as_ref().unwrap())),
            "foo\n"
        );
        assert_eq!(
            content_value(first(inner.inverse.as_ref().unwrap())),
            "  bar \n"
        );
        assert_eq!(content_value(&ast.body[2]), "");
    }

    fn partial(statement: &Statement) -> &PartialStatement {
        match statement {
            Statement::Partial(partial) => partial,
            other => panic!("expected a partial, got {other:?}"),
        }
    }

    #[test]
    fn partials() {
        assert_eq!(content_value(&raw("{{> partial }} ").body[1]), " ");

        let ast = raw("  {{> partial }} ");
        assert_eq!(content_value(&ast.body[0]), "  ");
        assert_eq!(partial(&ast.body[1]).indent, "");
        assert_eq!(content_value(&ast.body[2]), " ");

        assert_eq!(content_value(&processed("{{> partial }} ").body[1]), "");

        let ast = processed("  {{> partial }} ");
        assert_eq!(content_value(&ast.body[0]), "");
        assert_eq!(partial(&ast.body[1]).indent, "  ");
        assert_eq!(content_value(&ast.body[2]), "");

        assert_eq!(content_value(&processed("a{{> partial }}").body[0]), "a");
        assert_eq!(content_value(&processed("{{> partial }}a").body[1]), "a");
    }

    #[test]
    fn comments() {
        assert_eq!(content_value(&raw("{{! comment }} ").body[1]), " ");

        let ast = raw("  {{! comment }} ");
        assert_eq!(content_value(&ast.body[0]), "  ");
        assert_eq!(content_value(&ast.body[2]), " ");

        assert_eq!(content_value(&processed("{{! comment }} ").body[1]), "");

        let ast = processed("  {{! comment }} ");
        assert_eq!(content_value(&ast.body[0]), "");
        assert_eq!(content_value(&ast.body[2]), "");

        assert_eq!(content_value(&processed("a{{! comment }}").body[0]), "a");
        assert_eq!(content_value(&processed("{{! comment }}a").body[1]), "a");
    }

    #[test]
    fn ignore_standalone_keeps_the_whitespace() {
        let options = ParseOptions {
            ignore_standalone: true,
            ..ParseOptions::default()
        };
        let ast = parse("  {{! comment }} ", options).unwrap();
        assert_eq!(content_value(&ast.body[0]), "  ");
        assert_eq!(content_value(&ast.body[2]), " ");
    }
}

mod details {
    //! Behaviour of `@handlebars/parser` that its own specs do not cover,
    //! checked against it while porting.
    use super::*;

    #[test]
    fn else_followed_by_a_word_is_a_mustache() {
        equals_ast("{{elsewhere}}", "{{ p%elsewhere }}");
    }

    #[test]
    fn escaped_mustaches_are_content() {
        let ast = raw_template("a\\{{b}} {{c}}");
        assert_eq!(content_value(&ast.body[0]), "a");
        assert_eq!(content_value(&ast.body[1]), "{{b}} ");
        // The location of the first content includes the `\`.
        assert_eq!(ast.body[0].loc().end, 2);
    }

    #[test]
    fn a_double_backslash_keeps_one_backslash() {
        let ast = raw_template("a\\\\{{b}}");
        assert_eq!(content_value(&ast.body[0]), "a\\");
        assert_eq!(path(&ast.body[1]).original, "b");
    }

    fn raw_template(template: &str) -> Program {
        parse_without_processing(template, ParseOptions::default()).unwrap()
    }

    #[test]
    fn raw_blocks_keep_nested_raw_blocks_as_content() {
        let ast = raw_template("{{{{raw}}}}{{{{z}}}}w{{{{/z}}}}{{{{/raw}}}}");
        let program = block(&ast.body[0]).program.as_ref().unwrap();
        let contents: Vec<&str> = program.body.iter().map(content_value).collect();
        assert_eq!(contents, ["{{{{", "z}}}}w", "{{{{/z}}}}"]);
    }

    #[test]
    fn a_sub_expression_head_gives_an_undefined_original() {
        assert_eq!(
            path(first(&raw_template("{{(foo).bar}}"))).original,
            "undefined.bar"
        );
    }

    #[test]
    fn an_unexpected_token_after_a_path_is_reported_before_an_invalid_path() {
        should_throw("{{foo this.this=1}}", "got 'EQUALS'");
    }

    #[test]
    fn lexical_errors() {
        let error = parse("{{!-- never closed", ParseOptions::default()).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Lexical);
        // Jison shows part of `{{!--` twice.
        assert_eq!(
            error.message,
            "Lexical error on line 1. Unrecognized text.\n{{!-{{!-- never closed\n----^"
        );
    }

    #[test]
    fn parse_error_messages() {
        let error = parse("{{foo}", ParseOptions::default()).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Parse);
        assert!(error
            .message
            .starts_with("Parse error on line 1:\n{{foo}\n-----^\nExpecting "));
        assert!(error.message.ends_with(", got 'INVALID'"));
    }

    #[test]
    fn the_end_of_a_raw_block_is_named_1() {
        // Jison has no rule for the end of the input inside a raw block, so
        // it names the end by its symbol number.
        should_throw(
            "{{{{raw}}}}",
            "Expecting 'CONTENT', 'END_RAW_BLOCK', got '1'",
        );
        should_throw("{{{{raw}}}} x", "Lexical error on line 1.");
    }

    #[test]
    fn error_context_counts_utf16_code_units() {
        // "😀" is two UTF-16 units. The 20 units before the error are seven
        // of them and "x{{foo", and the pointer counts units too.
        let template = format!("{}x{{{{foo}}", "😀".repeat(12));
        let error = parse(&template, ParseOptions::default()).unwrap_err();
        let lines: Vec<&str> = error.message.lines().collect();
        assert_eq!(lines[1], format!("...{}x{{{{foo}}", "😀".repeat(7)));
        assert_eq!(lines[2], format!("{}^", "-".repeat(3 + 20)));
    }
}

mod quoted_positions {
    //! `Error::message_at`, which parseFile uses to quote a position in the
    //! whole file.
    use super::*;

    fn first_error(template: &str) -> Error {
        let (_, errors) = parse_recovering(template, ParseOptions::default());
        errors
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("{template:?} did not fail"))
    }

    #[test]
    fn each_kind_records_the_offset_it_quotes() {
        // A parse error quotes the line where the last token ended.
        let error = first_error("x\n{{foo bar=\n}}");
        assert!(error.message.starts_with("Parse error on line 2:"));
        assert_eq!(error.quoted_offset, Some(12));
        assert_eq!(first_error("{{}}").quoted_offset, Some(2));
        let error = first_error("x\n{{foo.[bar}}");
        assert!(error.message.starts_with("Lexical error on line 2."));
        assert_eq!(error.quoted_offset, Some(8));
        let error = first_error("x\n{{#if a}}{{/each}}");
        assert!(error.message.ends_with(" - 2:3"));
        assert_eq!(error.quoted_offset, Some(5));
    }

    #[test]
    fn rewrites_only_the_quoted_numbers() {
        let error = first_error("x\n{{foo bar=}}");
        let rewritten = error.message_at(12, 30);
        assert!(rewritten.starts_with("Parse error on line 12:\n"));
        assert_eq!(
            rewritten.split_once('\n').map(|(_, rest)| rest),
            error.message.split_once('\n').map(|(_, rest)| rest)
        );
        let error = first_error("x\n{{foo.[bar}}");
        let rewritten = error.message_at(12, 30);
        assert!(rewritten.starts_with("Lexical error on line 12. Unrecognized text.\n"));
        let error = first_error("x\n{{#if a}}{{/each}}");
        assert_eq!(error.message_at(12, 30), "if doesn't match each - 12:30");
    }
}

mod recovery {
    //! `parse_recovering`, which has no upstream counterpart.
    use super::*;

    /// The recovered program, printed, and the start of each error message.
    #[track_caller]
    fn recovers(template: &str, expected: &str, errors: &[&str]) {
        let (program, found) = parse_recovering(template, ParseOptions::default());
        assert_eq!(
            Printer::default().program(&program),
            format!("{expected}\n"),
            "source: {template:?}"
        );
        assert_eq!(
            found.len(),
            errors.len(),
            "errors of {template:?}: {found:#?}"
        );
        for (error, start) in found.iter().zip(errors) {
            assert!(
                error.message.starts_with(start),
                "{:?} does not start with {start:?}",
                error.message
            );
        }
        // The first error is the one strict parsing gives.
        let strict = parse(template, ParseOptions::default());
        assert_eq!(strict.err().as_ref(), found.first(), "source: {template:?}");
    }

    #[test]
    fn a_valid_template_has_no_errors() {
        recovers(
            "{{#if a}}{{b}}{{/if}}",
            "BLOCK:\n  p%if [p%a]\n  PROGRAM:\n    {{ p%b }}",
            &[],
        );
    }

    #[test]
    fn a_broken_mustache_becomes_invalid_text() {
        recovers(
            "a {{foo bar=}} b",
            "CONTENT[ 'a ' ]\nINVALID[ '{{foo bar=}}' ]\nCONTENT[ ' b' ]",
            &["Parse error on line 1:"],
        );
        recovers("{{}}", "INVALID[ '{{}}' ]", &["Parse error on line 1:"]);
    }

    #[test]
    fn a_mustache_ends_before_a_tag_that_interrupts_it() {
        recovers(
            "{{foo \"<b>\" <div>",
            "INVALID[ '{{foo \"<b>\" ' ]\nCONTENT[ '<div>' ]",
            &["Parse error on line 1:"],
        );
    }

    #[test]
    fn an_unclosed_comment_runs_to_the_end() {
        recovers(
            "{{!-- open",
            "INVALID[ '{{!-- open' ]",
            &["Lexical error on line 1."],
        );
    }

    #[test]
    fn an_unclosed_block_ends_at_the_end() {
        recovers(
            "{{#if a}}{{#each b}}x",
            "BLOCK:\n  p%if [p%a]\n  PROGRAM:\n    BLOCK:\n      p%each [p%b]\n      PROGRAM:\n        CONTENT[ 'x' ]",
            &["Parse error on line 1:", "if is not closed - 1:3"],
        );
    }

    #[test]
    fn a_closing_tag_for_an_outer_block_closes_the_inner_one() {
        recovers(
            "{{#if a}}{{#each b}}x{{/if}}",
            "BLOCK:\n  p%if [p%a]\n  PROGRAM:\n    BLOCK:\n      p%each [p%b]\n      PROGRAM:\n        CONTENT[ 'x' ]",
            &["each doesn't match if - 1:12"],
        );
    }

    #[test]
    fn a_closing_tag_for_no_open_block_becomes_invalid_text() {
        recovers(
            "{{#if a}}x{{/each}}y{{/if}}",
            "BLOCK:\n  p%if [p%a]\n  PROGRAM:\n    CONTENT[ 'x' ]\n    INVALID[ '{{/each}}' ]\n    CONTENT[ 'y' ]",
            &["if doesn't match each - 1:3"],
        );
        recovers(
            "x{{/if}}y",
            "CONTENT[ 'x' ]\nINVALID[ '{{/if}}' ]\nCONTENT[ 'y' ]",
            &["Parse error on line 1:"],
        );
    }

    #[test]
    fn an_else_where_none_is_allowed_becomes_invalid_text() {
        recovers(
            "{{else}}",
            "INVALID[ '{{else}}' ]",
            &["Parse error on line 1:"],
        );
        recovers(
            "{{#if a}}x{{else}}y{{else}}z{{/if}}",
            "BLOCK:\n  p%if [p%a]\n  PROGRAM:\n    CONTENT[ 'x' ]\n  {{^}}\n    CONTENT[ 'y' ]\n    INVALID[ '{{else}}' ]\n    CONTENT[ 'z' ]",
            &["Parse error on line 1:"],
        );
    }

    #[test]
    fn a_broken_else_if_becomes_invalid_text_in_the_block() {
        recovers(
            "{{#if a}}x{{else if (}}y{{/if}}",
            "BLOCK:\n  p%if [p%a]\n  PROGRAM:\n    CONTENT[ 'x' ]\n    INVALID[ '{{else if (}}' ]\n    CONTENT[ 'y' ]",
            &["Parse error on line 1:"],
        );
    }

    #[test]
    fn an_else_on_a_decorator_block_is_kept() {
        let (program, errors) = parse_recovering(
            "{{#*inline \"a\"}}x{{else}}y{{/inline}}",
            ParseOptions::default(),
        );
        assert!(block(first(&program)).inverse.is_some());
        assert_eq!(errors[0].message, "Unexpected inverse block on decorator");
    }

    #[test]
    fn an_unclosed_raw_block_ends_at_the_end() {
        let (program, errors) = parse_recovering("{{{{raw}}}}", ParseOptions::default());
        assert_eq!(block(first(&program)).loc.end, 11);
        assert!(errors[0].message.ends_with("got '1'"));
    }

    #[test]
    fn text_no_rule_matches_becomes_invalid_text() {
        recovers(
            "a\0b",
            "CONTENT[ 'a' ]\nINVALID[ '\0' ]\nCONTENT[ 'b' ]",
            &["Lexical error on line 1."],
        );
    }

    #[test]
    fn whitespace_control_still_applies() {
        let (program, _) = parse_recovering("  {{#if a}}\n  x\n", ParseOptions::default());
        assert_eq!(
            content_value(&block(&program.body[1]).program.as_ref().unwrap().body[0]),
            "  x\n"
        );
    }

    #[test]
    fn an_else_chain_cannot_end_an_inverse_section() {
        // `{{else if}}` is not allowed after `{{^foo}}`, so the first error
        // must be the one strict parsing gives at that `{{else}}`.
        let template = "{{^a}}{{else b as |x|";
        let (_, found) = parse_recovering(template, ParseOptions::default());
        let strict = parse(template, ParseOptions::default());
        assert!(strict.is_err());
        assert_eq!(strict.err().as_ref(), found.first());
    }
}
