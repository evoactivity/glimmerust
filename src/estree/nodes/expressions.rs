//! Expressions.

use super::{
    ArrowFunctionExpression, AssignmentTarget, BigIntLiteral, BooleanLiteral, ClassExpression,
    FunctionExpression, GlimmerTemplate, Identifier, NullLiteral, NumericLiteral,
    RecoveredIdentifier, RecoveredSequence, RecoveredSpread, RegExpLiteral, StringLiteral,
    TaggedTemplateExpression, TemplateLiteral, TsEmptyBodyFunctionExpression,
    TsTypeParameterInstantiation, Unconverted,
};
use crate::estree::values::{Span, Text};
// The TS types family's expressions.
use super::{
    TsAsExpression, TsInstantiationExpression, TsNonNullExpression, TsSatisfiesExpression,
    TsTypeAssertion,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Expression {
    Identifier(Box<Identifier>),
    String(Box<StringLiteral>),
    Numeric(Box<NumericLiteral>),
    Boolean(Box<BooleanLiteral>),
    Null(Box<NullLiteral>),
    RegExp(Box<RegExpLiteral>),
    BigInt(Box<BigIntLiteral>),
    GlimmerTemplate(Box<GlimmerTemplate>),
    // Expressions family: add variants here.
    Member(Box<MemberExpression>),
    Call(Box<CallExpression>),
    New(Box<NewExpression>),
    Chain(Box<ChainExpression>),
    ChainNonNull(Box<ChainNonNullExpression>),
    Parenthesized(Box<ParenthesizedExpression>),
    This(Box<ThisExpression>),
    Super(Box<Super>),
    Array(Box<ArrayExpression>),
    Object(Box<ObjectExpression>),
    /// Only in the arguments of a call and the elements of an array.
    Spread(Box<SpreadElement>),
    Await(Box<AwaitExpression>),
    Binary(Box<BinaryExpression>),
    Logical(Box<LogicalExpression>),
    Unary(Box<UnaryExpression>),
    Update(Box<UpdateExpression>),
    Assignment(Box<AssignmentExpression>),
    Conditional(Box<ConditionalExpression>),
    Sequence(Box<SequenceExpression>),
    Yield(Box<YieldExpression>),
    Import(Box<ImportExpression>),
    MetaProperty(Box<MetaProperty>),
    /// Only as the property of `a.#b`, the left side of `#b in c` and the
    /// key of a class member.
    PrivateName(Box<PrivateName>),
    // Literals family: add variants here.
    TemplateLiteral(Box<TemplateLiteral>),
    TaggedTemplate(Box<TaggedTemplateExpression>),
    // Functions family: add variants here.
    Function(Box<FunctionExpression>),
    ArrowFunction(Box<ArrowFunctionExpression>),
    TsEmptyBodyFunction(Box<TsEmptyBodyFunctionExpression>),
    // Classes family: add variants here.
    Class(Box<ClassExpression>),
    // TS types family: add variants here.
    TsAs(Box<TsAsExpression>),
    TsSatisfies(Box<TsSatisfiesExpression>),
    TsNonNull(Box<TsNonNullExpression>),
    TsTypeAssertion(Box<TsTypeAssertion>),
    TsInstantiation(Box<TsInstantiationExpression>),
    Recovered(Box<RecoveredIdentifier>),
    RecoveredSequence(Box<RecoveredSequence>),
    Unconverted(Box<Unconverted>),
}

/// An item of an object expression's `properties`.
#[derive(Clone, Debug, PartialEq)]
pub enum ObjectMember {
    // Expressions family: add variants here.
    Property(Box<Property>),
    Spread(Box<SpreadElement>),
    Recovered(Box<RecoveredSpread>),
    Unconverted(Box<Unconverted>),
}

/// `a.b`, `a[b]` or `a.#b`. `property` is an [Identifier], an expression
/// or a [PrivateName].
#[derive(Clone, Debug, PartialEq)]
pub struct MemberExpression {
    pub object: Expression,
    pub property: Expression,
    pub optional: bool,
    pub computed: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CallExpression {
    pub callee: Expression,
    #[cfg_attr(any(), transfer(ts))]
    pub type_arguments: Option<TsTypeParameterInstantiation>,
    pub arguments: Vec<Expression>,
    pub optional: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NewExpression {
    pub callee: Expression,
    #[cfg_attr(any(), transfer(ts))]
    pub type_arguments: Option<TsTypeParameterInstantiation>,
    pub arguments: Vec<Expression>,
    pub span: Span,
}

/// An optional chain, such as `a?.b.c()`, around its outermost member,
/// call or `!`.
#[derive(Clone, Debug, PartialEq)]
pub struct ChainExpression {
    pub expression: Expression,
    pub span: Span,
}

/// A `!` inside an optional chain, as in `a?.b!.c`. Outside a chain, the
/// TS types family converts `!`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSNonNullExpression"))]
pub struct ChainNonNullExpression {
    pub expression: Expression,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParenthesizedExpression {
    pub expression: Expression,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThisExpression {
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Super {
    pub span: Span,
}

/// An array. A hole, as in `[a, , b]`, is `None`.
#[derive(Clone, Debug, PartialEq)]
pub struct ArrayExpression {
    pub elements: Vec<Option<Expression>>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObjectExpression {
    pub properties: Vec<ObjectMember>,
    pub span: Span,
}

/// A property, method, getter or setter of an object expression. `kind` is
/// `"init"`, `"get"` or `"set"`.
#[derive(Clone, Debug, PartialEq)]
pub struct Property {
    pub kind: Text,
    pub key: Expression,
    pub value: Expression,
    pub method: bool,
    pub shorthand: bool,
    pub computed: bool,
    #[cfg_attr(any(), transfer(ts))]
    pub optional: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpreadElement {
    pub argument: Expression,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AwaitExpression {
    pub argument: Expression,
    pub span: Span,
}

/// A binary operation, including `in` and `instanceof`. In `#a in b`, `left`
/// is a [PrivateName].
#[derive(Clone, Debug, PartialEq)]
pub struct BinaryExpression {
    pub left: Expression,
    pub operator: Text,
    pub right: Expression,
    pub span: Span,
}

/// `&&`, `||` or `??`.
#[derive(Clone, Debug, PartialEq)]
pub struct LogicalExpression {
    pub left: Expression,
    pub operator: Text,
    pub right: Expression,
    pub span: Span,
}

/// A unary operation. `prefix` is always true.
#[derive(Clone, Debug, PartialEq)]
pub struct UnaryExpression {
    pub operator: Text,
    pub argument: Expression,
    pub prefix: bool,
    pub span: Span,
}

/// `++` or `--`, before or after its argument.
#[derive(Clone, Debug, PartialEq)]
pub struct UpdateExpression {
    pub operator: Text,
    pub prefix: bool,
    pub argument: AssignmentTarget,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AssignmentExpression {
    pub operator: Text,
    pub left: AssignmentTarget,
    pub right: Expression,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConditionalExpression {
    pub test: Expression,
    pub consequent: Expression,
    pub alternate: Expression,
    pub span: Span,
}

/// `a, b, c`, as one list.
#[derive(Clone, Debug, PartialEq)]
pub struct SequenceExpression {
    pub expressions: Vec<Expression>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct YieldExpression {
    pub delegate: bool,
    pub argument: Option<Expression>,
    pub span: Span,
}

/// `import(source, options)`. `phase` is `"source"` or `"defer"` for
/// `import.source()` and `import.defer()`.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportExpression {
    pub source: Expression,
    pub options: Option<Expression>,
    pub phase: Option<Text>,
    pub span: Span,
}

/// `new.target` or `import.meta`. `meta` and `property` are identifiers,
/// or the stand-in for a missing one.
#[derive(Clone, Debug, PartialEq)]
pub struct MetaProperty {
    pub meta: Expression,
    pub property: Expression,
    pub span: Span,
}

/// A private name, such as `#b` in `a.#b` or a class member key. `name`
/// has no `#`, and the span does.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "PrivateIdentifier"))]
pub struct PrivateName {
    pub name: Text,
    pub span: Span,
}
