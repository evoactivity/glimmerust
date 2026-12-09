//! The states of the tokenizer.

/// A state of [super::EventedTokenizer]. The names match
/// `simple-html-tokenizer`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    BeforeData,
    Data,
    TagOpen,
    MarkupDeclarationOpen,
    Doctype,
    BeforeDoctypeName,
    DoctypeName,
    AfterDoctypeName,
    AfterDoctypePublicKeyword,
    /// Upstream moves to this state but has no handler for it, so
    /// tokenizing fails with [super::TokenizerError::UnhandledState] when it is reached.
    BeforeDoctypePublicIdentifier,
    DoctypePublicIdentifierDoubleQuoted,
    DoctypePublicIdentifierSingleQuoted,
    AfterDoctypePublicIdentifier,
    BetweenDoctypePublicAndSystemIdentifiers,
    /// Upstream moves to this state but has no handler for it, so
    /// tokenizing fails with [super::TokenizerError::UnhandledState] when it is reached.
    AfterDoctypeSystemKeyword,
    DoctypeSystemIdentifierDoubleQuoted,
    DoctypeSystemIdentifierSingleQuoted,
    AfterDoctypeSystemIdentifier,
    CommentStart,
    CommentStartDash,
    Comment,
    CommentEndDash,
    CommentEnd,
    TagName,
    EndTagName,
    BeforeAttributeName,
    AttributeName,
    AfterAttributeName,
    BeforeAttributeValue,
    AttributeValueDoubleQuoted,
    AttributeValueSingleQuoted,
    AttributeValueUnquoted,
    AfterAttributeValueQuoted,
    SelfClosingStartTag,
    EndTagOpen,
}

impl State {
    /// The name upstream uses, such as `beforeAttributeName`.
    pub fn as_str(self) -> &'static str {
        match self {
            State::BeforeData => "beforeData",
            State::Data => "data",
            State::TagOpen => "tagOpen",
            State::MarkupDeclarationOpen => "markupDeclarationOpen",
            State::Doctype => "doctype",
            State::BeforeDoctypeName => "beforeDoctypeName",
            State::DoctypeName => "doctypeName",
            State::AfterDoctypeName => "afterDoctypeName",
            State::AfterDoctypePublicKeyword => "afterDoctypePublicKeyword",
            State::BeforeDoctypePublicIdentifier => "beforeDoctypePublicIdentifier",
            State::DoctypePublicIdentifierDoubleQuoted => "doctypePublicIdentifierDoubleQuoted",
            State::DoctypePublicIdentifierSingleQuoted => "doctypePublicIdentifierSingleQuoted",
            State::AfterDoctypePublicIdentifier => "afterDoctypePublicIdentifier",
            State::BetweenDoctypePublicAndSystemIdentifiers => {
                "betweenDoctypePublicAndSystemIdentifiers"
            }
            State::AfterDoctypeSystemKeyword => "afterDoctypeSystemKeyword",
            State::DoctypeSystemIdentifierDoubleQuoted => "doctypeSystemIdentifierDoubleQuoted",
            State::DoctypeSystemIdentifierSingleQuoted => "doctypeSystemIdentifierSingleQuoted",
            State::AfterDoctypeSystemIdentifier => "afterDoctypeSystemIdentifier",
            State::CommentStart => "commentStart",
            State::CommentStartDash => "commentStartDash",
            State::Comment => "comment",
            State::CommentEndDash => "commentEndDash",
            State::CommentEnd => "commentEnd",
            State::TagName => "tagName",
            State::EndTagName => "endTagName",
            State::BeforeAttributeName => "beforeAttributeName",
            State::AttributeName => "attributeName",
            State::AfterAttributeName => "afterAttributeName",
            State::BeforeAttributeValue => "beforeAttributeValue",
            State::AttributeValueDoubleQuoted => "attributeValueDoubleQuoted",
            State::AttributeValueSingleQuoted => "attributeValueSingleQuoted",
            State::AttributeValueUnquoted => "attributeValueUnquoted",
            State::AfterAttributeValueQuoted => "afterAttributeValueQuoted",
            State::SelfClosingStartTag => "selfClosingStartTag",
            State::EndTagOpen => "endTagOpen",
        }
    }
}
