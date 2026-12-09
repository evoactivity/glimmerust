//! The handlers for `<!DOCTYPE ...>`.

use super::evented::{is_space, lower_case_code_unit};
use super::{EventedTokenizer, State, TokenizerDelegate, TokenizerError};

type Result<E> = std::result::Result<(), E>;

impl EventedTokenizer {
    /// Ends the doctype at a `>`, in every doctype state that does.
    fn end_doctype<D: TokenizerDelegate>(&mut self, delegate: &mut D) -> Result<D::Error> {
        delegate.end_doctype(self)?;
        self.transition_to(State::BeforeData);
        Ok(())
    }

    pub(super) fn doctype(&mut self) {
        if is_space(self.consume_char()) {
            self.transition_to(State::BeforeDoctypeName);
        }
    }

    pub(super) fn before_doctype_name<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.consume_char();
        if !is_space(c) {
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
        let is_public = self.next_upper_case_is(c, 5, "PUBLIC");
        let is_system = self.next_upper_case_is(c, 5, "SYSTEM");
        // Upstream consumes six more code units, which is the rest of the
        // keyword and the character after it. When that character is outside
        // the Basic Multilingual Plane, upstream stops between its two halves
        // and reads the second half in the next state, where it fails.
        let split = (is_public || is_system) && self.consume_code_units(6);
        if is_public {
            self.transition_to(State::AfterDoctypePublicKeyword);
            if split {
                return Err(TokenizerError::Stuck(self.state).into());
            }
        } else if is_system {
            self.transition_to(State::AfterDoctypeSystemKeyword);
            if split {
                return Err(TokenizerError::UnhandledState(self.state).into());
            }
        }
        Ok(())
    }

    pub(super) fn after_doctype_public_keyword<D: TokenizerDelegate>(
        &mut self,
        delegate: &mut D,
    ) -> Result<D::Error> {
        let c = self.peek().unwrap_or_default();
        if is_space(c) {
            self.transition_to(State::BeforeDoctypePublicIdentifier);
            self.consume();
        } else if c == '"' {
            self.transition_to(State::DoctypePublicIdentifierDoubleQuoted);
            self.consume();
        } else if c == '\'' {
            self.transition_to(State::DoctypePublicIdentifierSingleQuoted);
            self.consume();
        } else if c == '>' {
            self.consume();
            self.end_doctype(delegate)?;
        } else {
            // Upstream neither consumes the character nor leaves the state.
            return Err(TokenizerError::Stuck(self.state).into());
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
