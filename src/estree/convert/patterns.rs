//! Binding patterns and assignment targets.

use biome_js_syntax::{
    AnyJsArrayAssignmentPatternElement, AnyJsArrayBindingPatternElement, AnyJsAssignment,
    AnyJsAssignmentPattern, AnyJsBinding, AnyJsBindingPattern, AnyJsName,
    AnyJsObjectAssignmentPatternMember, AnyJsObjectBindingPatternMember, AnyJsObjectMemberName,
    JsArrayAssignmentPattern, JsArrayBindingPattern, JsInitializerClause,
    JsObjectAssignmentPattern, JsObjectBindingPattern, JsSyntaxNode,
};
use biome_rowan::{AstNode, AstSeparatedList, SyntaxResult};

use super::recovery::{RecoverSlot, Recovery};
use super::Converter;
use crate::estree::nodes::*;
use crate::estree::values::{Span, Text};

impl Converter<'_> {
    pub(super) fn convert_binding_pattern(&self, pattern: &AnyJsBindingPattern) -> Pattern {
        match pattern {
            AnyJsBindingPattern::AnyJsBinding(binding) => self.convert_any_binding(binding),
            AnyJsBindingPattern::JsArrayBindingPattern(pattern) => {
                Pattern::Array(Box::new(self.convert_array_binding_pattern(pattern)))
            }
            AnyJsBindingPattern::JsObjectBindingPattern(pattern) => {
                Pattern::Object(Box::new(self.convert_object_binding_pattern(pattern)))
            }
        }
    }

    /// A binding as a pattern: an identifier, or a stand-in.
    pub(super) fn convert_any_binding(&self, binding: &AnyJsBinding) -> Pattern {
        match binding {
            AnyJsBinding::JsIdentifierBinding(identifier) => {
                self.convert_required(identifier.name_token(), identifier.syntax(), 0, |token| {
                    Pattern::Identifier(Box::new(self.make_identifier(token)))
                })
            }
            AnyJsBinding::JsBogusBinding(bogus) => self.bogus(bogus.syntax()),
            // Only in GritQL patterns.
            AnyJsBinding::JsMetavariable(_) => {
                Pattern::Unconverted(self.unconverted(binding.syntax()))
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

    fn convert_array_binding_pattern(&self, pattern: &JsArrayBindingPattern) -> ArrayPattern {
        let list = pattern.elements();
        let elements = list
            .iter()
            .enumerate()
            .map(|(index, element)| match element {
                Ok(AnyJsArrayBindingPatternElement::JsArrayHole(_)) => None,
                Ok(AnyJsArrayBindingPatternElement::JsArrayBindingPatternElement(element)) => {
                    let target =
                        self.convert_required(element.pattern(), element.syntax(), 0, |pattern| {
                            self.convert_binding_pattern(pattern)
                        });
                    Some(self.add_binding_default(target, element.init(), element.syntax()))
                }
                Ok(AnyJsArrayBindingPatternElement::JsArrayBindingPatternRestElement(rest)) => {
                    let argument =
                        self.convert_required(rest.pattern(), rest.syntax(), 1, |pattern| {
                            self.convert_binding_pattern(pattern)
                        });
                    Some(Pattern::Rest(Box::new(make_rest_element(
                        argument,
                        self.span(rest.syntax()),
                    ))))
                }
                Err(_) => Some(self.missing(list.syntax(), 2 * index)),
            })
            .collect();
        ArrayPattern {
            decorators: Vec::new(),
            elements,
            optional: false,
            type_annotation: None,
            span: self.span(pattern.syntax()),
        }
    }

    fn convert_object_binding_pattern(&self, pattern: &JsObjectBindingPattern) -> ObjectPattern {
        let list = pattern.properties();
        let properties = list
            .iter()
            .enumerate()
            .map(|(index, member)| match member {
                Ok(member) => self.convert_object_binding_member(&member),
                Err(_) => self.missing(list.syntax(), 2 * index),
            })
            .collect();
        ObjectPattern {
            decorators: Vec::new(),
            properties,
            optional: false,
            type_annotation: None,
            span: self.span(pattern.syntax()),
        }
    }

    fn convert_object_binding_member(
        &self,
        member: &AnyJsObjectBindingPatternMember,
    ) -> BindingPatternMember {
        match member {
            AnyJsObjectBindingPatternMember::JsObjectBindingPatternProperty(property) => {
                let (key, computed) =
                    self.convert_pattern_key(property.member(), property.syntax());
                let value =
                    self.convert_required(property.pattern(), property.syntax(), 2, |pattern| {
                        self.convert_binding_pattern(pattern)
                    });
                let value = self.add_binding_default(value, property.init(), property.syntax());
                BindingPatternMember::Property(Box::new(BindingProperty {
                    kind: Text::Owned("init".into()),
                    key,
                    value,
                    method: false,
                    shorthand: false,
                    computed,
                    optional: false,
                    span: self.span(property.syntax()),
                }))
            }
            AnyJsObjectBindingPatternMember::JsObjectBindingPatternShorthandProperty(property) => {
                let value =
                    self.convert_required(property.identifier(), property.syntax(), 0, |binding| {
                        self.convert_any_binding(binding)
                    });
                // The key is the same identifier, or the same stand-in.
                let key = match &value {
                    Pattern::Identifier(identifier) => Expression::Identifier(identifier.clone()),
                    Pattern::Recovered(identifier) => Expression::Recovered(identifier.clone()),
                    _ => Expression::Unconverted(self.unconverted(property.syntax())),
                };
                let value = self.add_binding_default(value, property.init(), property.syntax());
                BindingPatternMember::Property(Box::new(BindingProperty {
                    kind: Text::Owned("init".into()),
                    key,
                    value,
                    method: false,
                    shorthand: true,
                    computed: false,
                    optional: false,
                    span: self.span(property.syntax()),
                }))
            }
            AnyJsObjectBindingPatternMember::JsObjectBindingPatternRest(rest) => {
                let argument = self.convert_required(rest.binding(), rest.syntax(), 1, |binding| {
                    self.convert_any_binding(binding)
                });
                BindingPatternMember::Rest(Box::new(make_rest_element(
                    argument,
                    self.span(rest.syntax()),
                )))
            }
            AnyJsObjectBindingPatternMember::JsBogusBinding(bogus) => self.bogus(bogus.syntax()),
            // Only in GritQL patterns.
            AnyJsObjectBindingPatternMember::JsMetavariable(_) => {
                BindingPatternMember::Unconverted(self.unconverted(member.syntax()))
            }
        }
    }

    /// Wraps a pattern in an `AssignmentPattern` when it has a default. The
    /// wrapper's span runs from the pattern to the end of `node`.
    fn add_binding_default(
        &self,
        pattern: Pattern,
        init: Option<JsInitializerClause>,
        node: &JsSyntaxNode,
    ) -> Pattern {
        let Some(init) = init else {
            return pattern;
        };
        let node_span = self.span(node);
        let start = get_pattern_span(&pattern).map_or(node_span.start, |span| span.start);
        Pattern::Assignment(Box::new(AssignmentPattern {
            decorators: Vec::new(),
            left: pattern,
            right: self.convert_required_expression(init.expression(), init.syntax(), 1),
            optional: false,
            type_annotation: None,
            span: Span {
                start,
                end: node_span.end,
            },
        }))
    }

    /// The key of a property in an object pattern, and whether it is
    /// computed. The name is slot 0 of the property.
    fn convert_pattern_key(
        &self,
        name: SyntaxResult<AnyJsObjectMemberName>,
        property: &JsSyntaxNode,
    ) -> (Expression, bool) {
        match name {
            Ok(name) => {
                let key = self.convert_object_member_name(&name);
                (key.key, key.computed)
            }
            Err(_) => (self.missing(property, 0), false),
        }
    }

    /// The left side of an assignment, or of `for (x in y)` and
    /// `for (x of y)`.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the expressions and statements families call it")
    )]
    pub(super) fn convert_assignment_pattern(
        &self,
        pattern: &AnyJsAssignmentPattern,
    ) -> AssignmentTarget {
        match pattern {
            AnyJsAssignmentPattern::AnyJsAssignment(assignment) => {
                self.convert_assignment(assignment)
            }
            AnyJsAssignmentPattern::JsArrayAssignmentPattern(pattern) => {
                AssignmentTarget::Array(Box::new(self.convert_array_assignment_pattern(pattern)))
            }
            AnyJsAssignmentPattern::JsObjectAssignmentPattern(pattern) => {
                AssignmentTarget::Object(Box::new(self.convert_object_assignment_pattern(pattern)))
            }
        }
    }

    /// A simple assignment target. Parentheses around it are left out, as
    /// oxc does.
    fn convert_assignment(&self, assignment: &AnyJsAssignment) -> AssignmentTarget {
        let span = self.span(assignment.syntax());
        match assignment {
            AnyJsAssignment::JsIdentifierAssignment(identifier) => {
                self.convert_required(identifier.name_token(), identifier.syntax(), 0, |token| {
                    AssignmentTarget::Identifier(Box::new(self.make_identifier(token)))
                })
            }
            AnyJsAssignment::JsStaticMemberAssignment(member) => {
                let property = self.convert_required(member.member(), member.syntax(), 2, |name| {
                    self.convert_assignment_member_name(name)
                });
                AssignmentTarget::StaticMember(Box::new(StaticMemberAssignment {
                    object: self.convert_required_expression(member.object(), member.syntax(), 0),
                    property,
                    optional: false,
                    computed: false,
                    span,
                }))
            }
            AnyJsAssignment::JsComputedMemberAssignment(member) => {
                AssignmentTarget::ComputedMember(Box::new(ComputedMemberAssignment {
                    object: self.convert_required_expression(member.object(), member.syntax(), 0),
                    property: self.convert_required_expression(member.member(), member.syntax(), 2),
                    optional: false,
                    computed: true,
                    span,
                }))
            }
            AnyJsAssignment::JsParenthesizedAssignment(parenthesized) => {
                self.convert_inner_assignment(parenthesized.assignment(), parenthesized.syntax(), 1)
            }
            AnyJsAssignment::TsAsAssignment(assignment) => {
                AssignmentTarget::TsAs(Box::new(TsAsAssignment {
                    expression: self.convert_inner_assignment(
                        assignment.assignment(),
                        assignment.syntax(),
                        0,
                    ),
                    type_annotation: self.convert_required(
                        assignment.ty(),
                        assignment.syntax(),
                        2,
                        |ty| self.convert_ts_type(ty),
                    ),
                    span,
                }))
            }
            AnyJsAssignment::TsSatisfiesAssignment(assignment) => {
                AssignmentTarget::TsSatisfies(Box::new(TsSatisfiesAssignment {
                    expression: self.convert_inner_assignment(
                        assignment.assignment(),
                        assignment.syntax(),
                        0,
                    ),
                    type_annotation: self.convert_required(
                        assignment.ty(),
                        assignment.syntax(),
                        2,
                        |ty| self.convert_ts_type(ty),
                    ),
                    span,
                }))
            }
            AnyJsAssignment::TsNonNullAssertionAssignment(assignment) => {
                AssignmentTarget::TsNonNull(Box::new(TsNonNullAssignment {
                    expression: self.convert_inner_assignment(
                        assignment.assignment(),
                        assignment.syntax(),
                        0,
                    ),
                    span,
                }))
            }
            AnyJsAssignment::TsTypeAssertionAssignment(assignment) => {
                AssignmentTarget::TsTypeAssertion(Box::new(TsTypeAssertionAssignment {
                    type_annotation: self.convert_required(
                        assignment.ty(),
                        assignment.syntax(),
                        1,
                        |ty| self.convert_ts_type(ty),
                    ),
                    expression: self.convert_inner_assignment(
                        assignment.assignment(),
                        assignment.syntax(),
                        3,
                    ),
                    span,
                }))
            }
            AnyJsAssignment::JsBogusAssignment(bogus) => self.bogus(bogus.syntax()),
        }
    }

    fn convert_inner_assignment(
        &self,
        assignment: SyntaxResult<AnyJsAssignment>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> AssignmentTarget {
        self.convert_required(assignment, parent, slot, |assignment| {
            self.convert_assignment(assignment)
        })
    }

    fn convert_assignment_member_name(&self, name: &AnyJsName) -> AssignmentMemberName {
        match name {
            AnyJsName::JsName(name) => {
                self.convert_required(name.value_token(), name.syntax(), 0, |token| {
                    AssignmentMemberName::Identifier(Box::new(self.make_identifier(token)))
                })
            }
            AnyJsName::JsPrivateName(name) => {
                self.convert_required(name.value_token(), name.syntax(), 1, |token| {
                    AssignmentMemberName::Private(Box::new(AssignmentPrivateName {
                        name: self.make_identifier(token).name,
                        span: self.span(name.syntax()),
                    }))
                })
            }
            // Only in GritQL patterns.
            AnyJsName::JsMetavariable(_) => {
                AssignmentMemberName::Unconverted(self.unconverted(name.syntax()))
            }
        }
    }

    fn convert_array_assignment_pattern(
        &self,
        pattern: &JsArrayAssignmentPattern,
    ) -> ArrayAssignmentPattern {
        let list = pattern.elements();
        let elements = list
            .iter()
            .enumerate()
            .map(|(index, element)| match element {
                Ok(AnyJsArrayAssignmentPatternElement::JsArrayHole(_)) => None,
                Ok(AnyJsArrayAssignmentPatternElement::JsArrayAssignmentPatternElement(
                    element,
                )) => {
                    let target =
                        self.convert_required(element.pattern(), element.syntax(), 0, |pattern| {
                            self.convert_assignment_pattern(pattern)
                        });
                    Some(self.add_assignment_default(target, element.init(), element.syntax()))
                }
                Ok(AnyJsArrayAssignmentPatternElement::JsArrayAssignmentPatternRestElement(
                    rest,
                )) => {
                    let argument =
                        self.convert_required(rest.pattern(), rest.syntax(), 1, |pattern| {
                            self.convert_assignment_pattern(pattern)
                        });
                    Some(AssignmentTarget::Rest(Box::new(make_assignment_rest(
                        argument,
                        self.span(rest.syntax()),
                    ))))
                }
                Err(_) => Some(self.missing(list.syntax(), 2 * index)),
            })
            .collect();
        ArrayAssignmentPattern {
            decorators: Vec::new(),
            elements,
            optional: false,
            type_annotation: None,
            span: self.span(pattern.syntax()),
        }
    }

    fn convert_object_assignment_pattern(
        &self,
        pattern: &JsObjectAssignmentPattern,
    ) -> ObjectAssignmentPattern {
        let list = pattern.properties();
        let properties = list
            .iter()
            .enumerate()
            .map(|(index, member)| match member {
                Ok(member) => self.convert_object_assignment_member(&member),
                Err(_) => self.missing(list.syntax(), 2 * index),
            })
            .collect();
        ObjectAssignmentPattern {
            decorators: Vec::new(),
            properties,
            optional: false,
            type_annotation: None,
            span: self.span(pattern.syntax()),
        }
    }

    fn convert_object_assignment_member(
        &self,
        member: &AnyJsObjectAssignmentPatternMember,
    ) -> AssignmentPatternMember {
        match member {
            AnyJsObjectAssignmentPatternMember::JsObjectAssignmentPatternProperty(property) => {
                let (key, computed) =
                    self.convert_pattern_key(property.member(), property.syntax());
                let value =
                    self.convert_required(property.pattern(), property.syntax(), 2, |pattern| {
                        self.convert_assignment_pattern(pattern)
                    });
                let value = self.add_assignment_default(value, property.init(), property.syntax());
                AssignmentPatternMember::Property(Box::new(AssignmentTargetProperty {
                    kind: Text::Owned("init".into()),
                    key,
                    value,
                    method: false,
                    shorthand: false,
                    computed,
                    optional: false,
                    span: self.span(property.syntax()),
                }))
            }
            AnyJsObjectAssignmentPatternMember::JsObjectAssignmentPatternShorthandProperty(
                property,
            ) => {
                let value = self.convert_required(
                    property.identifier(),
                    property.syntax(),
                    0,
                    |identifier| self.convert_assignment(&identifier.clone().into()),
                );
                // The key is the same identifier, or the same stand-in.
                let key = match &value {
                    AssignmentTarget::Identifier(identifier) => {
                        Expression::Identifier(identifier.clone())
                    }
                    AssignmentTarget::Recovered(identifier) => {
                        Expression::Recovered(identifier.clone())
                    }
                    _ => Expression::Unconverted(self.unconverted(property.syntax())),
                };
                let value = self.add_assignment_default(value, property.init(), property.syntax());
                AssignmentPatternMember::Property(Box::new(AssignmentTargetProperty {
                    kind: Text::Owned("init".into()),
                    key,
                    value,
                    method: false,
                    shorthand: true,
                    computed: false,
                    optional: false,
                    span: self.span(property.syntax()),
                }))
            }
            AnyJsObjectAssignmentPatternMember::JsObjectAssignmentPatternRest(rest) => {
                let argument = self.convert_required(rest.target(), rest.syntax(), 1, |target| {
                    self.convert_assignment(target)
                });
                AssignmentPatternMember::Rest(Box::new(make_assignment_rest(
                    argument,
                    self.span(rest.syntax()),
                )))
            }
            AnyJsObjectAssignmentPatternMember::JsBogusAssignment(bogus) => {
                self.bogus(bogus.syntax())
            }
        }
    }

    /// Wraps a target in an `AssignmentPattern` when it has a default.
    fn add_assignment_default(
        &self,
        target: AssignmentTarget,
        init: Option<JsInitializerClause>,
        node: &JsSyntaxNode,
    ) -> AssignmentTarget {
        let Some(init) = init else {
            return target;
        };
        let node_span = self.span(node);
        let start = get_assignment_span(&target).map_or(node_span.start, |span| span.start);
        AssignmentTarget::Default(Box::new(AssignmentTargetWithDefault {
            decorators: Vec::new(),
            left: target,
            right: self.convert_required_expression(init.expression(), init.syntax(), 1),
            optional: false,
            type_annotation: None,
            span: Span {
                start,
                end: node_span.end,
            },
        }))
    }
}

/// Puts a type annotation on a binding pattern, whose span then covers it,
/// as typescript-estree does. A stand-in or a placeholder is left as it is.
pub(super) fn set_pattern_type_annotation(pattern: &mut Pattern, annotation: TsTypeAnnotation) {
    let (type_annotation, span) = match pattern {
        Pattern::Identifier(node) => (&mut node.type_annotation, &mut node.span),
        Pattern::Object(node) => (&mut node.type_annotation, &mut node.span),
        Pattern::Array(node) => (&mut node.type_annotation, &mut node.span),
        _ => return,
    };
    span.end = annotation.span.end;
    *type_annotation = Some(Box::new(annotation));
}

fn make_rest_element(argument: Pattern, span: Span) -> RestElement {
    RestElement {
        decorators: Vec::new(),
        argument,
        optional: false,
        type_annotation: None,
        value: None,
        span,
    }
}

fn make_assignment_rest(argument: AssignmentTarget, span: Span) -> AssignmentRestElement {
    AssignmentRestElement {
        decorators: Vec::new(),
        argument,
        optional: false,
        type_annotation: None,
        value: None,
        span,
    }
}

/// The span of a pattern, which can be a stand-in or a placeholder.
pub(super) fn get_pattern_span(pattern: &Pattern) -> Option<Span> {
    match pattern {
        Pattern::Identifier(node) => Some(node.span),
        Pattern::Object(node) => Some(node.span),
        Pattern::Array(node) => Some(node.span),
        Pattern::Rest(node) => Some(node.span),
        Pattern::Assignment(node) => Some(node.span),
        Pattern::Recovered(node) => Some(node.span),
        Pattern::Unconverted(node) => Some(node.span),
        // The classes family adds `TSParameterProperty`, which is never
        // inside another pattern.
        #[allow(unreachable_patterns, reason = "the classes family adds variants")]
        _ => None,
    }
}

fn get_assignment_span(target: &AssignmentTarget) -> Option<Span> {
    match target {
        AssignmentTarget::Identifier(node) => Some(node.span),
        AssignmentTarget::StaticMember(node) => Some(node.span),
        AssignmentTarget::ComputedMember(node) => Some(node.span),
        AssignmentTarget::Object(node) => Some(node.span),
        AssignmentTarget::Array(node) => Some(node.span),
        AssignmentTarget::Rest(node) => Some(node.span),
        AssignmentTarget::Default(node) => Some(node.span),
        AssignmentTarget::TsAs(node) => Some(node.span),
        AssignmentTarget::TsSatisfies(node) => Some(node.span),
        AssignmentTarget::TsNonNull(node) => Some(node.span),
        AssignmentTarget::TsTypeAssertion(node) => Some(node.span),
        AssignmentTarget::Recovered(node) => Some(node.span),
        AssignmentTarget::Unconverted(node) => Some(node.span),
    }
}

pub(super) fn get_recovery_text(recovery: Recovery) -> Text {
    Text::Owned(
        match recovery {
            Recovery::Missing => "missing",
            Recovery::Bogus => "bogus",
        }
        .into(),
    )
}

/// An identifier with an empty name, as `recovery.rs` makes for a pattern.
pub(super) fn make_recovered_identifier(recovery: Recovery, span: Span) -> RecoveredIdentifier {
    RecoveredIdentifier {
        decorators: Vec::new(),
        name: Text::Owned(String::new()),
        optional: false,
        type_annotation: None,
        recovered: get_recovery_text(recovery),
        span,
    }
}

/// A member of an object pattern: a rest element whose argument is an
/// empty identifier.
impl RecoverSlot for BindingPatternMember {
    fn recover(recovery: Recovery, span: Span, _templates: Vec<GlimmerTemplate>) -> Self {
        BindingPatternMember::Recovered(Box::new(make_recovered_rest(recovery, span)))
    }
}

impl RecoverSlot for AssignmentPatternMember {
    fn recover(recovery: Recovery, span: Span, _templates: Vec<GlimmerTemplate>) -> Self {
        AssignmentPatternMember::Recovered(Box::new(make_recovered_rest(recovery, span)))
    }
}

impl RecoverSlot for AssignmentMemberName {
    fn recover(recovery: Recovery, span: Span, _templates: Vec<GlimmerTemplate>) -> Self {
        AssignmentMemberName::Recovered(Box::new(make_recovered_identifier(recovery, span)))
    }
}

fn make_recovered_rest(recovery: Recovery, span: Span) -> RecoveredRestElement {
    RecoveredRestElement {
        decorators: Vec::new(),
        argument: make_recovered_identifier(recovery, span),
        optional: false,
        type_annotation: None,
        value: None,
        recovered: get_recovery_text(recovery),
        span,
    }
}

#[cfg(test)]
mod tests {
    use biome_js_syntax::AnyJsAssignmentPattern;
    use biome_rowan::AstNode;

    use super::*;
    use crate::estree::convert::convert_file;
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

    fn get_id(program: &Program) -> &Pattern {
        match &program.body[0] {
            Statement::Declaration(Declaration::Variable(declaration)) => {
                &declaration.declarations[0].id
            }
            other => panic!("expected a variable declaration, got {other:?}"),
        }
    }

    /// The left side of the first assignment in the source.
    fn convert_first_target(source: &str, kind: FileKind) -> AssignmentTarget {
        let file = parse_file(source, kind);
        let converter = Converter {
            file: &file,
            source,
            is_ts: kind == FileKind::Gts,
        };
        let Some(pattern) = file
            .root
            .syntax()
            .descendants()
            .find_map(AnyJsAssignmentPattern::cast)
        else {
            panic!("expected an assignment target");
        };
        converter.convert_assignment_pattern(&pattern)
    }

    fn get_property(member: &BindingPatternMember) -> &BindingProperty {
        match member {
            BindingPatternMember::Property(property) => property,
            other => panic!("expected a property, got {other:?}"),
        }
    }

    #[test]
    fn converts_object_binding_patterns() {
        let source = "let { a, b = 1, c: [d], 'e': f = 2, [g]: h, ...i } = j;";
        let program = convert(source, FileKind::Gjs);
        let Pattern::Object(object) = get_id(&program) else {
            panic!("expected an object pattern");
        };
        assert_eq!(object.span, Span::new(4, 50));
        let a = get_property(&object.properties[0]);
        assert!(a.shorthand && !a.computed && !a.method);
        assert_eq!(get_text(source, &a.kind), "init");
        assert!(matches!(a.key, Expression::Identifier(_)));
        assert!(matches!(a.value, Pattern::Identifier(_)));
        // A shorthand default is an assignment pattern as the value.
        let b = get_property(&object.properties[1]);
        let Pattern::Assignment(default) = &b.value else {
            panic!("expected a default");
        };
        assert_eq!(default.span, Span::new(9, 14));
        assert_eq!(b.span, Span::new(9, 14));
        let c = get_property(&object.properties[2]);
        assert!(!c.shorthand && matches!(c.value, Pattern::Array(_)));
        let e = get_property(&object.properties[3]);
        assert!(matches!(e.key, Expression::String(_)));
        let Pattern::Assignment(default) = &e.value else {
            panic!("expected a default");
        };
        assert_eq!(default.span, Span::new(29, 34));
        let g = get_property(&object.properties[4]);
        assert!(g.computed);
        let BindingPatternMember::Rest(rest) = &object.properties[5] else {
            panic!("expected a rest element");
        };
        assert_eq!(rest.span, Span::new(44, 48));
    }

    #[test]
    fn converts_array_binding_patterns() {
        let source = "let [a, , b = 1, ...[c]]: T = d;";
        let program = convert(source, FileKind::Gts);
        let Pattern::Array(array) = get_id(&program) else {
            panic!("expected an array pattern");
        };
        // The span covers the type annotation, as for an identifier.
        assert_eq!(array.span, Span::new(4, 27));
        assert!(array.type_annotation.is_some());
        assert_eq!(array.elements.len(), 4);
        assert!(array.elements[1].is_none());
        let Some(Pattern::Assignment(default)) = &array.elements[2] else {
            panic!("expected a default");
        };
        assert_eq!(default.span, Span::new(10, 15));
        let Some(Pattern::Rest(rest)) = &array.elements[3] else {
            panic!("expected a rest element");
        };
        assert!(matches!(rest.argument, Pattern::Array(_)));
        assert_eq!(rest.span, Span::new(17, 23));
    }

    #[test]
    fn converts_simple_assignment_targets() {
        let source = "a.b = 1;";
        let AssignmentTarget::StaticMember(member) = convert_first_target(source, FileKind::Gjs)
        else {
            panic!("expected a member");
        };
        assert!(!member.computed && !member.optional);
        assert_eq!(member.span, Span::new(0, 3));
        assert!(matches!(
            member.property,
            AssignmentMemberName::Identifier(_)
        ));

        let source = "class A { #b; m() { this.#b = 1; } }";
        let AssignmentTarget::StaticMember(member) = convert_first_target(source, FileKind::Gjs)
        else {
            panic!("expected a member");
        };
        let AssignmentMemberName::Private(name) = &member.property else {
            panic!("expected a private name");
        };
        assert_eq!(get_text(source, &name.name), "b");
        assert_eq!(name.span, Span::new(25, 27));

        let source = "a[0] = 1;";
        let AssignmentTarget::ComputedMember(member) = convert_first_target(source, FileKind::Gjs)
        else {
            panic!("expected a member");
        };
        assert!(member.computed);
        assert!(matches!(member.property, Expression::Numeric(_)));
        assert_eq!(member.span, Span::new(0, 4));

        // Parentheses are left out.
        let source = "((a)) = 1;";
        let AssignmentTarget::Identifier(identifier) = convert_first_target(source, FileKind::Gjs)
        else {
            panic!("expected an identifier");
        };
        assert_eq!(identifier.span, Span::new(2, 3));
    }

    #[test]
    fn converts_typescript_assignment_targets() {
        let source = "(a as T) = 1;";
        let AssignmentTarget::TsAs(target) = convert_first_target(source, FileKind::Gts) else {
            panic!("expected an as expression");
        };
        assert_eq!(target.span, Span::new(1, 7));
        assert!(matches!(target.expression, AssignmentTarget::Identifier(_)));

        let source = "(a satisfies T) = 1;";
        let AssignmentTarget::TsSatisfies(target) = convert_first_target(source, FileKind::Gts)
        else {
            panic!("expected a satisfies expression");
        };
        assert_eq!(target.span, Span::new(1, 14));

        let source = "a! = 1;";
        let AssignmentTarget::TsNonNull(target) = convert_first_target(source, FileKind::Gts)
        else {
            panic!("expected a non-null expression");
        };
        assert_eq!(target.span, Span::new(0, 2));

        let source = "(<T>a) = 1;";
        let AssignmentTarget::TsTypeAssertion(target) = convert_first_target(source, FileKind::Gts)
        else {
            panic!("expected a type assertion");
        };
        assert_eq!(target.span, Span::new(1, 5));
        assert!(matches!(target.expression, AssignmentTarget::Identifier(_)));
    }

    #[test]
    fn converts_assignment_patterns() {
        let source = "({ a, b = 1, c: d.e = 2, ...f } = g);";
        let AssignmentTarget::Object(object) = convert_first_target(source, FileKind::Gjs) else {
            panic!("expected an object pattern");
        };
        assert_eq!(object.span, Span::new(1, 31));
        let AssignmentPatternMember::Property(a) = &object.properties[0] else {
            panic!("expected a property");
        };
        assert!(a.shorthand && matches!(a.value, AssignmentTarget::Identifier(_)));
        let AssignmentPatternMember::Property(b) = &object.properties[1] else {
            panic!("expected a property");
        };
        let AssignmentTarget::Default(default) = &b.value else {
            panic!("expected a default");
        };
        assert_eq!(default.span, Span::new(6, 11));
        let AssignmentPatternMember::Property(c) = &object.properties[2] else {
            panic!("expected a property");
        };
        let AssignmentTarget::Default(default) = &c.value else {
            panic!("expected a default");
        };
        assert!(matches!(default.left, AssignmentTarget::StaticMember(_)));
        assert_eq!(default.span, Span::new(16, 23));
        let AssignmentPatternMember::Rest(rest) = &object.properties[3] else {
            panic!("expected a rest element");
        };
        assert_eq!(rest.span, Span::new(25, 29));

        let source = "[a, , b = 1, ...c] = d;";
        let AssignmentTarget::Array(array) = convert_first_target(source, FileKind::Gjs) else {
            panic!("expected an array pattern");
        };
        assert_eq!(array.elements.len(), 4);
        assert!(array.elements[1].is_none());
        assert!(matches!(
            array.elements[2],
            Some(AssignmentTarget::Default(_))
        ));
        assert!(matches!(array.elements[3], Some(AssignmentTarget::Rest(_))));
    }

    #[test]
    fn recovers_missing_and_bogus_bindings() {
        // A property with no value.
        let source = "let { a: } = b;";
        let program = convert(source, FileKind::Gjs);
        let Pattern::Object(object) = get_id(&program) else {
            panic!("expected an object pattern, got {:?}", get_id(&program));
        };
        let property = get_property(&object.properties[0]);
        let Pattern::Recovered(value) = &property.value else {
            panic!("expected a recovered value, got {:?}", property.value);
        };
        assert_eq!(get_text(source, &value.recovered), "missing");
        assert_eq!(value.span, Span::empty(8));

        // A member that is not a binding.
        let source = "let { a, % } = b;";
        let program = convert(source, FileKind::Gjs);
        let Pattern::Object(object) = get_id(&program) else {
            panic!("expected an object pattern, got {:?}", get_id(&program));
        };
        let recovered = object.properties.iter().find_map(|member| match member {
            BindingPatternMember::Recovered(rest) => Some(rest),
            _ => None,
        });
        let Some(rest) = recovered else {
            panic!("expected a recovered member, got {:?}", object.properties);
        };
        assert_eq!(get_text(source, &rest.recovered), "bogus");
        assert_eq!(get_text(source, &rest.argument.recovered), "bogus");
        assert_eq!(rest.span, Span::new(9, 10));

        // A rest element whose argument is not a binding.
        let source = "let { ...{b} } = c;";
        let program = convert(source, FileKind::Gjs);
        let Pattern::Object(object) = get_id(&program) else {
            panic!("expected an object pattern, got {:?}", get_id(&program));
        };
        let BindingPatternMember::Rest(rest) = &object.properties[0] else {
            panic!("expected a rest element, got {:?}", object.properties);
        };
        let Pattern::Recovered(argument) = &rest.argument else {
            panic!("expected a recovered argument, got {:?}", rest.argument);
        };
        assert_eq!(get_text(source, &argument.recovered), "bogus");
        assert_eq!(argument.span, Span::new(9, 12));
    }

    #[test]
    fn recovers_missing_assignment_parts() {
        // A member with no name.
        let source = "a. = 1;";
        let target = convert_first_target(source, FileKind::Gjs);
        let AssignmentTarget::StaticMember(member) = target else {
            panic!("expected a member, got {target:?}");
        };
        let AssignmentMemberName::Recovered(name) = &member.property else {
            panic!("expected a recovered name, got {:?}", member.property);
        };
        assert_eq!(get_text(source, &name.recovered), "missing");
        assert_eq!(name.span, Span::empty(2));
    }
}
