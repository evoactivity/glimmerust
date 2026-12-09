//! Classes and decorators.

use biome_js_syntax::{
    AnyJsBinding, AnyJsClassMember, AnyJsClassMemberName, AnyJsDecorator, AnyJsExpression,
    JsClassDeclaration, JsClassExportDefaultDeclaration, JsClassExpression, JsClassMemberList,
    JsDecoratorList, JsExtendsClause, JsSyntaxNode, JsSyntaxToken, TsImplementsClause,
    TsPropertyParameter, TsTypeParameters,
};
use biome_rowan::{AstNode, AstNodeList, AstSeparatedList, SyntaxResult};

use super::expressions::PropertyKey;
use super::Converter;
use crate::estree::nodes::*;
use crate::estree::values::Span;

/// The parts that a class declaration and a default exported class share.
struct ClassParts {
    node: JsSyntaxNode,
    decorators: JsDecoratorList,
    abstract_token: Option<JsSyntaxToken>,
    id: Option<AnyJsBinding>,
    type_parameters: Option<TsTypeParameters>,
    extends_clause: Option<JsExtendsClause>,
    implements_clause: Option<TsImplementsClause>,
    l_curly_token: SyntaxResult<JsSyntaxToken>,
    members: JsClassMemberList,
    r_curly_token: SyntaxResult<JsSyntaxToken>,
}

