//! Parses a whole gjs or gts file: the JavaScript or TypeScript with the
//! Biome fork, which reads each `<template>` tag as a `JsGlimmerTemplate`
//! node, and the content of each tag with the Glimmer parser. An hbs file is
//! one template, parsed with the Glimmer parser only.
//!
//! Offsets here are UTF-8 byte offsets into the file, as Biome gives them.
//! [FileOffsets] converts them for JavaScript.

mod offsets;

use biome_js_parser::{parse, JsParserOptions, Parse};
use biome_js_syntax::{AnyJsRoot, JsSyntaxKind, JsSyntaxToken};
use biome_languages::javascript::JsFileSource;
use biome_rowan::{AstNode, Direction};

use crate::ast::Template;
use crate::parser::{preprocess, Mode, PreprocessOptions};
use crate::source::SourceSpan;

pub use offsets::FileOffsets;

/// The language of the JavaScript around the templates, or `Hbs` for a
/// file that is one template.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Gjs,
    Gts,
    Hbs,
}

/// The extensions that [FileKind::for_filename] accepts, and their kinds.
const EXTENSIONS: [(&str, FileKind); 9] = [
    (".gjs", FileKind::Gjs),
    (".js", FileKind::Gjs),
    (".mjs", FileKind::Gjs),
    (".cjs", FileKind::Gjs),
    (".gts", FileKind::Gts),
    (".ts", FileKind::Gts),
    (".mts", FileKind::Gts),
    (".cts", FileKind::Gts),
    (".hbs", FileKind::Hbs),
];

/// A file name that is missing, or whose extension says neither JavaScript
/// nor TypeScript.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnsupportedFilename {
    pub filename: Option<String>,
}

impl std::fmt::Display for UnsupportedFilename {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "Expected a filename that ends in .gjs, .js, .mjs or .cjs (JavaScript), \
             .gts, .ts, .mts or .cts (TypeScript) or .hbs (a template), "
        )?;
        match &self.filename {
            Some(filename) => write!(formatter, "got {filename:?}"),
            None => write!(formatter, "got no filename"),
        }
    }
}

impl FileKind {
    /// The kind for a file name, from its extension. Names that end in
    /// `.gjs`, `.js`, `.mjs` or `.cjs` are gjs, names that end in `.gts`,
    /// `.ts`, `.mts` or `.cts` are gts, and names that end in `.hbs` are hbs.
    /// Any other name, or none, is an error.
    pub fn for_filename(filename: Option<&str>) -> Result<FileKind, UnsupportedFilename> {
        let kind = filename.and_then(|filename| {
            EXTENSIONS
                .iter()
                .find(|(extension, _)| filename.ends_with(extension))
                .map(|(_, kind)| *kind)
        });
        kind.ok_or_else(|| UnsupportedFilename {
            filename: filename.map(String::from),
        })
    }

    fn file_source(self) -> JsFileSource {
        match self {
            FileKind::Gjs | FileKind::Hbs => JsFileSource::js_module(),
            FileKind::Gts => JsFileSource::ts(),
        }
        .with_glimmer_templates(true)
    }
}

/// Where a template tag is in the JavaScript, which decides how content-tag
/// and ember-estree read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagKind {
    Expression,
    ClassMember,
}

/// A `<template>` tag, with byte offsets into the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TemplateTag {
    pub kind: TagKind,
    /// The start of `<template>`.
    pub start: usize,
    /// The end of `</template>`, or of the content when the closing tag is
    /// missing.
    pub end: usize,
    pub content_start: usize,
    pub content_end: usize,
    /// Whether the closing tag is there.
    pub closed: bool,
}

/// A syntax error in the JavaScript, or about a template tag, from Biome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsSyntaxError {
    pub message: String,
    pub start: usize,
    pub end: usize,
}

pub struct ParsedFile {
    pub kind: FileKind,
    /// Biome's tree. For an hbs file, the tree of an empty module.
    pub root: AnyJsRoot,
    /// Every tag, in source order. An hbs file has one, which covers the
    /// whole file and has no tags around its content.
    pub tags: Vec<TemplateTag>,
    /// The tree of each tag's content, in the order of `tags`. They are
    /// parsed with recovery, so each has its errors.
    pub templates: Vec<Template>,
    pub errors: Vec<JsSyntaxError>,
}

impl ParsedFile {
    /// The index in `tags` of the tag that starts at `start`.
    pub fn find_tag(&self, start: usize) -> Option<usize> {
        self.tags.binary_search_by_key(&start, |tag| tag.start).ok()
    }
}

