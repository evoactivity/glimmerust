//! The nodes of the Glimmer template tree, ASTv1 in `@glimmer/syntax`. They
//! follow `lib/v1/nodes-v1.ts`, without the properties that upstream computes
//! from other properties, such as `ElementNode.tag` or `PathExpression.parts`.
//!
//! These types are the source for the code that moves a tree to JavaScript.
//! `pnpm codegen` (the tool in `tasks/codegen`) reads this file and writes
//! `src/transfer/write_nodes.rs`, `js/parser/read-nodes.js` and
//! `js/v1/visitor-keys.js`. Run it after changing a type here.
//!
//! The tool reads `#[cfg_attr(any(), transfer(...))]` attributes. `any()` is
//! always false, so the compiler ignores them. On a struct, the keys are:
//!
//! - `builder = "name"` names the method of `js/v1/parser-builders.js` that
//!   builds the node.
//! - `pass_type` gives the builder the struct name as `type`.
//! - `js_value = "expression"` gives the builder that JavaScript as `value`.
//! - `no_visitor_keys` leaves the node out of `visitorKeys`.
//!
//! On a field, the keys are:
//!
//! - `visit` lists the field in `visitorKeys`, in field order.
//! - `rename = "name"` gives the field to the builder under another name.
//! - `skip` leaves the field out of the transfer.
//! - `empty_if = "field"` writes strip flags as `{}` when that bool is true.
//! - `default_if_none = "field"` writes strip flags as upstream's default,
//!   `{ close: false, open: false }`, when that `Option` is `None`.
//! - `assign_if_some` sets the field on the built node, only when it is not
//!   `None`, instead of giving it to the builder.

use crate::source::SourceSpan;

pub use crate::handlebars::StripFlags;

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "template"))]
pub struct Template {
    #[cfg_attr(any(), transfer(visit))]
    pub body: Vec<Statement>,
    /// The names that are in scope in the template, from the `locals` option.
    pub block_params: Vec<String>,
    pub loc: SourceSpan,
    /// The errors that were recovered from, in the order they were found.
    /// It is `None` unless the template was parsed with `recover: true`.
    #[cfg_attr(any(), transfer(assign_if_some))]
    pub errors: Option<Vec<crate::parser::ParseError>>,
}

/// The program of a block, such as the part of `{{#if x}}...{{/if}}`
/// between the opening and closing mustaches.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "blockItself"))]
pub struct Block {
    #[cfg_attr(any(), transfer(visit))]
    pub body: Vec<Statement>,
    pub params: Vec<VarHead>,
    /// Whether this block only holds the block of an `{{else if}}`.
    pub chained: bool,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Statement {
    Mustache(MustacheStatement),
    Block(BlockStatement),
    /// An HTML comment, such as `<!-- x -->`.
    Comment(CommentStatement),
    /// A Handlebars comment, such as `{{! x }}`.
    MustacheComment(MustacheCommentStatement),
    Element(ElementNode),
    Text(TextNode),
}

impl Statement {
    pub fn loc(&self) -> &SourceSpan {
        match self {
            Statement::Mustache(node) => &node.loc,
            Statement::Block(node) => &node.loc,
            Statement::Comment(node) => &node.loc,
            Statement::MustacheComment(node) => &node.loc,
            Statement::Element(node) => &node.loc,
            Statement::Text(node) => &node.loc,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "mustache"))]
pub struct MustacheStatement {
    #[cfg_attr(any(), transfer(visit))]
    pub path: Expression,
    #[cfg_attr(any(), transfer(visit))]
    pub params: Vec<Expression>,
    #[cfg_attr(any(), transfer(visit))]
    pub hash: Hash,
    /// `true` for `{{{x}}}` and `{{&x}}`, which are not escaped.
    pub trusting: bool,
    pub strip: StripFlags,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "block"))]
pub struct BlockStatement {
    /// A raw block, `{{{{raw}}}}...{{{{/raw}}}}`. Upstream gives its strip
    /// flags as empty objects.
    #[cfg_attr(any(), transfer(skip))]
    pub raw: bool,
    /// A path or a sub-expression.
    #[cfg_attr(any(), transfer(visit))]
    pub path: Expression,
    #[cfg_attr(any(), transfer(visit))]
    pub params: Vec<Expression>,
    #[cfg_attr(any(), transfer(visit))]
    pub hash: Hash,
    #[cfg_attr(any(), transfer(visit, rename = "defaultBlock"))]
    pub program: Block,
    #[cfg_attr(any(), transfer(visit, rename = "elseBlock"))]
    pub inverse: Option<Block>,
    #[cfg_attr(any(), transfer(empty_if = "raw"))]
    pub open_strip: StripFlags,
    #[cfg_attr(any(), transfer(empty_if = "raw", default_if_none = "inverse"))]
    pub inverse_strip: StripFlags,
    #[cfg_attr(any(), transfer(empty_if = "raw"))]
    pub close_strip: StripFlags,
    pub loc: SourceSpan,
}

/// A modifier in a start tag, such as `{{on "click" this.go}}`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "elementModifier"))]
pub struct ElementModifierStatement {
    /// A path or a sub-expression.
    #[cfg_attr(any(), transfer(visit))]
    pub path: Expression,
    #[cfg_attr(any(), transfer(visit))]
    pub params: Vec<Expression>,
    #[cfg_attr(any(), transfer(visit))]
    pub hash: Hash,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "comment"))]
