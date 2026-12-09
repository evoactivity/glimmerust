//! The tokens of a whole file, for `program.tokens`, which ESLint reads.
//!
//! The JavaScript and TypeScript tokens have the types that
//! `@typescript-eslint/typescript-estree` gives them. Each template has the
//! tokens that ember-estree builds for it: the `<template>` tag, the words,
//! punctuators, comments and text nodes of its content, and the
//! `</template>` tag. Comments outside templates are not tokens.

use biome_js_syntax::{AnyJsRoot, JsSyntaxKind, JsSyntaxToken};
use biome_rowan::AstNode;

use super::glimmer::TemplateMarks;
use super::Converter;
use crate::estree::values::Span;
use crate::gjs::FileKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Boolean,
    Identifier,
    Keyword,
    Null,
    Numeric,
    Punctuator,
    RegularExpression,
    String,
    /// A whole template literal with no substitutions, or one piece of one:
    /// `` `a${ ``, `}b${` or `` }c` ``.
    Template,
    /// `#name`. Its value leaves out the `#`.
    PrivateIdentifier,
    /// A `<template>` or `</template>` tag, a `Punctuator`.
    TemplateTag,
    /// A run of ASCII letters and digits in a template, a `word`.
    TemplateWord,
    /// Any other character in a template that is not a space, tab, line
    /// feed, carriage return or vertical tab, a `Punctuator`. ember-estree
    /// gives one token per UTF-16 code unit, so a character outside the
    /// Basic Multilingual Plane becomes two tokens when written.
    TemplatePunctuator,
    /// A comment in a template, a `Block`. Its span is the comment's, but
    /// its range and value start one character later, as ember-estree
    /// places it (see eslint/eslint#20492). Its `loc` is the comment's.
    TemplateComment,
    /// A text node of a template, which is the node itself in JavaScript.
    TemplateText,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

/// The tokens of one tag, as a range of indexes into [FileTokens::tokens].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TemplateTokens {
    /// The start of `<template>`, which is the start of its `GlimmerTemplate`.
    pub start: u32,
    pub first: usize,
    pub end: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileTokens {
    /// Every token, in source order.
    pub tokens: Vec<Token>,
    /// The tokens of each tag, in source order.
    pub templates: Vec<TemplateTokens>,
}

impl Converter<'_> {
    pub(super) fn convert_tokens(&self, root: &AnyJsRoot) -> FileTokens {
        if self.file.kind == FileKind::Hbs {
            return self.convert_template_file_tokens();
        }
        let mut builder = TokenBuilder {
            file: FileTokens {
                tokens: Vec::with_capacity(self.source.len() / 3),
                templates: Vec::new(),
            },
            template_piece: None,
        };
        let mut token = root.syntax().first_token();
        while let Some(current) = token {
            token = current.next_token();
            let span = self.token_span(&current);
            match current.kind() {
                JsSyntaxKind::EOF | JsSyntaxKind::JS_SHEBANG | JsSyntaxKind::UNICODE_BOM => {}
                JsSyntaxKind::GLIMMER_TEMPLATE_OPENING => {
                    builder.finish_template_piece();
                    if let Some(index) = self.file.find_tag(span.start as usize) {
                        self.push_template_tokens(index, &mut builder.file);
                    }
                }
                JsSyntaxKind::GLIMMER_TEMPLATE_CONTENT | JsSyntaxKind::GLIMMER_TEMPLATE_CLOSING => {
                }
                JsSyntaxKind::BACKTICK => match builder.template_piece.take() {
                    Some(piece) => builder.push(TokenKind::Template, join(piece, span)),
                    None => builder.template_piece = Some(span),
                },
                JsSyntaxKind::TEMPLATE_CHUNK => {
                    let piece = builder.template_piece.unwrap_or(span);
                    builder.template_piece = Some(join(piece, span));
                }
                JsSyntaxKind::DOLLAR_CURLY => {
                    let piece = builder.template_piece.take().unwrap_or(span);
                    builder.push(TokenKind::Template, join(piece, span));
                }
                JsSyntaxKind::R_CURLY if is_in_template_element(&current) => {
                    builder.finish_template_piece();
                    builder.template_piece = Some(span);
                }
                JsSyntaxKind::HASH => match get_private_name(&current) {
                    Some(name) => {
                        builder.push(
                            TokenKind::PrivateIdentifier,
                            join(span, self.token_span(&name)),
                        );
                        token = name.next_token();
                    }
                    None => builder.push(TokenKind::Punctuator, span),
                },
                JsSyntaxKind::THIS_KW if is_this_parameter(&current) => {
                    builder.push(TokenKind::Identifier, span)
                }
                kind => builder.push(get_token_kind(kind), span),
            }
        }
        builder.finish_template_piece();
        builder.file
    }

    /// The tokens of an hbs file: those of its one template, with no tags
    /// around them, as ember-estree's `templateOnly` gives them.
    fn convert_template_file_tokens(&self) -> FileTokens {
        let mut tokens = Vec::with_capacity(self.source.len() / 2);
        push_content_tokens(self.source, 0, self.collect_template_marks(0), &mut tokens);
        let end = tokens.len();
        FileTokens {
            tokens,
            templates: vec![TemplateTokens {
                start: 0,
                first: 0,
                end,
            }],
        }
    }

    /// Pushes the tokens of `self.file.tags[index]`.
    fn push_template_tokens(&self, index: usize, file: &mut FileTokens) {
        let tag = &self.file.tags[index];
        let first = file.tokens.len();
        file.tokens.push(Token {
            kind: TokenKind::TemplateTag,
            span: Span::new(tag.start, tag.content_start),
        });
        let content = &self.source[tag.content_start..tag.content_end];
        let marks = self.collect_template_marks(index);
        push_content_tokens(content, tag.content_start, marks, &mut file.tokens);
        if tag.closed {
            file.tokens.push(Token {
                kind: TokenKind::TemplateTag,
                span: Span::new(tag.content_end, tag.end),
            });
        }
        file.templates.push(TemplateTokens {
            start: tag.start as u32,
            first,
            end: file.tokens.len(),
        });
    }
}

