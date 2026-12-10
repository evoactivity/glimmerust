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
    /// Upstream moves to this state but has no handler for it. The port
    /// handles it as the HTML standard does.
    /// <https://github.com/emberjs/simple-html-tokenizer/pull/129>
    BeforeDoctypePublicIdentifier,
    DoctypePublicIdentifierDoubleQuoted,
    DoctypePublicIdentifierSingleQuoted,
    AfterDoctypePublicIdentifier,
    BetweenDoctypePublicAndSystemIdentifiers,
    /// Upstream moves to this state but has no handler for it. The port
    /// handles it as the HTML standard does.
    /// <https://github.com/emberjs/simple-html-tokenizer/pull/129>
    AfterDoctypeSystemKeyword,
    /// Upstream names this state but never enters it. The port adds it from the HTML standard.
    /// <https://github.com/emberjs/simple-html-tokenizer/pull/129>
    BeforeDoctypeSystemIdentifier,
    DoctypeSystemIdentifierDoubleQuoted,
    DoctypeSystemIdentifierSingleQuoted,
    AfterDoctypeSystemIdentifier,
    /// Upstream names this state but never enters it. The port adds it from the HTML standard, to skip
    /// the rest of a doctype it cannot read.
    /// <https://github.com/emberjs/simple-html-tokenizer/pull/129>
    BogusDoctype,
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
            State::BeforeDoctypeSystemIdentifier => "beforeDoctypeSystemIdentifier",
            State::DoctypeSystemIdentifierDoubleQuoted => "doctypeSystemIdentifierDoubleQuoted",
            State::DoctypeSystemIdentifierSingleQuoted => "doctypeSystemIdentifierSingleQuoted",
            State::AfterDoctypeSystemIdentifier => "afterDoctypeSystemIdentifier",
            State::BogusDoctype => "bogusDoctype",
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
