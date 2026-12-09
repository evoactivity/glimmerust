//! The Handlebars syntax tree, as `@handlebars/parser` builds it.

use crate::source::Span;

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub body: Vec<Statement>,
    pub block_params: Option<Vec<String>>,
    /// Whether this program only holds the block of an `{{else if}}`.
    pub chained: bool,
    /// From the start of the first statement to the end of the last. It is
    /// `None` when there are no statements, except in a raw block, where it
    /// is the whole block.
    pub loc: Option<Span>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Statement {
    Mustache(MustacheStatement),
    Block(BlockStatement),
    Partial(PartialStatement),
    PartialBlock(PartialBlockStatement),
    Content(ContentStatement),
    Comment(CommentStatement),
    /// Text that could not be parsed, such as `{{foo bar=}}`, kept as it is
    /// written. Only [crate::handlebars::parse_recovering] makes these.
    Invalid(InvalidStatement),
}

#[derive(Clone, Debug, PartialEq)]
pub struct InvalidStatement {
    pub text: String,
    pub loc: Span,
}

/// Whether a `~` strips the whitespace before (`open`) or after (`close`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StripFlags {
    pub open: bool,
    pub close: bool,
}

/// A mustache, or a decorator such as `{{* foo}}`.
#[derive(Clone, Debug, PartialEq)]
pub struct MustacheStatement {
    pub decorator: bool,
    pub path: Expression,
    pub params: Vec<Expression>,
    pub hash: Option<Hash>,
    /// `false` for `{{{foo}}}` and `{{&foo}}`.
    pub escaped: bool,
    pub strip: StripFlags,
    pub loc: Span,
}

/// A block, or a decorator block such as `{{#* foo}}{{/foo}}`.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockStatement {
    pub decorator: bool,
    /// A raw block, `{{{{raw}}}}...{{{{/raw}}}}`.
    pub raw: bool,
    pub path: Expression,
    pub params: Vec<Expression>,
    pub hash: Option<Hash>,
    /// `None` for an inverse section without `{{else}}`, such as
    /// `{{^foo}}bar{{/foo}}`.
    pub program: Option<Program>,
    pub inverse: Option<Program>,
    pub open_strip: StripFlags,
    pub inverse_strip: Option<StripFlags>,
    pub close_strip: Option<StripFlags>,
    pub loc: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PartialStatement {
    pub name: Expression,
    pub params: Vec<Expression>,
    pub hash: Option<Hash>,
    pub indent: String,
    pub strip: StripFlags,
    pub loc: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PartialBlockStatement {
    pub name: Expression,
    pub params: Vec<Expression>,
    pub hash: Option<Hash>,
    pub program: Program,
    pub open_strip: StripFlags,
    pub close_strip: StripFlags,
    pub loc: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContentStatement {
    /// The text after whitespace control.
    pub value: String,
    /// The text as it is in the template, without the `\` of an escaped
    /// mustache.
    pub original: String,
    pub loc: Span,
    pub(crate) left_stripped: bool,
    pub(crate) right_stripped: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CommentStatement {
    pub value: String,
    pub strip: StripFlags,
    pub loc: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expression {
    Path(PathExpression),
    SubExpression(SubExpression),
    String(StringLiteral),
    Number(NumberLiteral),
    Boolean(BooleanLiteral),
    Undefined(Span),
    Null(Span),
    /// `{{foo=bar}}` or `(foo=bar)`.
    HashLiteral(HashLiteral),
    /// `[foo bar]`, only with the `square: node` option.
    ArrayLiteral(ArrayLiteral),
}

#[derive(Clone, Debug, PartialEq)]
pub struct PathExpression {
    /// Whether `original` starts with `this.`.
    pub this: bool,
    /// Whether the path starts with `@`.
    pub data: bool,
    /// The number of `..` segments.
    pub depth: usize,
    pub head: Option<PathHead>,
    pub tail: Vec<String>,
    pub original: String,
    pub loc: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PathHead {
    Name(String),
    /// A path that starts with a sub-expression, such as `(foo).bar`.
    Expression(Box<Expression>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SubExpression {
    pub path: Box<Expression>,
    pub params: Vec<Expression>,
    pub hash: Option<Hash>,
    pub loc: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StringLiteral {
    pub value: String,
    pub loc: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NumberLiteral {
    pub value: f64,
    pub loc: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BooleanLiteral {
    pub value: bool,
    pub loc: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hash {
    pub pairs: Vec<HashPair>,
    pub loc: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HashPair {
    pub key: String,
    pub value: Expression,
    pub loc: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HashLiteral {
    pub pairs: Vec<HashPair>,
    pub loc: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArrayLiteral {
    pub items: Vec<Expression>,
    pub loc: Span,
}

/// The `original` of an expression, as a JavaScript value. Only paths and
/// literals have one; for other expressions it is `undefined`.
#[derive(Clone, Debug, PartialEq)]
pub enum Original<'a> {
    String(&'a str),
    Number(f64),
    Boolean(bool),
    Undefined,
    Null,
}

impl std::fmt::Display for Original<'_> {
    /// Formats the value the way JavaScript's `String()` does.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Original::String(text) => formatter.write_str(text),
            Original::Number(number) => formatter.write_str(&format_js_number(*number)),
            Original::Boolean(value) => write!(formatter, "{value}"),
            Original::Undefined => formatter.write_str("undefined"),
            Original::Null => formatter.write_str("null"),
        }
    }
}

/// Formats a number the way JavaScript's `String()` does, for the numbers a
/// template can contain.
pub(crate) fn format_js_number(number: f64) -> String {
    if number == 0.0 {
        "0".to_owned()
    } else if number.fract() == 0.0 && number.abs() < 1e21 {
        format!("{number:.0}")
    } else {
        format!("{number}")
    }
}

impl Expression {
    pub fn loc(&self) -> Span {
        match self {
            Expression::Path(path) => path.loc,
            Expression::SubExpression(sexpr) => sexpr.loc,
            Expression::String(literal) => literal.loc,
            Expression::Number(literal) => literal.loc,
            Expression::Boolean(literal) => literal.loc,
            Expression::Undefined(loc) | Expression::Null(loc) => *loc,
            Expression::HashLiteral(literal) => literal.loc,
            Expression::ArrayLiteral(literal) => literal.loc,
        }
    }

    pub fn original(&self) -> Original<'_> {
        match self {
            Expression::Path(path) => Original::String(&path.original),
            Expression::String(literal) => Original::String(&literal.value),
            Expression::Number(literal) => Original::Number(literal.value),
            Expression::Boolean(literal) => Original::Boolean(literal.value),
            Expression::Null(_) => Original::Null,
            _ => Original::Undefined,
        }
    }
}

impl PathExpression {
    /// The head, when it is a name, followed by the tail.
    pub fn parts(&self) -> Vec<&str> {
        let head = match &self.head {
            Some(PathHead::Name(name)) => Some(name.as_str()),
            _ => None,
        };
        head.into_iter()
            .chain(self.tail.iter().map(String::as_str))
            .collect()
    }
}

impl Statement {
    pub fn loc(&self) -> Span {
        match self {
            Statement::Mustache(node) => node.loc,
            Statement::Block(node) => node.loc,
            Statement::Partial(node) => node.loc,
            Statement::PartialBlock(node) => node.loc,
            Statement::Content(node) => node.loc,
            Statement::Comment(node) => node.loc,
            Statement::Invalid(node) => node.loc,
        }
    }
}