struct TokenBuilder {
    file: FileTokens,
    /// The template literal piece read so far, which ends at `${` or `` ` ``.
    template_piece: Option<Span>,
}

impl TokenBuilder {
    /// Pushes a token, after the template literal piece that a broken file
    /// left open.
    fn push(&mut self, kind: TokenKind, span: Span) {
        self.finish_template_piece();
        self.file.tokens.push(Token { kind, span });
    }

    fn finish_template_piece(&mut self) {
        if let Some(piece) = self.template_piece.take() {
            self.file.tokens.push(Token {
                kind: TokenKind::Template,
                span: piece,
            });
        }
    }
}

fn join(first: Span, last: Span) -> Span {
    Span {
        start: first.start,
        end: last.end,
    }
}

/// The type of a token that is not part of a template literal, a private
/// name or a template tag. typescript-estree gives `Keyword` only to the
/// reserved words and the strict mode reserved words, such as `let`,
/// `static` and `yield`. A contextual keyword such as `as`, `async`, `of`
/// or `type` is an `Identifier`, as is a reserved word that Biome reads as
/// a name, such as the `class` of `x.class`.
fn get_token_kind(kind: JsSyntaxKind) -> TokenKind {
    match kind {
        JsSyntaxKind::TRUE_KW | JsSyntaxKind::FALSE_KW => TokenKind::Boolean,
        JsSyntaxKind::NULL_KW => TokenKind::Null,
        kind if kind.is_non_contextual_keyword() => TokenKind::Keyword,
        JsSyntaxKind::JS_NUMBER_LITERAL | JsSyntaxKind::JS_BIGINT_LITERAL => TokenKind::Numeric,
        JsSyntaxKind::JS_STRING_LITERAL => TokenKind::String,
        JsSyntaxKind::JS_REGEX_LITERAL => TokenKind::RegularExpression,
        kind if kind.is_punct() => TokenKind::Punctuator,
        _ => TokenKind::Identifier,
    }
}

/// Whether a `this` is the `this` parameter of a TypeScript function, which
/// typescript-estree reads as an identifier.
fn is_this_parameter(token: &JsSyntaxToken) -> bool {
    token
        .parent()
        .is_some_and(|parent| parent.kind() == JsSyntaxKind::TS_THIS_PARAMETER)
}

/// Whether a `}` closes a substitution of a template literal.
fn is_in_template_element(token: &JsSyntaxToken) -> bool {
    token.parent().is_some_and(|parent| {
        matches!(
            parent.kind(),
            JsSyntaxKind::JS_TEMPLATE_ELEMENT | JsSyntaxKind::TS_TEMPLATE_ELEMENT
        )
    })
}

