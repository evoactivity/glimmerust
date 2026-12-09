//! Classes, class members, decorators and constructor parameters with
//! modifiers.

use biome_js_syntax::{
    AnyJsBinding, AnyJsClassMember, AnyJsClassMemberName, AnyJsDecorator, AnyJsExpression,
    AnyJsFormalParameter, AnyTsName, AnyTsPropertyAnnotation, AnyTsPropertySignatureAnnotation,
    JsBogusMember, JsClassDeclaration, JsClassExportDefaultDeclaration, JsClassExpression,
    JsClassMemberList, JsConstructorParameters, JsDecorator, JsDecoratorList, JsExtendsClause,
    JsFunctionBody, JsInitializerClause, JsLiteralMemberName, JsParameters,
    JsPrivateClassMemberName, JsSyntaxKind, JsSyntaxNode, JsSyntaxToken, TsImplementsClause,
    TsIndexSignatureClassMember, TsPropertyParameter, TsReferenceType, TsReturnTypeAnnotation,
    TsTypeList, TsTypeParameters,
};
use biome_rowan::{AstNode, AstNodeList, AstSeparatedList, NodeOrToken, SyntaxResult};

use super::expressions::PropertyKey;
use super::functions::{MethodParameters, MethodParts, MethodReturnType};
use super::Converter;
use crate::estree::nodes::*;
use crate::estree::values::{Span, Text};

/// The parts that every kind of class shares.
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

/// The modifiers and decorators before a class member or a constructor
/// parameter.
#[derive(Default)]
struct Modifiers {
    decorators: Vec<Decorator>,
    accessibility: Option<Text>,
    is_static: bool,
    is_abstract: bool,
    is_accessor: bool,
    is_override: bool,
    is_readonly: bool,
    is_declare: bool,
}

/// A method, getter, setter or constructor, before it becomes a
/// [ClassElement].
struct MethodMember {
    node: JsSyntaxNode,
    modifiers: Modifiers,
    key: PropertyKey,
    is_optional: bool,
    kind: &'static str,
    parts: MethodParts,
    is_rebuilt: bool,
}

/// A field, before it becomes a [ClassElement].
struct FieldMember {
    node: JsSyntaxNode,
    modifiers: Modifiers,
    key: PropertyKey,
    annotation: FieldAnnotation,
    value: Option<Expression>,
    is_rebuilt: bool,
}

/// The type annotation of a field, with its `?` or `!`.
#[derive(Default)]
struct FieldAnnotation {
    type_annotation: Option<TsTypeAnnotation>,
    is_optional: bool,
    is_definite: bool,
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

