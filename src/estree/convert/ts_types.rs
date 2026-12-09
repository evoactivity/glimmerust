//! TypeScript types, type annotations, type parameters and arguments, and
//! the TypeScript expressions.

use biome_js_syntax as js;
use biome_js_syntax::{
    AnyJsObjectMemberName, AnyTsName, AnyTsReturnType, AnyTsTemplateElement, AnyTsTupleTypeElement,
    AnyTsType, AnyTsTypeMember, AnyTsTypeParameterModifier, AnyTsTypePredicateParameterName,
    JsParameters, JsSyntaxKind, JsSyntaxNode, JsSyntaxToken, TsAssertsReturnType,
    TsCallSignatureTypeMember, TsConstructSignatureTypeMember, TsGetterSignatureTypeMember,
    TsImportTypeAssertion, TsIndexSignatureTypeMember, TsMethodSignatureTypeMember,
    TsNonNullAssertionExpression, TsPredicateReturnType, TsPropertySignatureTypeMember,
    TsReturnTypeAnnotation, TsSetterSignatureTypeMember, TsTypeArguments,
    TsTypeAssertionExpression, TsTypeParameters,
};
use biome_rowan::{AstNode, AstNodeList, AstSeparatedList, SyntaxResult, TextRange};

use super::literals::cook_string;
use super::Converter;
use crate::estree::nodes::*;
use crate::estree::values::{Span, Text};

