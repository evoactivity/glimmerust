//! Expressions and object members.

use biome_js_syntax::{
    AnyJsArrayElement, AnyJsAssignment, AnyJsAssignmentPattern, AnyJsCallArgument, AnyJsExpression,
    AnyJsInProperty, AnyJsName, AnyJsObjectMember, AnyJsObjectMemberName, JsArrayExpression,
    JsAssignmentExpression, JsAwaitExpression, JsBinaryExpression, JsCallArguments,
    JsCallExpression, JsComputedMemberExpression, JsComputedMemberName, JsConditionalExpression,
    JsGetterObjectMember, JsIdentifierExpression, JsImportCallExpression, JsImportMetaExpression,
    JsInExpression, JsInstanceofExpression, JsLiteralMemberName, JsLogicalExpression,
    JsMethodObjectMember, JsNewExpression, JsNewTargetExpression, JsObjectExpression,
    JsParenthesizedExpression, JsPostUpdateExpression, JsPreUpdateExpression, JsPrivateName,
    JsPropertyObjectMember, JsSequenceExpression, JsSetterObjectMember,
    JsShorthandPropertyObjectMember, JsSpread, JsStaticMemberExpression, JsSyntaxKind,
    JsSyntaxNode, JsSyntaxToken, JsUnaryExpression, JsYieldExpression,
    TsNonNullAssertionExpression,
};
use biome_rowan::{AstNode, AstSeparatedList, SyntaxResult};

use super::functions::{MethodParameters, MethodParts, MethodReturnType};
use super::recovery::{RecoverSlot, Recovery};
use super::Converter;
use crate::estree::nodes::*;
use crate::estree::values::{Span, Text};