    pub(super) fn convert_class_expression(&self, class: &JsClassExpression) -> Expression {
        let class = self.convert_class(ClassParts {
            node: class.syntax().clone(),
            decorators: class.decorators(),
            abstract_token: None,
            id: class.id(),
            type_parameters: class.type_parameters(),
            extends_clause: class.extends_clause(),
            implements_clause: class.implements_clause(),
            l_curly_token: class.l_curly_token(),
            members: class.members(),
            r_curly_token: class.r_curly_token(),
        });
        Expression::Class(Box::new(ClassExpression {
            decorators: class.decorators,
            id: class.id,
            type_parameters: class.type_parameters,
            super_class: class.super_class,
            super_type_arguments: class.super_type_arguments,
            implements: class.implements,
            body: class.body,
            r#abstract: class.r#abstract,
            declare: class.declare,
            span: class.span,
        }))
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
            .map(|clause| {
                self.convert_heritage_list(&clause.types())
                    .into_iter()
                    .map(|item| TsClassImplements {
                        expression: item.name,
                        type_arguments: item.type_arguments,
                        span: item.span,
                    })
                    .collect()
            })
            .unwrap_or_default();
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
                span: self.get_braces_span(&parts.l_curly_token, &parts.r_curly_token, span),
            },
            r#abstract: parts.abstract_token.is_some(),
            declare: false,
            span,
        }
    }

    /// The span from `{` to `}` of a body that Biome has no node for. A
    /// missing brace gives the end of `outer`.
    pub(super) fn get_braces_span(
        &self,
        l_curly_token: &SyntaxResult<JsSyntaxToken>,
        r_curly_token: &SyntaxResult<JsSyntaxToken>,
        outer: Span,
    ) -> Span {
        Span {
            start: l_curly_token
                .as_ref()
                .map_or(outer.end, |token| self.token_span(token).start),
            end: r_curly_token
                .as_ref()
                .map_or(outer.end, |token| self.token_span(token).end),
        }
    }

    /// The items of `implements` or an interface's `extends`. An item that
    /// Biome could not parse is left out, as there is no stand-in for it.
    pub(super) fn convert_heritage_list(&self, list: &TsTypeList) -> Vec<HeritageItem> {
        list.iter()
            .filter_map(Result::ok)
            .map(|reference| self.convert_heritage_item(&reference))
            .collect()
    }

    fn convert_heritage_item(&self, reference: &TsReferenceType) -> HeritageItem {
        HeritageItem {
            name: match reference.name() {
                Ok(name) => self.convert_heritage_name(&name),
                Err(_) => TsHeritageName::Name(self.missing(reference.syntax(), 0)),
            },
            type_arguments: reference
                .type_arguments()
                .map(|arguments| self.convert_type_arguments(&arguments)),
            span: self.span(reference.syntax()),
        }
    }

    /// A type name such as `A.B`, as the member expression that oxc gives
    /// for it in `implements` and `extends`.
    fn convert_heritage_name(&self, name: &AnyTsName) -> TsHeritageName {
        match name {
            AnyTsName::JsReferenceIdentifier(identifier) => TsHeritageName::Name(
                self.convert_required(identifier.value_token(), identifier.syntax(), 0, |token| {
                    Expression::Identifier(Box::new(self.make_identifier(token)))
                }),
            ),
            AnyTsName::TsQualifiedName(name) => {
                let object = match name.left() {
                    Ok(left) => self.convert_heritage_name(&left),
                    Err(_) => TsHeritageName::Name(self.missing(name.syntax(), 0)),
                };
                let property = self.convert_required(name.right(), name.syntax(), 2, |right| {
                    self.convert_required(right.value_token(), right.syntax(), 0, |token| {
                        Expression::Identifier(Box::new(self.make_identifier(token)))
                    })
                });
                TsHeritageName::Member(Box::new(HeritageMemberExpression {
                    object,
                    property,
                    optional: false,
                    computed: false,
                    span: self.span(name.syntax()),
                }))
            }
        }
    }

    fn convert_class_members(&self, members: &JsClassMemberList) -> Vec<ClassElement> {
        let mut elements = Vec::new();
        for member in members.iter() {
            match &member {
                // ESTree has no node for a `;` between members.
                AnyJsClassMember::JsEmptyClassMember(_) => {}
                AnyJsClassMember::JsBogusMember(bogus) => match self.rebuild_bogus_member(bogus) {
                    Some(element) => elements.push(element),
                    None => self.push_bogus_class_members(bogus.syntax(), &mut elements),
                },
                member => elements.push(self.convert_class_member(member)),
            }
        }
        elements
    }

    fn convert_class_member(&self, member: &AnyJsClassMember) -> ClassElement {
        let node = member.syntax().clone();
        match member {
            AnyJsClassMember::JsMethodClassMember(method) => self.make_method(MethodMember {
                modifiers: self.convert_modifiers(method.modifiers().syntax()),
                key: self.convert_required_member_name(method.name(), &node, 3),
                is_optional: method.question_mark_token().is_some(),
                kind: "method",
                parts: MethodParts {
                    member: node.clone(),
                    async_token: method.async_token(),
                    star_token: method.star_token(),
                    type_parameters: method.type_parameters(),
                    parameters: MethodParameters::List(method.parameters()),
                    return_type: get_return_type(method.return_type_annotation()),
                    body: Some(method.body()),
                },
                node,
                is_rebuilt: false,
            }),
            AnyJsClassMember::TsMethodSignatureClassMember(method) => {
                self.make_method(MethodMember {
                    modifiers: self.convert_modifiers(method.modifiers().syntax()),
                    key: self.convert_required_member_name(method.name(), &node, 2),
                    is_optional: method.question_mark_token().is_some(),
                    kind: "method",
                    parts: MethodParts {
                        member: node.clone(),
                        async_token: method.async_token(),
                        star_token: None,
                        type_parameters: method.type_parameters(),
                        parameters: MethodParameters::List(method.parameters()),
                        return_type: get_return_type(method.return_type_annotation()),
                        body: None,
                    },
                    node,
                    is_rebuilt: false,
                })
            }
            AnyJsClassMember::JsConstructorClassMember(constructor) => {
                self.make_method(MethodMember {
                    modifiers: self.convert_modifiers(constructor.modifiers().syntax()),
                    key: self.convert_constructor_name(constructor.name(), &node, 1),
                    is_optional: false,
                    kind: "constructor",
                    parts: make_constructor_parts(
                        &node,
                        constructor.parameters(),
                        Some(constructor.body()),
                    ),
                    node,
                    is_rebuilt: false,
                })
            }
            AnyJsClassMember::TsConstructorSignatureClassMember(constructor) => {
                self.make_method(MethodMember {
                    modifiers: self.convert_modifiers(constructor.modifiers().syntax()),
                    key: self.convert_constructor_name(constructor.name(), &node, 1),
                    is_optional: false,
                    kind: "constructor",
                    parts: make_constructor_parts(&node, constructor.parameters(), None),
                    node,
                    is_rebuilt: false,
                })
            }
            AnyJsClassMember::JsGetterClassMember(getter) => self.make_method(MethodMember {
                modifiers: self.convert_modifiers(getter.modifiers().syntax()),
                key: self.convert_required_member_name(getter.name(), &node, 2),
                is_optional: false,
                kind: "get",
                parts: make_getter_parts(
                    &node,
                    getter.l_paren_token(),
                    getter.r_paren_token(),
                    getter.return_type(),
                    Some(getter.body()),
                ),
                node,
                is_rebuilt: false,
            }),
            AnyJsClassMember::TsGetterSignatureClassMember(getter) => {
                self.make_method(MethodMember {
                    modifiers: self.convert_modifiers(getter.modifiers().syntax()),
                    key: self.convert_required_member_name(getter.name(), &node, 2),
                    is_optional: false,
                    kind: "get",
                    parts: make_getter_parts(
                        &node,
                        getter.l_paren_token(),
                        getter.r_paren_token(),
                        getter.return_type(),
                        None,
                    ),
                    node,
                    is_rebuilt: false,
                })
            }
            AnyJsClassMember::JsSetterClassMember(setter) => self.make_method(MethodMember {
                modifiers: self.convert_modifiers(setter.modifiers().syntax()),
                key: self.convert_required_member_name(setter.name(), &node, 2),
                is_optional: false,
                kind: "set",
                parts: make_setter_parts(
                    &node,
                    setter.l_paren_token(),
                    setter.parameter(),
                    setter.r_paren_token(),
                    Some(setter.body()),
                ),
                node,
                is_rebuilt: false,
            }),
            AnyJsClassMember::TsSetterSignatureClassMember(setter) => {
                self.make_method(MethodMember {
                    modifiers: self.convert_modifiers(setter.modifiers().syntax()),
                    key: self.convert_required_member_name(setter.name(), &node, 2),
                    is_optional: false,
                    kind: "set",
                    parts: make_setter_parts(
                        &node,
                        setter.l_paren_token(),
                        setter.parameter(),
                        setter.r_paren_token(),
                        None,
                    ),
                    node,
                    is_rebuilt: false,
                })
            }
            AnyJsClassMember::JsPropertyClassMember(property) => self.make_field(FieldMember {
                modifiers: self.convert_modifiers(property.modifiers().syntax()),
                key: self.convert_required_member_name(property.name(), &node, 1),
                annotation: self.convert_property_annotation(property.property_annotation()),
                value: property
                    .value()
                    .map(|initializer| self.convert_initializer(&initializer)),
                node,
                is_rebuilt: false,
            }),
            AnyJsClassMember::TsPropertySignatureClassMember(property) => {
                let annotation = property.property_annotation().map(|annotation| match annotation {
                    AnyTsPropertySignatureAnnotation::TsTypeAnnotation(annotation) => {
                        AnyTsPropertyAnnotation::TsTypeAnnotation(annotation)
                    }
                    AnyTsPropertySignatureAnnotation::TsOptionalPropertyAnnotation(annotation) => {
                        AnyTsPropertyAnnotation::TsOptionalPropertyAnnotation(annotation)
                    }
                });
                self.make_field(FieldMember {
                    modifiers: self.convert_modifiers(property.modifiers().syntax()),
                    key: self.convert_required_member_name(property.name(), &node, 1),
                    annotation: self.convert_property_annotation(annotation),
                    value: None,
                    node,
                    is_rebuilt: false,
                })
            }
            AnyJsClassMember::TsInitializedPropertySignatureClassMember(property) => {
                self.make_field(FieldMember {
                    modifiers: self.convert_modifiers(property.modifiers().syntax()),
                    key: self.convert_required_member_name(property.name(), &node, 1),
                    annotation: FieldAnnotation {
                        is_optional: property.question_mark_token().is_some(),
                        ..FieldAnnotation::default()
                    },
                    value: Some(match property.value() {
                        Ok(initializer) => self.convert_initializer(&initializer),
                        Err(_) => self.missing(&node, 3),
                    }),
                    node,
                    is_rebuilt: false,
                })
            }
            AnyJsClassMember::TsIndexSignatureClassMember(signature) => {
                self.convert_index_signature(signature)
            }
            AnyJsClassMember::JsStaticInitializationBlockClassMember(block) => {
                ClassElement::StaticBlock(Box::new(StaticBlock {
                    body: self.convert_statements(&block.statements()),
                    span: self.span(&node),
                }))
            }
            AnyJsClassMember::JsGlimmerTemplate(template) => match self.convert_template(template)
            {
                Some(template) => ClassElement::GlimmerTemplate(template),
                None => ClassElement::Unconverted(self.unconverted(&node)),
            },
            AnyJsClassMember::JsBogusMember(bogus) => self.bogus(bogus.syntax()),
            // The member list leaves out empty members.
            AnyJsClassMember::JsEmptyClassMember(_)
            // Only in GritQL patterns.
            | AnyJsClassMember::JsMetavariable(_) => {
                ClassElement::Unconverted(self.unconverted(&node))
            }
        }
    }

    fn make_method(&self, member: MethodMember) -> ClassElement {
        let span = self.span(&member.node);
        let modifiers = member.modifiers;
        let method = MethodDefinition {
            decorators: modifiers.decorators,
            key: member.key.key,
            value: self.convert_method_function(member.parts),
            kind: Text::Owned(member.kind.into()),
            computed: member.key.computed,
            r#static: modifiers.is_static,
            r#override: modifiers.is_override,
            optional: member.is_optional,
            accessibility: modifiers.accessibility,
            recovered: get_rebuilt_marker(member.is_rebuilt),
            span,
        };
        if !modifiers.is_abstract {
            return ClassElement::Method(Box::new(method));
        }
        ClassElement::AbstractMethod(Box::new(TsAbstractMethodDefinition {
            decorators: method.decorators,
            key: method.key,
            value: method.value,
            kind: method.kind,
            computed: method.computed,
            r#static: method.r#static,
            r#override: method.r#override,
            optional: method.optional,
            accessibility: method.accessibility,
            recovered: method.recovered,
            span,
        }))
    }

    fn make_field(&self, member: FieldMember) -> ClassElement {
        let span = self.span(&member.node);
        let modifiers = member.modifiers;
        let annotation = member.annotation;
        let recovered = get_rebuilt_marker(member.is_rebuilt);
        if modifiers.is_accessor {
            let accessor = AccessorProperty {
                decorators: modifiers.decorators,
                key: member.key.key,
                type_annotation: annotation.type_annotation,
                value: member.value,
                computed: member.key.computed,
                r#static: modifiers.is_static,
                r#override: modifiers.is_override,
                definite: annotation.is_definite,
                accessibility: modifiers.accessibility,
                declare: modifiers.is_declare,
                optional: annotation.is_optional,
                readonly: modifiers.is_readonly,
                recovered,
                span,
            };
            if !modifiers.is_abstract {
                return ClassElement::Accessor(Box::new(accessor));
            }
            return ClassElement::AbstractAccessor(Box::new(TsAbstractAccessorProperty {
                decorators: accessor.decorators,
                key: accessor.key,
                type_annotation: accessor.type_annotation,
                value: accessor.value,
                computed: accessor.computed,
                r#static: accessor.r#static,
                r#override: accessor.r#override,
                definite: accessor.definite,
                accessibility: accessor.accessibility,
                declare: accessor.declare,
                optional: accessor.optional,
                readonly: accessor.readonly,
                recovered: accessor.recovered,
                span,
            }));
        }
        let property = PropertyDefinition {
            decorators: modifiers.decorators,
            key: member.key.key,
            type_annotation: annotation.type_annotation,
            value: member.value,
            computed: member.key.computed,
            r#static: modifiers.is_static,
            declare: modifiers.is_declare,
            r#override: modifiers.is_override,
            optional: annotation.is_optional,
            definite: annotation.is_definite,
            readonly: modifiers.is_readonly,
            accessibility: modifiers.accessibility,
            recovered,
            span,
        };
        if !modifiers.is_abstract {
            return ClassElement::Property(Box::new(property));
        }
        ClassElement::AbstractProperty(Box::new(TsAbstractPropertyDefinition {
            decorators: property.decorators,
            key: property.key,
            type_annotation: property.type_annotation,
            value: property.value,
            computed: property.computed,
            r#static: property.r#static,
            declare: property.declare,
            r#override: property.r#override,
            optional: property.optional,
            definite: property.definite,
            readonly: property.readonly,
            accessibility: property.accessibility,
            recovered: property.recovered,
            span,
        }))
    }

    /// The modifiers in any of Biome's modifier lists. They are read by
    /// kind, so that the list in a bogus member works too.
    fn convert_modifiers(&self, list: &JsSyntaxNode) -> Modifiers {
        let mut modifiers = Modifiers::default();
        for modifier in list.children() {
            match modifier.kind() {
                JsSyntaxKind::JS_DECORATOR => {
                    if let Some(decorator) = JsDecorator::cast(modifier) {
                        modifiers
                            .decorators
                            .push(self.convert_decorator(&decorator));
                    }
                }
                JsSyntaxKind::TS_ACCESSIBILITY_MODIFIER => {
                    modifiers.accessibility =
                        modifier.first_token().map(|token| self.token_text(&token));
                }
                JsSyntaxKind::JS_STATIC_MODIFIER => modifiers.is_static = true,
                JsSyntaxKind::TS_ABSTRACT_MODIFIER => modifiers.is_abstract = true,
                JsSyntaxKind::JS_ACCESSOR_MODIFIER => modifiers.is_accessor = true,
                JsSyntaxKind::TS_OVERRIDE_MODIFIER => modifiers.is_override = true,
                JsSyntaxKind::TS_READONLY_MODIFIER => modifiers.is_readonly = true,
                JsSyntaxKind::TS_DECLARE_MODIFIER => modifiers.is_declare = true,
                _ => {}
            }
        }
        modifiers
    }

    /// A member name, or a missing one's stand-in.
    fn convert_required_member_name(
        &self,
        name: SyntaxResult<AnyJsClassMemberName>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> PropertyKey {
        match name {
            Ok(name) => self.convert_class_member_name(&name),
            Err(_) => PropertyKey {
                key: self.missing(parent, slot),
                computed: false,
            },
        }
    }

    fn convert_constructor_name(
        &self,
        name: SyntaxResult<JsLiteralMemberName>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> PropertyKey {
        PropertyKey {
            key: self.convert_required(name, parent, slot, |name| {
                self.convert_literal_member_name(name)
            }),
            computed: false,
        }
    }

    /// The name of a class member, which can also be private, as in `#a`.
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
            AnyJsClassMemberName::JsPrivateClassMemberName(name) => PropertyKey {
                key: self.convert_private_member_name(name),
                computed: false,
            },
            // Only in GritQL patterns.
            AnyJsClassMemberName::JsMetavariable(_) => PropertyKey {
                key: Expression::Unconverted(self.unconverted(name.syntax())),
                computed: false,
            },
        }
    }

    fn convert_private_member_name(&self, name: &JsPrivateClassMemberName) -> Expression {
        self.convert_required(name.id_token(), name.syntax(), 1, |token| {
            Expression::ClassPrivateName(Box::new(ClassPrivateName {
                name: self.make_identifier(token).name,
                span: self.span(name.syntax()),
            }))
        })
    }

    fn convert_property_annotation(
        &self,
        annotation: Option<AnyTsPropertyAnnotation>,
    ) -> FieldAnnotation {
        match annotation {
            None => FieldAnnotation::default(),
            Some(AnyTsPropertyAnnotation::TsTypeAnnotation(annotation)) => FieldAnnotation {
                type_annotation: Some(self.convert_type_annotation(&annotation)),
                ..FieldAnnotation::default()
            },
            Some(AnyTsPropertyAnnotation::TsOptionalPropertyAnnotation(annotation)) => {
                FieldAnnotation {
                    type_annotation: annotation
                        .type_annotation()
                        .map(|annotation| self.convert_type_annotation(&annotation)),
                    is_optional: true,
                    is_definite: false,
                }
            }
            Some(AnyTsPropertyAnnotation::TsDefinitePropertyAnnotation(annotation)) => {
                FieldAnnotation {
                    type_annotation: Some(self.convert_required_type_annotation(
                        annotation.type_annotation(),
                        annotation.syntax(),
                        1,
                    )),
                    is_optional: false,
                    is_definite: true,
                }
            }
        }
    }

    /// A type annotation, or for a missing one an empty annotation whose
    /// type is the missing stand-in.
    fn convert_required_type_annotation(
        &self,
        annotation: SyntaxResult<biome_js_syntax::TsTypeAnnotation>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> TsTypeAnnotation {
        match annotation {
            Ok(annotation) => self.convert_type_annotation(&annotation),
            Err(_) => TsTypeAnnotation {
                type_annotation: self.missing(parent, slot),
                span: Span::empty(self.get_missing_offset(parent, slot)),
            },
        }
    }

    pub(super) fn convert_initializer(&self, initializer: &JsInitializerClause) -> Expression {
        self.convert_required_expression(initializer.expression(), initializer.syntax(), 1)
    }

    /// `[key: string]: T`. The parameter's span covers its annotation.
    fn convert_index_signature(&self, signature: &TsIndexSignatureClassMember) -> ClassElement {
        let node = signature.syntax();
        let modifiers = self.convert_modifiers(signature.modifiers().syntax());
        let parameter = self.convert_required(signature.parameter(), node, 2, |parameter| {
            let type_annotation = self.convert_required_type_annotation(
                parameter.type_annotation(),
                parameter.syntax(),
                1,
            );
            self.convert_required(parameter.binding(), parameter.syntax(), 0, |binding| {
                self.convert_required(binding.name_token(), binding.syntax(), 0, |token| {
                    let mut identifier = self.make_identifier(token);
                    identifier.span.end = identifier.span.end.max(type_annotation.span.end);
                    identifier.type_annotation = Some(Box::new(type_annotation));
                    Pattern::Identifier(Box::new(identifier))
                })
            })
        });
        ClassElement::IndexSignature(Box::new(TsClassIndexSignature {
            parameters: vec![parameter],
            type_annotation: self.convert_required_type_annotation(
                signature.type_annotation(),
                node,
                4,
            ),
            readonly: modifiers.is_readonly,
            r#static: modifiers.is_static,
            accessibility: None,
            span: self.span(node),
        }))
    }

    pub(super) fn convert_decorators(&self, decorators: &JsDecoratorList) -> Vec<Decorator> {
        decorators
            .iter()
            .map(|decorator| self.convert_decorator(&decorator))
            .collect()
    }

    fn convert_decorator(&self, decorator: &JsDecorator) -> Decorator {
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
    }

    /// A constructor parameter with a modifier, such as `private a`.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the functions family calls it for constructors")
    )]
    pub(super) fn convert_property_parameter(&self, parameter: &TsPropertyParameter) -> Pattern {
        let modifiers = self.convert_modifiers(parameter.modifiers().syntax());
        Pattern::ParameterProperty(Box::new(TsParameterProperty {
            accessibility: modifiers.accessibility,
            decorators: self.convert_decorators(&parameter.decorators()),
            r#override: modifiers.is_override,
            parameter: self.convert_required(
                parameter.formal_parameter(),
                parameter.syntax(),
                2,
                |parameter| self.convert_formal_parameter(parameter),
            ),
            readonly: modifiers.is_readonly,
            r#static: false,
            span: self.span(parameter.syntax()),
        }))
    }

    /// Rebuilds a member from the children of a bogus member, when they are
    /// the parts of one member. Biome gives a bogus member for TypeScript-only
    /// syntax in a gjs file, such as `private get a() {}`, and reports it,
    /// which is right. oxc's JavaScript parser accepts accessibility
    /// modifiers without an error and drops them. The rebuilt member matches
    /// oxc's apart from `recovered: "bogus"`, and Biome's error is kept.
    /// Gives `None` when the children do not form one member.
    fn rebuild_bogus_member(&self, bogus: &JsBogusMember) -> Option<ClassElement> {
        let node = bogus.syntax().clone();
        let parts = BogusMemberParts::read(&node)?;
        let modifier_list = parts.modifiers.clone()?;
        let modifiers = self.convert_modifiers(&modifier_list);
        match modifier_list.kind() {
            JsSyntaxKind::JS_PROPERTY_MODIFIER_LIST
            | JsSyntaxKind::TS_PROPERTY_SIGNATURE_MODIFIER_LIST => {
                if parts.has_method_parts() {
                    return None;
                }
                let key = self.convert_class_member_name(&parts.name?);
                Some(
                    self.make_field(FieldMember {
                        modifiers,
                        key,
                        annotation: self.convert_property_annotation(parts.property_annotation),
                        value: parts
                            .initializer
                            .map(|initializer| self.convert_initializer(&initializer)),
                        node,
                        is_rebuilt: true,
                    }),
                )
            }
            JsSyntaxKind::JS_METHOD_MODIFIER_LIST
            | JsSyntaxKind::TS_METHOD_SIGNATURE_MODIFIER_LIST => {
                if parts.initializer.is_some() || parts.property_annotation.is_some() {
                    return None;
                }
                let key = self.convert_class_member_name(&parts.name?);
                let body = parts.body.map(Ok);
                let (kind, method_parts) = if parts.get_token.is_some() {
                    if parts.set_token.is_some()
                        || parts.parameters.is_some()
                        || parts.setter_parameter.is_some()
                    {
                        return None;
                    }
                    let parts = make_getter_parts(
                        &node,
                        Ok(parts.l_paren_token?),
                        Ok(parts.r_paren_token?),
                        parts.getter_return_type,
                        body,
                    );
                    ("get", parts)
                } else if parts.set_token.is_some() {
                    if parts.parameters.is_some() {
                        return None;
                    }
                    let parts = make_setter_parts(
                        &node,
                        Ok(parts.l_paren_token?),
                        Ok(parts.setter_parameter?),
                        Ok(parts.r_paren_token?),
                        body,
                    );
                    ("set", parts)
                } else {
                    if parts.l_paren_token.is_some() || parts.getter_return_type.is_some() {
                        return None;
                    }
                    let parts = MethodParts {
                        member: node.clone(),
                        async_token: parts.async_token,
                        star_token: parts.star_token,
                        type_parameters: parts.type_parameters,
                        parameters: MethodParameters::List(Ok(parts.parameters?)),
                        return_type: get_return_type(parts.return_type),
                        body,
                    };
                    ("method", parts)
                };
                Some(self.make_method(MethodMember {
                    modifiers,
                    key,
                    is_optional: parts.question_mark_token.is_some(),
                    kind,
                    parts: method_parts,
                    node,
                    is_rebuilt: true,
                }))
            }
            _ => None,
        }
    }
}

