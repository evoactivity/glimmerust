//! TypeScript types, type annotations, type parameters and arguments, and
//! the TypeScript expressions.

use biome_js_syntax::{
    AnyTsReturnType, AnyTsType, AnyTsTypeMember, AnyTsTypeParameterModifier, TsAsExpression,
    TsInstantiationExpression, TsNonNullAssertionExpression, TsReturnTypeAnnotation,
    TsSatisfiesExpression, TsTypeArguments, TsTypeAssertionExpression, TsTypeParameters,
};
use biome_rowan::{AstNode, AstNodeList, AstSeparatedList};

use super::Converter;
use crate::estree::nodes::*;

impl Converter<'_> {
    pub(super) fn convert_ts_type(&self, ty: &AnyTsType) -> TsType {
        match ty {
            AnyTsType::TsBogusType(bogus) => self.bogus(bogus.syntax()),
            // TS types family.
            AnyTsType::TsAnyType(_)
            | AnyTsType::TsArrayType(_)
            | AnyTsType::TsBigintLiteralType(_)
            | AnyTsType::TsBigintType(_)
            | AnyTsType::TsBooleanLiteralType(_)
            | AnyTsType::TsBooleanType(_)
            | AnyTsType::TsConditionalType(_)
            | AnyTsType::TsConstructorType(_)
            | AnyTsType::TsFunctionType(_)
            | AnyTsType::TsImportType(_)
            | AnyTsType::TsIndexedAccessType(_)
            | AnyTsType::TsInferType(_)
            | AnyTsType::TsIntersectionType(_)
            | AnyTsType::TsMappedType(_)
            | AnyTsType::TsNeverType(_)
            | AnyTsType::TsNonPrimitiveType(_)
            | AnyTsType::TsNullLiteralType(_)
            | AnyTsType::TsNumberLiteralType(_)
            | AnyTsType::TsNumberType(_)
            | AnyTsType::TsObjectType(_)
            | AnyTsType::TsParenthesizedType(_)
            | AnyTsType::TsReferenceType(_)
            | AnyTsType::TsStringLiteralType(_)
            | AnyTsType::TsStringType(_)
            | AnyTsType::TsSymbolType(_)
            | AnyTsType::TsTemplateLiteralType(_)
            | AnyTsType::TsThisType(_)
            | AnyTsType::TsTupleType(_)
            | AnyTsType::TsTypeOperatorType(_)
            | AnyTsType::TsTypeofType(_)
            | AnyTsType::TsUndefinedType(_)
            | AnyTsType::TsUnionType(_)
            | AnyTsType::TsUnknownType(_)
            | AnyTsType::TsVoidType(_)
            // Only in GritQL patterns.
            | AnyTsType::JsMetavariable(_) => TsType::Unconverted(self.unconverted(ty.syntax())),
        }
    }

    /// A member of an object type or an interface body.
    #[expect(
        dead_code,
        reason = "the TS types and TS declarations families call it"
    )]
    pub(super) fn convert_type_member(&self, member: &AnyTsTypeMember) -> TsSignature {
        match member {
            // TS types family. A bogus member has no stand-in yet.
            AnyTsTypeMember::JsBogusMember(_)
            | AnyTsTypeMember::TsCallSignatureTypeMember(_)
            | AnyTsTypeMember::TsConstructSignatureTypeMember(_)
            | AnyTsTypeMember::TsGetterSignatureTypeMember(_)
            | AnyTsTypeMember::TsIndexSignatureTypeMember(_)
            | AnyTsTypeMember::TsMethodSignatureTypeMember(_)
            | AnyTsTypeMember::TsPropertySignatureTypeMember(_)
            | AnyTsTypeMember::TsSetterSignatureTypeMember(_)
            // Only in GritQL patterns.
            | AnyTsTypeMember::JsMetavariable(_) => {
                TsSignature::Unconverted(self.unconverted(member.syntax()))
            }
        }
    }

    /// A type annotation such as `: number`, whose span starts at the colon.
    pub(super) fn convert_type_annotation(
        &self,
        annotation: &biome_js_syntax::TsTypeAnnotation,
    ) -> TsTypeAnnotation {
        TsTypeAnnotation {
            type_annotation: self.convert_required(annotation.ty(), annotation.syntax(), 1, |ty| {
                self.convert_ts_type(ty)
            }),
            span: self.span(annotation.syntax()),
        }
    }

    /// The return type of a function, which can also be a type predicate
    /// such as `: x is string`.
    #[expect(dead_code, reason = "the functions family calls it")]
    pub(super) fn convert_return_type(
        &self,
        annotation: &TsReturnTypeAnnotation,
    ) -> TsTypeAnnotation {
        TsTypeAnnotation {
            type_annotation: self.convert_required(annotation.ty(), annotation.syntax(), 1, |ty| {
                match ty {
                    AnyTsReturnType::AnyTsType(ty) => self.convert_ts_type(ty),
                    // TS types family.
                    AnyTsReturnType::TsAssertsReturnType(_)
                    | AnyTsReturnType::TsPredicateReturnType(_) => {
                        TsType::Unconverted(self.unconverted(ty.syntax()))
                    }
                }
            }),
            span: self.span(annotation.syntax()),
        }
    }

    /// Type parameters such as `<T extends U = V>`.
    pub(super) fn convert_type_parameters(
        &self,
        parameters: &TsTypeParameters,
    ) -> TsTypeParameterDeclaration {
        TsTypeParameterDeclaration {
            // A parameter that Biome could not parse is left out.
            params: parameters
                .items()
                .iter()
                .filter_map(Result::ok)
                .map(|parameter| self.convert_type_parameter(&parameter))
                .collect(),
            span: self.span(parameters.syntax()),
        }
    }

    fn convert_type_parameter(
        &self,
        parameter: &biome_js_syntax::TsTypeParameter,
    ) -> TsTypeParameter {
        let (mut is_in, mut is_out, mut is_const) = (false, false, false);
        for modifier in parameter.modifiers().iter() {
            match modifier {
                AnyTsTypeParameterModifier::TsInModifier(_) => is_in = true,
                AnyTsTypeParameterModifier::TsOutModifier(_) => is_out = true,
                AnyTsTypeParameterModifier::TsConstModifier(_) => is_const = true,
            }
        }
        let name = self.convert_required(parameter.name(), parameter.syntax(), 1, |name| {
            self.convert_required(name.ident_token(), name.syntax(), 0, |token| {
                Pattern::Identifier(Box::new(self.make_identifier(token)))
            })
        });
        TsTypeParameter {
            name,
            constraint: parameter.constraint().map(|clause| {
                self.convert_required(clause.ty(), clause.syntax(), 1, |ty| {
                    self.convert_ts_type(ty)
                })
            }),
            default: parameter.default().map(|clause| {
                self.convert_required(clause.ty(), clause.syntax(), 1, |ty| {
                    self.convert_ts_type(ty)
                })
            }),
            r#in: is_in,
            out: is_out,
            r#const: is_const,
            span: self.span(parameter.syntax()),
        }
    }

    /// Type arguments such as `<T, U>`.
    pub(super) fn convert_type_arguments(
        &self,
        arguments: &TsTypeArguments,
    ) -> TsTypeParameterInstantiation {
        let list = arguments.ts_type_argument_list();
        TsTypeParameterInstantiation {
            params: list
                .iter()
                .enumerate()
                .map(|(index, ty)| match ty {
                    Ok(ty) => self.convert_ts_type(&ty),
                    Err(_) => self.missing(list.syntax(), 2 * index),
                })
                .collect(),
            span: self.span(arguments.syntax()),
        }
    }

    /// `a as T`.
    pub(super) fn convert_as_expression(&self, expression: &TsAsExpression) -> Expression {
        Expression::Unconverted(self.unconverted(expression.syntax()))
    }

    /// `f<T>` without a call.
    pub(super) fn convert_instantiation_expression(
        &self,
        expression: &TsInstantiationExpression,
    ) -> Expression {
        Expression::Unconverted(self.unconverted(expression.syntax()))
    }

    /// `a!`.
    pub(super) fn convert_non_null_expression(
        &self,
        expression: &TsNonNullAssertionExpression,
    ) -> Expression {
        Expression::Unconverted(self.unconverted(expression.syntax()))
    }

    /// `a satisfies T`.
    pub(super) fn convert_satisfies_expression(
        &self,
        expression: &TsSatisfiesExpression,
    ) -> Expression {
        Expression::Unconverted(self.unconverted(expression.syntax()))
    }

    /// `<T>a`.
    pub(super) fn convert_type_assertion_expression(
        &self,
        expression: &TsTypeAssertionExpression,
    ) -> Expression {
        Expression::Unconverted(self.unconverted(expression.syntax()))
    }
}
