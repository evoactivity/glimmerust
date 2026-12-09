//! The nodes of the Glimmer template tree, ASTv1 in `@glimmer/syntax`. They
//! follow `lib/v1/nodes-v1.ts`, without the properties that upstream computes
//! from other properties, such as `ElementNode.tag` or `PathExpression.parts`.

use crate::source::SourceSpan;

pub use crate::handlebars::StripFlags;

#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    pub body: Vec<Statement>,
    /// The names that are in scope in the template, from the `locals` option.
    pub block_params: Vec<String>,
    pub loc: SourceSpan,
    /// The errors that were recovered from, in the order they were found.
    /// It is `None` unless the template was parsed with `recover: true`.
    pub errors: Option<Vec<crate::parser::ParseError>>,
}

/// The program of a block, such as the part of `{{#if x}}...{{/if}}`
/// between the opening and closing mustaches.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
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
pub struct MustacheStatement {
    pub path: Expression,
    pub params: Vec<Expression>,
    pub hash: Hash,
    /// `true` for `{{{x}}}` and `{{&x}}`, which are not escaped.
    pub trusting: bool,
    pub strip: StripFlags,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlockStatement {
    /// A raw block, `{{{{raw}}}}...{{{{/raw}}}}`. Upstream gives its strip
    /// flags as empty objects.
    pub raw: bool,
    /// A path or a sub-expression.
    pub path: Expression,
    pub params: Vec<Expression>,
    pub hash: Hash,
    pub program: Block,
    pub inverse: Option<Block>,
    pub open_strip: StripFlags,
    pub inverse_strip: StripFlags,
    pub close_strip: StripFlags,
    pub loc: SourceSpan,
}

/// A modifier in a start tag, such as `{{on "click" this.go}}`.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementModifierStatement {
    /// A path or a sub-expression.
    pub path: Expression,
    pub params: Vec<Expression>,
    pub hash: Hash,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CommentStatement {
    pub value: String,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MustacheCommentStatement {
    pub value: String,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ElementNode {
    /// The tag name as a path, so `<foo.bar>` has the head `foo` and the
    /// tail `bar`.
    pub path: PathExpression,
    pub self_closing: bool,
    pub attributes: Vec<AttrNode>,
    /// The block params of `as |x y|`.
    pub params: Vec<VarHead>,
    pub modifiers: Vec<ElementModifierStatement>,
    pub comments: Vec<MustacheCommentStatement>,
    pub children: Vec<Statement>,
    pub open_tag: SourceSpan,
    /// `None` for a void or self-closing element.
    pub close_tag: Option<SourceSpan>,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AttrNode {
    pub name: String,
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
pub struct TextNode {
    pub chars: String,
    pub loc: SourceSpan,
}

/// A quoted attribute value with mustaches in it, such as `"a {{b}}"`.
#[derive(Clone, Debug, PartialEq)]
pub struct ConcatStatement {
    /// There is always at least one part.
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
pub struct SubExpression {
    /// A path or a sub-expression.
    pub path: Box<Expression>,
    pub params: Vec<Expression>,
    pub hash: Hash,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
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
pub struct ThisHead {
    pub loc: SourceSpan,
}

/// An `@` name, such as `@foo`. The name includes the `@`.
#[derive(Clone, Debug, PartialEq)]
pub struct AtHead {
    pub name: String,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VarHead {
    pub name: String,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StringLiteral {
    pub value: String,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BooleanLiteral {
    pub value: bool,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NumberLiteral {
    pub value: f64,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UndefinedLiteral {
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NullLiteral {
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hash {
    pub pairs: Vec<HashPair>,
    pub loc: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HashPair {
    pub key: String,
    pub value: Expression,
    pub loc: SourceSpan,
}