/// An item of `implements` or an interface's `extends`.
pub(super) struct HeritageItem {
    pub name: TsHeritageName,
    pub type_arguments: Option<TsTypeParameterInstantiation>,
    pub span: Span,
}

/// The children of a bogus member, sorted by what they are. Each kind of
/// child can be there once.
#[derive(Default)]
struct BogusMemberParts {
    modifiers: Option<JsSyntaxNode>,
    async_token: Option<JsSyntaxToken>,
    star_token: Option<JsSyntaxToken>,
    get_token: Option<JsSyntaxToken>,
    set_token: Option<JsSyntaxToken>,
    name: Option<AnyJsClassMemberName>,
    question_mark_token: Option<JsSyntaxToken>,
    type_parameters: Option<TsTypeParameters>,
    parameters: Option<JsParameters>,
    l_paren_token: Option<JsSyntaxToken>,
    setter_parameter: Option<AnyJsFormalParameter>,
    r_paren_token: Option<JsSyntaxToken>,
    return_type: Option<TsReturnTypeAnnotation>,
    getter_return_type: Option<biome_js_syntax::TsTypeAnnotation>,
    property_annotation: Option<AnyTsPropertyAnnotation>,
    initializer: Option<JsInitializerClause>,
    body: Option<JsFunctionBody>,
}

