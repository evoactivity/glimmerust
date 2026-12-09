//! The JSON that the JavaScript API reads the tree from.

use glimmerust::parser::{preprocess, PreprocessOptions};
use glimmerust::transfer::{encode_error, encode_template};

fn encode(template: &str, options: &PreprocessOptions) -> String {
    let ast = preprocess(template, options).expect("the template parses");
    encode_template(&ast, template)
}

#[test]
fn writes_statements_with_their_type_and_span() {
    assert_eq!(
        encode("a{{b}}", &PreprocessOptions::default()),
        r#"[[[6,"a",[1,0,1,1]],[1,[8,[2,"b",[1,3,1,4]],[],[1,3,1,4]],[],[[],[1,4,1,4]],false,0,[1,1,1,6]]],[],[1,0,1,6],null]"#
    );
}

#[test]
fn writes_offsets_in_utf16_code_units() {
    // The tag name `b` is at bytes 5 to 6, and code units 3 to 4.
    let json = encode("😀<b></b>", &PreprocessOptions::default());
    assert!(json.contains(r#"[2,"b",[3,4]]"#), "{json}");
}

#[test]
fn writes_raw_block_and_default_inverse_strip_flags() {
    let raw = encode("{{{{a}}}}x{{{{/a}}}}", &PreprocessOptions::default());
    assert!(raw.contains("-1,-1,-1,"), "{raw}");
    let block = encode("{{#a}}x{{/a}}", &PreprocessOptions::default());
    assert!(block.contains(",null,0,-2,0,"), "{block}");
}

#[test]
fn escapes_strings_for_json() {
    let json = encode("\"\\\t\u{1}", &PreprocessOptions::default());
    assert!(json.contains(r#""\"\\\t\u0001""#), "{json}");
}

#[test]
fn writes_errors_when_recovering() {
    let options = PreprocessOptions {
        recover: true,
        ..Default::default()
    };
    let json = encode("<div>", &options);
    assert!(
        json.contains(r#"[["syntax","Unclosed element `div`: "#),
        "{json}"
    );
    assert!(json.ends_with(r#""<div>",[1,0,1,5]]]]"#), "{json}");
}

#[test]
fn writes_a_failure_as_its_kind_and_message() {
    let template = "{{";
    let error = preprocess(template, &PreprocessOptions::default()).unwrap_err();
    let json = encode_error(&error, template);
    assert!(
        json.starts_with(r#"["handlebars","Parse error on line 1:"#),
        "{json}"
    );
}