/// The name after the `#` of a private name, when it follows with no space.
fn get_private_name(hash: &JsSyntaxToken) -> Option<JsSyntaxToken> {
    let parent = hash.parent()?;
    if !matches!(
        parent.kind(),
        JsSyntaxKind::JS_PRIVATE_NAME | JsSyntaxKind::JS_PRIVATE_CLASS_MEMBER_NAME
    ) {
        return None;
    }
    let name = hash.next_token()?;
    let is_adjacent = name.text_trimmed_range().start() == hash.text_trimmed_range().end();
    (is_adjacent && name.parent().as_ref() == Some(&parent)).then_some(name)
}

/// Pushes the tokens of a template's content, as ember-estree's
/// `buildTokenStream` merges them: the words and punctuators of the
/// content, without those inside a comment or a text node, with a token
/// for each comment and the text nodes themselves. `marks` is in the order
/// that ember-estree collects them, and the merge keeps its rules, so that
/// the result is the same when a text node is out of source order.
fn push_content_tokens(
    content: &str,
    content_start: usize,
    mut marks: TemplateMarks,
    tokens: &mut Vec<Token>,
) {
    let raw_tokens = tokenize(content, content_start);
    // ember-estree sorts the comments, with a stable sort.
    marks.comments.sort_by_key(|span| span.start);
    let comment_tokens = marks.comments.iter().map(|comment| Token {
        kind: TokenKind::TemplateComment,
        span: *comment,
    });
    let text_tokens = marks.texts.iter().map(|text| Token {
        kind: TokenKind::TemplateText,
        span: *text,
    });
    let spliceables = merge_by_start(text_tokens.collect(), comment_tokens.collect());

    let mut raw_index = 0;
    let mut spliceable_index = 0;
    let mut comment_index = 0;
    let mut text_index = 0;
    let comments = &marks.comments;
    let texts = &marks.texts;
    while raw_index < raw_tokens.len() || spliceable_index < spliceables.len() {
        let Some(raw) = raw_tokens.get(raw_index) else {
            tokens.push(spliceables[spliceable_index]);
            spliceable_index += 1;
            continue;
        };
        let start = raw.span.start;
        while comment_index < comments.len() && comments[comment_index].end <= start {
            comment_index += 1;
        }
        while text_index < texts.len() && texts[text_index].end <= start {
            text_index += 1;
        }
        let is_in_comment = comments
            .get(comment_index)
            .is_some_and(|comment| comment.start <= start);
        let is_in_text = texts
            .get(text_index)
            .is_some_and(|text| text.start <= start);
        if is_in_comment || is_in_text {
            raw_index += 1;
            continue;
        }
        match spliceables.get(spliceable_index) {
            Some(spliceable) if get_range_start(spliceable) < start => {
                tokens.push(*spliceable);
                spliceable_index += 1;
            }
            _ => {
                tokens.push(*raw);
                raw_index += 1;
            }
        }
    }
}

/// Where a token's range starts, in bytes. A template comment's starts one
/// character after the comment, which starts with `<` or `{`.
fn get_range_start(token: &Token) -> u32 {
    match token.kind {
        TokenKind::TemplateComment => (token.span.start + 1).min(token.span.end),
        _ => token.span.start,
    }
}

/// Merges two lists that are each sorted by start, taking from `first` on a
/// tie, as ember-estree's `linearMerge` does.
fn merge_by_start(first: Vec<Token>, second: Vec<Token>) -> Vec<Token> {
    let mut merged = Vec::with_capacity(first.len() + second.len());
    let mut first = first.into_iter().peekable();
    let mut second = second.into_iter().peekable();
    loop {
        let take_first = match (first.peek(), second.peek()) {
            (Some(a), Some(b)) => get_range_start(a) <= get_range_start(b),
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => break,
        };
        let next = if take_first {
            first.next()
        } else {
            second.next()
        };
        merged.extend(next);
    }
    merged
}

