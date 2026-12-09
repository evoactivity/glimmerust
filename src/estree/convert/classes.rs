//! Classes and decorators.

use biome_js_syntax::{
    AnyJsBinding, AnyJsClassMember, AnyJsDecorator, JsClassDeclaration,
    JsClassExportDefaultDeclaration, JsClassMemberList, JsDecoratorList, JsExtendsClause,
    JsSyntaxNode, JsSyntaxToken, TsImplementsClause, TsTypeParameters,
};
use biome_rowan::{AstNode, AstNodeList, AstSeparatedList, SyntaxResult};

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
                Some(self.convert_required_expression(clause.super_class(), clause.syntax())),
                clause.type_arguments().map(|arguments| {
                    TsPlaceholder::Unconverted(self.unconverted(arguments.syntax()))
                }),
            ),
            None => (None, None),
        };
        let implements = parts
            .implements_clause
            .iter()
            .flat_map(|clause| clause.types().iter())
            .filter_map(Result::ok)
            .map(|ty| TsPlaceholder::Unconverted(self.unconverted(ty.syntax())))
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
            type_parameters: parts.type_parameters.map(|parameters| {
                TsPlaceholder::Unconverted(self.unconverted(parameters.syntax()))
            }),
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
        members
            .iter()
            .filter_map(|member| match &member {
                // ESTree has no node for a `;` between members.
                AnyJsClassMember::JsEmptyClassMember(_) => None,
                AnyJsClassMember::JsGlimmerTemplate(template) => {
                    Some(match self.convert_template(template) {
                        Some(template) => ClassElement::GlimmerTemplate(template),
                        None => ClassElement::Unconverted(self.unconverted(template.syntax())),
                    })
                }
                _ => Some(ClassElement::Unconverted(self.unconverted(member.syntax()))),
            })
            .collect()
    }

    pub(super) fn convert_decorators(&self, decorators: &JsDecoratorList) -> Vec<Decorator> {
        decorators
            .iter()
            .map(|decorator| {
                let expression = match decorator.expression() {
                    Ok(AnyJsDecorator::JsIdentifierExpression(identifier)) => {
                        self.convert_expression(&identifier.into())
                    }
                    Ok(other) => Expression::Unconverted(self.unconverted(other.syntax())),
                    Err(_) => Expression::Unconverted(self.missing(decorator.syntax())),
                };
                Decorator {
                    expression,
                    span: self.span(decorator.syntax()),
                }
            })
            .collect()
    }
}
