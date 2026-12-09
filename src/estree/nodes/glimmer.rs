//! Glimmer template nodes, in the shape that ember-estree gives them: the
//! ASTv1 nodes of `@glimmer/syntax` with `Glimmer` before their type, and
//! the properties that ember-estree adds, such as `range`, `parts` and
//! `blockParamNodes`. Positions are in the whole file.
//!
//! ember-estree leaves some nodes as `@glimmer/syntax` gives them, without
//! the prefix or a `range`: the heads of paths, an element's `path`, and the
//! block params in `params`. The `Raw` nodes here are those, with a `loc` in
//! the whole file.

use crate::estree::values::{GlimmerSpan, Loc, StripCode, Text};

/// A `<template>` tag. Its span covers the tags, and `contents` is the text
/// between them.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    any(),
    transfer(type_name = "GlimmerTemplate", parent_links, js_hook = "addTemplate")
)]
pub struct GlimmerTemplate {
    #[cfg_attr(any(), transfer(visit))]
    pub body: Vec<GlimmerStatement>,
    /// Always empty, as a template in a file has no `locals`.
    pub block_params: Vec<Text>,
    pub errors: Vec<TemplateError>,
    /// Always empty, as `block_params` is.
    pub block_param_nodes: Vec<GlimmerBlockParam>,
    pub contents: Text,
    pub span: GlimmerSpan,
}

/// An error that the template parser recovered from. ember-estree gives
/// only a name and a message for an error with no location.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(no_type))]
pub struct TemplateError {
    /// `"SyntaxError"` for Glimmer's syntax errors, `"Error"` for others.
    pub name: Text,
    pub message: Text,
    #[cfg_attr(any(), transfer(assign_if_some))]
    pub code: Option<Text>,
    #[cfg_attr(any(), transfer(assign_if_some))]
    pub span: Option<GlimmerSpan>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GlimmerStatement {
    Mustache(Box<GlimmerMustacheStatement>),
    Block(Box<GlimmerBlockStatement>),
    Comment(Box<GlimmerCommentStatement>),
    MustacheComment(Box<GlimmerMustacheCommentStatement>),
    Element(Box<GlimmerElementNode>),
    Text(Box<GlimmerTextNode>),
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "GlimmerBlock", parent_links))]
pub struct GlimmerBlock {
    #[cfg_attr(any(), transfer(visit))]
    pub body: Vec<GlimmerStatement>,
    pub params: Vec<RawVarHead>,
    pub block_params: Vec<Text>,
    pub chained: bool,
    #[cfg_attr(any(), transfer(parent))]
    pub block_param_nodes: Vec<GlimmerBlockParam>,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "GlimmerMustacheStatement", parent_links))]
pub struct GlimmerMustacheStatement {
    #[cfg_attr(any(), transfer(visit))]
    pub path: GlimmerExpression,
    #[cfg_attr(any(), transfer(visit))]
    pub params: Vec<GlimmerExpression>,
    /// `None` when there are no pairs.
    #[cfg_attr(any(), transfer(visit))]
    pub hash: Option<GlimmerHash>,
    pub trusting: bool,
    pub strip: StripCode,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "GlimmerBlockStatement", parent_links))]
pub struct GlimmerBlockStatement {
    #[cfg_attr(any(), transfer(visit))]
    pub path: GlimmerExpression,
    #[cfg_attr(any(), transfer(visit))]
    pub params: Vec<GlimmerExpression>,
    /// `None` when there are no pairs.
    #[cfg_attr(any(), transfer(visit))]
    pub hash: Option<GlimmerHash>,
    #[cfg_attr(any(), transfer(visit))]
    pub program: GlimmerBlock,
    #[cfg_attr(any(), transfer(visit))]
    pub inverse: Option<GlimmerBlock>,
    pub open_strip: StripCode,
    pub inverse_strip: StripCode,
    pub close_strip: StripCode,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    any(),
    transfer(type_name = "GlimmerElementModifierStatement", parent_links)
)]
pub struct GlimmerElementModifierStatement {
    #[cfg_attr(any(), transfer(visit))]
    pub path: GlimmerExpression,
    #[cfg_attr(any(), transfer(visit))]
    pub params: Vec<GlimmerExpression>,
    /// A modifier keeps its hash when it has no pairs.
    #[cfg_attr(any(), transfer(visit))]
    pub hash: GlimmerHash,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    any(),
    transfer(
        type_name = "GlimmerCommentStatement",
        parent_links,
        js_hook = "addTemplateComment"
    )
)]
pub struct GlimmerCommentStatement {
    pub value: Text,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    any(),
    transfer(
        type_name = "GlimmerMustacheCommentStatement",
        parent_links,
        js_hook = "addTemplateComment"
    )
)]
pub struct GlimmerMustacheCommentStatement {
    pub value: Text,
    /// Whether the comment is `{{!-- --}}` rather than `{{! }}`.
    pub long_form: bool,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "GlimmerElementNode", parent_links))]
pub struct GlimmerElementNode {
    pub path: RawPathExpression,
    #[cfg_attr(any(), transfer(visit))]
    pub attributes: Vec<GlimmerAttrNode>,
    #[cfg_attr(any(), transfer(visit))]
    pub modifiers: Vec<GlimmerElementModifierStatement>,
    pub params: Vec<RawVarHead>,
    #[cfg_attr(any(), transfer(visit))]
    pub children: Vec<GlimmerStatement>,
    #[cfg_attr(any(), transfer(visit))]
    pub comments: Vec<GlimmerMustacheCommentStatement>,
    pub open_tag: Loc,
    pub close_tag: Option<Loc>,
    pub tag: Text,
    pub block_params: Vec<Text>,
    pub self_closing: bool,
    pub name: Text,
    #[cfg_attr(any(), transfer(visit))]
    pub block_param_nodes: Vec<GlimmerBlockParam>,
    #[cfg_attr(any(), transfer(visit))]
    pub parts: Vec<GlimmerElementNodePart>,
    pub span: GlimmerSpan,
}

