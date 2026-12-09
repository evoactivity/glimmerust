//! The state of the tree while it is built, which the HTML tokenizer's
//! callbacks and the Handlebars visitors share. This is the `Parser` class in
//! `lib/parser.ts`.

use crate::ast::*;
use crate::html::EventedTokenizer;
use crate::source::{Position, Source, SourceOffset, SourceSpan};

use super::element_stack::ElementStack;
use super::error::SyntaxError;

/// An element, block or template whose children are being read.
#[derive(Debug)]
pub(super) enum Parent {
    Template(Template),
    Block(Block),
    Element(Box<ElementNode>),
}

impl Parent {
    pub(super) fn children(&mut self) -> &mut Vec<Statement> {
        match self {
            Parent::Template(template) => &mut template.body,
            Parent::Block(block) => &mut block.body,
            Parent::Element(element) => &mut element.children,
        }
    }
}

/// A start tag that is being read.
#[derive(Debug)]
pub(super) struct StartTag {
    pub name: String,
    pub name_start: Option<SourceOffset>,
    pub name_end: Option<SourceOffset>,
    pub attributes: Vec<AttrNode>,
    pub modifiers: Vec<ElementModifierStatement>,
    pub comments: Vec<MustacheCommentStatement>,
    pub params: Vec<VarHead>,
    pub self_closing: bool,
    pub start: SourceOffset,
}

/// The node that the HTML tokenizer is reading.
#[derive(Debug)]
pub(super) enum CurrentNode {
    Comment { value: String, start: SourceOffset },
    Text { chars: String, start: SourceOffset },
    StartTag(StartTag),
    EndTag { name: String, start: SourceOffset },
}

/// An attribute that is being read.
#[derive(Debug)]
pub(super) struct Attribute {
    pub name: String,
    /// The text that is being read, which becomes a part when a mustache
    /// or the end of the value follows it.
    pub current_part: Option<TextNode>,
    pub parts: Vec<AttrPart>,
    pub is_quoted: bool,
    pub is_dynamic: bool,
    pub start: SourceOffset,
    pub value_span: SourceSpan,
}

/// An error that the block params reader found where the HTML ran out. The
/// next mustache, or the end of the template, reports it with its position.
#[derive(Clone, Copy, Debug)]
pub(super) enum PendingError {
    /// Inside the block params list, as in `<Foo as |x {{y}}|>`.
    InsideParams { attribute_start: SourceOffset },
    /// After the block params list, as in `<Foo as |x| {{y}}>`.
    AfterParams { attribute_start: SourceOffset },
}

pub(super) type Result<T = ()> = std::result::Result<T, super::ParseError>;

pub(super) struct Builder<'s> {
    pub source: &'s Source,
    pub element_stack: ElementStack,
    pub current_node: Option<CurrentNode>,
    pub current_attribute: Option<Attribute>,
    pub pending_error: Option<PendingError>,
    /// Whether errors are recorded in `errors` instead of returned.
    pub recover: bool,
    pub errors: Vec<super::ParseError>,
    /// Where the `<` of the last tag or comment is.
    pub tag_open: Position,
}

impl<'s> Builder<'s> {
    pub(super) fn new(source: &'s Source) -> Self {
        Builder {
            source,
            element_stack: ElementStack::default(),
            current_node: None,
            current_attribute: None,
            pending_error: None,
            recover: false,
            errors: Vec::new(),
            tag_open: Position { line: 0, column: 0 },
        }
    }

    /// Records an error when recovering, so the caller carries on, and
    /// returns it otherwise.
    pub(super) fn report(
        &mut self,
        description: impl Into<String>,
        location: SourceSpan,
    ) -> Result {
        self.report_error(SyntaxError::new(description, location, self.source).into())
    }

    pub(super) fn report_error(&mut self, error: super::ParseError) -> Result {
        if self.recover {
            self.errors.push(error);
            Ok(())
        } else {
            Err(error)
        }
    }

    /// Ends an element that has no end tag, after its last child, and adds
    /// it to its parent. Only recovery does this.
    pub(super) fn close_unclosed_element(&mut self, mut element: ElementNode) {
        let end = element
            .children
            .last()
            .map_or(element.open_tag.end(), |child| child.loc().end());
        element.close_tag = None;
        element.loc = element.loc.with_end(end, self.source);
        self.append_child(Statement::Element(element));
    }

    /// Where the tokenizer is.
    pub(super) fn offset(&self, tokenizer: &EventedTokenizer) -> SourceOffset {
        self.source.offset_for(tokenizer.line, tokenizer.column)
    }

    pub(super) fn tag_open_offset(&self) -> SourceOffset {
        self.source
            .offset_for(self.tag_open.line, self.tag_open.column)
    }

    /// The offset of the character before `offset`. Upstream moves back one
    /// UTF-16 code unit, which is the start of the character, because it
    /// reads the second half of a surrogate pair later.
    pub(super) fn back_one_character(&self, offset: SourceOffset) -> SourceOffset {
        let length = offset
            .offset(self.source)
            .and_then(|end| self.source.text()[..end].chars().next_back())
            .map_or(1, char::len_utf8);
        offset.move_by(-(length as isize), self.source)
    }

    /// The offset of the character after `offset`, which is `move(1)` upstream.
    pub(super) fn forward_one_character(
        &self,
        offset: SourceOffset,
        next: Option<char>,
    ) -> SourceOffset {
        offset.move_by(next.map_or(1, char::len_utf8) as isize, self.source)
    }

    pub(super) fn current_element(&mut self) -> &mut Parent {
        self.element_stack
            .last_mut()
            .expect("the element stack holds the template")
    }

    pub(super) fn append_child(&mut self, statement: Statement) {
        self.current_element().children().push(statement);
    }

    pub(super) fn current_start_tag(&mut self) -> Option<&mut StartTag> {
        match &mut self.current_node {
            Some(CurrentNode::StartTag(tag)) => Some(tag),
            _ => None,
        }
    }

    pub(super) fn current_tag_is_end_tag(&self) -> bool {
        matches!(self.current_node, Some(CurrentNode::EndTag { .. }))
    }

    /// The start of the tag that is being read.
    pub(super) fn current_tag_start(&self) -> SourceOffset {
        match &self.current_node {
            Some(CurrentNode::StartTag(tag)) => tag.start,
            Some(CurrentNode::EndTag { start, .. }) => *start,
            _ => self.tag_open_offset(),
        }
    }

    pub(super) fn current_attr(&mut self) -> &mut Attribute {
        self.current_attribute
            .as_mut()
            .expect("an attribute is being read")
    }

    /// The source of a part of the template, with each line break as `\n`.
    /// This is `sourceForNode` upstream.
    pub(super) fn source_for(&self, span: &SourceSpan) -> String {
        let text = span.as_string(self.source);
        text.replace("\r\n", "\n").replace('\r', "\n")
    }
}
