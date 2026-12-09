//! Writes a template tree as compact JSON, for the JavaScript API to read
//! back into `@glimmer/syntax` nodes. `js/parse.js` reads this format.
//!
//! Each node is an array. A statement or expression starts with a number
//! that says its type, as in [NodeType]. Nodes whose type is known from
//! where they are, such as a hash or an attribute, have no number. Every
//! node ends with its span, written as [json::Writer::span] says.

mod json;

use crate::ast::*;
use crate::parser::ParseError;
use crate::source::SourceSpan;
use json::Writer;

/// The number that starts a statement or expression.
#[derive(Clone, Copy)]
enum NodeType {
    Mustache = 1,
    Block = 2,
    Comment = 3,
    MustacheComment = 4,
    Element = 5,
    Text = 6,
    Concat = 7,
    Path = 8,
    SubExpression = 9,
    String = 10,
    Boolean = 11,
    Number = 12,
    Undefined = 13,
    Null = 14,
}

/// `[body, blockParams, loc, errors]`, where `errors` is `null` unless the
/// template was read with recovery.
pub fn encode_template(template: &Template, source: &str) -> String {
    let mut writer = Writer::new(source);
    writer.raw("[");
    writer.list(&template.body, statement);
    writer.raw(",");
    writer.list(&template.block_params, |writer, name| writer.string(name));
    writer.raw(",");
    writer.span(&template.loc);
    writer.raw(",");
    match &template.errors {
        Some(errors) => writer.list(errors, error),
        None => writer.raw("null"),
    }
    writer.raw("]");
    writer.out
}

/// One error, written as [error] writes it.
pub fn encode_error(parse_error: &ParseError, source: &str) -> String {
    let mut writer = Writer::new(source);
    error(&mut writer, parse_error);
    writer.out
}

/// `["syntax", message, code, loc]` for a Glimmer syntax error, and
/// `[kind, message]` for others, where `kind` is `"handlebars"` or `"error"`.
fn error(writer: &mut Writer, parse_error: &ParseError) {
    match parse_error {
        ParseError::Syntax(syntax) => {
            writer.raw("[\"syntax\",");
            writer.string(&syntax.message);
            writer.raw(",");
            writer.string(&syntax.code);
            writer.raw(",");
            writer.span(&syntax.location);
            writer.raw("]");
        }
        ParseError::Handlebars(_) => {
            writer.raw("[\"handlebars\",");
            writer.string(&parse_error.message());
            writer.raw("]");
        }
        ParseError::Tokenizer(_) | ParseError::Unsupported(_) => {
            writer.raw("[\"error\",");
            writer.string(&parse_error.message());
            writer.raw("]");
        }
    }
}

fn start(writer: &mut Writer, node_type: NodeType) {
    writer.raw(&format!("[{},", node_type as u8));
}

fn end(writer: &mut Writer, loc: &SourceSpan) {
    writer.span(loc);
    writer.raw("]");
}

/// A block is `[type, path, params, hash, program, inverse, openStrip,
/// inverseStrip, closeStrip, loc]`.
fn statement(writer: &mut Writer, node: &Statement) {
    match node {
        Statement::Mustache(node) => mustache(writer, node),
        Statement::Block(node) => {
            start(writer, NodeType::Block);
            call(writer, &node.path, &node.params, &node.hash);
            block(writer, &node.program);
            writer.raw(",");
            match &node.inverse {
                Some(inverse) => block(writer, inverse),
                None => writer.raw("null"),
            }
            writer.raw(",");
            // -1 stands for the empty strip flags of a raw block, and -2 for
            // the default that upstream gives a block with no inverse.
            for (index, strip) in [&node.open_strip, &node.inverse_strip, &node.close_strip]
                .into_iter()
                .enumerate()
            {
                if node.raw {
                    writer.raw("-1");
                } else if index == 1 && node.inverse.is_none() {
                    writer.raw("-2");
                } else {
                    strip_flags(writer, strip);
                }
                writer.raw(",");
            }
            end(writer, &node.loc);
        }
        Statement::Comment(node) => text_node(writer, NodeType::Comment, &node.value, &node.loc),
        Statement::MustacheComment(node) => mustache_comment(writer, node),
        Statement::Element(node) => element(writer, node),
        Statement::Text(node) => text_node(writer, NodeType::Text, &node.chars, &node.loc),
    }
}

/// `[type, path, params, hash, trusting, strip, loc]`
fn mustache(writer: &mut Writer, node: &MustacheStatement) {
    start(writer, NodeType::Mustache);
    call(writer, &node.path, &node.params, &node.hash);
    writer.bool(node.trusting);
    writer.raw(",");
    strip_flags(writer, &node.strip);
    writer.raw(",");
    end(writer, &node.loc);
}

fn mustache_comment(writer: &mut Writer, node: &MustacheCommentStatement) {
    text_node(writer, NodeType::MustacheComment, &node.value, &node.loc);
}

/// `[type, text, loc]`
fn text_node(writer: &mut Writer, node_type: NodeType, text: &str, loc: &SourceSpan) {
    start(writer, node_type);
    writer.string(text);
    writer.raw(",");
    end(writer, loc);
}