/// Puts `value` in `slot`, or gives `None` when the slot is taken.
fn fill<T>(slot: &mut Option<T>, value: T) -> Option<()> {
    if slot.is_some() {
        return None;
    }
    *slot = Some(value);
    Some(())
}

impl BogusMemberParts {
    /// Sorts the children, or gives `None` for a child that has no place in
    /// a member, such as another bogus node.
    fn read(node: &JsSyntaxNode) -> Option<BogusMemberParts> {
        let mut parts = BogusMemberParts::default();
        for (index, element) in node.children_with_tokens().enumerate() {
            match element {
                NodeOrToken::Node(child) => match child.kind() {
                    JsSyntaxKind::JS_METHOD_MODIFIER_LIST
                    | JsSyntaxKind::JS_PROPERTY_MODIFIER_LIST
                    | JsSyntaxKind::TS_METHOD_SIGNATURE_MODIFIER_LIST
                    | JsSyntaxKind::TS_PROPERTY_SIGNATURE_MODIFIER_LIST
                        if index == 0 =>
                    {
                        parts.modifiers = Some(child)
                    }
                    JsSyntaxKind::TS_TYPE_PARAMETERS => {
                        fill(&mut parts.type_parameters, TsTypeParameters::cast(child)?)?
                    }
                    JsSyntaxKind::JS_PARAMETERS => {
                        fill(&mut parts.parameters, JsParameters::cast(child)?)?
                    }
                    JsSyntaxKind::TS_RETURN_TYPE_ANNOTATION => {
                        fill(&mut parts.return_type, TsReturnTypeAnnotation::cast(child)?)?
                    }
                    // A plain annotation is a getter's return type or a
                    // field's type.
                    JsSyntaxKind::TS_TYPE_ANNOTATION if parts.get_token.is_some() => fill(
                        &mut parts.getter_return_type,
                        biome_js_syntax::TsTypeAnnotation::cast(child)?,
                    )?,
                    JsSyntaxKind::TS_TYPE_ANNOTATION
                    | JsSyntaxKind::TS_OPTIONAL_PROPERTY_ANNOTATION
                    | JsSyntaxKind::TS_DEFINITE_PROPERTY_ANNOTATION => fill(
                        &mut parts.property_annotation,
                        AnyTsPropertyAnnotation::cast(child)?,
                    )?,
                    JsSyntaxKind::JS_INITIALIZER_CLAUSE => {
                        fill(&mut parts.initializer, JsInitializerClause::cast(child)?)?
                    }
                    JsSyntaxKind::JS_FUNCTION_BODY => {
                        fill(&mut parts.body, JsFunctionBody::cast(child)?)?
                    }
                    JsSyntaxKind::JS_LITERAL_MEMBER_NAME
                    | JsSyntaxKind::JS_COMPUTED_MEMBER_NAME
                    | JsSyntaxKind::JS_PRIVATE_CLASS_MEMBER_NAME => {
                        fill(&mut parts.name, AnyJsClassMemberName::cast(child)?)?
                    }
                    // A setter's parameter comes after its `(`.
                    _ if parts.set_token.is_some() && parts.l_paren_token.is_some() => fill(
                        &mut parts.setter_parameter,
                        AnyJsFormalParameter::cast(child)?,
                    )?,
                    _ => return None,
                },
                NodeOrToken::Token(token) => {
                    let slot = match token.kind() {
                        // A setter's `,` and a member's `;` change nothing.
                        JsSyntaxKind::COMMA | JsSyntaxKind::SEMICOLON => continue,
                        JsSyntaxKind::ASYNC_KW => &mut parts.async_token,
                        JsSyntaxKind::STAR => &mut parts.star_token,
                        JsSyntaxKind::GET_KW => &mut parts.get_token,
                        JsSyntaxKind::SET_KW => &mut parts.set_token,
                        JsSyntaxKind::QUESTION => &mut parts.question_mark_token,
                        JsSyntaxKind::L_PAREN => &mut parts.l_paren_token,
                        JsSyntaxKind::R_PAREN => &mut parts.r_paren_token,
                        _ => return None,
                    };
                    fill(slot, token)?;
                }
            }
        }
        Some(parts)
    }

