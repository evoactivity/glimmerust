//! Expressions and object members.

use biome_js_syntax::{AnyJsExpression, AnyJsObjectMember, JsIdentifierExpression};
use biome_rowan::AstNode;

use super::Converter;
use crate::estree::nodes::*;

impl Converter<'_> {
    pub(super) fn convert_expression(&self, expression: &AnyJsExpression) -> Expression {
        match expression {
            AnyJsExpression::JsIdentifierExpression(identifier) => {
                self.convert_identifier_expression(identifier)
            }
            AnyJsExpression::JsBogusExpression(bogus) => self.bogus(bogus.syntax()),
            // Expressions family.
            AnyJsExpression::JsArrayExpression(_)
            | AnyJsExpression::JsAssignmentExpression(_)
            | AnyJsExpression::JsAwaitExpression(_)
            | AnyJsExpression::JsBinaryExpression(_)
            | AnyJsExpression::JsCallExpression(_)
            | AnyJsExpression::JsComputedMemberExpression(_)
            | AnyJsExpression::JsConditionalExpression(_)
            | AnyJsExpression::JsImportCallExpression(_)
            | AnyJsExpression::JsImportMetaExpression(_)
            | AnyJsExpression::JsInExpression(_)
            | AnyJsExpression::JsInstanceofExpression(_)
            | AnyJsExpression::JsLogicalExpression(_)
            | AnyJsExpression::JsNewExpression(_)
            | AnyJsExpression::JsNewTargetExpression(_)
            | AnyJsExpression::JsObjectExpression(_)
            | AnyJsExpression::JsParenthesizedExpression(_)
            | AnyJsExpression::JsPostUpdateExpression(_)
            | AnyJsExpression::JsPreUpdateExpression(_)
            | AnyJsExpression::JsSequenceExpression(_)
            | AnyJsExpression::JsStaticMemberExpression(_)
            | AnyJsExpression::JsSuperExpression(_)
            | AnyJsExpression::JsThisExpression(_)
            | AnyJsExpression::JsUnaryExpression(_)
            | AnyJsExpression::JsYieldExpression(_) => {
                Expression::Unconverted(self.unconverted(expression.syntax()))
            }
            // Literals family.
            AnyJsExpression::AnyJsLiteralExpression(literal) => self.convert_literal(literal),
            AnyJsExpression::JsTemplateExpression(template) => {
                self.convert_template_literal(template)
            }
            // Functions family.
            AnyJsExpression::JsArrowFunctionExpression(function) => {
                self.convert_arrow_function(function)
            }
            AnyJsExpression::JsFunctionExpression(function) => {
                self.convert_function_expression(function)
            }
            // Classes family.
            AnyJsExpression::JsClassExpression(class) => self.convert_class_expression(class),
            // TS types family.
            AnyJsExpression::TsAsExpression(expression) => self.convert_as_expression(expression),
            AnyJsExpression::TsInstantiationExpression(expression) => {
                self.convert_instantiation_expression(expression)
            }
            AnyJsExpression::TsNonNullAssertionExpression(expression) => {
                self.convert_non_null_expression(expression)
            }
            AnyJsExpression::TsSatisfiesExpression(expression) => {
                self.convert_satisfies_expression(expression)
            }
            AnyJsExpression::TsTypeAssertionExpression(expression) => {
                self.convert_type_assertion_expression(expression)
            }
            // Templates, which are done.
            AnyJsExpression::JsGlimmerTemplate(template) => match self.convert_template(template) {
                Some(template) => Expression::GlimmerTemplate(template),
                None => Expression::Unconverted(self.unconverted(template.syntax())),
            },
            // JSX cannot be in gjs and gts files, and metavariables are only
            // in GritQL patterns.
            AnyJsExpression::JsxTagExpression(_) | AnyJsExpression::JsMetavariable(_) => {
                Expression::Unconverted(self.unconverted(expression.syntax()))
            }
        }
    }

    fn convert_identifier_expression(&self, identifier: &JsIdentifierExpression) -> Expression {
        self.convert_required(identifier.name(), identifier.syntax(), 0, |name| {
            self.convert_required(name.value_token(), name.syntax(), 0, |token| {
                Expression::Identifier(Box::new(self.make_identifier(token)))
            })
        })
    }

    /// Converts an item of an object expression's members.
    #[expect(
        dead_code,
        reason = "the expressions family calls it for object expressions"
    )]
    pub(super) fn convert_object_member(&self, member: &AnyJsObjectMember) -> ObjectMember {
        match member {
            AnyJsObjectMember::JsBogusMember(bogus) => self.bogus(bogus.syntax()),
            // Expressions family.
            AnyJsObjectMember::JsGetterObjectMember(_)
            | AnyJsObjectMember::JsMethodObjectMember(_)
            | AnyJsObjectMember::JsPropertyObjectMember(_)
            | AnyJsObjectMember::JsSetterObjectMember(_)
            | AnyJsObjectMember::JsShorthandPropertyObjectMember(_)
            | AnyJsObjectMember::JsSpread(_)
            // Only in GritQL patterns.
            | AnyJsObjectMember::JsMetavariable(_) => {
                ObjectMember::Unconverted(self.unconverted(member.syntax()))
            }
        }
    }
}
