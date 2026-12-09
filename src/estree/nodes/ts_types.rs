//! TypeScript types, type annotations, type parameters and arguments, and
//! the TypeScript expressions.

use super::{
    BigIntLiteral, BooleanLiteral, Expression, Identifier, NumericLiteral, Pattern,
    RecoveredIdentifier, RecoveredTsSignature, RecoveredTsType, StringLiteral, Unconverted,
};
use crate::estree::values::{Span, Text};

/// A type annotation, such as `: number`. Its span starts at the colon.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeAnnotation"))]
pub struct TsTypeAnnotation {
    pub type_annotation: TsType,
    pub span: Span,
}

/// A type.
#[derive(Clone, Debug, PartialEq)]
pub enum TsType {
    // TS types family: add variants here.
    Any(Box<TsAnyKeyword>),
    Unknown(Box<TsUnknownKeyword>),
    Number(Box<TsNumberKeyword>),
    Object(Box<TsObjectKeyword>),
    Boolean(Box<TsBooleanKeyword>),
    BigInt(Box<TsBigIntKeyword>),
    String(Box<TsStringKeyword>),
    Symbol(Box<TsSymbolKeyword>),
    Void(Box<TsVoidKeyword>),
    Undefined(Box<TsUndefinedKeyword>),
    Never(Box<TsNeverKeyword>),
    Null(Box<TsNullKeyword>),
    This(Box<TsThisType>),
    Reference(Box<TsTypeReference>),
    Literal(Box<TsLiteralType>),
    TemplateLiteral(Box<TsTemplateLiteralType>),
    TypeLiteral(Box<TsTypeLiteral>),
    Union(Box<TsUnionType>),
    Intersection(Box<TsIntersectionType>),
    Array(Box<TsArrayType>),
    Tuple(Box<TsTupleType>),
    NamedTupleMember(Box<TsNamedTupleMember>),
    Optional(Box<TsOptionalType>),
    Rest(Box<TsRestType>),
    Function(Box<TsFunctionType>),
    Constructor(Box<TsConstructorType>),
    Conditional(Box<TsConditionalType>),
    Infer(Box<TsInferType>),
    Mapped(Box<TsMappedType>),
    IndexedAccess(Box<TsIndexedAccessType>),
    Operator(Box<TsTypeOperator>),
    Query(Box<TsTypeQuery>),
    Import(Box<TsImportType>),
    Predicate(Box<TsTypePredicate>),
    Parenthesized(Box<TsParenthesizedType>),
    Recovered(Box<RecoveredTsType>),
    Unconverted(Box<Unconverted>),
}

/// A member of an object type or an interface body, such as `a: T` or
/// `(): T`.
#[derive(Clone, Debug, PartialEq)]
pub enum TsSignature {
    // TS types family: add variants here.
    Property(Box<TsPropertySignature>),
    Method(Box<TsMethodSignature>),
    Call(Box<TsCallSignatureDeclaration>),
    Construct(Box<TsConstructSignatureDeclaration>),
    Index(Box<TsIndexSignature>),
    Recovered(Box<RecoveredTsSignature>),
    Unconverted(Box<Unconverted>),
}

/// The type parameters of a declaration, such as `<T extends U = V>`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeParameterDeclaration"))]
pub struct TsTypeParameterDeclaration {
    pub params: Vec<TsTypeParameter>,
    pub span: Span,
}

/// One type parameter. Its span takes in the `const`, `in` and `out`
/// modifiers before it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeParameter"))]
pub struct TsTypeParameter {
    pub name: Pattern,
    pub constraint: Option<TsType>,
    pub default: Option<TsType>,
    pub r#in: bool,
    pub out: bool,
    pub r#const: bool,
    pub span: Span,
}

