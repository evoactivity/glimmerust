//! The handlers for `<!DOCTYPE ...>`.

use super::evented::{is_space, lower_case_code_unit};
use super::{EventedTokenizer, State, TokenizerDelegate};

type Result<E> = std::result::Result<(), E>;

impl EventedTokenizer {
    /// Ends the doctype at a `>`, in every doctype state that does.
    fn end_doctype<D: TokenizerDelegate>(&mut self, delegate: &mut D) -> Result<D::Error> {
        delegate.end_doctype(self)?;
        self.transition_to(State::BeforeData);
        Ok(())
    }

    // Upstream stays in `doctype` until a space, so `<!DOCTYPE>` swallows the
    // rest of the input and `<!DOCTYPEhtml>` loses its name.
    // https://github.com/emberjs/simple-html-tokenizer/pull/132
    pub(super) fn doctype(&mut self) {
        if self.peek().is_some_and(is_space) {
            self.consume();
        }
        self.transition_to(State::BeforeDoctypeName);
    }

    pub(super) fn before_doctype_name<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.consume_char();
        if c == '>' {
            self.end_doctype(delegate)?;
        } else if !is_space(c) {
            self.transition_to(State::DoctypeName);
            delegate.append_to_doctype_name(self, &lower_case_code_unit(c))?;
        }
        Ok(())
    }

    pub(super) fn doctype_name<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.consume_char();
        if is_space(c) {
            self.transition_to(State::AfterDoctypeName);
        } else if c == '>' {
            self.end_doctype(delegate)?;
        } else {
            delegate.append_to_doctype_name(self, &lower_case_code_unit(c))?;
        }
        Ok(())
    }

    pub(super) fn after_doctype_name<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.consume_char();
        if is_space(c) {
            return Ok(());
        }
        if c == '>' {
            return self.end_doctype(delegate);
        }
        let next_state = if self.next_upper_case_is(c, 5, "PUBLIC") {
            State::AfterDoctypePublicKeyword
        } else if self.next_upper_case_is(c, 5, "SYSTEM") {
            State::AfterDoctypeSystemKeyword
        } else {
            return Ok(());
        };
        // The rest of the keyword is five characters in the Basic
        // Multilingual Plane. Upstream also consumes the character after it.
        // https://github.com/emberjs/simple-html-tokenizer/pull/130
        for _ in 0..5 {
            self.consume();
        }
        self.transition_to(next_state);
        Ok(())
    }

    // Upstream has no handler for `beforeDoctypePublicIdentifier` and
    // `afterDoctypeSystemKeyword`, and stays in `afterDoctypePublicKeyword`
    // forever on any character other than a space, a quote or `>`. The four
    // states after a keyword follow the HTML standard instead.
    // https://github.com/emberjs/simple-html-tokenizer/pull/129
    // https://github.com/emberjs/simple-html-tokenizer/pull/130

    pub(super) fn after_doctype_public_keyword<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        if self.peek().is_some_and(is_space) {
            self.consume();
            self.transition_to(State::BeforeDoctypePublicIdentifier);
            return Ok(());
        }
        self.start_doctype_identifier(
            delegate,
            State::DoctypePublicIdentifierDoubleQuoted,
            State::DoctypePublicIdentifierSingleQuoted,
        )
    }

    pub(super) fn before_doctype_public_identifier<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        if self.peek().is_some_and(is_space) {
            self.consume();
            return Ok(());
        }
        self.start_doctype_identifier(
            delegate,
            State::DoctypePublicIdentifierDoubleQuoted,
            State::DoctypePublicIdentifierSingleQuoted,
        )
    }

    pub(super) fn after_doctype_system_keyword<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        if self.peek().is_some_and(is_space) {
            self.consume();
            self.transition_to(State::BeforeDoctypeSystemIdentifier);
            return Ok(());
        }
        self.start_doctype_identifier(
            delegate,
            State::DoctypeSystemIdentifierDoubleQuoted,
            State::DoctypeSystemIdentifierSingleQuoted,
        )
    }

    pub(super) fn before_doctype_system_identifier<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        if self.peek().is_some_and(is_space) {
            self.consume();
            return Ok(());
        }
        self.start_doctype_identifier(
            delegate,
            State::DoctypeSystemIdentifierDoubleQuoted,
            State::DoctypeSystemIdentifierSingleQuoted,
        )
    }

    /// What the states after `PUBLIC` or `SYSTEM` do with the next character
    /// when it is not a space. A quote starts the identifier and `>` ends the
    /// doctype. Anything else is read again in `bogusDoctype`.
    fn start_doctype_identifier<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
        double_quoted: State,
        single_quoted: State,
    ) -> Result<D::Error> {
        match self.peek() {
            Some('"') => {
                self.consume();
                self.transition_to(double_quoted);
            }
            Some('\'') => {
                self.consume();
                self.transition_to(single_quoted);
            }
            Some('>') => {
                self.consume();
                self.end_doctype(delegate)?;
            }
            _ => self.transition_to(State::BogusDoctype),
        }
        Ok(())
    }

    pub(super) fn bogus_doctype<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        if self.consume_char() == '>' {
            self.end_doctype(delegate)?;
        }
        Ok(())
    }

    /// `doctypePublicIdentifierDoubleQuoted` and
    /// `doctypePublicIdentifierSingleQuoted`.
    pub(super) fn doctype_public_identifier<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
        quote: char,
    ) -> Result<D::Error> {
        let c = self.consume_char();
        if c == quote {
            self.transition_to(State::AfterDoctypePublicIdentifier);
        } else if c == '>' {
            self.end_doctype(delegate)?;
        } else {
            delegate.append_to_doctype_public_identifier(self, c.encode_utf8(&mut [0; 4]))?;
        }
        Ok(())
    }

    pub(super) fn after_doctype_public_identifier<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.consume_char();
        if is_space(c) {
            self.transition_to(State::BetweenDoctypePublicAndSystemIdentifiers);
            Ok(())
        } else {
            self.start_doctype_system_identifier(delegate, c)
        }
    }

    pub(super) fn between_doctype_public_and_system_identifiers<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.consume_char();
        if is_space(c) {
            Ok(())
        } else {
            self.start_doctype_system_identifier(delegate, c)
        }
    }

    /// What the two states after a public identifier do with a character
    /// that is not a space.
    fn start_doctype_system_identifier<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
        c: char,
    ) -> Result<D::Error> {
        if c == '>' {
            self.end_doctype(delegate)?;
        } else if c == '"' {
            self.transition_to(State::DoctypeSystemIdentifierDoubleQuoted);
        } else if c == '\'' {
            self.transition_to(State::DoctypeSystemIdentifierSingleQuoted);
        }
        Ok(())
    }

    /// `doctypeSystemIdentifierDoubleQuoted` and
    /// `doctypeSystemIdentifierSingleQuoted`.
    pub(super) fn doctype_system_identifier<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
        quote: char,
    ) -> Result<D::Error> {
        let c = self.consume_char();
        if c == quote {
            self.transition_to(State::AfterDoctypeSystemIdentifier);
        } else if c == '>' {
            self.end_doctype(delegate)?;
        } else {
            delegate.append_to_doctype_system_identifier(self, c.encode_utf8(&mut [0; 4]))?;
        }
        Ok(())
    }

    pub(super) fn after_doctype_system_identifier<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        if self.consume_char() == '>' {
            self.end_doctype(delegate)?;
        }
        Ok(())
    }
}