/// Writes `path, params, hash,`, which calls of every kind start with.
fn call(writer: &mut Writer, path: &Expression, params: &[Expression], hash: &Hash) {
    expression(writer, path);
    writer.raw(",");
    writer.list(params, expression);
    writer.raw(",");
    writer.raw("[");
    writer.list(&hash.pairs, |writer, pair| {
        writer.raw("[");
        writer.string(&pair.key);
        writer.raw(",");
        expression(writer, &pair.value);
        writer.raw(",");
        end(writer, &pair.loc);
    });
    writer.raw(",");
    end(writer, &hash.loc);
    writer.raw(",");
}

fn strip_flags(writer: &mut Writer, strip: &StripFlags) {
    writer.raw(match (strip.open, strip.close) {
        (false, false) => "0",
        (true, false) => "1",
        (false, true) => "2",
        (true, true) => "3",
    });
}

/// `[body, params, chained, loc]`
fn block(writer: &mut Writer, node: &Block) {
    writer.raw("[");
    writer.list(&node.body, statement);
    writer.raw(",");
    writer.list(&node.params, var_head);
    writer.raw(",");
    writer.bool(node.chained);
    writer.raw(",");
    end(writer, &node.loc);
}

/// `[name, loc]`
fn var_head(writer: &mut Writer, node: &VarHead) {
    writer.raw("[");
    writer.string(&node.name);
    writer.raw(",");
    end(writer, &node.loc);
}

/// `[type, path, selfClosing, attributes, params, modifiers, comments,
/// children, openTag, closeTag, loc]`
fn element(writer: &mut Writer, node: &ElementNode) {
    start(writer, NodeType::Element);
    path(writer, &node.path);
    writer.raw(",");
    writer.bool(node.self_closing);
    writer.raw(",");
    writer.list(&node.attributes, |writer, attribute| {
        writer.raw("[");
        writer.string(&attribute.name);
        writer.raw(",");
        match &attribute.value {
            AttrValue::Text(text) => text_node(writer, NodeType::Text, &text.chars, &text.loc),
            AttrValue::Mustache(node) => mustache(writer, node),
            AttrValue::Concat(concat) => {
                start(writer, NodeType::Concat);
                writer.list(&concat.parts, |writer, part| match part {
                    AttrPart::Text(text) => {
                        text_node(writer, NodeType::Text, &text.chars, &text.loc)
                    }
                    AttrPart::Mustache(node) => mustache(writer, node),
                });
                writer.raw(",");
                end(writer, &concat.loc);
            }
        }
        writer.raw(",");
        end(writer, &attribute.loc);
    });
    writer.raw(",");
    writer.list(&node.params, var_head);
    writer.raw(",");
    writer.list(&node.modifiers, |writer, modifier| {
        writer.raw("[");
        call(writer, &modifier.path, &modifier.params, &modifier.hash);
        end(writer, &modifier.loc);
    });
    writer.raw(",");
    writer.list(&node.comments, mustache_comment);
    writer.raw(",");
    writer.list(&node.children, statement);
    writer.raw(",");
    writer.span(&node.open_tag);
    writer.raw(",");
    match &node.close_tag {
        Some(close_tag) => writer.span(close_tag),
        None => writer.raw("null"),
    }
    writer.raw(",");
    end(writer, &node.loc);
}

/// `[type, head, tail, loc]`, where `head` is `[kind, name, loc]` and
/// `kind` is 0 for `this`, 1 for `@name` and 2 for a variable.
fn path(writer: &mut Writer, node: &PathExpression) {
    start(writer, NodeType::Path);
    let kind = match &node.head {
        PathHead::This(_) => 0,
        PathHead::At(_) => 1,
        PathHead::Var(_) => 2,
    };
    writer.raw(&format!("[{kind},"));
    writer.string(node.head.original());
    writer.raw(",");
    end(writer, node.head.loc());
    writer.raw(",");
    writer.list(&node.tail, |writer, part| writer.string(part));
    writer.raw(",");
    end(writer, &node.loc);
}

fn expression(writer: &mut Writer, node: &Expression) {
    match node {
        Expression::Path(node) => path(writer, node),
        Expression::SubExpression(node) => {
            start(writer, NodeType::SubExpression);
            call(writer, &node.path, &node.params, &node.hash);
            end(writer, &node.loc);
        }
        Expression::String(node) => text_node(writer, NodeType::String, &node.value, &node.loc),
        Expression::Boolean(node) => {
            start(writer, NodeType::Boolean);
            writer.bool(node.value);
            writer.raw(",");
            end(writer, &node.loc);
        }
        Expression::Number(node) => {
            start(writer, NodeType::Number);
            writer.raw(&crate::handlebars::format_js_number(node.value));
            writer.raw(",");
            end(writer, &node.loc);
        }
        Expression::Undefined(node) => {
            start(writer, NodeType::Undefined);
            end(writer, &node.loc);
        }
        Expression::Null(node) => {
            start(writer, NodeType::Null);
            end(writer, &node.loc);
        }
    }
}
