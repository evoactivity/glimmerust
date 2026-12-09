//! Binding patterns and assignment targets.

use biome_js_syntax::{AnyJsAssignment, AnyJsAssignmentPattern, AnyJsBinding, AnyJsBindingPattern};
use biome_rowan::AstNode;

use super::Converter;
use crate::estree::nodes::*;

impl Converter<'_> {
    pub(super) fn convert_binding_pattern(&self, pattern: &AnyJsBindingPattern) -> Pattern {
        match pattern {
            AnyJsBindingPattern::AnyJsBinding(binding) => match binding {
                AnyJsBinding::JsIdentifierBinding(identifier) => self.convert_required(
                    identifier.name_token(),
                    identifier.syntax(),
                    0,
                    |token| Pattern::Identifier(Box::new(self.make_identifier(token))),
                ),
                AnyJsBinding::JsBogusBinding(bogus) => self.bogus(bogus.syntax()),
                // Only in GritQL patterns.
                AnyJsBinding::JsMetavariable(_) => {
                    Pattern::Unconverted(self.unconverted(binding.syntax()))
                }
            },
            // Patterns family.
            AnyJsBindingPattern::JsArrayBindingPattern(_)
            | AnyJsBindingPattern::JsObjectBindingPattern(_) => {
                Pattern::Unconverted(self.unconverted(pattern.syntax()))
            }
        }
    }

    /// A binding's identifier, or `None` for a bogus or missing binding.
    pub(super) fn convert_binding(&self, binding: &AnyJsBinding) -> Option<Identifier> {
        match binding {
            AnyJsBinding::JsIdentifierBinding(binding) => binding
                .name_token()
                .ok()
                .map(|token| self.make_identifier(&token)),
            _ => None,
        }
    }

    /// The left side of an assignment, or of `for (x in y)` and
    /// `for (x of y)`.
    #[expect(dead_code, reason = "the expressions and statements families call it")]
    pub(super) fn convert_assignment_pattern(
        &self,
        pattern: &AnyJsAssignmentPattern,
    ) -> AssignmentTarget {
        match pattern {
            AnyJsAssignmentPattern::AnyJsAssignment(AnyJsAssignment::JsBogusAssignment(bogus)) => {
                self.bogus(bogus.syntax())
            }
            // Patterns family.
            AnyJsAssignmentPattern::AnyJsAssignment(
                AnyJsAssignment::JsComputedMemberAssignment(_)
                | AnyJsAssignment::JsIdentifierAssignment(_)
                | AnyJsAssignment::JsParenthesizedAssignment(_)
                | AnyJsAssignment::JsStaticMemberAssignment(_)
                | AnyJsAssignment::TsAsAssignment(_)
                | AnyJsAssignment::TsNonNullAssertionAssignment(_)
                | AnyJsAssignment::TsSatisfiesAssignment(_)
                | AnyJsAssignment::TsTypeAssertionAssignment(_),
            )
            | AnyJsAssignmentPattern::JsArrayAssignmentPattern(_)
            | AnyJsAssignmentPattern::JsObjectAssignmentPattern(_) => {
                AssignmentTarget::Unconverted(self.unconverted(pattern.syntax()))
            }
        }
    }
}