/// The `key` of a property or a method, and whether it is computed, as in
/// `[a]: 1`.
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
            AnyJsExpression::JsStaticMemberExpression(_)
            | AnyJsExpression::JsComputedMemberExpression(_)
            | AnyJsExpression::JsCallExpression(_) => self.convert_chain(expression),
            AnyJsExpression::JsArrayExpression(array) => self.convert_array(array),
            AnyJsExpression::JsAssignmentExpression(assignment) => {
                self.convert_assignment_expression(assignment)
            }
            AnyJsExpression::JsAwaitExpression(expression) => self.convert_await(expression),
            AnyJsExpression::JsBinaryExpression(expression) => self.convert_binary(expression),
            AnyJsExpression::JsConditionalExpression(expression) => {
                self.convert_conditional(expression)
            }
            AnyJsExpression::JsImportCallExpression(expression) => {
                self.convert_import_call(expression)
            }
            AnyJsExpression::JsImportMetaExpression(expression) => {
                self.convert_import_meta(expression)
            }
            AnyJsExpression::JsInExpression(expression) => self.convert_in(expression),
            AnyJsExpression::JsInstanceofExpression(expression) => {
                self.convert_instanceof(expression)
            }
            AnyJsExpression::JsLogicalExpression(expression) => self.convert_logical(expression),
            AnyJsExpression::JsNewExpression(expression) => self.convert_new(expression),
            AnyJsExpression::JsNewTargetExpression(expression) => {
                self.convert_new_target(expression)
            }
            AnyJsExpression::JsObjectExpression(object) => self.convert_object(object),
            AnyJsExpression::JsParenthesizedExpression(expression) => {
                self.convert_parenthesized(expression)
            }
            AnyJsExpression::JsPostUpdateExpression(expression) => {
                self.convert_post_update(expression)
            }
            AnyJsExpression::JsPreUpdateExpression(expression) => {
                self.convert_pre_update(expression)
            }
            AnyJsExpression::JsSequenceExpression(sequence) => self.convert_sequence(sequence),
            AnyJsExpression::JsSuperExpression(expression) => Expression::Super(Box::new(Super {
                span: self.span(expression.syntax()),
            })),
            AnyJsExpression::JsThisExpression(expression) => {
                Expression::This(Box::new(ThisExpression {
                    span: self.span(expression.syntax()),
                }))
            }
            AnyJsExpression::JsUnaryExpression(expression) => self.convert_unary(expression),
            AnyJsExpression::JsYieldExpression(expression) => self.convert_yield(expression),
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
            // A `!` in an optional chain is part of the chain.
            AnyJsExpression::TsNonNullAssertionExpression(non_null)
                if has_optional_chain(non_null.expression()) =>
            {
                self.convert_chain(expression)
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
    pub(super) fn convert_object_member(&self, member: &AnyJsObjectMember) -> ObjectMember {
        match member {
            AnyJsObjectMember::JsBogusMember(bogus) => self.bogus(bogus.syntax()),
            // Expressions family.
            AnyJsObjectMember::JsPropertyObjectMember(member) => self.convert_property(member),
            AnyJsObjectMember::JsShorthandPropertyObjectMember(member) => {
                self.convert_shorthand_property(member)
            }
            AnyJsObjectMember::JsGetterObjectMember(member) => self.convert_getter(member),
            AnyJsObjectMember::JsSetterObjectMember(member) => self.convert_setter(member),
            AnyJsObjectMember::JsMethodObjectMember(member) => self.convert_method(member),
            AnyJsObjectMember::JsSpread(spread) => {
                ObjectMember::Spread(Box::new(self.make_spread(spread)))
            }
            // Only in GritQL patterns.
            AnyJsObjectMember::JsMetavariable(_) => {
                ObjectMember::Unconverted(self.unconverted(member.syntax()))
            }
        }
    }

    /// The name of an object member.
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
    pub(super) fn convert_computed_member_name(&self, name: &JsComputedMemberName) -> Expression {
        self.convert_required_expression(name.expression(), name.syntax(), 1)
    }

    /// A member, call or `!` that can be part of an optional chain. When the
    /// chain has a `?.`, its outermost node is wrapped in a
    /// `ChainExpression`.
    fn convert_chain(&self, expression: &AnyJsExpression) -> Expression {
        let (converted, is_optional) = self.convert_chain_element(expression);
        if !is_optional {
            return converted;
        }
        Expression::Chain(Box::new(ChainExpression {
            expression: converted,
            span: self.span(expression.syntax()),
        }))
    }

    /// Converts a node of a chain without wrapping it, and gives whether
    /// the chain up to it has a `?.`.
    fn convert_chain_element(&self, expression: &AnyJsExpression) -> (Expression, bool) {
        match expression {
            AnyJsExpression::JsStaticMemberExpression(member) => self.convert_static_member(member),
            AnyJsExpression::JsComputedMemberExpression(member) => {
                self.convert_computed_member(member)
            }
            AnyJsExpression::JsCallExpression(call) => self.convert_call(call),
            AnyJsExpression::TsNonNullAssertionExpression(non_null) => {
                self.convert_chain_non_null(non_null)
            }
            _ => (self.convert_expression(expression), false),
        }
    }

    /// The object or callee of a chain's node.
    fn convert_chain_object(
        &self,
        object: SyntaxResult<AnyJsExpression>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> (Expression, bool) {
        match object {
            Ok(object) => self.convert_chain_element(&object),
            Err(_) => (self.missing(parent, slot), false),
        }
    }

    fn convert_static_member(&self, member: &JsStaticMemberExpression) -> (Expression, bool) {
        let (object, is_chain_optional) =
            self.convert_chain_object(member.object(), member.syntax(), 0);
        let optional = member
            .operator_token()
            .is_ok_and(|token| token.kind() == JsSyntaxKind::QUESTIONDOT);
        let property = self.convert_required(member.member(), member.syntax(), 2, |name| {
            self.convert_member_property(name)
        });
        let converted = Expression::Member(Box::new(MemberExpression {
            object,
            property,
            optional,
            computed: false,
            span: self.span(member.syntax()),
        }));
        (converted, is_chain_optional || optional)
    }

    fn convert_computed_member(&self, member: &JsComputedMemberExpression) -> (Expression, bool) {
        let (object, is_chain_optional) =
            self.convert_chain_object(member.object(), member.syntax(), 0);
        let optional = member.optional_chain_token().is_some();
        let converted = Expression::Member(Box::new(MemberExpression {
            object,
            property: self.convert_required_expression(member.member(), member.syntax(), 3),
            optional,
            computed: true,
            span: self.span(member.syntax()),
        }));
        (converted, is_chain_optional || optional)
    }

    fn convert_call(&self, call: &JsCallExpression) -> (Expression, bool) {
        let (callee, is_chain_optional) =
            self.convert_chain_object(call.callee(), call.syntax(), 0);
        let optional = call.optional_chain_token().is_some();
        let converted = Expression::Call(Box::new(CallExpression {
            callee,
            type_arguments: call
                .type_arguments()
                .map(|arguments| self.convert_type_arguments(&arguments)),
            arguments: match call.arguments() {
                Ok(arguments) => self.convert_call_arguments(&arguments),
                Err(_) => Vec::new(),
            },
            optional,
            span: self.span(call.syntax()),
        }));
        (converted, is_chain_optional || optional)
    }

    fn convert_chain_non_null(
        &self,
        non_null: &TsNonNullAssertionExpression,
    ) -> (Expression, bool) {
        let (expression, is_chain_optional) =
            self.convert_chain_object(non_null.expression(), non_null.syntax(), 0);
        let converted = Expression::ChainNonNull(Box::new(TsNonNullExpression {
            expression,
            span: self.span(non_null.syntax()),
        }));
        (converted, is_chain_optional)
    }

    /// The property of `a.b` or `a.#b`.
    fn convert_member_property(&self, name: &AnyJsName) -> Expression {
        match name {
            AnyJsName::JsName(name) => {
                self.convert_required(name.value_token(), name.syntax(), 0, |token| {
                    Expression::Identifier(Box::new(self.make_identifier(token)))
                })
            }
            AnyJsName::JsPrivateName(name) => self.convert_private_name(name),
            // Only in GritQL patterns.
            AnyJsName::JsMetavariable(_) => {
                Expression::Unconverted(self.unconverted(name.syntax()))
            }
        }
    }

    fn convert_private_name(&self, name: &JsPrivateName) -> Expression {
        self.convert_required(name.value_token(), name.syntax(), 1, |token| {
            Expression::PrivateName(Box::new(PrivateName {
                name: self.make_identifier(token).name,
                span: self.span(name.syntax()),
            }))
        })
    }

    /// The arguments of a call, `new` or `import()`.
    fn convert_call_arguments(&self, arguments: &JsCallArguments) -> Vec<Expression> {
        let list = arguments.args();
        list.iter()
            .enumerate()
            .map(|(index, argument)| match argument {
                Ok(AnyJsCallArgument::AnyJsExpression(expression)) => {
                    self.convert_expression(&expression)
                }
                Ok(AnyJsCallArgument::JsSpread(spread)) => {
                    Expression::Spread(Box::new(self.make_spread(&spread)))
                }
                Err(_) => self.missing(list.syntax(), 2 * index),
            })
            .collect()
    }

    fn make_spread(&self, spread: &JsSpread) -> SpreadElement {
        SpreadElement {
            argument: self.convert_required_expression(spread.argument(), spread.syntax(), 1),
            span: self.span(spread.syntax()),
        }
    }

    fn convert_new(&self, expression: &JsNewExpression) -> Expression {
        Expression::New(Box::new(NewExpression {
            callee: self.convert_required_expression(expression.callee(), expression.syntax(), 1),
            type_arguments: expression
                .type_arguments()
                .map(|arguments| self.convert_type_arguments(&arguments)),
            arguments: expression
                .arguments()
                .map(|arguments| self.convert_call_arguments(&arguments))
                .unwrap_or_default(),
            span: self.span(expression.syntax()),
        }))
    }

    /// `import(source, options)`, with an optional `.source` or `.defer`
    /// phase.
    fn convert_import_call(&self, expression: &JsImportCallExpression) -> Expression {
        let span = self.span(expression.syntax());
        let (source, options) = match expression.arguments() {
            Ok(arguments) => {
                let mut converted = self.convert_call_arguments(&arguments).into_iter();
                let source = converted.next().unwrap_or_else(|| {
                    // `import()` has no source. The stand-in goes after `(`.
                    let offset = arguments
                        .l_paren_token()
                        .map_or(span.end, |token| self.token_span(&token).end);
                    Expression::recover(Recovery::Missing, Span::empty(offset as usize), Vec::new())
                });
                (source, converted.next())
            }
            Err(_) => (self.missing(expression.syntax(), 3), None),
        };
        Expression::Import(Box::new(ImportExpression {
            source,
            options,
            phase: expression.phase().map(|token| self.token_text(&token)),
            span,
        }))
    }

    fn convert_import_meta(&self, expression: &JsImportMetaExpression) -> Expression {
        let node = expression.syntax();
        Expression::MetaProperty(Box::new(MetaProperty {
            meta: self.make_keyword_identifier(expression.import_token(), node, 0),
            property: self.make_keyword_identifier(expression.meta_token(), node, 2),
            span: self.span(node),
        }))
    }

    fn convert_new_target(&self, expression: &JsNewTargetExpression) -> Expression {
        let node = expression.syntax();
        Expression::MetaProperty(Box::new(MetaProperty {
            meta: self.make_keyword_identifier(expression.new_token(), node, 0),
            property: self.make_keyword_identifier(expression.target_token(), node, 2),
            span: self.span(node),
        }))
    }

    /// An identifier from a keyword token, such as `new` in `new.target`.
    fn make_keyword_identifier(
        &self,
        token: SyntaxResult<JsSyntaxToken>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> Expression {
        self.convert_required(token, parent, slot, |token| {
            Expression::Identifier(Box::new(self.make_identifier(token)))
        })
    }

    fn convert_array(&self, array: &JsArrayExpression) -> Expression {
        let list = array.elements();
        let elements = list
            .iter()
            .enumerate()
            .map(|(index, element)| match element {
                Ok(AnyJsArrayElement::AnyJsExpression(expression)) => {
                    Some(self.convert_expression(&expression))
                }
                Ok(AnyJsArrayElement::JsSpread(spread)) => {
                    Some(Expression::Spread(Box::new(self.make_spread(&spread))))
                }
                Ok(AnyJsArrayElement::JsArrayHole(_)) => None,
                Err(_) => Some(self.missing(list.syntax(), 2 * index)),
            })
            .collect();
        Expression::Array(Box::new(ArrayExpression {
            elements,
            span: self.span(array.syntax()),
        }))
    }

    fn convert_object(&self, object: &JsObjectExpression) -> Expression {
        let list = object.members();
        let properties = list
            .iter()
            .enumerate()
            .map(|(index, member)| match member {
                Ok(member) => self.convert_object_member(&member),
                Err(_) => self.missing(list.syntax(), 2 * index),
            })
            .collect();
        Expression::Object(Box::new(ObjectExpression {
            properties,
            span: self.span(object.syntax()),
        }))
    }

    /// The key of an object member or type member, from its name in `slot`.
    pub(super) fn convert_member_key(
        &self,
        name: SyntaxResult<AnyJsObjectMemberName>,
        member: &JsSyntaxNode,
        slot: usize,
    ) -> PropertyKey {
        match name {
            Ok(name) => self.convert_object_member_name(&name),
            Err(_) => PropertyKey {
                key: self.missing(member, slot),
                computed: false,
            },
        }
    }

    fn convert_property(&self, member: &JsPropertyObjectMember) -> ObjectMember {
        let key = self.convert_member_key(member.name(), member.syntax(), 0);
        ObjectMember::Property(Box::new(Property {
            kind: Text::Owned("init".into()),
            key: key.key,
            value: self.convert_required_expression(member.value(), member.syntax(), 2),
            method: false,
            shorthand: false,
            computed: key.computed,
            optional: false,
            span: self.span(member.syntax()),
        }))
    }

    /// `{ a }`, whose key and value are the same identifier.
    fn convert_shorthand_property(&self, member: &JsShorthandPropertyObjectMember) -> ObjectMember {
        let value: Expression = self.convert_required(member.name(), member.syntax(), 0, |name| {
            self.convert_required(name.value_token(), name.syntax(), 0, |token| {
                Expression::Identifier(Box::new(self.make_identifier(token)))
            })
        });
        ObjectMember::Property(Box::new(Property {
            kind: Text::Owned("init".into()),
            key: value.clone(),
            value,
            method: false,
            shorthand: true,
            computed: false,
            optional: false,
            span: self.span(member.syntax()),
        }))
    }

    fn convert_getter(&self, member: &JsGetterObjectMember) -> ObjectMember {
        let node = member.syntax();
        let value = self.convert_method_function(MethodParts {
            member: node.clone(),
            async_token: None,
            star_token: None,
            type_parameters: None,
            parameters: MethodParameters::Getter {
                l_paren_token: member.l_paren_token(),
                r_paren_token: member.r_paren_token(),
            },
            return_type: match member.return_type() {
                Some(annotation) => MethodReturnType::Getter(annotation),
                None => MethodReturnType::None,
            },
            body: Some(member.body()),
        });
        self.make_method_property(member.get_token(), member.name(), node, value, false)
    }

    fn convert_setter(&self, member: &JsSetterObjectMember) -> ObjectMember {
        let node = member.syntax();
        let value = self.convert_method_function(MethodParts {
            member: node.clone(),
            async_token: None,
            star_token: None,
            type_parameters: None,
            parameters: MethodParameters::Setter {
                l_paren_token: member.l_paren_token(),
                parameter: member.parameter(),
                r_paren_token: member.r_paren_token(),
            },
            return_type: MethodReturnType::None,
            body: Some(member.body()),
        });
        self.make_method_property(member.set_token(), member.name(), node, value, false)
    }

    fn convert_method(&self, member: &JsMethodObjectMember) -> ObjectMember {
        let node = member.syntax();
        let key = self.convert_member_key(member.name(), node, 2);
        let value = self.convert_method_function(MethodParts {
            member: node.clone(),
            async_token: member.async_token(),
            star_token: member.star_token(),
            type_parameters: member.type_parameters(),
            parameters: MethodParameters::List(member.parameters()),
            return_type: match member.return_type_annotation() {
                Some(annotation) => MethodReturnType::Return(annotation),
                None => MethodReturnType::None,
            },
            body: Some(member.body()),
        });
        ObjectMember::Property(Box::new(Property {
            kind: Text::Owned("init".into()),
            key: key.key,
            value,
            method: true,
            shorthand: false,
            computed: key.computed,
            optional: false,
            span: self.span(node),
        }))
    }

    /// The property of a getter or a setter, whose `kind` is the text of its
    /// `get` or `set` token. The name is in slot 1.
    fn make_method_property(
        &self,
        kind_token: SyntaxResult<JsSyntaxToken>,
        name: SyntaxResult<AnyJsObjectMemberName>,
        member: &JsSyntaxNode,
        value: Expression,
        method: bool,
    ) -> ObjectMember {
        let key = self.convert_member_key(name, member, 1);
        ObjectMember::Property(Box::new(Property {
            kind: match kind_token {
                Ok(token) => self.token_text(&token),
                Err(_) => Text::Owned(String::new()),
            },
            key: key.key,
            value,
            method,
            shorthand: false,
            computed: key.computed,
            optional: false,
            span: self.span(member),
        }))
    }

    fn convert_parenthesized(&self, expression: &JsParenthesizedExpression) -> Expression {
        Expression::Parenthesized(Box::new(ParenthesizedExpression {
            expression: self.convert_required_expression(
                expression.expression(),
                expression.syntax(),
                1,
            ),
            span: self.span(expression.syntax()),
        }))
    }

    fn convert_await(&self, expression: &JsAwaitExpression) -> Expression {
        Expression::Await(Box::new(AwaitExpression {
            argument: self.convert_required_expression(
                expression.argument(),
                expression.syntax(),
                1,
            ),
            span: self.span(expression.syntax()),
        }))
    }

    fn convert_yield(&self, expression: &JsYieldExpression) -> Expression {
        let argument = expression.argument();
        Expression::Yield(Box::new(YieldExpression {
            delegate: argument
                .as_ref()
                .is_some_and(|argument| argument.star_token().is_some()),
            argument: argument.map(|argument| {
                self.convert_required_expression(argument.expression(), argument.syntax(), 1)
            }),
            span: self.span(expression.syntax()),
        }))
    }

    /// An operator token as a slice of the file, or an empty text when it
    /// is missing.
    fn get_operator(&self, token: SyntaxResult<JsSyntaxToken>) -> Text {
        match token {
            Ok(token) => self.token_text(&token),
            Err(_) => Text::Owned(String::new()),
        }
    }

    fn convert_binary(&self, expression: &JsBinaryExpression) -> Expression {
        let node = expression.syntax();
        Expression::Binary(Box::new(BinaryExpression {
            left: self.convert_required_expression(expression.left(), node, 0),
            operator: self.get_operator(expression.operator_token()),
            right: self.convert_required_expression(expression.right(), node, 2),
            span: self.span(node),
        }))
    }

    fn convert_instanceof(&self, expression: &JsInstanceofExpression) -> Expression {
        let node = expression.syntax();
        Expression::Binary(Box::new(BinaryExpression {
            left: self.convert_required_expression(expression.left(), node, 0),
            operator: self.get_operator(expression.instanceof_token()),
            right: self.convert_required_expression(expression.right(), node, 2),
            span: self.span(node),
        }))
    }

    /// `a in b`, or `#a in b`, whose left side is a private name.
    fn convert_in(&self, expression: &JsInExpression) -> Expression {
        let node = expression.syntax();
        let left =
            self.convert_required(expression.property(), node, 0, |property| match property {
                AnyJsInProperty::AnyJsExpression(expression) => self.convert_expression(expression),
                AnyJsInProperty::JsPrivateName(name) => self.convert_private_name(name),
            });
        Expression::Binary(Box::new(BinaryExpression {
            left,
            operator: self.get_operator(expression.in_token()),
            right: self.convert_required_expression(expression.object(), node, 2),
            span: self.span(node),
        }))
    }

    fn convert_logical(&self, expression: &JsLogicalExpression) -> Expression {
        let node = expression.syntax();
        Expression::Logical(Box::new(LogicalExpression {
            left: self.convert_required_expression(expression.left(), node, 0),
            operator: self.get_operator(expression.operator_token()),
            right: self.convert_required_expression(expression.right(), node, 2),
            span: self.span(node),
        }))
    }

    fn convert_unary(&self, expression: &JsUnaryExpression) -> Expression {
        let node = expression.syntax();
        Expression::Unary(Box::new(UnaryExpression {
            operator: self.get_operator(expression.operator_token()),
            argument: self.convert_required_expression(expression.argument(), node, 1),
            prefix: true,
            span: self.span(node),
        }))
    }

    /// The target of `++` or `--`.
    fn convert_update_operand(
        &self,
        operand: SyntaxResult<AnyJsAssignment>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> AssignmentTarget {
        self.convert_required(operand, parent, slot, |operand| {
            self.convert_assignment_pattern(&AnyJsAssignmentPattern::AnyJsAssignment(
                operand.clone(),
            ))
        })
    }

    fn convert_pre_update(&self, expression: &JsPreUpdateExpression) -> Expression {
        let node = expression.syntax();
        Expression::Update(Box::new(UpdateExpression {
            operator: self.get_operator(expression.operator_token()),
            prefix: true,
            argument: self.convert_update_operand(expression.operand(), node, 1),
            span: self.span(node),
        }))
    }

    fn convert_post_update(&self, expression: &JsPostUpdateExpression) -> Expression {
        let node = expression.syntax();
        Expression::Update(Box::new(UpdateExpression {
            operator: self.get_operator(expression.operator_token()),
            prefix: false,
            argument: self.convert_update_operand(expression.operand(), node, 0),
            span: self.span(node),
        }))
    }

    fn convert_assignment_expression(&self, assignment: &JsAssignmentExpression) -> Expression {
        let node = assignment.syntax();
        Expression::Assignment(Box::new(AssignmentExpression {
            operator: self.get_operator(assignment.operator_token()),
            left: self.convert_required(assignment.left(), node, 0, |left| {
                self.convert_assignment_pattern(left)
            }),
            right: self.convert_required_expression(assignment.right(), node, 2),
            span: self.span(node),
        }))
    }

    fn convert_conditional(&self, expression: &JsConditionalExpression) -> Expression {
        let node = expression.syntax();
        Expression::Conditional(Box::new(ConditionalExpression {
            test: self.convert_required_expression(expression.test(), node, 0),
            consequent: self.convert_required_expression(expression.consequent(), node, 2),
            alternate: self.convert_required_expression(expression.alternate(), node, 4),
            span: self.span(node),
        }))
    }

    /// `a, b, c`, which Biome nests as `(a, b), c`, as one list.
    fn convert_sequence(&self, sequence: &JsSequenceExpression) -> Expression {
        let mut expressions = Vec::new();
        self.push_sequence_items(sequence, &mut expressions);
        Expression::Sequence(Box::new(SequenceExpression {
            expressions,
            span: self.span(sequence.syntax()),
        }))
    }

    fn push_sequence_items(&self, sequence: &JsSequenceExpression, items: &mut Vec<Expression>) {
        let node = sequence.syntax();
        match sequence.left() {
            Ok(AnyJsExpression::JsSequenceExpression(left)) => {
                self.push_sequence_items(&left, items)
            }
            left => items.push(self.convert_required_expression(left, node, 0)),
        }
        items.push(self.convert_required_expression(sequence.right(), node, 2));
    }
}

/// Whether an expression is a chain of members, calls and `!` that has a
/// `?.`, without parentheses in between.
fn has_optional_chain(expression: SyntaxResult<AnyJsExpression>) -> bool {
    let mut current = expression.ok();
    while let Some(expression) = current {
        current = match expression {
            AnyJsExpression::JsStaticMemberExpression(member) => {
                if member
                    .operator_token()
                    .is_ok_and(|token| token.kind() == JsSyntaxKind::QUESTIONDOT)
                {
                    return true;
                }
                member.object().ok()
            }
            AnyJsExpression::JsComputedMemberExpression(member) => {
                if member.optional_chain_token().is_some() {
                    return true;
                }
                member.object().ok()
            }
            AnyJsExpression::JsCallExpression(call) => {
                if call.optional_chain_token().is_some() {
                    return true;
                }
                call.callee().ok()
            }
            AnyJsExpression::TsNonNullAssertionExpression(non_null) => non_null.expression().ok(),
            _ => None,
        };
    }
    false
}

#[cfg(test)]
mod tests {
    use biome_js_syntax::{
        AnyJsClassMemberName, AnyJsExpression, AnyJsObjectMemberName, JsSyntaxKind,
    };
    use biome_rowan::AstNode;

    use super::super::Converter;
    use crate::estree::nodes::*;
    use crate::estree::values::{Span, Text};
    use crate::gjs::{parse_file, FileKind};

    fn get_text<'a>(source: &'a str, text: &'a Text) -> &'a str {
        match text {
            Text::Source(span) => &source[span.start as usize..span.end as usize],
            Text::Owned(text) => text,
        }
    }

    /// Converts the first expression of `kind` in `source`.
    fn convert_first(source: &str, file_kind: FileKind, kind: JsSyntaxKind) -> Expression {
        let file = parse_file(source, file_kind);
        let converter = Converter {
            file: &file,
            source,
            is_ts: file_kind == FileKind::Gts,
            file_lines: std::cell::OnceCell::new(),
        };
        let Some(expression) = file
            .root
            .syntax()
            .descendants()
            .filter(|node| node.kind() == kind)
            .find_map(AnyJsExpression::cast)
        else {
            panic!("no {kind:?} in {source}");
        };
        converter.convert_expression(&expression)
    }

    /// Converts the whole expression of `source`'s first statement.
    fn convert_statement(source: &str, file_kind: FileKind) -> Expression {
        let file = parse_file(source, file_kind);
        let converter = Converter {
            file: &file,
            source,
            is_ts: file_kind == FileKind::Gts,
            file_lines: std::cell::OnceCell::new(),
        };
        let Some(statement) = file
            .root
            .syntax()
            .descendants()
            .find_map(biome_js_syntax::JsExpressionStatement::cast)
        else {
            panic!("no expression statement in {source}");
        };
        let Ok(expression) = statement.expression() else {
            panic!("no expression in {source}");
        };
        converter.convert_expression(&expression)
    }

    fn get_name<'a>(source: &'a str, expression: &'a Expression) -> &'a str {
        match expression {
            Expression::Identifier(identifier) => get_text(source, &identifier.name),
            Expression::PrivateName(name) => get_text(source, &name.name),
            other => panic!("expected an identifier, got {other:?}"),
        }
    }

    fn get_member(expression: &Expression) -> &MemberExpression {
        match expression {
            Expression::Member(member) => member,
            other => panic!("expected a member expression, got {other:?}"),
        }
    }

    /// Picks the child of an expression that a test checks.
    type GetChild = fn(&Expression) -> &Expression;

    /// The stand-in of a missing expression, and its span.
    fn get_missing_span(expression: &Expression) -> Span {
        match expression {
            Expression::Recovered(identifier) => {
                assert_eq!(get_text("", &identifier.recovered), "missing");
                identifier.span
            }
            other => panic!("expected a missing expression, got {other:?}"),
        }
    }

    #[test]
    fn converts_member_names() {
        let source = "({ a: 1, 'b': 2, 3: 3, [c]: 4 }); class A { d; #e; }";
        let file = parse_file(source, FileKind::Gjs);
        let converter = Converter {
            file: &file,
            source,
            is_ts: false,
            file_lines: std::cell::OnceCell::new(),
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
        assert!(matches!(key.key, Expression::PrivateName(_)));
    }

    #[test]
    fn wraps_an_optional_chain_at_its_outermost_node() {
        let source = "a?.b.c();";
        let Expression::Chain(chain) = convert_statement(source, FileKind::Gjs) else {
            panic!("expected a chain");
        };
        assert_eq!(chain.span, Span::new(0, 8));
        let Expression::Call(call) = &chain.expression else {
            panic!("expected a call");
        };
        assert!(!call.optional);
        let outer = get_member(&call.callee);
        assert!(!outer.optional);
        assert_eq!(get_name(source, &outer.property), "c");
        let inner = get_member(&outer.object);
        assert!(inner.optional);
        assert!(!inner.computed);
        assert_eq!(inner.span, Span::new(0, 4));

        // A chain without `?.` has no wrapper.
        let source = "a.b[c](d, ...e);";
        let Expression::Call(call) = convert_statement(source, FileKind::Gjs) else {
            panic!("expected a call");
        };
        assert!(get_member(&call.callee).computed);
        assert!(matches!(call.arguments[1], Expression::Spread(_)));

        // Parentheses end a chain.
        let source = "(a?.b).c;";
        let outer = convert_statement(source, FileKind::Gjs);
        let Expression::Parenthesized(parenthesized) = &get_member(&outer).object else {
            panic!("expected parentheses");
        };
        assert!(matches!(parenthesized.expression, Expression::Chain(_)));
    }

    #[test]
    fn keeps_a_non_null_assertion_inside_its_chain() {
        let source = "a?.b!.c;";
        let Expression::Chain(chain) = convert_statement(source, FileKind::Gts) else {
            panic!("expected a chain");
        };
        let outer = get_member(&chain.expression);
        let Expression::ChainNonNull(non_null) = &outer.object else {
            panic!("expected a non-null assertion, got {:?}", outer.object);
        };
        assert_eq!(non_null.span, Span::new(0, 5));
        assert!(get_member(&non_null.expression).optional);
        // `a?.b!` is a chain around the assertion.
        let Expression::Chain(chain) = convert_statement("a?.b!;", FileKind::Gts) else {
            panic!("expected a chain");
        };
        assert!(matches!(chain.expression, Expression::ChainNonNull(_)));
    }

    #[test]
    fn converts_private_names() {
        let source = "class A { #x; m(o) { return #x in o && o.#x; } }";
        let Expression::Binary(binary) =
            convert_first(source, FileKind::Gjs, JsSyntaxKind::JS_IN_EXPRESSION)
        else {
            panic!("expected a binary expression");
        };
        let Expression::PrivateName(name) = &binary.left else {
            panic!("expected a private name");
        };
        assert_eq!(get_text(source, &name.name), "x");
        assert_eq!(name.span, Span::new(28, 30));
        assert_eq!(get_text(source, &binary.operator), "in");
        let member = convert_first(
            source,
            FileKind::Gjs,
            JsSyntaxKind::JS_STATIC_MEMBER_EXPRESSION,
        );
        assert!(matches!(
            get_member(&member).property,
            Expression::PrivateName(_)
        ));
    }

    #[test]
    fn flattens_sequences() {
        let source = "a, b, c;";
        let Expression::Sequence(sequence) = convert_statement(source, FileKind::Gjs) else {
            panic!("expected a sequence");
        };
        let names: Vec<&str> = sequence
            .expressions
            .iter()
            .map(|expression| get_name(source, expression))
            .collect();
        assert_eq!(names, vec!["a", "b", "c"]);
        let Expression::Sequence(sequence) = convert_statement("(a, b), c;", FileKind::Gjs) else {
            panic!("expected a sequence");
        };
        assert_eq!(sequence.expressions.len(), 2);
        assert!(matches!(
            sequence.expressions[0],
            Expression::Parenthesized(_)
        ));
    }

    #[test]
    fn converts_arrays_with_holes() {
        let Expression::Array(array) = convert_statement("[, a, , ...b];", FileKind::Gjs) else {
            panic!("expected an array");
        };
        let shapes: Vec<&str> = array
            .elements
            .iter()
            .map(|element| match element {
                None => "hole",
                Some(Expression::Spread(_)) => "spread",
                Some(_) => "expression",
            })
            .collect();
        assert_eq!(shapes, vec!["hole", "expression", "hole", "spread"]);
        // A trailing comma adds no hole.
        let Expression::Array(array) = convert_statement("[a,];", FileKind::Gjs) else {
            panic!("expected an array");
        };
        assert_eq!(array.elements.len(), 1);
    }

    #[test]
    fn converts_object_members() {
        let source = "({ a, b: 1, [c]: 2, get d() {}, set e(v) {}, f() {}, ...g });";
        let Expression::Parenthesized(parenthesized) = convert_statement(source, FileKind::Gjs)
        else {
            panic!("expected parentheses");
        };
        let Expression::Object(object) = &parenthesized.expression else {
            panic!("expected an object");
        };
        let shapes: Vec<String> = object
            .properties
            .iter()
            .map(|member| match member {
                ObjectMember::Property(property) => format!(
                    "{} {} method={} shorthand={} computed={}",
                    get_text(source, &property.kind),
                    get_name(source, &property.key),
                    property.method,
                    property.shorthand,
                    property.computed
                ),
                ObjectMember::Spread(spread) => {
                    format!("spread {}", get_name(source, &spread.argument))
                }
                other => panic!("unexpected member {other:?}"),
            })
            .collect();
        assert_eq!(
            shapes,
            vec![
                "init a method=false shorthand=true computed=false",
                "init b method=false shorthand=false computed=false",
                "init c method=false shorthand=false computed=true",
                "get d method=false shorthand=false computed=false",
                "set e method=false shorthand=false computed=false",
                "init f method=true shorthand=false computed=false",
                "spread g",
            ]
        );
        let ObjectMember::Property(shorthand) = &object.properties[0] else {
            panic!("expected a property");
        };
        assert_eq!(shorthand.key, shorthand.value);
        assert_eq!(shorthand.span, Span::new(3, 4));
    }

    #[test]
    fn converts_operators() {
        let cases = [
            ("a + b;", "+"),
            ("a ** b;", "**"),
            ("a instanceof b;", "instanceof"),
            ("a in b;", "in"),
            ("a ?? b;", "??"),
            ("a || b;", "||"),
            ("typeof a;", "typeof"),
            ("void 0;", "void"),
            ("a >>>= b;", ">>>="),
            ("a ??= b;", "??="),
            ("a++;", "++"),
            ("--a;", "--"),
        ];
        for (source, expected) in cases {
            let operator = match convert_statement(source, FileKind::Gjs) {
                Expression::Binary(expression) => expression.operator,
                Expression::Logical(expression) => expression.operator,
                Expression::Unary(expression) => expression.operator,
                Expression::Assignment(expression) => expression.operator,
                Expression::Update(expression) => {
                    assert_eq!(expression.prefix, source.starts_with("--"));
                    expression.operator
                }
                other => panic!("unexpected {other:?} for {source}"),
            };
            assert_eq!(get_text(source, &operator), expected);
        }
    }

    #[test]
    fn converts_meta_properties_and_imports() {
        let source = "import.meta;";
        let Expression::MetaProperty(meta) = convert_statement(source, FileKind::Gjs) else {
            panic!("expected a meta property");
        };
        assert_eq!(get_name(source, &meta.meta), "import");
        assert_eq!(get_name(source, &meta.property), "meta");
        assert_eq!(meta.span, Span::new(0, 11));
        let source = "function f() { new.target; }";
        let Expression::MetaProperty(meta) = convert_first(
            source,
            FileKind::Gjs,
            JsSyntaxKind::JS_NEW_TARGET_EXPRESSION,
        ) else {
            panic!("expected a meta property");
        };
        assert_eq!(get_name(source, &meta.meta), "new");
        assert_eq!(get_name(source, &meta.property), "target");

        let source = "import('a', b);";
        let Expression::Import(import) = convert_statement(source, FileKind::Gjs) else {
            panic!("expected an import");
        };
        assert!(matches!(import.source, Expression::String(_)));
        assert!(import.options.is_some());
        assert_eq!(import.phase, None);
        let source = "import.source('a');";
        let Expression::Import(import) = convert_statement(source, FileKind::Gjs) else {
            panic!("expected an import");
        };
        let Some(phase) = &import.phase else {
            panic!("expected a phase");
        };
        assert_eq!(get_text(source, phase), "source");
    }

    #[test]
    fn converts_keywords_new_await_and_yield() {
        let source = "class A extends B { m() { this.a; super.b; } }";
        let member = convert_first(
            source,
            FileKind::Gjs,
            JsSyntaxKind::JS_STATIC_MEMBER_EXPRESSION,
        );
        assert!(matches!(get_member(&member).object, Expression::This(_)));
        let source = "class A extends B { m() { super.b; } }";
        let member = convert_first(
            source,
            FileKind::Gjs,
            JsSyntaxKind::JS_STATIC_MEMBER_EXPRESSION,
        );
        assert!(matches!(get_member(&member).object, Expression::Super(_)));

        let Expression::New(new) = convert_statement("new A;", FileKind::Gjs) else {
            panic!("expected new");
        };
        assert!(new.arguments.is_empty());
        let source = "new A<T>(1);";
        let Expression::New(new) = convert_statement(source, FileKind::Gts) else {
            panic!("expected new");
        };
        assert_eq!(new.arguments.len(), 1);
        assert!(new.type_arguments.is_some());

        let Expression::Await(_) = convert_statement("await a;", FileKind::Gjs) else {
            panic!("expected await");
        };
        let source = "function* g() { yield* a; yield; }";
        let Expression::Yield(delegated) =
            convert_first(source, FileKind::Gjs, JsSyntaxKind::JS_YIELD_EXPRESSION)
        else {
            panic!("expected yield");
        };
        assert!(delegated.delegate);
        assert!(delegated.argument.is_some());
    }

    #[test]
    fn recovers_missing_expressions() {
        // Each case gives the stand-in's span, at the end of the token
        // before the missing child.
        let cases: [(&str, GetChild, Span); 13] = [
            (
                "a.;",
                |expression| &get_member(expression).property,
                Span::empty(2),
            ),
            (
                "a[;",
                |expression| &get_member(expression).property,
                Span::empty(2),
            ),
            (
                "a ? b :;",
                |expression| match expression {
                    Expression::Conditional(conditional) => &conditional.alternate,
                    other => panic!("expected a conditional, got {other:?}"),
                },
                Span::empty(7),
            ),
            (
                "a +;",
                |expression| match expression {
                    Expression::Binary(binary) => &binary.right,
                    other => panic!("expected a binary expression, got {other:?}"),
                },
                Span::empty(3),
            ),
            (
                "a = ;",
                |expression| match expression {
                    Expression::Assignment(assignment) => &assignment.right,
                    other => panic!("expected an assignment, got {other:?}"),
                },
                Span::empty(3),
            ),
            (
                "f(a,,b);",
                |expression| match expression {
                    Expression::Call(call) => &call.arguments[1],
                    other => panic!("expected a call, got {other:?}"),
                },
                Span::empty(4),
            ),
            (
                "[...];",
                |expression| match expression {
                    Expression::Array(array) => match &array.elements[0] {
                        Some(Expression::Spread(spread)) => &spread.argument,
                        other => panic!("expected a spread, got {other:?}"),
                    },
                    other => panic!("expected an array, got {other:?}"),
                },
                Span::empty(4),
            ),
            (
                "a, ;",
                |expression| match expression {
                    Expression::Sequence(sequence) => &sequence.expressions[1],
                    other => panic!("expected a sequence, got {other:?}"),
                },
                Span::empty(2),
            ),
            (
                "`${}`;",
                |expression| match expression {
                    Expression::TemplateLiteral(template) => &template.expressions[0],
                    other => panic!("expected a template, got {other:?}"),
                },
                Span::empty(3),
            ),
            (
                "new;",
                |expression| match expression {
                    Expression::New(new) => &new.callee,
                    other => panic!("expected new, got {other:?}"),
                },
                Span::empty(3),
            ),
            (
                "!;",
                |expression| match expression {
                    Expression::Unary(unary) => &unary.argument,
                    other => panic!("expected a unary expression, got {other:?}"),
                },
                Span::empty(1),
            ),
            (
                "import();",
                |expression| match expression {
                    Expression::Import(import) => &import.source,
                    other => panic!("expected an import, got {other:?}"),
                },
                Span::empty(7),
            ),
            (
                "(;",
                |expression| match expression {
                    Expression::Parenthesized(parenthesized) => &parenthesized.expression,
                    other => panic!("expected parentheses, got {other:?}"),
                },
                Span::empty(1),
            ),
        ];
        for (source, get_child, span) in cases {
            let expression = convert_statement(source, FileKind::Gjs);
            assert_eq!(get_missing_span(get_child(&expression)), span, "{source}");
        }
    }

    #[test]
    fn recovers_missing_members_and_their_parts() {
        let source = "({ a: });";
        let Expression::Parenthesized(parenthesized) = convert_statement(source, FileKind::Gjs)
        else {
            panic!("expected parentheses");
        };
        let Expression::Object(object) = &parenthesized.expression else {
            panic!("expected an object");
        };
        let ObjectMember::Property(property) = &object.properties[0] else {
            panic!("expected a property");
        };
        assert_eq!(get_missing_span(&property.value), Span::empty(5));

        // A missing member is a spread whose argument is missing.
        let source = "({ ,a });";
        let Expression::Parenthesized(parenthesized) = convert_statement(source, FileKind::Gjs)
        else {
            panic!("expected parentheses");
        };
        let Expression::Object(object) = &parenthesized.expression else {
            panic!("expected an object");
        };
        let ObjectMember::Recovered(spread) = &object.properties[0] else {
            panic!(
                "expected a recovered member, got {:?}",
                object.properties[0]
            );
        };
        assert_eq!(spread.span, Span::empty(2));
        assert_eq!(get_missing_span(&spread.argument), Span::empty(2));

        let source = "++;";
        let Expression::Update(update) = convert_statement(source, FileKind::Gjs) else {
            panic!("expected an update");
        };
        let AssignmentTarget::Recovered(target) = &update.argument else {
            panic!("expected a recovered target");
        };
        assert_eq!(target.span, Span::empty(2));

        let source = "function f() { new.; }";
        let Expression::MetaProperty(meta) = convert_first(
            source,
            FileKind::Gjs,
            JsSyntaxKind::JS_NEW_TARGET_EXPRESSION,
        ) else {
            panic!("expected a meta property");
        };
        assert_eq!(get_missing_span(&meta.property), Span::empty(19));
    }

    #[test]
    fn keeps_templates_in_expressions() {
        let source = "x = c ? <template>a</template> : [<template>b</template>];";
        let Expression::Assignment(assignment) = convert_statement(source, FileKind::Gjs) else {
            panic!("expected an assignment");
        };
        let Expression::Conditional(conditional) = &assignment.right else {
            panic!("expected a conditional");
        };
        assert!(matches!(
            conditional.consequent,
            Expression::GlimmerTemplate(_)
        ));
        let Expression::Array(array) = &conditional.alternate else {
            panic!("expected an array");
        };
        assert!(matches!(
            array.elements[0],
            Some(Expression::GlimmerTemplate(_))
        ));
    }
}