/// The type arguments of a reference or a call, such as `<T, U>`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeParameterInstantiation"))]
pub struct TsTypeParameterInstantiation {
    pub params: Vec<TsType>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSAnyKeyword"))]
pub struct TsAnyKeyword {
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSUnknownKeyword"))]
pub struct TsUnknownKeyword {
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSNumberKeyword"))]
pub struct TsNumberKeyword {
    pub span: Span,
}

/// `object`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSObjectKeyword"))]
pub struct TsObjectKeyword {
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSBooleanKeyword"))]
pub struct TsBooleanKeyword {
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSBigIntKeyword"))]
pub struct TsBigIntKeyword {
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSStringKeyword"))]
pub struct TsStringKeyword {
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSSymbolKeyword"))]
pub struct TsSymbolKeyword {
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSVoidKeyword"))]
pub struct TsVoidKeyword {
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSUndefinedKeyword"))]
pub struct TsUndefinedKeyword {
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSNeverKeyword"))]
pub struct TsNeverKeyword {
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSNullKeyword"))]
pub struct TsNullKeyword {
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSThisType"))]
pub struct TsThisType {
    pub span: Span,
}

/// A named type, such as `A.B<C>`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeReference"))]
pub struct TsTypeReference {
    pub type_name: TsTypeName,
    pub type_arguments: Option<TsTypeParameterInstantiation>,
    pub span: Span,
}

/// The name of a type reference or a `typeof` query: `A`, `A.B`, or the
/// `this` of `typeof this.a`.
#[derive(Clone, Debug, PartialEq)]
pub enum TsTypeName {
    Identifier(Box<Identifier>),
    Qualified(Box<TsQualifiedName>),
    This(Box<TsThisExpression>),
    Recovered(Box<RecoveredIdentifier>),
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSQualifiedName"))]
pub struct TsQualifiedName {
    pub left: TsTypeName,
    /// An identifier, or its stand-in when it is missing.
    pub right: Pattern,
    pub span: Span,
}

/// The `this` of `typeof this.a`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "ThisExpression"))]
pub struct TsThisExpression {
    pub span: Span,
}

/// A literal type, such as `1`, `-1`, `"a"`, `true` or a template with no
/// substitutions.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSLiteralType"))]
pub struct TsLiteralType {
    pub literal: TsLiteral,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TsLiteral {
    Boolean(Box<BooleanLiteral>),
    Numeric(Box<NumericLiteral>),
    BigInt(Box<BigIntLiteral>),
    String(Box<StringLiteral>),
    Template(Box<TsTemplateLiteral>),
    Negative(Box<TsNegativeLiteral>),
}

/// A template with no substitutions, as a literal type.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TemplateLiteral"))]
pub struct TsTemplateLiteral {
    pub quasis: Vec<TsTemplateElement>,
    /// Always empty.
    pub expressions: Vec<Expression>,
    pub span: Span,
}

/// The text between the substitutions of a template type. Its span takes in
/// the backtick, `${` or `}` on each side.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TemplateElement"))]
pub struct TsTemplateElement {
    pub value: TsTemplateElementValue,
    pub tail: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(no_type))]
pub struct TsTemplateElementValue {
    pub raw: Text,
    pub cooked: Option<Text>,
}

/// A negative number or BigInt as a literal type, such as `-1`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "UnaryExpression"))]
pub struct TsNegativeLiteral {
    pub operator: Text,
    pub argument: Expression,
    pub prefix: bool,
    pub span: Span,
}

/// A template type with substitutions, such as `` `a${B}` ``.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTemplateLiteralType"))]
pub struct TsTemplateLiteralType {
    pub quasis: Vec<TsTemplateElement>,
    pub types: Vec<TsType>,
    pub span: Span,
}

/// An object type, such as `{ a: T }`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeLiteral"))]
pub struct TsTypeLiteral {
    pub members: Vec<TsSignature>,
    pub span: Span,
}

/// `a: T`, `readonly a?: T` or `[a]: T` in an object type or an interface.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSPropertySignature"))]
pub struct TsPropertySignature {
    pub computed: bool,
    pub optional: bool,
    pub readonly: bool,
    pub key: Expression,
    pub type_annotation: Option<TsTypeAnnotation>,
    /// Always `None`.
    pub accessibility: Option<Text>,
    pub r#static: bool,
    pub span: Span,
}

/// A method, getter or setter signature, such as `a(): T`, `get a(): T` or
/// `set a(v)`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSMethodSignature"))]
pub struct TsMethodSignature {
    pub key: Expression,
    pub computed: bool,
    pub optional: bool,
    /// `"method"`, `"get"` or `"set"`.
    pub kind: Text,
    pub type_parameters: Option<TsTypeParameterDeclaration>,
    pub params: Vec<Pattern>,
    pub return_type: Option<TsTypeAnnotation>,
    /// Always `None`.
    pub accessibility: Option<Text>,
    pub readonly: bool,
    pub r#static: bool,
    pub span: Span,
}

/// `<T>(a): R` in an object type or an interface.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSCallSignatureDeclaration"))]
pub struct TsCallSignatureDeclaration {
    pub type_parameters: Option<TsTypeParameterDeclaration>,
    pub params: Vec<Pattern>,
    pub return_type: Option<TsTypeAnnotation>,
    pub span: Span,
}

/// `new (a): R` in an object type or an interface.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSConstructSignatureDeclaration"))]
pub struct TsConstructSignatureDeclaration {
    pub type_parameters: Option<TsTypeParameterDeclaration>,
    pub params: Vec<Pattern>,
    pub return_type: Option<TsTypeAnnotation>,
    pub span: Span,
}

/// `[key: string]: T` in an object type or an interface. Each parameter is
/// an identifier whose span takes in its type annotation.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSIndexSignature"))]
pub struct TsIndexSignature {
    pub parameters: Vec<Pattern>,
    pub type_annotation: TsTypeAnnotation,
    pub readonly: bool,
    pub r#static: bool,
    /// Always `None`.
    pub accessibility: Option<Text>,
    pub span: Span,
}

/// `A | B`. Its span takes in a leading `|`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSUnionType"))]
pub struct TsUnionType {
    pub types: Vec<TsType>,
    pub span: Span,
}

/// `A & B`. Its span takes in a leading `&`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSIntersectionType"))]
pub struct TsIntersectionType {
    pub types: Vec<TsType>,
    pub span: Span,
}

/// `T[]`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSArrayType"))]
pub struct TsArrayType {
    pub element_type: TsType,
    pub span: Span,
}

/// `[A, B]`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTupleType"))]
pub struct TsTupleType {
    pub element_types: Vec<TsType>,
    pub span: Span,
}

/// `a: T` or `a?: T` in a tuple. In `...a: T` it is the type of a
/// [TsRestType], and its span starts at the name.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSNamedTupleMember"))]
pub struct TsNamedTupleMember {
    /// An identifier, or its stand-in when it is missing.
    pub label: Pattern,
    pub element_type: TsType,
    pub optional: bool,
    pub span: Span,
}

/// `T?` in a tuple.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSOptionalType"))]
pub struct TsOptionalType {
    pub type_annotation: TsType,
    pub span: Span,
}

/// `...T` or `...a: T` in a tuple.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSRestType"))]
pub struct TsRestType {
    pub type_annotation: TsType,
    pub span: Span,
}

/// `(a: A) => R`. The return type's annotation starts at the `=>`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSFunctionType"))]
pub struct TsFunctionType {
    pub type_parameters: Option<TsTypeParameterDeclaration>,
    pub params: Vec<Pattern>,
    pub return_type: TsTypeAnnotation,
    pub span: Span,
}

/// `new (a: A) => R` or `abstract new () => R`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSConstructorType"))]
pub struct TsConstructorType {
    pub r#abstract: bool,
    pub type_parameters: Option<TsTypeParameterDeclaration>,
    pub params: Vec<Pattern>,
    pub return_type: TsTypeAnnotation,
    pub span: Span,
}

/// `A extends B ? C : D`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSConditionalType"))]
pub struct TsConditionalType {
    pub check_type: TsType,
    pub extends_type: TsType,
    pub true_type: TsType,
    pub false_type: TsType,
    pub span: Span,
}

/// `infer U` or `infer U extends T`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSInferType"))]
pub struct TsInferType {
    pub type_parameter: TsTypeParameter,
    pub span: Span,
}

/// `{ readonly [K in T as N]?: V }`. The transfer gives `optional` and
/// `readonly` as strings, `""` for no modifier, `"true"` for one with no
/// sign, or the sign. `setMappedTypeModifiers` in `js/estree/reader.js`
/// turns them into oxc's values.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    any(),
    transfer(type_name = "TSMappedType", js_hook = "setMappedTypeModifiers")
)]
pub struct TsMappedType {
    /// An identifier, or its stand-in when it is missing.
    pub key: Pattern,
    pub constraint: TsType,
    pub name_type: Option<TsType>,
    pub type_annotation: Option<TsType>,
    pub optional: Text,
    pub readonly: Text,
    pub span: Span,
}

/// `T[K]`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSIndexedAccessType"))]
pub struct TsIndexedAccessType {
    pub object_type: TsType,
    pub index_type: TsType,
    pub span: Span,
}

/// `keyof T`, `unique symbol` or `readonly T[]`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeOperator"))]
pub struct TsTypeOperator {
    pub operator: Text,
    pub type_annotation: TsType,
    pub span: Span,
}

/// `typeof a.b<T>`, or `typeof import("a")`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeQuery"))]
pub struct TsTypeQuery {
    pub expr_name: TsQueryName,
    pub type_arguments: Option<TsTypeParameterInstantiation>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TsQueryName {
    Name(TsTypeName),
    Import(Box<TsImportType>),
}

/// `import("a").B<C>`. Its span starts at `import`, also after `typeof`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSImportType"))]
pub struct TsImportType {
    pub source: StringLiteral,
    pub options: Option<TsImportTypeOptions>,
    pub qualifier: Option<TsTypeName>,
    pub type_arguments: Option<TsTypeParameterInstantiation>,
    pub span: Span,
}

/// The `{ with: { ... } }` of an import type, as an object expression.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "ObjectExpression"))]
pub struct TsImportTypeOptions {
    pub properties: Vec<TsImportTypeOption>,
    pub span: Span,
}

/// A property of [TsImportTypeOptions]: `with: { ... }`, or an attribute
/// such as `"resolution-mode": "import"` in it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "Property"))]
pub struct TsImportTypeOption {
    pub kind: Text,
    pub key: Expression,
    pub value: TsImportTypeOptionValue,
    pub method: bool,
    pub shorthand: bool,
    pub computed: bool,
    pub optional: bool,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TsImportTypeOptionValue {
    Object(Box<TsImportTypeOptions>),
    String(Box<StringLiteral>),
}

/// `a is T`, `asserts a` or `asserts this is T`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypePredicate"))]
pub struct TsTypePredicate {
    pub parameter_name: TsPredicateName,
    pub asserts: bool,
    /// Its span is the type's, with no colon.
    pub type_annotation: Option<TsTypeAnnotation>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TsPredicateName {
    Identifier(Box<Identifier>),
    This(Box<TsThisType>),
}

/// `(T)`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSParenthesizedType"))]
pub struct TsParenthesizedType {
    pub type_annotation: TsType,
    pub span: Span,
}

/// `a as T`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSAsExpression"))]
pub struct TsAsExpression {
    pub expression: Expression,
    pub type_annotation: TsType,
    pub span: Span,
}

/// `a satisfies T`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSSatisfiesExpression"))]
pub struct TsSatisfiesExpression {
    pub expression: Expression,
    pub type_annotation: TsType,
    pub span: Span,
}

/// `a!`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSNonNullExpression"))]
pub struct TsNonNullExpression {
    pub expression: Expression,
    pub span: Span,
}

/// `<T>a`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSTypeAssertion"))]
pub struct TsTypeAssertion {
    pub type_annotation: TsType,
    pub expression: Expression,
    pub span: Span,
}

/// `f<T>` without a call.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "TSInstantiationExpression"))]
pub struct TsInstantiationExpression {
    pub expression: Expression,
    pub type_arguments: TsTypeParameterInstantiation,
    pub span: Span,
}
