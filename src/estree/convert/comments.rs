//! Comments, for `File.comments`.

use biome_js_syntax::{AnyJsRoot, JsLanguage, JsSyntaxKind};
use biome_rowan::{AstNode, SyntaxTriviaPiece};

use super::Converter;
use crate::estree::nodes::*;
use crate::estree::values::{Span, Text};

impl Converter<'_> {
    /// Every comment in the file, in source order. They are the comment
    /// trivia of every token. A template's content is one token, so the
    /// comments in a template are not listed, as in ember-estree. oxc lists
    /// the hashbang as a line comment in JavaScript but not in TypeScript.
    pub(super) fn convert_comments(&self, root: &AnyJsRoot) -> Vec<Comment> {
        let mut comments = Vec::new();
        let mut token = root.syntax().first_token();
        while let Some(current) = token {
            if current.kind() == JsSyntaxKind::JS_SHEBANG && !self.is_ts {
                let span = self.token_span(&current);
                comments.push(Comment::Line(Box::new(LineComment {
                    value: Text::Source(Span::new(span.start as usize + 2, span.end as usize)),
                    span,
                })));
            }
            let pieces = current
                .leading_trivia()
                .pieces()
                .chain(current.trailing_trivia().pieces());
            comments.extend(pieces.filter_map(|piece| self.convert_comment(&piece)));
            token = current.next_token();
        }
        comments
    }

    /// A `//` or `/* */` comment. Biome's comment kinds tell apart comments
    /// with and without line breaks, so the text decides the type.
    fn convert_comment(&self, piece: &SyntaxTriviaPiece<JsLanguage>) -> Option<Comment> {
        if !piece.is_comments() {
            return None;
        }
        let range = piece.text_range();
        let start = usize::from(range.start());
        let end = usize::from(range.end());
        let text = piece.text();
        let span = Span::new(start, end);
        if text.starts_with("//") {
            Some(Comment::Line(Box::new(LineComment {
                value: Text::Source(Span::new(start + 2, end)),
                span,
            })))
        } else if text.starts_with("/*") {
            // An unclosed comment runs to the end of the file.
            let value_end = if text.len() >= 4 && text.ends_with("*/") {
                end - 2
            } else {
                end
            };
            Some(Comment::Block(Box::new(BlockComment {
                value: Text::Source(Span::new(start + 2, value_end)),
                span,
            })))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::estree::convert::convert_file;
    use crate::gjs::{parse_file, FileKind};

    /// Each comment's type, value and source text.
    fn get_comments(source: &str, kind: FileKind) -> Vec<(&'static str, String, String)> {
        let get_text = |text: &Text| match text {
            Text::Source(span) => source[span.start as usize..span.end as usize].to_string(),
            Text::Owned(text) => text.clone(),
        };
        let get_source = |span: Span| source[span.start as usize..span.end as usize].to_string();
        convert_file(&parse_file(source, kind), source)
            .comments
            .iter()
            .map(|comment| match comment {
                Comment::Line(comment) => {
                    ("Line", get_text(&comment.value), get_source(comment.span))
                }
                Comment::Block(comment) => {
                    ("Block", get_text(&comment.value), get_source(comment.span))
                }
            })
            .collect()
    }

    #[test]
    fn lists_comments_in_source_order() {
        let source = "// a\n/* b */ x; /** c\n d */\nconst t = <template>{{! e }}<!-- f --></template>; // g";
        assert_eq!(
            get_comments(source, FileKind::Gts),
            [
                ("Line", " a".into(), "// a".into()),
                ("Block", " b ".into(), "/* b */".into()),
                ("Block", "* c\n d ".into(), "/** c\n d */".into()),
                ("Line", " g".into(), "// g".into()),
            ]
        );
    }

    #[test]
    fn lists_the_hashbang_only_in_javascript() {
        let source = "#!/usr/bin/env node\n// a\nx;";
        assert_eq!(
            get_comments(source, FileKind::Gjs),
            [
                (
                    "Line",
                    "/usr/bin/env node".into(),
                    "#!/usr/bin/env node".into()
                ),
                ("Line", " a".into(), "// a".into()),
            ]
        );
        assert_eq!(
            get_comments(source, FileKind::Gts),
            [("Line", " a".into(), "// a".into())]
        );
    }

    #[test]
    fn keeps_an_unclosed_comment() {
        assert_eq!(
            get_comments("x; /* a", FileKind::Gjs),
            [("Block", " a".into(), "/* a".into())]
        );
        assert_eq!(
            get_comments("x; /*/", FileKind::Gjs),
            [("Block", "/".into(), "/*/".into())]
        );
    }
}