    /// Whether any child belongs only to a method.
    fn has_method_parts(&self) -> bool {
        self.async_token.is_some()
            || self.star_token.is_some()
            || self.get_token.is_some()
            || self.set_token.is_some()
            || self.question_mark_token.is_some()
            || self.type_parameters.is_some()
            || self.parameters.is_some()
            || self.l_paren_token.is_some()
            || self.return_type.is_some()
            || self.body.is_some()
    }
}

fn get_rebuilt_marker(is_rebuilt: bool) -> Option<Text> {
    is_rebuilt.then(|| Text::Owned("bogus".into()))
}

fn get_return_type(annotation: Option<TsReturnTypeAnnotation>) -> MethodReturnType {
    match annotation {
        Some(annotation) => MethodReturnType::Return(annotation),
        None => MethodReturnType::None,
    }
}

fn make_constructor_parts(
    node: &JsSyntaxNode,
    parameters: SyntaxResult<JsConstructorParameters>,
    body: Option<SyntaxResult<JsFunctionBody>>,
) -> MethodParts {
    MethodParts {
        member: node.clone(),
        async_token: None,
        star_token: None,
        type_parameters: None,
        parameters: MethodParameters::Constructor(parameters),
        return_type: MethodReturnType::None,
        body,
    }
}

fn make_getter_parts(
    node: &JsSyntaxNode,
    l_paren_token: SyntaxResult<JsSyntaxToken>,
    r_paren_token: SyntaxResult<JsSyntaxToken>,
    return_type: Option<biome_js_syntax::TsTypeAnnotation>,
    body: Option<SyntaxResult<JsFunctionBody>>,
) -> MethodParts {
    MethodParts {
        member: node.clone(),
        async_token: None,
        star_token: None,
        type_parameters: None,
        parameters: MethodParameters::Getter {
            l_paren_token,
            r_paren_token,
        },
        return_type: match return_type {
            Some(annotation) => MethodReturnType::Getter(annotation),
            None => MethodReturnType::None,
        },
        body,
    }
}

