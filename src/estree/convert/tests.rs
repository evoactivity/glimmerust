use super::*;
use crate::gjs::parse_file;

fn convert(source: &str, kind: FileKind) -> Program {
    convert_file(&parse_file(source, kind), source).program
}

fn get_text<'a>(source: &'a str, text: &'a Text) -> &'a str {
    match text {
        Text::Source(span) => &source[span.start as usize..span.end as usize],
        Text::Owned(text) => text,
    }
}

#[test]
fn converts_imports_exports_and_variables() {
    let source =
        "import a, { b as c } from \"x\";\nexport const d = 1, e = 'f';\nexport { d as g };\n";
    let program = convert(source, FileKind::Gjs);
    assert_eq!(get_text(source, &program.source_type), "module");
    assert_eq!(program.span, Span::new(0, source.len()));
    let Statement::Import(import) = &program.body[0] else {
        panic!("expected an import, got {:?}", program.body[0]);
    };
    assert_eq!(import.specifiers.len(), 2);
    assert_eq!(get_text(source, &import.source.value), "x");
    let Statement::ExportNamed(export) = &program.body[1] else {
        panic!("expected an export");
    };
    let Some(Declaration::Variable(declaration)) = &export.declaration else {
        panic!("expected a variable declaration");
    };
    assert_eq!(get_text(source, &declaration.kind), "const");
    // The declaration's span takes in the semicolon, as oxc's does.
    assert_eq!(declaration.span, Span::new(38, 59));
    let Some(Expression::Numeric(number)) = &declaration.declarations[0].init else {
        panic!("expected a number");
    };
    assert_eq!(number.value, 1.0);
    assert!(
        matches!(&program.body[2], Statement::ExportNamed(export) if export.specifiers.len() == 1)
    );
}

#[test]
fn puts_templates_where_ember_estree_does() {
    let source = "<template>a</template>\n<template>b</template>;\nexport default <template>c</template>\nclass A { <template>d</template> }\n";
    let program = convert(source, FileKind::Gjs);
    // A whole statement with no semicolon becomes the template.
    assert!(matches!(&program.body[0], Statement::GlimmerTemplate(_)));
    // With a semicolon, the template is the statement's expression.
    let Statement::Expression(statement) = &program.body[1] else {
        panic!("expected an expression statement");
    };
    assert!(matches!(
        statement.expression,
        Expression::GlimmerTemplate(_)
    ));
    let Statement::ExportDefault(export) = &program.body[2] else {
        panic!("expected an export default");
    };
    assert!(matches!(
        export.declaration,
        ExportDefaultValue::Expression(Expression::GlimmerTemplate(_))
    ));
    let Statement::Declaration(Declaration::Class(class)) = &program.body[3] else {
        panic!("expected a class");
    };
    let ClassElement::GlimmerTemplate(template) = &class.body.body[0] else {
        panic!("expected a template in the class body");
    };
    assert_eq!(get_text(source, &template.contents), "d");
    assert_eq!(template.span.0, Span::new(95, 117));
}

#[test]
fn gives_glimmer_nodes_whole_file_spans_without_whitespace_text() {
    let source = "const t = <template>\n  <p class=\"a {{b}}\">{{c}}</p>\n</template>;";
    let program = convert(source, FileKind::Gjs);
    let Statement::Declaration(Declaration::Variable(declaration)) = &program.body[0] else {
        panic!("expected a declaration");
    };
    let Some(Expression::GlimmerTemplate(template)) = &declaration.declarations[0].init else {
        panic!("expected a template");
    };
    assert_eq!(template.body.len(), 1);
    let GlimmerStatement::Element(element) = &template.body[0] else {
        panic!("expected an element");
    };
    let span = element.span.0;
    assert_eq!(
        &source[span.start as usize..span.end as usize],
        "<p class=\"a {{b}}\">{{c}}</p>"
    );
    assert_eq!(get_text(source, &element.tag), "p");
    let GlimmerStatement::Mustache(mustache) = &element.children[0] else {
        panic!("expected a mustache");
    };
    assert!(mustache.hash.is_none());
}