pub struct CommentStatement {
    pub value: String,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "mustacheComment"))]
pub struct MustacheCommentStatement {
    pub value: String,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "element"))]
pub struct ElementNode {
    /// The tag name as a path, so `<foo.bar>` has the head `foo` and the
    /// tail `bar`.
    pub path: PathExpression,
    pub self_closing: bool,
    #[cfg_attr(any(), transfer(visit))]
    pub attributes: Vec<AttrNode>,
    /// The block params of `as |x y|`.
    pub params: Vec<VarHead>,
    #[cfg_attr(any(), transfer(visit))]
    pub modifiers: Vec<ElementModifierStatement>,
    #[cfg_attr(any(), transfer(visit))]
    pub children: Vec<Statement>,
    #[cfg_attr(any(), transfer(visit))]
    pub comments: Vec<MustacheCommentStatement>,
    pub open_tag: SourceSpan,
    /// `None` for a void or self-closing element.
    pub close_tag: Option<SourceSpan>,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "attr"))]
pub struct AttrNode {
    pub name: String,
    #[cfg_attr(any(), transfer(visit))]
    pub value: AttrValue,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AttrValue {
    Text(TextNode),
    Mustache(Box<MustacheStatement>),
    Concat(ConcatStatement),
}

/// A part of a quoted attribute value that has mustaches in it.
#[derive(Clone, Debug, PartialEq)]
pub enum AttrPart {
    Text(TextNode),
    Mustache(Box<MustacheStatement>),
}

impl AttrPart {
    pub fn loc(&self) -> &SourceSpan {
        match self {
            AttrPart::Text(text) => &text.loc,
            AttrPart::Mustache(mustache) => &mustache.loc,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "text"))]
pub struct TextNode {
    pub chars: String,
    pub loc: SourceSpan,
}

/// A quoted attribute value with mustaches in it, such as `"a {{b}}"`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "concat"))]
pub struct ConcatStatement {
    /// There is always at least one part.
    #[cfg_attr(any(), transfer(visit))]
    pub parts: Vec<AttrPart>,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expression {
    Path(PathExpression),
    SubExpression(SubExpression),
    String(StringLiteral),
    Boolean(BooleanLiteral),
    Number(NumberLiteral),
    Undefined(UndefinedLiteral),
    Null(NullLiteral),
}

impl Expression {
    pub fn loc(&self) -> &SourceSpan {
        match self {
            Expression::Path(node) => &node.loc,
            Expression::SubExpression(node) => &node.loc,
            Expression::String(node) => &node.loc,
            Expression::Boolean(node) => &node.loc,
            Expression::Number(node) => &node.loc,
            Expression::Undefined(node) => &node.loc,
            Expression::Null(node) => &node.loc,
        }
    }

    pub fn is_literal(&self) -> bool {
        !matches!(self, Expression::Path(_) | Expression::SubExpression(_))
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "sexpr"))]
pub struct SubExpression {
    /// A path or a sub-expression.
    #[cfg_attr(any(), transfer(visit))]
    pub path: Box<Expression>,
    #[cfg_attr(any(), transfer(visit))]
    pub params: Vec<Expression>,
    #[cfg_attr(any(), transfer(visit))]
    pub hash: Hash,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "path"))]
pub struct PathExpression {
    pub head: PathHead,
    pub tail: Vec<String>,
    pub loc: SourceSpan,
}

impl PathExpression {
    /// The path as it is written, such as `this.foo.bar` or `@foo`.
    pub fn original(&self) -> String {
        let mut original = self.head.original().to_owned();
        for part in &self.tail {
            original.push('.');
            original.push_str(part);
        }
        original
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PathHead {
    This(ThisHead),
    At(AtHead),
    Var(VarHead),
}

impl PathHead {
    pub fn original(&self) -> &str {
        match self {
            PathHead::This(_) => "this",
            PathHead::At(head) => &head.name,
            PathHead::Var(head) => &head.name,
        }
    }

    pub fn loc(&self) -> &SourceSpan {
        match self {
            PathHead::This(head) => &head.loc,
            PathHead::At(head) => &head.loc,
            PathHead::Var(head) => &head.loc,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "this", no_visitor_keys))]
pub struct ThisHead {
    pub loc: SourceSpan,
}

/// An `@` name, such as `@foo`. The name includes the `@`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "atName", no_visitor_keys))]
pub struct AtHead {
    pub name: String,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "var", no_visitor_keys))]
pub struct VarHead {
    pub name: String,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "literal", pass_type))]
pub struct StringLiteral {
    pub value: String,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "literal", pass_type))]
pub struct BooleanLiteral {
    pub value: bool,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "literal", pass_type))]
pub struct NumberLiteral {
    pub value: f64,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "literal", pass_type, js_value = "null"))]
pub struct NullLiteral {
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    any(),
    transfer(builder = "literal", pass_type, js_value = "undefined")
)]
pub struct UndefinedLiteral {
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "hash"))]
pub struct Hash {
    #[cfg_attr(any(), transfer(visit))]
    pub pairs: Vec<HashPair>,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(builder = "pair"))]
pub struct HashPair {
    pub key: String,
    #[cfg_attr(any(), transfer(visit))]
    pub value: Expression,
    pub loc: SourceSpan,
}