impl Converter<'_> {
    pub(super) fn convert_ts_type(&self, ty: &AnyTsType) -> TsType {
        let span = self.span(ty.syntax());
        match ty {
            AnyTsType::TsBogusType(bogus) => self.bogus(bogus.syntax()),
            AnyTsType::TsAnyType(_) => TsType::Any(Box::new(TsAnyKeyword { span })),
            AnyTsType::TsUnknownType(_) => TsType::Unknown(Box::new(TsUnknownKeyword { span })),
            AnyTsType::TsNumberType(_) => TsType::Number(Box::new(TsNumberKeyword { span })),
            AnyTsType::TsNonPrimitiveType(_) => TsType::Object(Box::new(TsObjectKeyword { span })),
            AnyTsType::TsBooleanType(_) => TsType::Boolean(Box::new(TsBooleanKeyword { span })),
            AnyTsType::TsBigintType(_) => TsType::BigInt(Box::new(TsBigIntKeyword { span })),
            AnyTsType::TsStringType(_) => TsType::String(Box::new(TsStringKeyword { span })),
            AnyTsType::TsSymbolType(_) => TsType::Symbol(Box::new(TsSymbolKeyword { span })),
            AnyTsType::TsVoidType(_) => TsType::Void(Box::new(TsVoidKeyword { span })),
            AnyTsType::TsUndefinedType(_) => {
                TsType::Undefined(Box::new(TsUndefinedKeyword { span }))
            }
            AnyTsType::TsNeverType(_) => TsType::Never(Box::new(TsNeverKeyword { span })),
            AnyTsType::TsNullLiteralType(_) => TsType::Null(Box::new(TsNullKeyword { span })),
            AnyTsType::TsThisType(_) => TsType::This(Box::new(TsThisType { span })),
            AnyTsType::TsReferenceType(reference) => {
                self.convert_required(reference.name(), reference.syntax(), 0, |name| {
                    TsType::Reference(Box::new(TsTypeReference {
                        type_name: self.convert_ts_name(name, false),
                        type_arguments: self
                            .convert_optional_type_arguments(reference.type_arguments()),
                        span,
                    }))
                })
            }
            AnyTsType::TsStringLiteralType(literal) => {
                self.convert_required(literal.literal_token(), literal.syntax(), 0, |token| {
                    self.make_literal_type(
                        TsLiteral::String(Box::new(self.make_string_literal(token))),
                        span,
                    )
                })
            }
            AnyTsType::TsBooleanLiteralType(literal) => {
                self.convert_required(literal.literal(), literal.syntax(), 0, |token| {
                    let literal = BooleanLiteral {
                        value: token.kind() == JsSyntaxKind::TRUE_KW,
                        raw: self.token_text(token),
                        span: self.token_span(token),
                    };
                    self.make_literal_type(TsLiteral::Boolean(Box::new(literal)), span)
                })
            }
            AnyTsType::TsNumberLiteralType(literal) => {
                self.convert_required(literal.literal_token(), literal.syntax(), 1, |token| {
                    let number = self.make_number_literal(token);
                    match literal.minus_token() {
                        Some(_) => self.make_negative_literal_type(
                            Expression::Numeric(Box::new(number)),
                            span,
                        ),
                        None => self.make_literal_type(TsLiteral::Numeric(Box::new(number)), span),
                    }
                })
            }
            AnyTsType::TsBigintLiteralType(literal) => {
                self.convert_required(literal.literal_token(), literal.syntax(), 1, |token| {
                    let bigint = self.make_bigint_literal(token);
                    match literal.minus_token() {
                        Some(_) => self
                            .make_negative_literal_type(Expression::BigInt(Box::new(bigint)), span),
                        None => self.make_literal_type(TsLiteral::BigInt(Box::new(bigint)), span),
                    }
                })
            }
            AnyTsType::TsTemplateLiteralType(template) => {
                self.convert_template_literal_type(template)
            }
            AnyTsType::TsObjectType(object) => TsType::TypeLiteral(Box::new(TsTypeLiteral {
                members: object
                    .members()
                    .iter()
                    .map(|member| self.convert_type_member(&member))
                    .collect(),
                span,
            })),
            AnyTsType::TsUnionType(union) => {
                let list = union.types();
                TsType::Union(Box::new(TsUnionType {
                    types: self.convert_type_list(list.iter(), list.syntax()),
                    span,
                }))
            }
            AnyTsType::TsIntersectionType(intersection) => {
                let list = intersection.types();
                TsType::Intersection(Box::new(TsIntersectionType {
                    types: self.convert_type_list(list.iter(), list.syntax()),
                    span,
                }))
            }
            AnyTsType::TsArrayType(array) => TsType::Array(Box::new(TsArrayType {
                element_type: self.convert_required_type(array.element_type(), array.syntax(), 0),
                span,
            })),
            AnyTsType::TsTupleType(tuple) => {
                let list = tuple.elements();
                TsType::Tuple(Box::new(TsTupleType {
                    element_types: list
                        .iter()
                        .enumerate()
                        .map(|(index, element)| match element {
                            Ok(element) => self.convert_tuple_element(&element),
                            Err(_) => self.missing(list.syntax(), 2 * index),
                        })
                        .collect(),
                    span,
                }))
            }
            AnyTsType::TsFunctionType(function) => self.convert_function_type(function),
            AnyTsType::TsConstructorType(constructor) => self.convert_constructor_type(constructor),
            AnyTsType::TsConditionalType(conditional) => self.convert_conditional_type(conditional),
            AnyTsType::TsInferType(infer) => self.convert_infer_type(infer),
            AnyTsType::TsMappedType(mapped) => self.convert_mapped_type(mapped),
            AnyTsType::TsIndexedAccessType(access) => {
                TsType::IndexedAccess(Box::new(TsIndexedAccessType {
                    object_type: self.convert_required_type(
                        access.object_type(),
                        access.syntax(),
                        0,
                    ),
                    index_type: self.convert_required_type(access.index_type(), access.syntax(), 2),
                    span,
                }))
            }
            AnyTsType::TsTypeOperatorType(operator) => {
                self.convert_required(operator.operator_token(), operator.syntax(), 0, |token| {
                    TsType::Operator(Box::new(TsTypeOperator {
                        operator: self.token_text(token),
                        type_annotation: self.convert_required_type(
                            operator.ty(),
                            operator.syntax(),
                            1,
                        ),
                        span,
                    }))
                })
            }
            AnyTsType::TsTypeofType(query) => {
                self.convert_required(query.expression_name(), query.syntax(), 1, |name| {
                    TsType::Query(Box::new(TsTypeQuery {
                        expr_name: TsQueryName::Name(self.convert_ts_name(name, true)),
                        type_arguments: self
                            .convert_optional_type_arguments(query.type_arguments()),
                        span,
                    }))
                })
            }
            AnyTsType::TsImportType(import) => self.convert_import_type(import),
            AnyTsType::TsParenthesizedType(parenthesized) => {
                TsType::Parenthesized(Box::new(TsParenthesizedType {
                    type_annotation: self.convert_required_type(
                        parenthesized.ty(),
                        parenthesized.syntax(),
                        1,
                    ),
                    span,
                }))
            }
            // Only in GritQL patterns.
            AnyTsType::JsMetavariable(_) => TsType::Unconverted(self.unconverted(ty.syntax())),
        }
    }

    /// Converts a required type, or gives the stand-in for a missing one.
    fn convert_required_type(
        &self,
        ty: SyntaxResult<AnyTsType>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> TsType {
        self.convert_required(ty, parent, slot, |ty| self.convert_ts_type(ty))
    }

    /// The types of a union or an intersection.
    fn convert_type_list(
        &self,
        types: impl Iterator<Item = SyntaxResult<AnyTsType>>,
        list: &JsSyntaxNode,
    ) -> Vec<TsType> {
        types
            .enumerate()
            .map(|(index, ty)| match ty {
                Ok(ty) => self.convert_ts_type(&ty),
                Err(_) => self.missing(list, 2 * index),
            })
            .collect()
    }

    fn convert_optional_type_arguments(
        &self,
        arguments: Option<TsTypeArguments>,
    ) -> Option<TsTypeParameterInstantiation> {
        arguments.map(|arguments| self.convert_type_arguments(&arguments))
    }

    fn convert_optional_type_parameters(
        &self,
        parameters: Option<TsTypeParameters>,
    ) -> Option<TsTypeParameterDeclaration> {
        parameters.map(|parameters| self.convert_type_parameters(&parameters))
    }

    /// A type name such as `A` or `A.B`. In a `typeof` query, `this` is a
    /// `ThisExpression`.
    fn convert_ts_name(&self, name: &AnyTsName, is_query: bool) -> TsTypeName {
        match name {
            AnyTsName::JsReferenceIdentifier(identifier) => {
                self.convert_required(identifier.value_token(), identifier.syntax(), 0, |token| {
                    if is_query && token.text_trimmed() == "this" {
                        TsTypeName::This(Box::new(TsThisExpression {
                            span: self.token_span(token),
                        }))
                    } else {
                        TsTypeName::Identifier(Box::new(self.make_identifier(token)))
                    }
                })
            }
            AnyTsName::TsQualifiedName(qualified) => {
                TsTypeName::Qualified(Box::new(TsQualifiedName {
                    left: self.convert_required(qualified.left(), qualified.syntax(), 0, |left| {
                        self.convert_ts_name(left, is_query)
                    }),
                    right: self.convert_required(
                        qualified.right(),
                        qualified.syntax(),
                        2,
                        |right| {
                            self.convert_required(right.value_token(), right.syntax(), 0, |token| {
                                Pattern::Identifier(Box::new(self.make_identifier(token)))
                            })
                        },
                    ),
                    span: self.span(qualified.syntax()),
                }))
            }
        }
    }

    fn make_literal_type(&self, literal: TsLiteral, span: Span) -> TsType {
        TsType::Literal(Box::new(TsLiteralType { literal, span }))
    }

    /// `-1` or `-1n`, which oxc gives as a unary expression.
    fn make_negative_literal_type(&self, argument: Expression, span: Span) -> TsType {
        let negative = TsNegativeLiteral {
            operator: Text::Owned("-".into()),
            argument,
            prefix: true,
            span,
        };
        self.make_literal_type(TsLiteral::Negative(Box::new(negative)), span)
    }

    /// A template type. Without substitutions it is a literal type, as in
    /// oxc.
    fn convert_template_literal_type(&self, template: &js::TsTemplateLiteralType) -> TsType {
        let span = self.span(template.syntax());
        let mut quasis = Vec::new();
        let mut types = Vec::new();
        // Each quasi runs from the backtick or `}` before it to the `${` or
        // backtick after it, and its text is the chunks between them.
        let mut quasi_start = span.start as usize;
        let mut chunks: Option<TextRange> = None;
        for element in template.elements().iter() {
            match element {
                AnyTsTemplateElement::TsTemplateChunkElement(chunk) => {
                    if let Ok(token) = chunk.template_chunk_token() {
                        let range = token.text_trimmed_range();
                        chunks = Some(chunks.map_or(range, |chunks| chunks.cover(range)));
                    }
                }
                AnyTsTemplateElement::TsTemplateElement(substitution) => {
                    let quasi_end = substitution
                        .dollar_curly_token()
                        .map(|token| self.token_span(&token).end as usize)
                        .unwrap_or_else(|_| self.span(substitution.syntax()).start as usize);
                    quasis.push(self.make_template_element(
                        chunks.take(),
                        Span::new(quasi_start, quasi_end),
                        false,
                    ));
                    types.push(self.convert_required_type(
                        substitution.ty(),
                        substitution.syntax(),
                        1,
                    ));
                    quasi_start = substitution
                        .r_curly_token()
                        .map(|token| self.token_span(&token).start as usize)
                        .unwrap_or_else(|_| self.span(substitution.syntax()).end as usize);
                }
            }
        }
        quasis.push(self.make_template_element(
            chunks,
            Span::new(quasi_start, span.end as usize),
            true,
        ));
        if types.is_empty() {
            let literal = TsTemplateLiteral {
                quasis,
                expressions: Vec::new(),
                span,
            };
            return self.make_literal_type(TsLiteral::Template(Box::new(literal)), span);
        }
        TsType::TemplateLiteral(Box::new(TsTemplateLiteralType {
            quasis,
            types,
            span,
        }))
    }

    /// A quasi of a template type. `chunks` is the range of its text.
    fn make_template_element(
        &self,
        chunks: Option<TextRange>,
        span: Span,
        tail: bool,
    ) -> TsTemplateElement {
        let text = chunks.map_or("", |range| &self.source[range]);
        // Line breaks in a template are `\n`, in both the raw and cooked
        // text.
        let raw = match (chunks, text.contains('\r')) {
            (None, _) => Text::Owned(String::new()),
            (Some(range), false) => Text::Source(Span::new(
                usize::from(range.start()),
                usize::from(range.end()),
            )),
            (Some(_), true) => Text::Owned(text.replace("\r\n", "\n").replace('\r', "\n")),
        };
        let cooked = if text.contains('\\') {
            Text::Owned(cook_string(&text.replace("\r\n", "\n").replace('\r', "\n")))
        } else {
            raw.clone()
        };
        TsTemplateElement {
            value: TsTemplateElementValue {
                raw,
                cooked: Some(cooked),
            },
            tail,
            span,
        }
    }

    fn convert_tuple_element(&self, element: &AnyTsTupleTypeElement) -> TsType {
        let span = self.span(element.syntax());
        match element {
            AnyTsTupleTypeElement::AnyTsType(ty) => self.convert_ts_type(ty),
            AnyTsTupleTypeElement::TsNamedTupleTypeElement(named) => {
                let label = self.convert_required(named.name(), named.syntax(), 1, |name| {
                    self.convert_required(name.value_token(), name.syntax(), 0, |token| {
                        Pattern::Identifier(Box::new(self.make_identifier(token)))
                    })
                });
                let element_type = self.convert_required_type(named.ty(), named.syntax(), 4);
                match named.dotdotdot_token() {
                    // oxc gives `...a: T` as a rest type around a named
                    // member that starts at the name.
                    Some(_) => {
                        let member_start = match &label {
                            Pattern::Identifier(identifier) => identifier.span.start,
                            Pattern::Recovered(identifier) => identifier.span.start,
                            Pattern::Unconverted(unconverted) => unconverted.span.start,
                        };
                        TsType::Rest(Box::new(TsRestType {
                            type_annotation: TsType::NamedTupleMember(Box::new(
                                TsNamedTupleMember {
                                    label,
                                    element_type,
                                    optional: named.question_mark_token().is_some(),
                                    span: Span::new(member_start as usize, span.end as usize),
                                },
                            )),
                            span,
                        }))
                    }
                    None => TsType::NamedTupleMember(Box::new(TsNamedTupleMember {
                        label,
                        element_type,
                        optional: named.question_mark_token().is_some(),
                        span,
                    })),
                }
            }
            AnyTsTupleTypeElement::TsOptionalTupleTypeElement(optional) => {
                TsType::Optional(Box::new(TsOptionalType {
                    type_annotation: self.convert_required_type(
                        optional.ty(),
                        optional.syntax(),
                        0,
                    ),
                    span,
                }))
            }
            AnyTsTupleTypeElement::TsRestTupleTypeElement(rest) => {
                TsType::Rest(Box::new(TsRestType {
                    type_annotation: self.convert_required_type(rest.ty(), rest.syntax(), 1),
                    span,
                }))
            }
        }
    }

    /// The parameters of a function type or a signature. A missing list
    /// gives no parameters.
    fn convert_parameter_list(&self, parameters: SyntaxResult<JsParameters>) -> Vec<Pattern> {
        let Ok(parameters) = parameters else {
            return Vec::new();
        };
        let list = parameters.items();
        list.iter()
            .enumerate()
            .map(|(index, parameter)| match parameter {
                Ok(parameter) => self.convert_parameter(&parameter),
                Err(_) => self.missing(list.syntax(), 2 * index),
            })
            .collect()
    }

    /// The return type of a function or constructor type, whose annotation
    /// starts at the `=>`.
    fn make_arrow_return_type(
        &self,
        arrow: SyntaxResult<JsSyntaxToken>,
        type_annotation: TsType,
        type_span: Span,
    ) -> TsTypeAnnotation {
        let start = arrow.map_or(type_span.start, |token| self.token_span(&token).start);
        TsTypeAnnotation {
            type_annotation,
            span: Span::new(start as usize, type_span.end as usize),
        }
    }

    fn convert_function_type(&self, function: &js::TsFunctionType) -> TsType {
        let return_type =
            self.convert_required(function.return_type(), function.syntax(), 3, |ty| {
                self.convert_return_type_value(ty)
            });
        let return_type_span = get_type_span(&return_type);
        TsType::Function(Box::new(TsFunctionType {
            type_parameters: self.convert_optional_type_parameters(function.type_parameters()),
            params: self.convert_parameter_list(function.parameters()),
            return_type: self.make_arrow_return_type(
                function.fat_arrow_token(),
                return_type,
                return_type_span,
            ),
            span: self.span(function.syntax()),
        }))
    }

    fn convert_constructor_type(&self, constructor: &js::TsConstructorType) -> TsType {
        let return_type =
            self.convert_required_type(constructor.return_type(), constructor.syntax(), 5);
        let return_type_span = get_type_span(&return_type);
        TsType::Constructor(Box::new(TsConstructorType {
            r#abstract: constructor.abstract_token().is_some(),
            type_parameters: self.convert_optional_type_parameters(constructor.type_parameters()),
            params: self.convert_parameter_list(constructor.parameters()),
            return_type: self.make_arrow_return_type(
                constructor.fat_arrow_token(),
                return_type,
                return_type_span,
            ),
            span: self.span(constructor.syntax()),
        }))
    }

    fn convert_conditional_type(&self, conditional: &js::TsConditionalType) -> TsType {
        let node = conditional.syntax();
        TsType::Conditional(Box::new(TsConditionalType {
            check_type: self.convert_required_type(conditional.check_type(), node, 0),
            extends_type: self.convert_required_type(conditional.extends_type(), node, 2),
            true_type: self.convert_required_type(conditional.true_type(), node, 4),
            false_type: self.convert_required_type(conditional.false_type(), node, 6),
            span: self.span(node),
        }))
    }

    /// `infer U extends T`. Its type parameter runs from the name to the
    /// end of the constraint.
    fn convert_infer_type(&self, infer: &js::TsInferType) -> TsType {
        let span = self.span(infer.syntax());
        let name = self.convert_required(infer.name(), infer.syntax(), 1, |name| {
            self.convert_required(name.ident_token(), name.syntax(), 0, |token| {
                Pattern::Identifier(Box::new(self.make_identifier(token)))
            })
        });
        let name_start = match infer.name() {
            Ok(name) => self.span(name.syntax()).start,
            Err(_) => get_pattern_span(&name).start,
        };
        let constraint = infer.constraint().map(|clause| {
            self.convert_required(clause.ty(), clause.syntax(), 1, |ty| {
                self.convert_ts_type(ty)
            })
        });
        TsType::Infer(Box::new(TsInferType {
            type_parameter: TsTypeParameter {
                name,
                constraint,
                default: None,
                r#in: false,
                out: false,
                r#const: false,
                span: Span::new(name_start as usize, span.end as usize),
            },
            span,
        }))
    }

    fn convert_mapped_type(&self, mapped: &js::TsMappedType) -> TsType {
        let node = mapped.syntax();
        let key = self.convert_required(mapped.property_name(), node, 3, |name| {
            self.convert_required(name.ident_token(), name.syntax(), 0, |token| {
                Pattern::Identifier(Box::new(self.make_identifier(token)))
            })
        });
        let get_modifier = |operator: Option<JsSyntaxToken>, is_present: bool| match operator {
            Some(token) => self.token_text(&token),
            None => Text::Owned(if is_present { "true" } else { "" }.into()),
        };
        let readonly = mapped.readonly_modifier();
        let optional = mapped.optional_modifier();
        TsType::Mapped(Box::new(TsMappedType {
            key,
            constraint: self.convert_required_type(mapped.keys_type(), node, 5),
            name_type: mapped
                .as_clause()
                .map(|clause| self.convert_required_type(clause.ty(), clause.syntax(), 1)),
            type_annotation: mapped.mapped_type().map(|annotation| {
                self.convert_required_type(annotation.ty(), annotation.syntax(), 1)
            }),
            optional: get_modifier(
                optional.as_ref().and_then(|clause| clause.operator_token()),
                optional.is_some(),
            ),
            readonly: get_modifier(
                readonly.as_ref().and_then(|clause| clause.operator_token()),
                readonly.is_some(),
            ),
            span: self.span(node),
        }))
    }

    /// `import("a").B<C>`, or `typeof import("a")`, which is a type query
    /// of the import type. The source must be a string; when it is not, or
    /// is missing, the whole type is a stand-in.
    fn convert_import_type(&self, import: &js::TsImportType) -> TsType {
        let span = self.span(import.syntax());
        let Ok(arguments) = import.arguments() else {
            return self.missing(import.syntax(), 2);
        };
        let source = match arguments.argument() {
            Ok(AnyTsType::TsStringLiteralType(literal)) => match literal.literal_token() {
                Ok(token) => self.make_string_literal(&token),
                Err(_) => return self.bogus(import.syntax()),
            },
            Ok(_) => return self.bogus(import.syntax()),
            Err(_) => return self.missing(arguments.syntax(), 1),
        };
        let options = arguments
            .ts_import_type_assertion_block()
            .map(|block| TsImportTypeOptions {
                properties: block
                    .type_assertion()
                    .ok()
                    .map(|assertion| self.convert_import_type_assertion(&assertion))
                    .into_iter()
                    .collect(),
                span: self.span(block.syntax()),
            });
        let import_start = import
            .import_token()
            .map_or(span.start, |token| self.token_span(&token).start);
        let import_type = TsImportType {
            source,
            options,
            qualifier: import.qualifier_clause().map(|qualifier| {
                self.convert_required(qualifier.right(), qualifier.syntax(), 1, |name| {
                    self.convert_ts_name(name, false)
                })
            }),
            type_arguments: self.convert_optional_type_arguments(import.type_arguments()),
            span: Span::new(import_start as usize, span.end as usize),
        };
        match import.typeof_token() {
            Some(_) => TsType::Query(Box::new(TsTypeQuery {
                expr_name: TsQueryName::Import(Box::new(import_type)),
                type_arguments: None,
                span,
            })),
            None => TsType::Import(Box::new(import_type)),
        }
    }

    /// `with: { "resolution-mode": "import" }` as a property. Attributes
    /// that Biome could not parse are left out.
    fn convert_import_type_assertion(
        &self,
        assertion: &TsImportTypeAssertion,
    ) -> TsImportTypeOption {
        let span = self.span(assertion.syntax());
        let key = match assertion.with_token() {
            Ok(token) => Expression::Identifier(Box::new(self.make_identifier(&token))),
            Err(_) => self.missing(assertion.syntax(), 0),
        };
        let start = assertion
            .l_curly_token()
            .map_or(span.start, |token| self.token_span(&token).start);
        let attributes = TsImportTypeOptions {
            properties: assertion
                .assertions()
                .iter()
                .filter_map(|entry| entry.ok())
                .filter_map(|entry| {
                    let entry = entry.as_js_import_assertion_entry()?.clone();
                    let key_token = entry.key().ok()?;
                    let value_token = entry.value_token().ok()?;
                    let key = if key_token.kind() == JsSyntaxKind::JS_STRING_LITERAL {
                        Expression::String(Box::new(self.make_string_literal(&key_token)))
                    } else {
                        Expression::Identifier(Box::new(self.make_identifier(&key_token)))
                    };
                    let value = self.make_string_literal(&value_token);
                    Some(make_init_property(
                        key,
                        TsImportTypeOptionValue::String(Box::new(value)),
                        self.span(entry.syntax()),
                    ))
                })
                .collect(),
            span: Span::new(start as usize, span.end as usize),
        };
        make_init_property(
            key,
            TsImportTypeOptionValue::Object(Box::new(attributes)),
            span,
        )
    }

    /// A member of an object type or an interface body.
    pub(super) fn convert_type_member(&self, member: &AnyTsTypeMember) -> TsSignature {
        match member {
            AnyTsTypeMember::JsBogusMember(bogus) => self.bogus(bogus.syntax()),
            AnyTsTypeMember::TsPropertySignatureTypeMember(property) => {
                self.convert_property_signature(property)
            }
            AnyTsTypeMember::TsMethodSignatureTypeMember(method) => {
                self.convert_method_signature(method)
            }
            AnyTsTypeMember::TsGetterSignatureTypeMember(getter) => {
                self.convert_getter_signature(getter)
            }
            AnyTsTypeMember::TsSetterSignatureTypeMember(setter) => {
                self.convert_setter_signature(setter)
            }
            AnyTsTypeMember::TsCallSignatureTypeMember(call) => self.convert_call_signature(call),
            AnyTsTypeMember::TsConstructSignatureTypeMember(construct) => {
                self.convert_construct_signature(construct)
            }
            AnyTsTypeMember::TsIndexSignatureTypeMember(index) => {
                self.convert_index_signature(index)
            }
            // Only in GritQL patterns.
            AnyTsTypeMember::JsMetavariable(_) => {
                TsSignature::Unconverted(self.unconverted(member.syntax()))
            }
        }
    }

    /// The key of a type member, and whether it is computed.
    fn convert_member_key(
        &self,
        name: SyntaxResult<AnyJsObjectMemberName>,
        member: &JsSyntaxNode,
        slot: usize,
    ) -> (Expression, bool) {
        match name {
            Ok(name) => {
                let key = self.convert_object_member_name(&name);
                (key.key, key.computed)
            }
            Err(_) => (self.missing(member, slot), false),
        }
    }

    fn convert_property_signature(&self, property: &TsPropertySignatureTypeMember) -> TsSignature {
        let (key, computed) = self.convert_member_key(property.name(), property.syntax(), 1);
        TsSignature::Property(Box::new(TsPropertySignature {
            computed,
            optional: property.optional_token().is_some(),
            readonly: property.readonly_token().is_some(),
            key,
            type_annotation: property
                .type_annotation()
                .map(|annotation| self.convert_type_annotation(&annotation)),
            accessibility: None,
            r#static: false,
            span: self.span(property.syntax()),
        }))
    }

    /// A method signature of `kind` with no type parameters, parameters or
    /// return type, which the caller fills in.
    fn make_method_signature(
        &self,
        name: SyntaxResult<AnyJsObjectMemberName>,
        member: &JsSyntaxNode,
        name_slot: usize,
        kind: &str,
    ) -> TsMethodSignature {
        let (key, computed) = self.convert_member_key(name, member, name_slot);
        TsMethodSignature {
            key,
            computed,
            optional: false,
            kind: Text::Owned(kind.into()),
            type_parameters: None,
            params: Vec::new(),
            return_type: None,
            accessibility: None,
            readonly: false,
            r#static: false,
            span: self.span(member),
        }
    }

    fn convert_method_signature(&self, method: &TsMethodSignatureTypeMember) -> TsSignature {
        let mut signature = self.make_method_signature(method.name(), method.syntax(), 0, "method");
        signature.optional = method.optional_token().is_some();
        signature.type_parameters = self.convert_optional_type_parameters(method.type_parameters());
        signature.params = self.convert_parameter_list(method.parameters());
        signature.return_type = method
            .return_type_annotation()
            .map(|annotation| self.convert_return_type(&annotation));
        TsSignature::Method(Box::new(signature))
    }

    fn convert_getter_signature(&self, getter: &TsGetterSignatureTypeMember) -> TsSignature {
        let mut signature = self.make_method_signature(getter.name(), getter.syntax(), 1, "get");
        signature.return_type = getter
            .type_annotation()
            .map(|annotation| self.convert_type_annotation(&annotation));
        TsSignature::Method(Box::new(signature))
    }

    fn convert_setter_signature(&self, setter: &TsSetterSignatureTypeMember) -> TsSignature {
        let mut signature = self.make_method_signature(setter.name(), setter.syntax(), 1, "set");
        signature.params =
            vec![
                self.convert_required(setter.parameter(), setter.syntax(), 3, |parameter| {
                    self.convert_formal_parameter(parameter)
                }),
            ];
        TsSignature::Method(Box::new(signature))
    }

    fn convert_call_signature(&self, call: &TsCallSignatureTypeMember) -> TsSignature {
        TsSignature::Call(Box::new(TsCallSignatureDeclaration {
            type_parameters: self.convert_optional_type_parameters(call.type_parameters()),
            params: self.convert_parameter_list(call.parameters()),
            return_type: call
                .return_type_annotation()
                .map(|annotation| self.convert_return_type(&annotation)),
            span: self.span(call.syntax()),
        }))
    }

    fn convert_construct_signature(
        &self,
        construct: &TsConstructSignatureTypeMember,
    ) -> TsSignature {
        TsSignature::Construct(Box::new(TsConstructSignatureDeclaration {
            type_parameters: self.convert_optional_type_parameters(construct.type_parameters()),
            params: self.convert_parameter_list(construct.parameters()),
            return_type: construct
                .type_annotation()
                .map(|annotation| self.convert_type_annotation(&annotation)),
            span: self.span(construct.syntax()),
        }))
    }

    /// `[key: K]: T`. The parameter's span takes in its type annotation, as
    /// typescript-estree gives it.
    fn convert_index_signature(&self, index: &TsIndexSignatureTypeMember) -> TsSignature {
        let parameter = self.convert_required(index.parameter(), index.syntax(), 2, |parameter| {
            let annotation = match parameter.type_annotation() {
                Ok(annotation) => self.convert_type_annotation(&annotation),
                Err(_) => self.make_missing_type_annotation(parameter.syntax(), 1),
            };
            let mut pattern =
                self.convert_required(parameter.binding(), parameter.syntax(), 0, |binding| {
                    self.convert_required(binding.name_token(), binding.syntax(), 0, |token| {
                        Pattern::Identifier(Box::new(self.make_identifier(token)))
                    })
                });
            let span = self.span(parameter.syntax());
            match &mut pattern {
                Pattern::Identifier(identifier) => {
                    identifier.span = span;
                    identifier.type_annotation = Some(Box::new(annotation));
                }
                Pattern::Recovered(identifier) => {
                    identifier.type_annotation = Some(Box::new(annotation));
                }
                Pattern::Unconverted(_) => {}
            }
            pattern
        });
        TsSignature::Index(Box::new(TsIndexSignature {
            parameters: vec![parameter],
            type_annotation: match index.type_annotation() {
                Ok(annotation) => self.convert_type_annotation(&annotation),
                Err(_) => self.make_missing_type_annotation(index.syntax(), 4),
            },
            readonly: index.readonly_token().is_some(),
            r#static: false,
            accessibility: None,
            span: self.span(index.syntax()),
        }))
    }

    /// A required type annotation that is missing: an empty annotation of
    /// the missing type's stand-in.
    fn make_missing_type_annotation(&self, parent: &JsSyntaxNode, slot: usize) -> TsTypeAnnotation {
        let type_annotation: TsType = self.missing(parent, slot);
        let span = get_type_span(&type_annotation);
        TsTypeAnnotation {
            type_annotation,
            span,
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
    pub(super) fn convert_return_type(
        &self,
        annotation: &TsReturnTypeAnnotation,
    ) -> TsTypeAnnotation {
        TsTypeAnnotation {
            type_annotation: self.convert_required(annotation.ty(), annotation.syntax(), 1, |ty| {
                self.convert_return_type_value(ty)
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

    /// A return type, which can be a type predicate.
    fn convert_return_type_value(&self, ty: &AnyTsReturnType) -> TsType {
        match ty {
            AnyTsReturnType::AnyTsType(ty) => self.convert_ts_type(ty),
            AnyTsReturnType::TsPredicateReturnType(predicate) => self.convert_predicate(predicate),
            AnyTsReturnType::TsAssertsReturnType(asserts) => self.convert_asserts(asserts),
        }
    }

    /// `a is T`.
    fn convert_predicate(&self, predicate: &TsPredicateReturnType) -> TsType {
        let node = predicate.syntax();
        self.convert_required(predicate.parameter_name(), node, 0, |name| {
            let ty = self.convert_required_type(predicate.ty(), node, 2);
            TsType::Predicate(Box::new(TsTypePredicate {
                parameter_name: self.convert_predicate_name(name),
                asserts: false,
                type_annotation: Some(make_bare_type_annotation(ty)),
                span: self.span(node),
            }))
        })
    }

    /// `asserts a` or `asserts a is T`.
    fn convert_asserts(&self, asserts: &TsAssertsReturnType) -> TsType {
        let node = asserts.syntax();
        self.convert_required(asserts.parameter_name(), node, 1, |name| {
            let type_annotation = asserts.predicate().map(|condition| {
                make_bare_type_annotation(self.convert_required_type(
                    condition.ty(),
                    condition.syntax(),
                    1,
                ))
            });
            TsType::Predicate(Box::new(TsTypePredicate {
                parameter_name: self.convert_predicate_name(name),
                asserts: true,
                type_annotation,
                span: self.span(node),
            }))
        })
    }

    fn convert_predicate_name(&self, name: &AnyTsTypePredicateParameterName) -> TsPredicateName {
        match name {
            AnyTsTypePredicateParameterName::JsReferenceIdentifier(identifier) => {
                match identifier.value_token() {
                    Ok(token) => {
                        TsPredicateName::Identifier(Box::new(self.make_identifier(&token)))
                    }
                    // A reference identifier always has its token.
                    Err(_) => TsPredicateName::This(Box::new(TsThisType {
                        span: self.span(identifier.syntax()),
                    })),
                }
            }
            AnyTsTypePredicateParameterName::TsThisType(this) => {
                TsPredicateName::This(Box::new(TsThisType {
                    span: self.span(this.syntax()),
                }))
            }
        }
    }

    /// `a as T`.
    pub(super) fn convert_as_expression(&self, expression: &js::TsAsExpression) -> Expression {
        let node = expression.syntax();
        Expression::TsAs(Box::new(TsAsExpression {
            expression: self.convert_required_expression(expression.expression(), node, 0),
            type_annotation: self.convert_required_type(expression.ty(), node, 2),
            span: self.span(node),
        }))
    }

    /// `f<T>` without a call. Without type arguments the whole expression
    /// is a stand-in.
    pub(super) fn convert_instantiation_expression(
        &self,
        expression: &js::TsInstantiationExpression,
    ) -> Expression {
        let node = expression.syntax();
        self.convert_required(expression.arguments(), node, 1, |arguments| {
            Expression::TsInstantiation(Box::new(TsInstantiationExpression {
                expression: self.convert_required_expression(expression.expression(), node, 0),
                type_arguments: self.convert_type_arguments(arguments),
                span: self.span(node),
            }))
        })
    }

    /// `a!`.
    pub(super) fn convert_non_null_expression(
        &self,
        expression: &TsNonNullAssertionExpression,
    ) -> Expression {
        let node = expression.syntax();
        Expression::TsNonNull(Box::new(TsNonNullExpression {
            expression: self.convert_required_expression(expression.expression(), node, 0),
            span: self.span(node),
        }))
    }

    /// `a satisfies T`.
    pub(super) fn convert_satisfies_expression(
        &self,
        expression: &js::TsSatisfiesExpression,
    ) -> Expression {
        let node = expression.syntax();
        Expression::TsSatisfies(Box::new(TsSatisfiesExpression {
            expression: self.convert_required_expression(expression.expression(), node, 0),
            type_annotation: self.convert_required_type(expression.ty(), node, 2),
            span: self.span(node),
        }))
    }

    /// `<T>a`.
    pub(super) fn convert_type_assertion_expression(
        &self,
        expression: &TsTypeAssertionExpression,
    ) -> Expression {
        let node = expression.syntax();
        Expression::TsTypeAssertion(Box::new(TsTypeAssertion {
            type_annotation: self.convert_required_type(expression.ty(), node, 1),
            expression: self.convert_required_expression(expression.expression(), node, 3),
            span: self.span(node),
        }))
    }
}

/// The annotation of a type predicate, which has no colon, so its span is
/// the type's.
fn make_bare_type_annotation(type_annotation: TsType) -> TsTypeAnnotation {
    let span = get_type_span(&type_annotation);
    TsTypeAnnotation {
        type_annotation,
        span,
    }
}

fn make_init_property(
    key: Expression,
    value: TsImportTypeOptionValue,
    span: Span,
) -> TsImportTypeOption {
    TsImportTypeOption {
        kind: Text::Owned("init".into()),
        key,
        value,
        method: false,
        shorthand: false,
        computed: false,
        optional: false,
        span,
    }
}

fn get_pattern_span(pattern: &Pattern) -> Span {
    match pattern {
        Pattern::Identifier(identifier) => identifier.span,
        Pattern::Recovered(identifier) => identifier.span,
        Pattern::Unconverted(unconverted) => unconverted.span,
    }
}

/// The span of a converted type.
fn get_type_span(ty: &TsType) -> Span {
    match ty {
        TsType::Any(node) => node.span,
        TsType::Unknown(node) => node.span,
        TsType::Number(node) => node.span,
        TsType::Object(node) => node.span,
        TsType::Boolean(node) => node.span,
        TsType::BigInt(node) => node.span,
        TsType::String(node) => node.span,
        TsType::Symbol(node) => node.span,
        TsType::Void(node) => node.span,
        TsType::Undefined(node) => node.span,
        TsType::Never(node) => node.span,
        TsType::Null(node) => node.span,
        TsType::This(node) => node.span,
        TsType::Reference(node) => node.span,
        TsType::Literal(node) => node.span,
        TsType::TemplateLiteral(node) => node.span,
        TsType::TypeLiteral(node) => node.span,
        TsType::Union(node) => node.span,
        TsType::Intersection(node) => node.span,
        TsType::Array(node) => node.span,
        TsType::Tuple(node) => node.span,
        TsType::NamedTupleMember(node) => node.span,
        TsType::Optional(node) => node.span,
        TsType::Rest(node) => node.span,
        TsType::Function(node) => node.span,
        TsType::Constructor(node) => node.span,
        TsType::Conditional(node) => node.span,
        TsType::Infer(node) => node.span,
        TsType::Mapped(node) => node.span,
        TsType::IndexedAccess(node) => node.span,
        TsType::Operator(node) => node.span,
        TsType::Query(node) => node.span,
        TsType::Import(node) => node.span,
        TsType::Predicate(node) => node.span,
        TsType::Parenthesized(node) => node.span,
        TsType::Recovered(node) => node.span,
        TsType::Unconverted(node) => node.span,
    }
}

#[cfg(test)]
mod tests {
    use crate::estree::convert::convert_file;
    use crate::estree::nodes::*;
    use crate::estree::values::{Span, Text};
    use crate::gjs::{parse_file, FileKind};

    fn get_text<'a>(source: &'a str, text: &'a Text) -> &'a str {
        match text {
            Text::Source(span) => &source[span.start as usize..span.end as usize],
            Text::Owned(text) => text,
        }
    }

    fn get_declarator(source: &str) -> VariableDeclarator {
        let mut program = convert_file(&parse_file(source, FileKind::Gts), source).program;
        match program.body.remove(0) {
            Statement::Declaration(Declaration::Variable(mut declaration)) => {
                declaration.declarations.remove(0)
            }
            other => panic!("expected a variable declaration, got {other:?}"),
        }
    }

    /// The type of `a` in `let a: <source>`.
    fn convert_type(source: &str) -> TsType {
        let declarator = get_declarator(source);
        let Pattern::Identifier(identifier) = declarator.id else {
            panic!("expected an identifier");
        };
        match identifier.type_annotation {
            Some(annotation) => annotation.type_annotation,
            None => panic!("expected a type annotation"),
        }
    }

    fn convert_init(source: &str) -> Expression {
        match get_declarator(source).init {
            Some(init) => init,
            None => panic!("expected an initializer"),
        }
    }

    fn get_reference_name<'a>(source: &'a str, ty: &'a TsType) -> &'a str {
        match ty {
            TsType::Reference(reference) => match &reference.type_name {
                TsTypeName::Identifier(identifier) => get_text(source, &identifier.name),
                other => panic!("expected an identifier, got {other:?}"),
            },
            other => panic!("expected a type reference, got {other:?}"),
        }
    }

    fn assert_missing_type(ty: &TsType, offset: usize) {
        let TsType::Recovered(recovered) = ty else {
            panic!("expected a recovered type, got {ty:?}");
        };
        assert_eq!(get_text("", &recovered.recovered), "missing");
        assert_eq!(recovered.span, Span::empty(offset));
    }

    #[test]
    fn converts_type_references_and_qualified_names() {
        let source = "let a: A.B<string, this>;";
        let TsType::Reference(reference) = convert_type(source) else {
            panic!("expected a type reference");
        };
        assert_eq!(reference.span, Span::new(7, 24));
        let TsTypeName::Qualified(name) = &reference.type_name else {
            panic!("expected a qualified name");
        };
        assert_eq!(name.span, Span::new(7, 10));
        assert!(matches!(&name.left, TsTypeName::Identifier(left) if left.span == Span::new(7, 8)));
        assert!(
            matches!(&name.right, Pattern::Identifier(right) if right.span == Span::new(9, 10))
        );
        let Some(arguments) = &reference.type_arguments else {
            panic!("expected type arguments");
        };
        assert!(matches!(
            &arguments.params[..],
            [TsType::String(string), TsType::This(_)] if string.span == Span::new(11, 17)
        ));
    }

    #[test]
    fn converts_literal_types() {
        let source = "let a: -1;";
        let TsType::Literal(literal) = convert_type(source) else {
            panic!("expected a literal type");
        };
        let TsLiteral::Negative(negative) = &literal.literal else {
            panic!("expected a negative number");
        };
        assert_eq!(negative.span, Span::new(7, 9));
        assert!(matches!(&negative.argument, Expression::Numeric(number) if number.value == 1.0));
        let source = "let a: 'b' | true | 2n | `c`;";
        let TsType::Union(union) = convert_type(source) else {
            panic!("expected a union");
        };
        let literals: Vec<&TsLiteral> = union
            .types
            .iter()
            .map(|ty| match ty {
                TsType::Literal(literal) => &literal.literal,
                other => panic!("expected a literal type, got {other:?}"),
            })
            .collect();
        assert!(matches!(
            &literals[..],
            [TsLiteral::String(_), TsLiteral::Boolean(boolean), TsLiteral::BigInt(_), TsLiteral::Template(template)]
                if boolean.value && template.quasis.len() == 1 && template.quasis[0].tail
        ));
    }

    #[test]
    fn converts_template_literal_types() {
        let source = "let a: `a${B}c\\n`;";
        let TsType::TemplateLiteral(template) = convert_type(source) else {
            panic!("expected a template literal type");
        };
        assert_eq!(template.types.len(), 1);
        let quasis: Vec<(&str, Option<&str>, bool, Span)> = template
            .quasis
            .iter()
            .map(|quasi| {
                (
                    get_text(source, &quasi.value.raw),
                    quasi
                        .value
                        .cooked
                        .as_ref()
                        .map(|text| get_text(source, text)),
                    quasi.tail,
                    quasi.span,
                )
            })
            .collect();
        // Each quasi takes in the delimiters on each side.
        assert_eq!(
            quasis,
            vec![
                ("a", Some("a"), false, Span::new(7, 11)),
                ("c\\n", Some("c\n"), true, Span::new(12, 17)),
            ]
        );
    }

    #[test]
    fn keeps_leading_operators_in_unions_and_intersections() {
        let source = "let a: | A | & B;";
        let TsType::Union(union) = convert_type(source) else {
            panic!("expected a union");
        };
        assert_eq!(union.span, Span::new(7, 16));
        assert!(matches!(
            &union.types[1],
            TsType::Intersection(intersection) if intersection.span == Span::new(13, 16) && intersection.types.len() == 1
        ));
    }

    #[test]
    fn converts_tuples() {
        let source = "let a: [b: B, c?: C, ...d: D[], E?, ...F];";
        let TsType::Tuple(tuple) = convert_type(source) else {
            panic!("expected a tuple");
        };
        let [first, second, third, fourth, fifth] = &tuple.element_types[..] else {
            panic!("expected five elements");
        };
        assert!(matches!(first, TsType::NamedTupleMember(member) if !member.optional));
        assert!(matches!(second, TsType::NamedTupleMember(member) if member.optional));
        // A named rest member is a rest type around a member that starts
        // at its name.
        let TsType::Rest(rest) = third else {
            panic!("expected a rest type");
        };
        assert_eq!(rest.span, Span::new(21, 30));
        assert!(matches!(
            &rest.type_annotation,
            TsType::NamedTupleMember(member) if member.span == Span::new(24, 30)
        ));
        assert!(matches!(fourth, TsType::Optional(optional) if optional.span == Span::new(32, 34)));
        assert!(matches!(fifth, TsType::Rest(_)));
    }

    #[test]
    fn starts_arrow_return_types_at_the_arrow() {
        let source = "let a: <T>(b) => asserts b is T;";
        let TsType::Function(function) = convert_type(source) else {
            panic!("expected a function type");
        };
        assert!(function.type_parameters.is_some());
        assert_eq!(function.params.len(), 1);
        assert_eq!(function.return_type.span, Span::new(14, 31));
        let TsType::Predicate(predicate) = &function.return_type.type_annotation else {
            panic!("expected a type predicate");
        };
        assert!(predicate.asserts);
        assert!(matches!(
            &predicate.parameter_name,
            TsPredicateName::Identifier(_)
        ));
        // The predicate's annotation has no colon.
        assert!(matches!(
            &predicate.type_annotation,
            Some(annotation) if annotation.span == Span::new(30, 31)
        ));
        let source = "let a: abstract new () => A;";
        let TsType::Constructor(constructor) = convert_type(source) else {
            panic!("expected a constructor type");
        };
        assert!(constructor.r#abstract);
        assert!(matches!(
            &constructor.return_type.type_annotation,
            TsType::Reference(_)
        ));
    }

    #[test]
    fn converts_conditional_and_infer_types() {
        let source = "let a: A extends infer B extends C ? B : never;";
        let TsType::Conditional(conditional) = convert_type(source) else {
            panic!("expected a conditional type");
        };
        let TsType::Infer(infer) = &conditional.extends_type else {
            panic!("expected an infer type");
        };
        assert_eq!(infer.span, Span::new(17, 34));
        assert_eq!(infer.type_parameter.span, Span::new(23, 34));
        assert!(infer.type_parameter.constraint.is_some());
        assert!(matches!(conditional.false_type, TsType::Never(_)));
    }

    #[test]
    fn converts_mapped_types() {
        let source = "let a: { -readonly [K in T as N]?: V };";
        let TsType::Mapped(mapped) = convert_type(source) else {
            panic!("expected a mapped type");
        };
        assert_eq!(get_text(source, &mapped.readonly), "-");
        assert_eq!(get_text(source, &mapped.optional), "true");
        assert_eq!(get_reference_name(source, &mapped.constraint), "T");
        assert!(mapped.name_type.is_some());
        assert!(mapped.type_annotation.is_some());
        let TsType::Mapped(mapped) = convert_type("let a: { [K in T] };") else {
            panic!("expected a mapped type");
        };
        assert_eq!(get_text("", &mapped.readonly), "");
        assert_eq!(get_text("", &mapped.optional), "");
        assert!(mapped.type_annotation.is_none());
    }

    #[test]
    fn converts_type_operators_and_queries() {
        let source = "let a: keyof typeof this.b<C>;";
        let TsType::Operator(operator) = convert_type(source) else {
            panic!("expected a type operator");
        };
        assert_eq!(get_text(source, &operator.operator), "keyof");
        let TsType::Query(query) = &operator.type_annotation else {
            panic!("expected a type query");
        };
        assert!(query.type_arguments.is_some());
        let TsQueryName::Name(TsTypeName::Qualified(name)) = &query.expr_name else {
            panic!("expected a qualified name");
        };
        // `this` in a query is a this expression.
        assert!(matches!(&name.left, TsTypeName::This(this) if this.span == Span::new(20, 24)));
    }

    #[test]
    fn converts_import_types() {
        let source = "let a: typeof import('b', { with: { 'c': 'd' } }).E<F>;";
        let TsType::Query(query) = convert_type(source) else {
            panic!("expected a type query");
        };
        assert_eq!(query.span, Span::new(7, 54));
        assert!(query.type_arguments.is_none());
        let TsQueryName::Import(import) = &query.expr_name else {
            panic!("expected an import type");
        };
        // The import type starts after `typeof`.
        assert_eq!(import.span, Span::new(14, 54));
        assert_eq!(get_text(source, &import.source.value), "b");
        assert!(matches!(&import.qualifier, Some(TsTypeName::Identifier(_))));
        assert!(import.type_arguments.is_some());
        let Some(options) = &import.options else {
            panic!("expected options");
        };
        assert_eq!(options.span, Span::new(26, 48));
        let [with] = &options.properties[..] else {
            panic!("expected one property");
        };
        assert_eq!(with.span, Span::new(28, 46));
        let TsImportTypeOptionValue::Object(attributes) = &with.value else {
            panic!("expected an object");
        };
        assert_eq!(attributes.span, Span::new(34, 46));
        assert!(matches!(
            &attributes.properties[..],
            [attribute] if matches!(attribute.key, Expression::String(_))
        ));
    }

    #[test]
    fn converts_object_type_members() {
        let source = "let a: { readonly b?: B; c?<T>(d): R; get e(): E; set e(v); (): F; new (): G; [k: string]: H, [l](): I };";
        let TsType::TypeLiteral(literal) = convert_type(source) else {
            panic!("expected an object type");
        };
        let [property, method, getter, setter, call, construct, index, computed] =
            &literal.members[..]
        else {
            panic!("expected eight members, got {:?}", literal.members);
        };
        let TsSignature::Property(property) = property else {
            panic!("expected a property signature");
        };
        assert!(property.readonly && property.optional && !property.computed);
        // Members take in their separator.
        assert_eq!(property.span, Span::new(9, 24));
        assert!(matches!(
            method,
            TsSignature::Method(method) if method.optional && method.type_parameters.is_some() && method.params.len() == 1 && method.return_type.is_some()
        ));
        assert!(matches!(
            getter,
            TsSignature::Method(getter) if get_text(source, &getter.kind) == "get" && getter.params.is_empty() && getter.return_type.is_some()
        ));
        assert!(matches!(
            setter,
            TsSignature::Method(setter) if get_text(source, &setter.kind) == "set" && setter.params.len() == 1
        ));
        assert!(matches!(call, TsSignature::Call(call) if call.return_type.is_some()));
        assert!(matches!(construct, TsSignature::Construct(_)));
        let TsSignature::Index(index) = index else {
            panic!("expected an index signature");
        };
        // The parameter's span takes in its type annotation.
        assert!(matches!(
            &index.parameters[..],
            [Pattern::Identifier(parameter)] if parameter.span == Span::new(79, 88) && parameter.type_annotation.is_some()
        ));
        assert!(matches!(computed, TsSignature::Method(method) if method.computed));
    }

    #[test]
    fn converts_ts_expressions() {
        let source = "let a = <A>b! as C satisfies D;";
        let Expression::TsSatisfies(satisfies) = convert_init(source) else {
            panic!("expected a satisfies expression");
        };
        assert_eq!(satisfies.span, Span::new(8, 30));
        let Expression::TsAs(as_expression) = &satisfies.expression else {
            panic!("expected an as expression");
        };
        let Expression::TsTypeAssertion(assertion) = &as_expression.expression else {
            panic!("expected a type assertion");
        };
        assert_eq!(get_reference_name(source, &assertion.type_annotation), "A");
        assert!(
            matches!(&assertion.expression, Expression::TsNonNull(non_null) if non_null.span == Span::new(11, 13))
        );
        let source = "let a = b<C>;";
        let Expression::TsInstantiation(instantiation) = convert_init(source) else {
            panic!("expected an instantiation expression");
        };
        assert_eq!(instantiation.type_arguments.span, Span::new(9, 12));
    }

    #[test]
    fn recovers_missing_types() {
        let TsType::Union(union) = convert_type("let a: A | ;") else {
            panic!("expected a union");
        };
        assert_missing_type(&union.types[1], 10);
        let TsType::Conditional(conditional) = convert_type("let a: T extends ? : ;") else {
            panic!("expected a conditional type");
        };
        assert_missing_type(&conditional.extends_type, 16);
        assert_missing_type(&conditional.false_type, 20);
        let TsType::Function(function) = convert_type("let a: (b) => ;") else {
            panic!("expected a function type");
        };
        assert_missing_type(&function.return_type.type_annotation, 13);
        assert_eq!(function.return_type.span, Span::new(11, 13));
        let Expression::TsAs(as_expression) = convert_init("let a = b as ;") else {
            panic!("expected an as expression");
        };
        assert_missing_type(&as_expression.type_annotation, 12);
        let Expression::TsTypeAssertion(assertion) = convert_init("let a = <>b;") else {
            panic!("expected a type assertion");
        };
        assert_missing_type(&assertion.type_annotation, 9);
        let TsType::TypeLiteral(literal) = convert_type("let a: { [k: string] };") else {
            panic!("expected an object type");
        };
        let TsSignature::Index(index) = &literal.members[0] else {
            panic!("expected an index signature");
        };
        assert_missing_type(&index.type_annotation.type_annotation, 20);
    }

    #[test]
    fn recovers_missing_names_and_parameters() {
        let TsType::Reference(reference) = convert_type("let a: A.;") else {
            panic!("expected a type reference");
        };
        let TsTypeName::Qualified(name) = &reference.type_name else {
            panic!("expected a qualified name");
        };
        assert!(matches!(&name.right, Pattern::Recovered(right) if right.span == Span::empty(9)));
        let TsType::Query(query) = convert_type("let a: typeof .b;") else {
            panic!("expected a type query");
        };
        let TsQueryName::Name(TsTypeName::Qualified(name)) = &query.expr_name else {
            panic!("expected a qualified name");
        };
        assert!(matches!(&name.left, TsTypeName::Recovered(left) if left.span == Span::empty(13)));
        let TsType::TypeLiteral(literal) = convert_type("let a: { [ ]: X; set b() };") else {
            panic!("expected an object type");
        };
        assert!(matches!(
            &literal.members[0],
            TsSignature::Property(property) if matches!(&property.key, Expression::Recovered(key) if key.span == Span::empty(10))
        ));
        assert!(matches!(
            &literal.members[1],
            TsSignature::Method(setter) if matches!(&setter.params[..], [Pattern::Recovered(parameter)] if parameter.span == Span::empty(23))
        ));
    }

    #[test]
    fn gives_a_stand_in_for_an_import_type_without_a_string() {
        let source = "let a: import(B);";
        let TsType::Recovered(recovered) = convert_type(source) else {
            panic!("expected a recovered type");
        };
        assert_eq!(get_text(source, &recovered.recovered), "bogus");
        assert_eq!(recovered.span, Span::new(7, 16));
        assert_missing_type(&convert_type("let a: import();"), 14);
    }
}