impl Converter<'_> {
    pub(super) fn convert_class_declaration(&self, class: &JsClassDeclaration) -> ClassDeclaration {
        self.convert_class(ClassParts {
            node: class.syntax().clone(),
            decorators: class.decorators(),
            abstract_token: class.abstract_token(),
            id: class.id().ok(),
            type_parameters: class.type_parameters(),
            extends_clause: class.extends_clause(),
            implements_clause: class.implements_clause(),
            l_curly_token: class.l_curly_token(),
            members: class.members(),
            r_curly_token: class.r_curly_token(),
        })
    }

    pub(super) fn convert_class_export_default(
        &self,
        class: &JsClassExportDefaultDeclaration,
    ) -> ClassDeclaration {
        self.convert_class(ClassParts {
            node: class.syntax().clone(),
            decorators: class.decorators(),
            abstract_token: class.abstract_token(),
            id: class.id(),
            type_parameters: class.type_parameters(),
            extends_clause: class.extends_clause(),
            implements_clause: class.implements_clause(),
            l_curly_token: class.l_curly_token(),
            members: class.members(),
            r_curly_token: class.r_curly_token(),
        })
    }

    fn convert_class(&self, parts: ClassParts) -> ClassDeclaration {
        let span = self.span(&parts.node);
        let (super_class, super_type_arguments) = match &parts.extends_clause {
            Some(clause) => (
                Some(self.convert_required_expression(clause.super_class(), clause.syntax(), 1)),
                clause
                    .type_arguments()
                    .map(|arguments| self.convert_type_arguments(&arguments)),
            ),
            None => (None, None),
        };
        let implements = parts
            .implements_clause
            .iter()
            .flat_map(|clause| clause.types().iter())
            .filter_map(Result::ok)
            .map(|ty| TsType::Unconverted(self.unconverted(ty.syntax())))
            .collect();
        // Biome has no node for the body, so its span runs from `{` to `}`.
        let body_start = parts
            .l_curly_token
            .as_ref()
            .map_or(span.end, |token| self.token_span(token).start);
        let body_end = parts
            .r_curly_token
            .as_ref()
            .map_or(span.end, |token| self.token_span(token).end);
        ClassDeclaration {
            decorators: self.convert_decorators(&parts.decorators),
            id: parts.id.as_ref().and_then(|id| self.convert_binding(id)),
            type_parameters: parts
                .type_parameters
                .map(|parameters| self.convert_type_parameters(&parameters)),
            super_class,
            super_type_arguments,
            implements,
            body: ClassBody {
                body: self.convert_class_members(&parts.members),
                span: Span {
                    start: body_start,
                    end: body_end,
                },
            },
            r#abstract: parts.abstract_token.is_some(),
            declare: false,
            span,
        }
    }

    fn convert_class_members(&self, members: &JsClassMemberList) -> Vec<ClassElement> {
        let mut elements = Vec::new();
        for member in members.iter() {
            match &member {
                // ESTree has no node for a `;` between members.
                AnyJsClassMember::JsEmptyClassMember(_) => {}
                AnyJsClassMember::JsGlimmerTemplate(template) => {
                    elements.push(match self.convert_template(template) {
                        Some(template) => ClassElement::GlimmerTemplate(template),
                        None => ClassElement::Unconverted(self.unconverted(template.syntax())),
                    })
                }
                // Biome also gives a bogus member for TypeScript syntax in a
                // gjs file, such as `private get a() {}`, which oxc parses
                // as a normal method. Its children are the whole method. The
                // classes family decides between converting those and
                // `push_bogus_class_members`.
                AnyJsClassMember::JsBogusMember(_)
                |                 AnyJsClassMember::JsConstructorClassMember(_)
                | AnyJsClassMember::JsGetterClassMember(_)
                | AnyJsClassMember::JsMethodClassMember(_)
                | AnyJsClassMember::JsPropertyClassMember(_)
                | AnyJsClassMember::JsSetterClassMember(_)
                | AnyJsClassMember::JsStaticInitializationBlockClassMember(_)
                | AnyJsClassMember::TsConstructorSignatureClassMember(_)
                | AnyJsClassMember::TsGetterSignatureClassMember(_)
                | AnyJsClassMember::TsIndexSignatureClassMember(_)
                | AnyJsClassMember::TsInitializedPropertySignatureClassMember(_)
                | AnyJsClassMember::TsMethodSignatureClassMember(_)
                | AnyJsClassMember::TsPropertySignatureClassMember(_)
                | AnyJsClassMember::TsSetterSignatureClassMember(_)
                // Only in GritQL patterns.
                | AnyJsClassMember::JsMetavariable(_) => {
                    elements.push(ClassElement::Unconverted(self.unconverted(member.syntax())))
                }
            }
        }
        elements
    }

    pub(super) fn convert_decorators(&self, decorators: &JsDecoratorList) -> Vec<Decorator> {
        decorators
            .iter()
            .map(|decorator| {
                let expression = self.convert_required(
                    decorator.expression(),
                    decorator.syntax(),
                    1,
                    |expression| self.convert_expression(&get_decorator_expression(expression)),
                );
                Decorator {
                    expression,
                    span: self.span(decorator.syntax()),
                }
            })
            .collect()
    }

    /// The name of a class member, which can also be private, as in `#a`.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the classes family calls it for class members")
    )]
    pub(super) fn convert_class_member_name(&self, name: &AnyJsClassMemberName) -> PropertyKey {
        match name {
            AnyJsClassMemberName::JsLiteralMemberName(name) => PropertyKey {
                key: self.convert_literal_member_name(name),
                computed: false,
            },
            AnyJsClassMemberName::JsComputedMemberName(name) => PropertyKey {
                key: self.convert_computed_member_name(name),
                computed: true,
            },
            // Classes family.
            AnyJsClassMemberName::JsPrivateClassMemberName(_)
            // Only in GritQL patterns.
            | AnyJsClassMemberName::JsMetavariable(_) => PropertyKey {
                key: Expression::Unconverted(self.unconverted(name.syntax())),
                computed: false,
            },
        }
    }

    pub(super) fn convert_class_expression(&self, class: &JsClassExpression) -> Expression {
        Expression::Unconverted(self.unconverted(class.syntax()))
    }

    /// A constructor parameter with a modifier, such as `private a`.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the functions family calls it for constructors")
    )]
    pub(super) fn convert_property_parameter(&self, parameter: &TsPropertyParameter) -> Pattern {
        Pattern::Unconverted(self.unconverted(parameter.syntax()))
    }
}

/// The expression after `@`, which Biome reads as one of a few kinds.
fn get_decorator_expression(decorator: &AnyJsDecorator) -> AnyJsExpression {
    match decorator.clone() {
        AnyJsDecorator::JsBogusExpression(expression) => expression.into(),
        AnyJsDecorator::JsCallExpression(expression) => expression.into(),
        AnyJsDecorator::JsIdentifierExpression(expression) => expression.into(),
        AnyJsDecorator::JsParenthesizedExpression(expression) => expression.into(),
        AnyJsDecorator::JsStaticMemberExpression(expression) => expression.into(),
    }
}
