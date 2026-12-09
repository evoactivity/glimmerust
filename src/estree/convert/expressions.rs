//! Expressions and object members.

use biome_js_syntax::{
    AnyJsExpression, AnyJsObjectMember, AnyJsObjectMemberName, JsComputedMemberName,
    JsIdentifierExpression, JsLiteralMemberName, JsSyntaxKind,
};
use biome_rowan::AstNode;

use super::Converter;
use crate::estree::nodes::*;

/// The `key` of a property or a method, and whether it is computed, as in
/// `[a]: 1`.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the expressions and classes families read it")
)]
pub(super) struct PropertyKey {
    pub key: Expression,
    pub computed: bool,
}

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

    /// The name of an object member.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the expressions family calls it for object members"
        )
    )]
    pub(super) fn convert_object_member_name(&self, name: &AnyJsObjectMemberName) -> PropertyKey {
        match name {
            AnyJsObjectMemberName::JsLiteralMemberName(name) => PropertyKey {
                key: self.convert_literal_member_name(name),
                computed: false,
            },
            AnyJsObjectMemberName::JsComputedMemberName(name) => PropertyKey {
                key: self.convert_computed_member_name(name),
                computed: true,
            },
            // Only in GritQL patterns.
            AnyJsObjectMemberName::JsMetavariable(_) => PropertyKey {
                key: Expression::Unconverted(self.unconverted(name.syntax())),
                computed: false,
            },
        }
    }

    /// A member name as written: an identifier, a string or a number.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the expressions and classes families call it")
    )]
    pub(super) fn convert_literal_member_name(&self, name: &JsLiteralMemberName) -> Expression {
        self.convert_required(name.value(), name.syntax(), 0, |token| match token.kind() {
            JsSyntaxKind::JS_STRING_LITERAL => {
                Expression::String(Box::new(self.make_string_literal(token)))
            }
            JsSyntaxKind::JS_NUMBER_LITERAL => {
                Expression::Numeric(Box::new(self.make_number_literal(token)))
            }
            JsSyntaxKind::JS_BIGINT_LITERAL => {
                Expression::BigInt(Box::new(self.make_bigint_literal(token)))
            }
            _ => Expression::Identifier(Box::new(self.make_identifier(token))),
        })
    }

    /// The expression of `[a]` as a member name.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the expressions and classes families call it")
    )]
    pub(super) fn convert_computed_member_name(&self, name: &JsComputedMemberName) -> Expression {
        self.convert_required_expression(name.expression(), name.syntax(), 1)
    }
}

#[cfg(test)]
mod tests {
    use biome_js_syntax::{AnyJsClassMemberName, AnyJsObjectMemberName};
    use biome_rowan::AstNode;

    use super::super::Converter;
    use crate::estree::nodes::*;
    use crate::gjs::{parse_file, FileKind};

    #[test]
    fn converts_member_names() {
        let source = "({ a: 1, 'b': 2, 3: 3, [c]: 4 }); class A { d; #e; }";
        let file = parse_file(source, FileKind::Gjs);
        let converter = Converter {
            file: &file,
            source,
            is_ts: false,
        };
        let nodes: Vec<_> = file.root.syntax().descendants().collect();
        let keys: Vec<String> = nodes
            .iter()
            .filter_map(|node| AnyJsObjectMemberName::cast(node.clone()))
            .map(|name| {
                let key = converter.convert_object_member_name(&name);
                let kind = match key.key {
                    Expression::Identifier(_) => "identifier",
                    Expression::String(_) => "string",
                    Expression::Numeric(_) => "number",
                    _ => "other",
                };
                format!("{kind} {}", key.computed)
            })
            .collect();
        // The class member `d` is a literal member name too.
        assert_eq!(
            keys,
            vec![
                "identifier false",
                "string false",
                "number false",
                "identifier true",
                "identifier false",
            ]
        );
        let private = nodes
            .iter()
            .filter_map(|node| AnyJsClassMemberName::cast(node.clone()))
            .find(|name| matches!(name, AnyJsClassMemberName::JsPrivateClassMemberName(_)));
        let Some(private) = private else {
            panic!("expected a private name");
        };
        let key = converter.convert_class_member_name(&private);
        assert!(matches!(key.key, Expression::Unconverted(_)));
    }
}