fn make_setter_parts(
    node: &JsSyntaxNode,
    l_paren_token: SyntaxResult<JsSyntaxToken>,
    parameter: SyntaxResult<AnyJsFormalParameter>,
    r_paren_token: SyntaxResult<JsSyntaxToken>,
    body: Option<SyntaxResult<JsFunctionBody>>,
) -> MethodParts {
    MethodParts {
        member: node.clone(),
        async_token: None,
        star_token: None,
        type_parameters: None,
        parameters: MethodParameters::Setter {
            l_paren_token,
            parameter,
            r_paren_token,
        },
        return_type: MethodReturnType::None,
        body,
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

#[cfg(test)]
mod tests {
    use biome_js_syntax::TsPropertyParameter;
    use biome_rowan::AstNode;

    use super::super::{convert_file, Converter};
    use crate::estree::nodes::*;
    use crate::estree::values::{Span, Text};
    use crate::gjs::{parse_file, FileKind};

    fn convert(source: &str, kind: FileKind) -> Program {
        convert_file(&parse_file(source, kind), source).program
    }

    fn get_text<'a>(source: &'a str, text: &'a Text) -> &'a str {
        match text {
            Text::Source(span) => &source[span.start as usize..span.end as usize],
            Text::Owned(text) => text,
        }
    }

    fn get_members(program: &Program) -> &[ClassElement] {
        match &program.body[0] {
            Statement::Declaration(Declaration::Class(class)) => &class.body.body,
            other => panic!("expected a class, got {other:?}"),
        }
    }

    fn get_method(element: &ClassElement) -> &MethodDefinition {
        match element {
            ClassElement::Method(method) => method,
            other => panic!("expected a method, got {other:?}"),
        }
    }

    fn get_property(element: &ClassElement) -> &PropertyDefinition {
        match element {
            ClassElement::Property(property) => property,
            other => panic!("expected a property, got {other:?}"),
        }
    }

    #[test]
    fn converts_methods() {
        let source = "class A { @action static m() {} get #g() {} set s(v) {} constructor() {} async *[k]() {} }";
        let program = convert(source, FileKind::Gjs);
        let members = get_members(&program);
        let kinds: Vec<&str> = members
            .iter()
            .map(|member| get_text(source, &get_method(member).kind))
            .collect();
        assert_eq!(kinds, vec!["method", "get", "set", "constructor", "method"]);
        let method = get_method(&members[0]);
        assert!(method.r#static);
        assert_eq!(method.decorators.len(), 1);
        assert_eq!(method.span, Span::new(10, 31));
        let Expression::ClassPrivateName(name) = &get_method(&members[1]).key else {
            panic!("expected a private name");
        };
        assert_eq!(get_text(source, &name.name), "g");
        assert_eq!(name.span, Span::new(36, 38));
        assert!(get_method(&members[4]).computed);
        // The functions family converts the values.
        assert!(matches!(method.value, Expression::Unconverted(_)));
        assert!(method.recovered.is_none());
    }

    #[test]
    fn converts_typescript_methods() {
        let source = "abstract class A { protected abstract m?(): void; override n() {} }";
        let program = convert(source, FileKind::Gts);
        let members = get_members(&program);
        let ClassElement::AbstractMethod(method) = &members[0] else {
            panic!("expected an abstract method, got {:?}", members[0]);
        };
        assert!(method.optional);
        assert_eq!(
            method
                .accessibility
                .as_ref()
                .map(|text| get_text(source, text)),
            Some("protected")
        );
        assert_eq!(method.span, Span::new(19, 49));
        assert!(get_method(&members[1]).r#override);
    }

    #[test]
    fn converts_fields() {
        let source = "abstract class A { private static readonly a?: number = 1; declare b: string; c!: T; #d; accessor e = 1; abstract f: number; abstract accessor g: number; }";
        let program = convert(source, FileKind::Gts);
        let members = get_members(&program);
        let field = get_property(&members[0]);
        assert!(field.r#static && field.readonly && field.optional);
        assert!(matches!(field.value, Some(Expression::Numeric(_))));
        let Some(annotation) = &field.type_annotation else {
            panic!("expected a type annotation");
        };
        // The annotation starts at its colon, after the `?`.
        assert_eq!(annotation.span, Span::new(45, 53));
        assert_eq!(field.span, Span::new(19, 58));
        assert!(get_property(&members[1]).declare);
        assert!(get_property(&members[2]).definite);
        assert!(matches!(
            get_property(&members[3]).key,
            Expression::ClassPrivateName(_)
        ));
        assert!(matches!(&members[4], ClassElement::Accessor(_)));
        assert!(matches!(&members[5], ClassElement::AbstractProperty(_)));
        assert!(matches!(&members[6], ClassElement::AbstractAccessor(_)));
    }

    #[test]
    fn converts_static_blocks_and_index_signatures() {
        let source = "class A { static { a; } static readonly [k: string]: T; }";
        let program = convert(source, FileKind::Gts);
        let members = get_members(&program);
        let ClassElement::StaticBlock(block) = &members[0] else {
            panic!("expected a static block");
        };
        assert_eq!(block.body.len(), 1);
        assert_eq!(block.span, Span::new(10, 23));
        let ClassElement::IndexSignature(signature) = &members[1] else {
            panic!("expected an index signature");
        };
        assert!(signature.r#static && signature.readonly);
        assert_eq!(signature.span, Span::new(24, 55));
        let [Pattern::Identifier(parameter)] = &signature.parameters[..] else {
            panic!("expected one parameter");
        };
        // The parameter's span covers its annotation.
        assert_eq!(parameter.span, Span::new(41, 50));
        assert!(parameter.type_annotation.is_some());
    }

    #[test]
    fn converts_implements_and_class_expressions() {
        let source = "let A = class B<T> implements C, D.E<F> {};";
        let program = convert(source, FileKind::Gts);
        let Statement::Declaration(Declaration::Variable(declaration)) = &program.body[0] else {
            panic!("expected a variable declaration");
        };
        let Some(Expression::Class(class)) = &declaration.declarations[0].init else {
            panic!("expected a class expression");
        };
        assert!(class.type_parameters.is_some());
        assert_eq!(class.span, Span::new(8, 42));
        assert!(matches!(
            &class.implements[0].expression,
            TsHeritageName::Name(Expression::Identifier(_))
        ));
        let implements = &class.implements[1];
        assert_eq!(implements.span, Span::new(33, 39));
        assert!(implements.type_arguments.is_some());
        let TsHeritageName::Member(member) = &implements.expression else {
            panic!("expected a member expression");
        };
        assert_eq!(member.span, Span::new(33, 36));
        assert!(matches!(
            member.object,
            TsHeritageName::Name(Expression::Identifier(_))
        ));
    }

    #[test]
    fn converts_parameter_properties() {
        let source = "class A { constructor(@d private readonly a: T, override b) {} }";
        let file = parse_file(source, FileKind::Gts);
        let converter = Converter {
            file: &file,
            source,
            is_ts: true,
        };
        let parameters: Vec<TsParameterProperty> = file
            .root
            .syntax()
            .descendants()
            .filter_map(TsPropertyParameter::cast)
            .map(
                |parameter| match converter.convert_property_parameter(&parameter) {
                    Pattern::ParameterProperty(parameter) => *parameter,
                    other => panic!("expected a parameter property, got {other:?}"),
                },
            )
            .collect();
        assert_eq!(parameters.len(), 2);
        assert_eq!(parameters[0].decorators.len(), 1);
        assert!(parameters[0].readonly);
        assert_eq!(
            parameters[0]
                .accessibility
                .as_ref()
                .map(|text| get_text(source, text)),
            Some("private")
        );
        assert_eq!(parameters[0].span, Span::new(22, 46));
        assert!(parameters[1].r#override);
    }

    #[test]
    fn rebuilds_bogus_members_from_their_children() {
        // TypeScript-only modifiers in a gjs file give bogus members.
        let source =
            "class A { private get a() { return 1 } private b = 1; public static async c() {} }";
        let program = convert(source, FileKind::Gjs);
        let members = get_members(&program);
        assert_eq!(members.len(), 3);
        let getter = get_method(&members[0]);
        assert_eq!(get_text(source, &getter.kind), "get");
        assert_eq!(
            getter.recovered.as_ref().map(|text| get_text(source, text)),
            Some("bogus")
        );
        assert_eq!(getter.span, Span::new(10, 38));
        let field = get_property(&members[1]);
        assert!(field.value.is_some());
        assert!(field.recovered.is_some());
        let method = get_method(&members[2]);
        assert!(method.r#static);
        assert_eq!(get_text(source, &method.kind), "method");
    }

    #[test]
    fn gives_other_bogus_members_the_stand_in() {
        let source = "class A { ) }";
        let program = convert(source, FileKind::Gjs);
        let [ClassElement::Recovered(member)] = get_members(&program) else {
            panic!("expected a recovered member");
        };
        assert_eq!(get_text(source, &member.recovered), "bogus");
        assert_eq!(member.span, Span::new(10, 11));
    }

    #[test]
    fn recovers_missing_parts_of_members() {
        let source = "class A { a = ; [k: string]; b!: ; }";
        let program = convert(source, FileKind::Gts);
        let members = get_members(&program);
        let Some(Expression::Recovered(value)) = &get_property(&members[0]).value else {
            panic!("expected a recovered value");
        };
        assert_eq!(get_text(source, &value.recovered), "missing");
        assert_eq!(value.span, Span::empty(13));
        let ClassElement::IndexSignature(signature) = &members[1] else {
            panic!("expected an index signature, got {:?}", members[1]);
        };
        assert_eq!(signature.type_annotation.span, Span::empty(27));
        assert!(matches!(
            signature.type_annotation.type_annotation,
            TsType::Recovered(_)
        ));
        let Some(annotation) = &get_property(&members[2]).type_annotation else {
            panic!("expected a type annotation");
        };
        assert!(matches!(annotation.type_annotation, TsType::Recovered(_)));
    }
}