#[test]
fn keeps_template_errors() {
    let source = "const t = <template><div></template>;";
    let program = convert(source, FileKind::Gjs);
    let Statement::Declaration(Declaration::Variable(declaration)) = &program.body[0] else {
        panic!("expected a declaration");
    };
    let Some(Expression::GlimmerTemplate(template)) = &declaration.declarations[0].init else {
        panic!("expected a template");
    };
    assert_eq!(template.errors.len(), 1);
    assert_eq!(get_text(source, &template.errors[0].name), "SyntaxError");
    assert!(template.errors[0].span.is_some());
}

#[test]
fn marks_unconverted_nodes() {
    // JSX cannot be in gjs and gts files, so it stays unconverted. Biome only
    // gives JSX nodes for a JSX file, so the node comes from parsing one.
    let source = "x = <div />;\n";
    let file = parse_file("", FileKind::Gjs);
    let converter = Converter {
        file: &file,
        source,
        is_ts: false,
        file_lines: std::cell::OnceCell::new(),
    };
    let jsx = biome_js_parser::parse(
        source,
        biome_languages::javascript::JsFileSource::jsx(),
        biome_js_parser::JsParserOptions::default(),
    );
    let Some(node) = jsx
        .syntax()
        .descendants()
        .find(|node| node.kind() == biome_js_syntax::JsSyntaxKind::JSX_SELF_CLOSING_ELEMENT)
    else {
        panic!("expected a JSX element");
    };
    let element = converter.unconverted(&node);
    assert_eq!(
        get_text(source, &element.biome_kind),
        "JSX_SELF_CLOSING_ELEMENT"
    );
    assert_eq!(element.span, Span::new(4, 11));
}

#[test]
fn starts_a_typescript_program_at_its_first_statement() {
    let source = "// a comment\nlet x: number = 1;\n";
    let program = convert(source, FileKind::Gts);
    assert_eq!(program.span, Span::new(13, source.len()));
    assert_eq!(get_text(source, &program.source_type), "script");
    let Statement::Declaration(Declaration::Variable(declaration)) = &program.body[0] else {
        panic!("expected a declaration");
    };
    let Pattern::Identifier(identifier) = &declaration.declarations[0].id else {
        panic!("expected an identifier");
    };
    // The identifier's span covers its type annotation.
    assert_eq!(identifier.span, Span::new(17, 26));
    assert!(identifier.type_annotation.is_some());
}

#[test]
fn decodes_literals() {
    // A string first would be a directive.
    let source = "0x10; 'a\\u0062'; 10n; /a+/gi; null; true;";
    let program = convert(source, FileKind::Gjs);
    let expressions: Vec<&Expression> = program
        .body
        .iter()
        .map(|statement| match statement {
            Statement::Expression(statement) => &statement.expression,
            other => panic!("expected an expression statement, got {other:?}"),
        })
        .collect();
    assert!(
        matches!(expressions[1], Expression::String(literal) if get_text(source, &literal.value) == "ab")
    );
    assert!(matches!(expressions[0], Expression::Numeric(literal) if literal.value == 16.0));
    assert!(
        matches!(expressions[2], Expression::BigInt(literal) if get_text(source, &literal.bigint) == "10")
    );
    let Expression::RegExp(regexp) = expressions[3] else {
        panic!("expected a regular expression");
    };
    assert_eq!(get_text(source, &regexp.regex.pattern), "a+");
    assert_eq!(get_text(source, &regexp.regex.flags), "gi");
    assert!(matches!(expressions[4], Expression::Null(_)));
    assert!(matches!(expressions[5], Expression::Boolean(literal) if literal.value));
}

#[test]
fn gives_an_hbs_file_one_template_over_the_whole_file() {
    let source = "  <p>{{a}}</p>\nconst x = 1;\n";
    let program = convert(source, FileKind::Hbs);
    assert_eq!(program.span, Span::new(0, source.len()));
    let [Statement::GlimmerTemplate(template)] = &program.body[..] else {
        panic!("expected one template");
    };
    assert_eq!(template.span.0, Span::new(0, source.len()));
    assert_eq!(get_text(source, &template.contents), source);
    // The whitespace before the element is left out, as in any template.
    assert_eq!(template.body.len(), 2);
    assert!(convert_file(&parse_file(source, FileKind::Hbs), source)
        .comments
        .is_empty());
}