/// The tag name of an element, which ember-estree gives as its one part.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "GlimmerElementNodePart"))]
pub struct GlimmerElementNodePart {
    pub original: Text,
    pub name: Text,
    pub span: GlimmerSpan,
}

/// A block param, such as `item` in `as |item|`, with its own span.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "GlimmerBlockParam"))]
pub struct GlimmerBlockParam {
    pub name: Text,
    pub original: Text,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "GlimmerAttrNode", parent_links))]
pub struct GlimmerAttrNode {
    pub name: Text,
    #[cfg_attr(any(), transfer(visit))]
    pub value: GlimmerAttrValue,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GlimmerAttrValue {
    Text(Box<GlimmerTextNode>),
    Mustache(Box<GlimmerMustacheStatement>),
    Concat(Box<GlimmerConcatStatement>),
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    any(),
    transfer(
        type_name = "GlimmerTextNode",
        js_fields = "value: chars",
        parent_links,
        js_hook = "addTextNode"
    )
)]
pub struct GlimmerTextNode {
    pub chars: Text,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "GlimmerConcatStatement", parent_links))]
pub struct GlimmerConcatStatement {
    #[cfg_attr(any(), transfer(visit))]
    pub parts: Vec<GlimmerAttrPart>,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GlimmerAttrPart {
    Text(Box<GlimmerTextNode>),
    Mustache(Box<GlimmerMustacheStatement>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum GlimmerExpression {
    Path(Box<GlimmerPathExpression>),
    SubExpression(Box<GlimmerSubExpression>),
    String(Box<GlimmerStringLiteral>),
    Boolean(Box<GlimmerBooleanLiteral>),
    Number(Box<GlimmerNumberLiteral>),
    Undefined(Box<GlimmerUndefinedLiteral>),
    Null(Box<GlimmerNullLiteral>),
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "GlimmerSubExpression", parent_links))]
pub struct GlimmerSubExpression {
    #[cfg_attr(any(), transfer(visit))]
    pub path: GlimmerExpression,
    #[cfg_attr(any(), transfer(visit))]
    pub params: Vec<GlimmerExpression>,
    /// `None` when there are no pairs.
    #[cfg_attr(any(), transfer(visit))]
    pub hash: Option<GlimmerHash>,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "GlimmerPathExpression", parent_links))]
pub struct GlimmerPathExpression {
    pub head: GlimmerHead,
    pub tail: Vec<Text>,
    pub original: Text,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GlimmerHead {
    This(Box<GlimmerThisHead>),
    At(Box<GlimmerAtHead>),
    Var(Box<GlimmerVarHead>),
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    any(),
    transfer(type_name = "ThisHead", js_fields = "original: \"this\"")
)]
pub struct GlimmerThisHead {
    pub span: GlimmerSpan,
}

/// An `@` name. The name includes the `@`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "AtHead", js_fields = "original: name"))]
pub struct GlimmerAtHead {
    pub name: Text,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "VarHead", js_fields = "original: name"))]
pub struct GlimmerVarHead {
    pub name: Text,
    pub span: GlimmerSpan,
}

/// An element's tag name as a path, as `@glimmer/syntax` gives it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "PathExpression"))]
pub struct RawPathExpression {
    /// Not a visitor key, as ember-estree does not visit the heads of paths.
    #[cfg_attr(any(), transfer(no_visit))]
    pub head: RawHead,
    pub tail: Vec<Text>,
    pub original: Text,
    pub loc: Loc,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RawHead {
    This(Box<RawThisHead>),
    At(Box<RawAtHead>),
    Var(Box<RawVarHead>),
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    any(),
    transfer(type_name = "ThisHead", js_fields = "original: \"this\"")
)]
pub struct RawThisHead {
    pub loc: Loc,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "AtHead", js_fields = "original: name"))]
pub struct RawAtHead {
    pub name: Text,
    pub loc: Loc,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "VarHead", js_fields = "original: name"))]
pub struct RawVarHead {
    pub name: Text,
    pub loc: Loc,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "GlimmerStringLiteral", parent_links))]
pub struct GlimmerStringLiteral {
    pub value: Text,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "GlimmerBooleanLiteral", parent_links))]
pub struct GlimmerBooleanLiteral {
    pub value: bool,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "GlimmerNumberLiteral", parent_links))]
pub struct GlimmerNumberLiteral {
    pub value: f64,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    any(),
    transfer(
        type_name = "GlimmerNullLiteral",
        js_fields = "value: null",
        parent_links
    )
)]
pub struct GlimmerNullLiteral {
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    any(),
    transfer(
        type_name = "GlimmerUndefinedLiteral",
        js_fields = "value: undefined",
        parent_links
    )
)]
pub struct GlimmerUndefinedLiteral {
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "GlimmerHash", parent_links))]
pub struct GlimmerHash {
    #[cfg_attr(any(), transfer(visit))]
    pub pairs: Vec<GlimmerHashPair>,
    pub span: GlimmerSpan,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(any(), transfer(type_name = "GlimmerHashPair", parent_links))]
pub struct GlimmerHashPair {
    pub key: Text,
    #[cfg_attr(any(), transfer(visit))]
    pub value: GlimmerExpression,
    pub span: GlimmerSpan,
}