/// Parses the file once with Biome, and the content of each tag with the
/// Glimmer parser in codemod mode with recovery, as ember-estree does. An
/// hbs file is not given to Biome, and its whole source is one template.
pub fn parse_file(source: &str, kind: FileKind) -> ParsedFile {
    let parsed = parse_js(if kind == FileKind::Hbs { "" } else { source }, kind);
    let errors = collect_errors(&parsed);
    let root = parsed.tree();
    let tags = if kind == FileKind::Hbs {
        vec![make_whole_file_tag(source)]
    } else {
        find_tags(&root)
    };
    let options = PreprocessOptions {
        mode: Mode::Codemod,
        recover: true,
        ..Default::default()
    };
    let templates = tags
        .iter()
        .map(|tag| {
            let content = &source[tag.content_start..tag.content_end];
            // With `recover`, parsing always gives a template.
            preprocess(content, &options).unwrap_or_else(|error| Template {
                body: Vec::new(),
                block_params: Vec::new(),
                loc: SourceSpan::for_char_positions(0, content.len()),
                errors: Some(vec![error]),
            })
        })
        .collect();
    ParsedFile {
        kind,
        root,
        tags,
        templates,
        errors,
    }
}

/// Finds the tags without parsing their content. An hbs file has the one
/// tag that covers the whole file.
pub fn find_template_tags(source: &str, kind: FileKind) -> (Vec<TemplateTag>, Vec<JsSyntaxError>) {
    if kind == FileKind::Hbs {
        return (vec![make_whole_file_tag(source)], Vec::new());
    }
    let parsed = parse_js(source, kind);
    (find_tags(&parsed.tree()), collect_errors(&parsed))
}

/// The tag of an hbs file, whose content is the whole file.
fn make_whole_file_tag(source: &str) -> TemplateTag {
    TemplateTag {
        kind: TagKind::Expression,
        start: 0,
        end: source.len(),
        content_start: 0,
        content_end: source.len(),
        closed: true,
    }
}

fn collect_errors(parsed: &Parse<AnyJsRoot>) -> Vec<JsSyntaxError> {
    parsed
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            let (start, end) = diagnostic.span().map_or((0, 0), |range| {
                (usize::from(range.start()), usize::from(range.end()))
            });
            JsSyntaxError {
                message: diagnostic.message.to_string(),
                start,
                end,
            }
        })
        .collect()
}

fn parse_js(source: &str, kind: FileKind) -> Parse<AnyJsRoot> {
    let options = JsParserOptions::default().with_parse_class_parameter_decorators();
    parse(source, kind.file_source(), options)
}

/// Reads the tags from the tokens. The lexer reads every tag, so its tokens
/// are there even where error recovery left them in a bogus node instead of
/// a `JsGlimmerTemplate`.
fn find_tags(root: &AnyJsRoot) -> Vec<TemplateTag> {
    let mut tags = Vec::new();
    for opening in root.syntax().descendants_tokens(Direction::Next) {
        if opening.kind() != JsSyntaxKind::GLIMMER_TEMPLATE_OPENING {
            continue;
        }
        let start = usize::from(opening.text_trimmed_range().start());
        let content_start = usize::from(opening.text_trimmed_range().end());
        let mut content_end = content_start;
        let mut end = None;
        let mut next = opening.next_token();
        if let Some(token) = next
            .as_ref()
            .filter(|token| token.kind() == JsSyntaxKind::GLIMMER_TEMPLATE_CONTENT)
        {
            content_end = usize::from(token.text_trimmed_range().end());
            next = token.next_token();
        }
        if let Some(token) =
            next.filter(|token| token.kind() == JsSyntaxKind::GLIMMER_TEMPLATE_CLOSING)
        {
            end = Some(usize::from(token.text_trimmed_range().end()));
        }
        tags.push(TemplateTag {
            kind: get_tag_kind(&opening),
            start,
            end: end.unwrap_or(content_end),
            content_start,
            content_end,
            closed: end.is_some(),
        });
    }
    tags
}

/// A tag in a class body is a class member. In a bogus node, the closest
/// list decides.
fn get_tag_kind(opening: &JsSyntaxToken) -> TagKind {
    let is_member = match opening.parent() {
        Some(template) if template.kind() == JsSyntaxKind::JS_GLIMMER_TEMPLATE => template
            .parent()
            .is_some_and(|parent| parent.kind() == JsSyntaxKind::JS_CLASS_MEMBER_LIST),
        _ => opening
            .ancestors()
            .find(|node| node.kind().is_list())
            .is_some_and(|list| list.kind() == JsSyntaxKind::JS_CLASS_MEMBER_LIST),
    };
    if is_member {
        TagKind::ClassMember
    } else {
        TagKind::Expression
    }
}

#[cfg(test)]
mod tests;