/// The words and punctuators of a template's content, as ember-estree's
/// `tokenize` reads them.
fn tokenize(content: &str, content_start: usize) -> Vec<Token> {
    let mut tokens = Vec::with_capacity(content.len() / 2);
    let mut word_start = None;
    let make_span =
        |start: usize, end: usize| Span::new(content_start + start, content_start + end);
    for (index, character) in content.char_indices() {
        if character.is_ascii_alphanumeric() {
            word_start.get_or_insert(index);
            continue;
        }
        if let Some(start) = word_start.take() {
            tokens.push(Token {
                kind: TokenKind::TemplateWord,
                span: make_span(start, index),
            });
        }
        if !matches!(character, ' ' | '\t' | '\n' | '\r' | '\u{b}') {
            tokens.push(Token {
                kind: TokenKind::TemplatePunctuator,
                span: make_span(index, index + character.len_utf8()),
            });
        }
    }
    if let Some(start) = word_start {
        tokens.push(Token {
            kind: TokenKind::TemplateWord,
            span: make_span(start, content.len()),
        });
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::estree::convert::convert_tokens;
    use crate::gjs::{parse_file, FileKind};

    /// Each token's kind and source text.
    fn get_tokens(source: &str, kind: FileKind) -> Vec<(TokenKind, &str)> {
        convert_tokens(&parse_file(source, kind), source)
            .tokens
            .iter()
            .map(|token| {
                let text = &source[token.span.start as usize..token.span.end as usize];
                (token.kind, text)
            })
            .collect()
    }

    #[test]
    fn gives_typescript_estree_types() {
        use TokenKind::*;
        assert_eq!(
            get_tokens(
                "let a = null ?? true; x.class; async () => this;",
                FileKind::Gjs
            ),
            [
                (Keyword, "let"),
                (Identifier, "a"),
                (Punctuator, "="),
                (Null, "null"),
                (Punctuator, "??"),
                (Boolean, "true"),
                (Punctuator, ";"),
                (Identifier, "x"),
                (Punctuator, "."),
                (Identifier, "class"),
                (Punctuator, ";"),
                (Identifier, "async"),
                (Punctuator, "("),
                (Punctuator, ")"),
                (Punctuator, "=>"),
                (Keyword, "this"),
                (Punctuator, ";"),
            ]
        );
        assert_eq!(
            get_tokens("x = 1n + 'a' + /b/g; type T = string;", FileKind::Gts),
            [
                (Identifier, "x"),
                (Punctuator, "="),
                (Numeric, "1n"),
                (Punctuator, "+"),
                (String, "'a'"),
                (Punctuator, "+"),
                (RegularExpression, "/b/g"),
                (Punctuator, ";"),
                (Identifier, "type"),
                (Identifier, "T"),
                (Punctuator, "="),
                (Identifier, "string"),
                (Punctuator, ";"),
            ]
        );
    }

    #[test]
    fn reads_a_this_parameter_as_an_identifier() {
        let tokens = get_tokens("function f(this: A) { return this; }", FileKind::Gts);
        assert_eq!(tokens[3], (TokenKind::Identifier, "this"));
        assert_eq!(tokens[9], (TokenKind::Keyword, "this"));
    }

    #[test]
    fn joins_the_pieces_of_template_literals() {
        use TokenKind::*;
        assert_eq!(
            get_tokens("`a${b}c${`d`}e`; `f`", FileKind::Gjs),
            [
                (Template, "`a${"),
                (Identifier, "b"),
                (Template, "}c${"),
                (Template, "`d`"),
                (Template, "}e`"),
                (Punctuator, ";"),
                (Template, "`f`"),
            ]
        );
    }

    #[test]
    fn joins_a_private_name() {
        let tokens = get_tokens("class A { #a; m() { return #a in this; } }", FileKind::Gjs);
        assert_eq!(tokens[3], (TokenKind::PrivateIdentifier, "#a"));
        assert_eq!(tokens[10], (TokenKind::PrivateIdentifier, "#a"));
    }

    #[test]
    fn leaves_out_comments_and_the_hashbang() {
        assert_eq!(
            get_tokens("#!/usr/bin/env node\n// a\nx /* b */;", FileKind::Gjs),
            [(TokenKind::Identifier, "x"), (TokenKind::Punctuator, ";")]
        );
    }

    #[test]
    fn splices_in_the_tokens_of_each_template() {
        use TokenKind::*;
        let source = "x = <template>{{! c }}<p class=\"a\">hi {{y}}</p></template>;";
        assert_eq!(
            get_tokens(source, FileKind::Gjs),
            [
                (Identifier, "x"),
                (Punctuator, "="),
                (TemplateTag, "<template>"),
                (TemplateComment, "{{! c }}"),
                (TemplatePunctuator, "<"),
                (TemplateWord, "p"),
                (TemplateWord, "class"),
                (TemplatePunctuator, "="),
                (TemplateText, "\"a\""),
                (TemplatePunctuator, ">"),
                (TemplateText, "hi "),
                (TemplatePunctuator, "{"),
                (TemplatePunctuator, "{"),
                (TemplateWord, "y"),
                (TemplatePunctuator, "}"),
                (TemplatePunctuator, "}"),
                (TemplatePunctuator, "<"),
                (TemplatePunctuator, "/"),
                (TemplateWord, "p"),
                (TemplatePunctuator, ">"),
                (TemplateTag, "</template>"),
                (Punctuator, ";"),
            ]
        );
        let file = parse_file(source, FileKind::Gjs);
        assert_eq!(
            convert_tokens(&file, source).templates,
            [TemplateTokens {
                start: 4,
                first: 2,
                end: 21
            }]
        );
    }

    #[test]
    fn gives_an_hbs_file_its_template_tokens_without_tags() {
        use TokenKind::*;
        let source = "<b>{{! c }}x</b>";
        assert_eq!(
            get_tokens(source, FileKind::Hbs),
            [
                (TemplatePunctuator, "<"),
                (TemplateWord, "b"),
                (TemplatePunctuator, ">"),
                (TemplateComment, "{{! c }}"),
                (TemplateText, "x"),
                (TemplatePunctuator, "<"),
                (TemplatePunctuator, "/"),
                (TemplateWord, "b"),
                (TemplatePunctuator, ">"),
            ]
        );
        let file = parse_file(source, FileKind::Hbs);
        assert_eq!(
            convert_tokens(&file, source).templates,
            [TemplateTokens {
                start: 0,
                first: 0,
                end: 9
            }]
        );
    }

    #[test]
    fn gives_no_token_for_the_empty_value_of_a_valueless_attribute() {
        use TokenKind::*;
        let source = "<template><input disabled class=\"a\" b=\"\"></template>";
        assert_eq!(
            get_tokens(source, FileKind::Gjs),
            [
                (TemplateTag, "<template>"),
                (TemplatePunctuator, "<"),
                (TemplateWord, "input"),
                (TemplateWord, "disabled"),
                (TemplateWord, "class"),
                (TemplatePunctuator, "="),
                (TemplateText, "\"a\""),
                (TemplateWord, "b"),
                (TemplatePunctuator, "="),
                (TemplateText, "\"\""),
                (TemplatePunctuator, ">"),
                (TemplateTag, "</template>"),
            ]
        );
    }

    #[test]
    fn orders_attribute_and_body_comments_by_source() {
        let source = "<template><li {{! a }}>{{! b }}</li></template>";
        let tokens = get_tokens(source, FileKind::Gjs);
        let comments: Vec<_> = tokens
            .iter()
            .filter(|(kind, _)| *kind == TokenKind::TemplateComment)
            .map(|(_, text)| *text)
            .collect();
        assert_eq!(comments, ["{{! a }}", "{{! b }}"]);
        assert!(!tokens.contains(&(TokenKind::TemplatePunctuator, "!")));
    }

    #[test]
    fn keeps_an_unclosed_template_and_a_broken_file_in_order() {
        for source in [
            "x = <template>{{#if}}<p",
            "class { <template>a</template> `b${ ",
            "x = `a${ <template>{{y}}</template> }",
            "@@ #  } ` ${ <template></div></template>",
        ] {
            let file = parse_file(source, FileKind::Gts);
            let tokens = convert_tokens(&file, source).tokens;
            let mut previous_start = 0;
            for token in &tokens {
                assert!(token.span.start <= token.span.end, "{source:?}");
                assert!(token.span.end as usize <= source.len(), "{source:?}");
                assert!(token.span.start >= previous_start, "{source:?}");
                previous_start = token.span.start;
            }
        }
        let tokens = get_tokens("x = <template>{{y", FileKind::Gjs);
        assert_eq!(tokens[2], (TokenKind::TemplateTag, "<template>"));
        assert_ne!(tokens.last().unwrap().0, TokenKind::TemplateTag);
    }
}
