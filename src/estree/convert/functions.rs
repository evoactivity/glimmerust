//! Functions, arrow functions and parameters.

use biome_js_syntax::{
    AnyJsArrowFunctionParameters, AnyJsConstructorParameter, AnyJsFormalParameter,
    AnyJsFunctionBody, AnyJsParameter, JsArrowFunctionExpression, JsConstructorParameters,
    JsFormalParameter, JsFunctionBody, JsFunctionDeclaration, JsFunctionExportDefaultDeclaration,
    JsFunctionExpression, JsParameters, JsRestParameter, JsSyntaxNode, JsSyntaxToken,
    TsDeclareFunctionDeclaration, TsDeclareFunctionExportDefaultDeclaration,
    TsReturnTypeAnnotation, TsThisParameter, TsTypeParameters,
};
use biome_rowan::{AstNode, AstSeparatedList, SyntaxResult, SyntaxSlot};

use super::patterns::{get_pattern_span, get_recovery_text};
use super::recovery::{RecoverSlot, Recovery};
use super::Converter;
use crate::estree::nodes::*;
use crate::estree::values::Span;

/// The parts of a method, getter, setter or constructor, of a class or an
/// object, that become its function value. The classes and expressions
/// families build it, and [Converter::convert_method_function] converts it.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the classes and expressions families build it")
)]
pub(super) struct MethodParts {
    /// The member, such as a `JsMethodClassMember`.
    pub member: JsSyntaxNode,
    pub async_token: Option<JsSyntaxToken>,
    pub star_token: Option<JsSyntaxToken>,
    pub type_parameters: Option<TsTypeParameters>,
    pub parameters: MethodParameters,
    pub return_type: MethodReturnType,
    /// `None` for a member with no body, such as an abstract method or an
    /// overload.
    pub body: Option<SyntaxResult<JsFunctionBody>>,
}

/// The parameters of a [MethodParts], whose form depends on the member.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the classes and expressions families build it")
)]
pub(super) enum MethodParameters {
    List(SyntaxResult<JsParameters>),
    Constructor(SyntaxResult<JsConstructorParameters>),
    /// The `()` of a getter.
    Getter {
        l_paren_token: SyntaxResult<JsSyntaxToken>,
        r_paren_token: SyntaxResult<JsSyntaxToken>,
    },
    /// The `(value)` of a setter.
    Setter {
        l_paren_token: SyntaxResult<JsSyntaxToken>,
        parameter: SyntaxResult<AnyJsFormalParameter>,
        r_paren_token: SyntaxResult<JsSyntaxToken>,
    },
}

/// The return type of a [MethodParts]. A getter's is a plain annotation.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the classes and expressions families build it")
)]
pub(super) enum MethodReturnType {
    None,
    Return(TsReturnTypeAnnotation),
    Getter(biome_js_syntax::TsTypeAnnotation),
}

/// The type parameters, parameters and return type of a function.
struct Signature {
    type_parameters: Option<TsTypeParameterDeclaration>,
    params: Vec<Pattern>,
    return_type: Option<Box<TsTypeAnnotation>>,
}

/// The parts of every kind of function. Biome's function kinds share their
/// field order, so the slot of `parameters` and `body` is the same in each.
struct FunctionParts {
    node: JsSyntaxNode,
    async_token: Option<JsSyntaxToken>,
    star_token: Option<JsSyntaxToken>,
    type_parameters: Option<TsTypeParameters>,
    parameters: SyntaxResult<JsParameters>,
    return_type: Option<TsReturnTypeAnnotation>,
}

/// The slot of `body` in `JsFunctionDeclaration`, `JsFunctionExpression`
/// and `JsFunctionExportDefaultDeclaration`.
const FUNCTION_BODY_SLOT: usize = 7;

/// The slot of `body` in `JsArrowFunctionExpression`.
const ARROW_BODY_SLOT: usize = 5;

impl Converter<'_> {
    pub(super) fn convert_function_declaration(
        &self,
        function: &JsFunctionDeclaration,
    ) -> Declaration {
        Declaration::Function(Box::new(self.make_function_declaration(
            FunctionParts {
                node: function.syntax().clone(),
                async_token: function.async_token(),
                star_token: function.star_token(),
                type_parameters: function.type_parameters(),
                parameters: function.parameters(),
                return_type: function.return_type_annotation(),
            },
            function.id().ok().and_then(|id| self.convert_binding(&id)),
            function.body(),
        )))
    }

    /// `declare function f(): void;`, or an overload, which has no body.
    pub(super) fn convert_declare_function(
        &self,
        function: &TsDeclareFunctionDeclaration,
    ) -> Declaration {
        Declaration::TsDeclareFunction(Box::new(self.make_declare_function(
            FunctionParts {
                node: function.syntax().clone(),
                async_token: function.async_token(),
                star_token: None,
                type_parameters: function.type_parameters(),
                parameters: function.parameters(),
                return_type: function.return_type_annotation(),
            },
            function.id().ok().and_then(|id| self.convert_binding(&id)),
        )))
    }

    /// The function of `export default function`, whose `id` can be `None`.
    pub(super) fn convert_function_export_default(
        &self,
        function: &JsFunctionExportDefaultDeclaration,
    ) -> Declaration {
        Declaration::Function(Box::new(self.make_function_declaration(
            FunctionParts {
                node: function.syntax().clone(),
                async_token: function.async_token(),
                star_token: function.star_token(),
                type_parameters: function.type_parameters(),
                parameters: function.parameters(),
                return_type: function.return_type_annotation(),
            },
            function.id().and_then(|id| self.convert_binding(&id)),
            function.body(),
        )))
    }

    /// An overload of `export default function`, which has no body.
    pub(super) fn convert_declare_function_export_default(
        &self,
        function: &TsDeclareFunctionExportDefaultDeclaration,
    ) -> Declaration {
        Declaration::TsDeclareFunction(Box::new(self.make_declare_function(
            FunctionParts {
                node: function.syntax().clone(),
                async_token: function.async_token(),
                star_token: None,
                type_parameters: function.type_parameters(),
                parameters: function.parameters(),
                return_type: function.return_type_annotation(),
            },
            function.id().and_then(|id| self.convert_binding(&id)),
        )))
    }

    pub(super) fn convert_function_expression(
        &self,
        function: &JsFunctionExpression,
    ) -> Expression {
        let parts = FunctionParts {
            node: function.syntax().clone(),
            async_token: function.async_token(),
            star_token: function.star_token(),
            type_parameters: function.type_parameters(),
            parameters: function.parameters(),
            return_type: function.return_type_annotation(),
        };
        let signature = self.convert_signature(&parts);
        Expression::Function(Box::new(FunctionExpression {
            id: function.id().and_then(|id| self.convert_binding(&id)),
            generator: parts.star_token.is_some(),
            r#async: parts.async_token.is_some(),
            declare: false,
            type_parameters: signature.type_parameters,
            params: signature.params,
            return_type: signature.return_type,
            body: self.convert_body_slot(function.body(), &parts.node, FUNCTION_BODY_SLOT),
            expression: false,
            span: self.span(&parts.node),
        }))
    }

    pub(super) fn convert_arrow_function(
        &self,
        function: &JsArrowFunctionExpression,
    ) -> Expression {
        let params = match function.parameters() {
            Ok(AnyJsArrowFunctionParameters::JsParameters(parameters)) => {
                self.convert_parameters(&parameters)
            }
            Ok(AnyJsArrowFunctionParameters::AnyJsBinding(binding)) => {
                vec![self.convert_any_binding(&binding)]
            }
            Err(_) => Vec::new(),
        };
        let (expression, body) = match function.body() {
            Ok(AnyJsFunctionBody::JsFunctionBody(body)) => (
                false,
                ArrowFunctionBody::Block(Box::new(self.convert_function_body(&body))),
            ),
            Ok(AnyJsFunctionBody::AnyJsExpression(expression)) => (
                true,
                ArrowFunctionBody::Expression(self.convert_expression(&expression)),
            ),
            Err(_) => (
                true,
                ArrowFunctionBody::Expression(self.missing(function.syntax(), ARROW_BODY_SLOT)),
            ),
        };
        Expression::ArrowFunction(Box::new(ArrowFunctionExpression {
            expression,
            r#async: function.async_token().is_some(),
            type_parameters: function
                .type_parameters()
                .map(|parameters| self.convert_type_parameters(&parameters)),
            params,
            return_type: function
                .return_type_annotation()
                .map(|annotation| Box::new(self.convert_return_type(&annotation))),
            body,
            id: None,
            generator: false,
            span: self.span(function.syntax()),
        }))
    }

    /// The `FunctionExpression` value of a method, getter, setter or
    /// constructor, or `TSEmptyBodyFunctionExpression` when it has no body.
    /// Its span starts at the type parameters or the `(`, and ends with the
    /// body, or with the member when there is no body.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the classes and expressions families call it")
    )]
    pub(super) fn convert_method_function(&self, parts: MethodParts) -> Expression {
        let member_span = self.span(&parts.member);
        let (params, params_start) = match &parts.parameters {
            MethodParameters::List(Ok(parameters)) => (
                self.convert_parameters(parameters),
                Some(self.span(parameters.syntax()).start),
            ),
            MethodParameters::Constructor(Ok(parameters)) => (
                self.convert_constructor_parameters(parameters),
                Some(self.span(parameters.syntax()).start),
            ),
            MethodParameters::List(Err(_)) | MethodParameters::Constructor(Err(_)) => {
                (Vec::new(), None)
            }
            MethodParameters::Getter {
                l_paren_token,
                r_paren_token,
            } => (
                Vec::new(),
                self.get_parentheses_start(l_paren_token, r_paren_token),
            ),
            MethodParameters::Setter {
                l_paren_token,
                parameter,
                r_paren_token,
            } => {
                let params = match parameter {
                    Ok(parameter) => vec![self.convert_formal_parameter(parameter)],
                    Err(_) => {
                        match get_setter_parameter_slot(&parts.member, l_paren_token, r_paren_token)
                        {
                            Some(slot) => vec![self.missing(&parts.member, slot)],
                            None => Vec::new(),
                        }
                    }
                };
                (
                    params,
                    self.get_parentheses_start(l_paren_token, r_paren_token),
                )
            }
        };
        let type_parameters = parts
            .type_parameters
            .as_ref()
            .map(|parameters| self.convert_type_parameters(parameters));
        let start = type_parameters
            .as_ref()
            .map(|parameters| parameters.span.start)
            .or(params_start)
            .unwrap_or(member_span.start);
        let return_type = match &parts.return_type {
            MethodReturnType::None => None,
            MethodReturnType::Return(annotation) => {
                Some(Box::new(self.convert_return_type(annotation)))
            }
            MethodReturnType::Getter(annotation) => {
                Some(Box::new(self.convert_type_annotation(annotation)))
            }
        };
        let generator = parts.star_token.is_some();
        let is_async = parts.async_token.is_some();
        let Some(body) = parts.body else {
            return Expression::TsEmptyBodyFunction(Box::new(TsEmptyBodyFunctionExpression {
                id: None,
                generator,
                r#async: is_async,
                declare: false,
                type_parameters,
                params,
                return_type,
                body: None,
                expression: false,
                span: Span {
                    start,
                    end: member_span.end,
                },
            }));
        };
        // The body is the last slot of every member kind.
        let body_slot = parts.member.slots().count().saturating_sub(1);
        let body = self.convert_body_slot(body, &parts.member, body_slot);
        let end = match &body {
            FunctionBodySlot::Body(body) => body.span.end,
            FunctionBodySlot::Recovered(body) => body.span.end,
        };
        Expression::Function(Box::new(FunctionExpression {
            id: None,
            generator,
            r#async: is_async,
            declare: false,
            type_parameters,
            params,
            return_type,
            body,
            expression: false,
            span: Span { start, end },
        }))
    }

    /// Where the `(` of a getter or setter starts, or the `)` when the `(`
    /// is missing.
    fn get_parentheses_start(
        &self,
        l_paren_token: &SyntaxResult<JsSyntaxToken>,
        r_paren_token: &SyntaxResult<JsSyntaxToken>,
    ) -> Option<u32> {
        l_paren_token
            .as_ref()
            .or(r_paren_token.as_ref())
            .ok()
            .map(|token| self.token_span(token).start)
    }

    fn make_function_declaration(
        &self,
        parts: FunctionParts,
        id: Option<Identifier>,
        body: SyntaxResult<JsFunctionBody>,
    ) -> FunctionDeclaration {
        let signature = self.convert_signature(&parts);
        FunctionDeclaration {
            id,
            generator: parts.star_token.is_some(),
            r#async: parts.async_token.is_some(),
            declare: false,
            type_parameters: signature.type_parameters,
            params: signature.params,
            return_type: signature.return_type,
            body: self.convert_body_slot(body, &parts.node, FUNCTION_BODY_SLOT),
            expression: false,
            span: self.span(&parts.node),
        }
    }

    fn make_declare_function(
        &self,
        parts: FunctionParts,
        id: Option<Identifier>,
    ) -> TsDeclareFunction {
        let signature = self.convert_signature(&parts);
        TsDeclareFunction {
            id,
            generator: false,
            r#async: parts.async_token.is_some(),
            declare: false,
            type_parameters: signature.type_parameters,
            params: signature.params,
            return_type: signature.return_type,
            body: None,
            expression: false,
            span: self.span(&parts.node),
        }
    }

    fn convert_signature(&self, parts: &FunctionParts) -> Signature {
        Signature {
            type_parameters: parts
                .type_parameters
                .as_ref()
                .map(|parameters| self.convert_type_parameters(parameters)),
            // Missing parentheses give no parameters.
            params: parts.parameters.as_ref().map_or_else(
                |_| Vec::new(),
                |parameters| self.convert_parameters(parameters),
            ),
            return_type: parts
                .return_type
                .as_ref()
                .map(|annotation| Box::new(self.convert_return_type(annotation))),
        }
    }

    fn convert_body_slot(
        &self,
        body: SyntaxResult<JsFunctionBody>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> FunctionBodySlot {
        self.convert_required(body, parent, slot, |body| {
            FunctionBodySlot::Body(Box::new(self.convert_function_body(body)))
        })
    }

    fn convert_function_body(&self, body: &JsFunctionBody) -> FunctionBody {
        let mut statements = self.convert_directives(body.directives());
        statements.extend(self.convert_statements(&body.statements()));
        FunctionBody {
            body: statements,
            span: self.span(body.syntax()),
        }
    }

    fn convert_parameters(&self, parameters: &JsParameters) -> Vec<Pattern> {
        let list = parameters.items();
        list.iter()
            .enumerate()
            .map(|(index, parameter)| match parameter {
                Ok(parameter) => self.convert_parameter(&parameter),
                Err(_) => self.missing(list.syntax(), 2 * index),
            })
            .collect()
    }

    fn convert_constructor_parameters(&self, parameters: &JsConstructorParameters) -> Vec<Pattern> {
        let list = parameters.parameters();
        list.iter()
            .enumerate()
            .map(|(index, parameter)| match parameter {
                Ok(parameter) => self.convert_constructor_parameter(&parameter),
                Err(_) => self.missing(list.syntax(), 2 * index),
            })
            .collect()
    }

    pub(super) fn convert_parameter(&self, parameter: &AnyJsParameter) -> Pattern {
        match parameter {
            AnyJsParameter::AnyJsFormalParameter(parameter) => {
                self.convert_formal_parameter(parameter)
            }
            AnyJsParameter::JsRestParameter(parameter) => self.convert_rest_parameter(parameter),
            AnyJsParameter::TsThisParameter(parameter) => self.convert_this_parameter(parameter),
        }
    }

    pub(super) fn convert_constructor_parameter(
        &self,
        parameter: &AnyJsConstructorParameter,
    ) -> Pattern {
        match parameter {
            AnyJsConstructorParameter::AnyJsFormalParameter(parameter) => {
                self.convert_formal_parameter(parameter)
            }
            // Classes family.
            AnyJsConstructorParameter::TsPropertyParameter(parameter) => {
                self.convert_property_parameter(parameter)
            }
            AnyJsConstructorParameter::JsRestParameter(parameter) => {
                self.convert_rest_parameter(parameter)
            }
        }
    }

    /// A parameter, which is also the parameter of a setter.
    pub(super) fn convert_formal_parameter(&self, parameter: &AnyJsFormalParameter) -> Pattern {
        match parameter {
            AnyJsFormalParameter::JsFormalParameter(parameter) => {
                self.convert_js_formal_parameter(parameter)
            }
            AnyJsFormalParameter::JsBogusParameter(bogus) => self.bogus(bogus.syntax()),
            // Only in GritQL patterns.
            AnyJsFormalParameter::JsMetavariable(_) => {
                Pattern::Unconverted(self.unconverted(parameter.syntax()))
            }
        }
    }

    /// A parameter such as `@d a?: T = 1`, with oxc's spans.
    ///
    /// Without a default, the decorators, `?` and type annotation go on the
    /// pattern. Its span ends with the annotation, or with the `?`, and
    /// starts at the decorators only when there is a `?`.
    ///
    /// With a default, the decorators and `?` go on the `AssignmentPattern`,
    /// which spans the whole parameter, and the type annotation on its
    /// `left`, whose span then ends with the annotation.
    fn convert_js_formal_parameter(&self, parameter: &JsFormalParameter) -> Pattern {
        let span = self.span(parameter.syntax());
        let decorators = self.convert_decorators(&parameter.decorators());
        let mut pattern =
            self.convert_required(parameter.binding(), parameter.syntax(), 1, |binding| {
                self.convert_binding_pattern(binding)
            });
        let optional = parameter.question_mark_token().is_some();
        let type_annotation = parameter
            .type_annotation()
            .map(|annotation| Box::new(self.convert_type_annotation(&annotation)));
        let annotation_end = type_annotation
            .as_ref()
            .map(|annotation| annotation.span.end);
        let pattern_span = get_pattern_span(&pattern).unwrap_or(span);
        let Some(initializer) = parameter.initializer() else {
            let pattern_span = if optional {
                Span {
                    start: span.start,
                    end: annotation_end.unwrap_or(span.end),
                }
            } else {
                Span {
                    start: pattern_span.start,
                    end: annotation_end.unwrap_or(pattern_span.end),
                }
            };
            set_parameter_parts(
                &mut pattern,
                decorators,
                optional,
                type_annotation,
                pattern_span,
            );
            return pattern;
        };
        let left_span = Span {
            start: pattern_span.start,
            end: annotation_end.unwrap_or(pattern_span.end),
        };
        set_parameter_parts(&mut pattern, Vec::new(), false, type_annotation, left_span);
        Pattern::Assignment(Box::new(AssignmentPattern {
            decorators,
            left: pattern,
            right: self.convert_required_expression(
                initializer.expression(),
                initializer.syntax(),
                1,
            ),
            optional,
            type_annotation: None,
            span,
        }))
    }

    /// `...a: T`, whose type annotation goes on the rest element. oxc drops
    /// a rest parameter's decorators and starts it at the `...`.
    fn convert_rest_parameter(&self, parameter: &JsRestParameter) -> Pattern {
        let argument =
            self.convert_required(parameter.binding(), parameter.syntax(), 2, |binding| {
                self.convert_binding_pattern(binding)
            });
        let span = self.span(parameter.syntax());
        let start = parameter
            .dotdotdot_token()
            .map_or(span.start, |token| self.token_span(&token).start);
        Pattern::Rest(Box::new(RestElement {
            decorators: Vec::new(),
            argument,
            optional: false,
            type_annotation: parameter
                .type_annotation()
                .map(|annotation| Box::new(self.convert_type_annotation(&annotation))),
            value: None,
            span: Span {
                start,
                end: span.end,
            },
        }))
    }

    /// `this: T`, which oxc gives as an identifier named `this`.
    fn convert_this_parameter(&self, parameter: &TsThisParameter) -> Pattern {
        self.convert_required(parameter.this_token(), parameter.syntax(), 0, |token| {
            let mut identifier = self.make_identifier(token);
            identifier.type_annotation = parameter
                .type_annotation()
                .map(|annotation| Box::new(self.convert_type_annotation(&annotation)));
            identifier.span = self.span(parameter.syntax());
            Pattern::Identifier(Box::new(identifier))
        })
    }
}

/// Puts a parameter's decorators, `?` and type annotation on its pattern,
/// and gives the pattern `span`. A stand-in or a placeholder is left as it
/// is.
fn set_parameter_parts(
    pattern: &mut Pattern,
    decorators: Vec<Decorator>,
    optional: bool,
    type_annotation: Option<Box<TsTypeAnnotation>>,
    span: Span,
) {
    let fields = match pattern {
        Pattern::Identifier(node) => (
            &mut node.decorators,
            &mut node.optional,
            &mut node.type_annotation,
            &mut node.span,
        ),
        Pattern::Object(node) => (
            &mut node.decorators,
            &mut node.optional,
            &mut node.type_annotation,
            &mut node.span,
        ),
        Pattern::Array(node) => (
            &mut node.decorators,
            &mut node.optional,
            &mut node.type_annotation,
            &mut node.span,
        ),
        _ => return,
    };
    *fields.0 = decorators;
    *fields.1 = optional;
    *fields.2 = type_annotation;
    *fields.3 = span;
}

/// The slot of a setter's parameter: just after the `(`, or two before the
/// `)`, as an optional comma comes between them.
fn get_setter_parameter_slot(
    setter: &JsSyntaxNode,
    l_paren_token: &SyntaxResult<JsSyntaxToken>,
    r_paren_token: &SyntaxResult<JsSyntaxToken>,
) -> Option<usize> {
    let get_slot = |token: &JsSyntaxToken| {
        setter
            .slots()
            .position(|slot| matches!(slot, SyntaxSlot::Token(slot_token) if slot_token == *token))
    };
    match (l_paren_token, r_paren_token) {
        (Ok(token), _) => get_slot(token).map(|slot| slot + 1),
        (Err(_), Ok(token)) => get_slot(token).and_then(|slot| slot.checked_sub(2)),
        (Err(_), Err(_)) => None,
    }
}

/// A missing function body: an empty block.
impl RecoverSlot for FunctionBodySlot {
    fn recover(recovery: Recovery, span: Span, templates: Vec<GlimmerTemplate>) -> Self {
        FunctionBodySlot::Recovered(Box::new(RecoveredBlock {
            body: templates
                .into_iter()
                .map(|template| Statement::GlimmerTemplate(Box::new(template)))
                .collect(),
            recovered: get_recovery_text(recovery),
            span,
        }))
    }
}

#[cfg(test)]
mod tests {
    use biome_js_syntax::{
        AnyJsClassMember, JsConstructorClassMember, JsGetterClassMember, JsMethodClassMember,
        JsSetterClassMember, TsMethodSignatureClassMember,
    };
    use biome_rowan::AstNode;

    use super::*;
    use crate::estree::convert::convert_file;
    use crate::estree::values::Text;
    use crate::gjs::{parse_file, FileKind, ParsedFile};

    fn convert(source: &str, kind: FileKind) -> Program {
        convert_file(&parse_file(source, kind), source).program
    }

    fn get_text<'a>(source: &'a str, text: &'a Text) -> &'a str {
        match text {
            Text::Source(span) => &source[span.start as usize..span.end as usize],
            Text::Owned(text) => text,
        }
    }

    fn get_function(statement: &Statement) -> &FunctionDeclaration {
        match statement {
            Statement::Declaration(Declaration::Function(function)) => function,
            other => panic!("expected a function declaration, got {other:?}"),
        }
    }

    fn get_init(statement: &Statement) -> &Expression {
        match statement {
            Statement::Declaration(Declaration::Variable(declaration)) => {
                match &declaration.declarations[0].init {
                    Some(init) => init,
                    None => panic!("expected an initializer"),
                }
            }
            other => panic!("expected a variable declaration, got {other:?}"),
        }
    }

    fn get_body(body: &FunctionBodySlot) -> &FunctionBody {
        match body {
            FunctionBodySlot::Body(body) => body,
            other => panic!("expected a body, got {other:?}"),
        }
    }

    fn get_identifier(pattern: &Pattern) -> &Identifier {
        match pattern {
            Pattern::Identifier(identifier) => identifier,
            other => panic!("expected an identifier, got {other:?}"),
        }
    }

    #[test]
    fn converts_function_declarations() {
        let source = "async function* f(a, b = 1, ...c) { 'use strict'; a; }";
        let program = convert(source, FileKind::Gjs);
        let function = get_function(&program.body[0]);
        assert_eq!(function.span, Span::new(0, source.len()));
        assert!(function.r#async && function.generator && !function.expression);
        assert_eq!(get_text(source, &get_identifier_name(&function.id)), "f");
        assert_eq!(function.params.len(), 3);
        let Pattern::Assignment(default) = &function.params[1] else {
            panic!("expected a default");
        };
        assert_eq!(default.span, Span::new(21, 26));
        assert!(matches!(default.right, Expression::Numeric(_)));
        let Pattern::Rest(rest) = &function.params[2] else {
            panic!("expected a rest element");
        };
        assert_eq!(rest.span, Span::new(28, 32));
        assert_eq!(get_identifier(&rest.argument).span, Span::new(31, 32));
        let body = get_body(&function.body);
        assert_eq!(body.span, Span::new(34, source.len()));
        // The directive comes first, then the statements.
        assert!(matches!(body.body[0], Statement::Directive(_)));
        assert!(matches!(body.body[1], Statement::Expression(_)));
    }

    fn get_identifier_name(id: &Option<Identifier>) -> Text {
        match id {
            Some(id) => id.name.clone(),
            None => panic!("expected an id"),
        }
    }

    #[test]
    fn converts_function_and_arrow_expressions() {
        let source = "const f = function g() {}, h = async x => x, k = () => { x; };";
        let program = convert(source, FileKind::Gjs);
        let Statement::Declaration(Declaration::Variable(declaration)) = &program.body[0] else {
            panic!("expected a declaration");
        };
        let inits: Vec<&Expression> = declaration
            .declarations
            .iter()
            .filter_map(|declarator| declarator.init.as_ref())
            .collect();
        let Expression::Function(function) = inits[0] else {
            panic!("expected a function expression");
        };
        assert_eq!(get_text(source, &get_identifier_name(&function.id)), "g");
        assert_eq!(function.span, Span::new(10, 25));
        let Expression::ArrowFunction(arrow) = inits[1] else {
            panic!("expected an arrow function");
        };
        assert!(arrow.expression && arrow.r#async && arrow.id.is_none());
        assert_eq!(arrow.span, Span::new(31, 43));
        assert_eq!(get_identifier(&arrow.params[0]).span, Span::new(37, 38));
        assert!(matches!(
            arrow.body,
            ArrowFunctionBody::Expression(Expression::Identifier(_))
        ));
        let Expression::ArrowFunction(arrow) = inits[2] else {
            panic!("expected an arrow function");
        };
        assert!(!arrow.expression && arrow.params.is_empty());
        let ArrowFunctionBody::Block(body) = &arrow.body else {
            panic!("expected a block body");
        };
        assert_eq!(body.span, Span::new(55, 61));
    }

    #[test]
    fn puts_parameter_parts_where_typescript_estree_does() {
        let source = "function f<T>(this: X, a?: number, { b }: T = {}, c?, ...d: T[]): void {}";
        let program = convert(source, FileKind::Gts);
        let function = get_function(&program.body[0]);
        assert!(function.type_parameters.is_some());
        assert!(function.return_type.is_some());
        let this = get_identifier(&function.params[0]);
        assert_eq!(get_text(source, &this.name), "this");
        assert_eq!(this.span, Span::new(14, 21));
        assert!(this.type_annotation.is_some());
        // The identifier's span covers its `?` and type annotation.
        let a = get_identifier(&function.params[1]);
        assert!(a.optional);
        assert_eq!(a.span, Span::new(23, 33));
        // With a default, the annotation goes on the left side.
        let Pattern::Assignment(default) = &function.params[2] else {
            panic!("expected a default");
        };
        assert_eq!(default.span, Span::new(35, 48));
        assert!(default.type_annotation.is_none() && !default.optional);
        let Pattern::Object(object) = &default.left else {
            panic!("expected an object pattern");
        };
        assert_eq!(object.span, Span::new(35, 43));
        assert!(object.type_annotation.is_some());
        let c = get_identifier(&function.params[3]);
        assert!(c.optional && c.type_annotation.is_none());
        assert_eq!(c.span, Span::new(50, 52));
        // A rest parameter's annotation goes on the rest element.
        let Pattern::Rest(rest) = &function.params[4] else {
            panic!("expected a rest element");
        };
        assert_eq!(rest.span, Span::new(54, 63));
        assert!(rest.type_annotation.is_some());
        assert!(get_identifier(&rest.argument).type_annotation.is_none());
    }

    #[test]
    fn converts_declared_functions_and_overloads() {
        let source = "function f(a: string): void;\nfunction f(a) {}\nexport default function (): void;\nexport default function () {}\n";
        let program = convert(source, FileKind::Gts);
        let Statement::Declaration(Declaration::TsDeclareFunction(overload)) = &program.body[0]
        else {
            panic!("expected a declared function, got {:?}", program.body[0]);
        };
        assert_eq!(overload.span, Span::new(0, 28));
        assert!(!overload.declare && overload.body.is_none());
        let Statement::ExportDefault(export) = &program.body[2] else {
            panic!("expected an export default");
        };
        let ExportDefaultValue::Declaration(Declaration::TsDeclareFunction(overload)) =
            &export.declaration
        else {
            panic!("expected a declared function");
        };
        assert!(overload.id.is_none());
        assert_eq!(overload.span, Span::new(61, 79));
        let Statement::ExportDefault(export) = &program.body[3] else {
            panic!("expected an export default");
        };
        let ExportDefaultValue::Declaration(Declaration::Function(function)) = &export.declaration
        else {
            panic!("expected a function");
        };
        assert!(function.id.is_none());
        assert_eq!(function.span, Span::new(95, 109));
    }

    fn find_member<Member: AstNode<Language = biome_js_syntax::JsLanguage>>(
        file: &ParsedFile,
    ) -> Member {
        match file.root.syntax().descendants().find_map(Member::cast) {
            Some(member) => member,
            None => panic!("expected a member"),
        }
    }

    fn make_converter<'a>(file: &'a ParsedFile, source: &'a str) -> Converter<'a> {
        Converter {
            file,
            source,
            is_ts: true,
        }
    }

    #[test]
    fn converts_method_values() {
        let source = "class A { async *m<T>(a) {} get g(): number { return 1 } set s(v) {} constructor(b, ...c) {} n(): void; }";
        let file = parse_file(source, FileKind::Gts);
        let converter = make_converter(&file, source);

        let method: JsMethodClassMember = find_member(&file);
        let value = converter.convert_method_function(MethodParts {
            member: method.syntax().clone(),
            async_token: method.async_token(),
            star_token: method.star_token(),
            type_parameters: method.type_parameters(),
            parameters: MethodParameters::List(method.parameters()),
            return_type: MethodReturnType::None,
            body: Some(method.body()),
        });
        let Expression::Function(function) = value else {
            panic!("expected a function expression");
        };
        // The value starts at the type parameters.
        assert_eq!(function.span, Span::new(18, 27));
        assert!(function.r#async && function.generator && function.id.is_none());

        let getter: JsGetterClassMember = find_member(&file);
        let value = converter.convert_method_function(MethodParts {
            member: getter.syntax().clone(),
            async_token: None,
            star_token: None,
            type_parameters: None,
            parameters: MethodParameters::Getter {
                l_paren_token: getter.l_paren_token(),
                r_paren_token: getter.r_paren_token(),
            },
            return_type: match getter.return_type() {
                Some(annotation) => MethodReturnType::Getter(annotation),
                None => MethodReturnType::None,
            },
            body: Some(getter.body()),
        });
        let Expression::Function(function) = value else {
            panic!("expected a function expression");
        };
        assert_eq!(function.span, Span::new(33, 56));
        assert!(function.params.is_empty() && function.return_type.is_some());

        let setter: JsSetterClassMember = find_member(&file);
        let value = converter.convert_method_function(MethodParts {
            member: setter.syntax().clone(),
            async_token: None,
            star_token: None,
            type_parameters: None,
            parameters: MethodParameters::Setter {
                l_paren_token: setter.l_paren_token(),
                parameter: setter.parameter(),
                r_paren_token: setter.r_paren_token(),
            },
            return_type: MethodReturnType::None,
            body: Some(setter.body()),
        });
        let Expression::Function(function) = value else {
            panic!("expected a function expression");
        };
        assert_eq!(function.span, Span::new(62, 68));
        assert_eq!(function.params.len(), 1);

        let constructor: JsConstructorClassMember = find_member(&file);
        let value = converter.convert_method_function(MethodParts {
            member: constructor.syntax().clone(),
            async_token: None,
            star_token: None,
            type_parameters: None,
            parameters: MethodParameters::Constructor(constructor.parameters()),
            return_type: MethodReturnType::None,
            body: Some(constructor.body()),
        });
        let Expression::Function(function) = value else {
            panic!("expected a function expression");
        };
        assert_eq!(function.params.len(), 2);
        assert!(matches!(function.params[1], Pattern::Rest(_)));

        let signature: TsMethodSignatureClassMember = find_member(&file);
        let value = converter.convert_method_function(MethodParts {
            member: signature.syntax().clone(),
            async_token: None,
            star_token: None,
            type_parameters: None,
            parameters: MethodParameters::List(signature.parameters()),
            return_type: match signature.return_type_annotation() {
                Some(annotation) => MethodReturnType::Return(annotation),
                None => MethodReturnType::None,
            },
            body: None,
        });
        // A method with no body ends with the member, after its `;`.
        let Expression::TsEmptyBodyFunction(function) = value else {
            panic!("expected an empty body function");
        };
        assert_eq!(function.span, Span::new(94, 103));
        assert!(function.body.is_none() && function.return_type.is_some());
    }

    #[test]
    fn puts_decorators_on_method_parameters() {
        let source = "class A { m(@d a, @e b = 1, @f c?, @g ...d) {} }";
        let file = parse_file(source, FileKind::Gts);
        let converter = make_converter(&file, source);
        let method: JsMethodClassMember = find_member(&file);
        let Ok(parameters) = method.parameters() else {
            panic!("expected parameters");
        };
        let params = converter.convert_parameters(&parameters);
        // Without a `?`, the span is the binding's.
        let a = get_identifier(&params[0]);
        assert_eq!(a.decorators.len(), 1);
        assert_eq!(a.span, Span::new(15, 16));
        let Pattern::Assignment(default) = &params[1] else {
            panic!("expected a default");
        };
        assert_eq!(default.decorators.len(), 1);
        assert_eq!(default.span, Span::new(18, 26));
        let b = get_identifier(&default.left);
        assert!(b.decorators.is_empty());
        assert_eq!(b.span, Span::new(21, 22));
        // With a `?`, the span starts at the decorators.
        let c = get_identifier(&params[2]);
        assert!(c.optional);
        assert_eq!(c.span, Span::new(28, 33));
        // A rest parameter's decorators are dropped.
        let Pattern::Rest(rest) = &params[3] else {
            panic!("expected a rest element");
        };
        assert!(rest.decorators.is_empty());
        assert_eq!(rest.span, Span::new(38, 42));
    }

    #[test]
    fn recovers_missing_bodies_and_parameters() {
        // `function f()` with no body.
        let source = "function f()";
        let program = convert(source, FileKind::Gjs);
        let function = get_function(&program.body[0]);
        let FunctionBodySlot::Recovered(body) = &function.body else {
            panic!("expected a recovered body, got {:?}", function.body);
        };
        assert_eq!(get_text(source, &body.recovered), "missing");
        assert_eq!(body.span, Span::empty(12));

        // An arrow function with no body gets an expression's stand-in.
        let source = "const f = () =>;";
        let program = convert(source, FileKind::Gjs);
        let Expression::ArrowFunction(arrow) = get_init(&program.body[0]) else {
            panic!("expected an arrow function");
        };
        let ArrowFunctionBody::Expression(Expression::Recovered(body)) = &arrow.body else {
            panic!("expected a recovered body, got {:?}", arrow.body);
        };
        assert_eq!(get_text(source, &body.recovered), "missing");
        assert_eq!(body.span, Span::empty(15));
        assert!(arrow.expression);
    }

    #[test]
    fn recovers_bogus_parameters() {
        let source = "function f(a, @d b) {}";
        let program = convert(source, FileKind::Gjs);
        let function = get_function(&program.body[0]);
        let Pattern::Recovered(parameter) = &function.params[1] else {
            panic!(
                "expected a recovered parameter, got {:?}",
                function.params[1]
            );
        };
        assert_eq!(get_text(source, &parameter.recovered), "bogus");
        assert_eq!(parameter.span, Span::new(14, 18));
    }

    #[test]
    fn recovers_a_missing_setter_parameter() {
        let source = "class A { set s() {} }";
        let file = parse_file(source, FileKind::Gjs);
        let converter = make_converter(&file, source);
        let Some(AnyJsClassMember::JsSetterClassMember(setter)) = file
            .root
            .syntax()
            .descendants()
            .find_map(AnyJsClassMember::cast)
        else {
            panic!("expected a setter");
        };
        let value = converter.convert_method_function(MethodParts {
            member: setter.syntax().clone(),
            async_token: None,
            star_token: None,
            type_parameters: None,
            parameters: MethodParameters::Setter {
                l_paren_token: setter.l_paren_token(),
                parameter: setter.parameter(),
                r_paren_token: setter.r_paren_token(),
            },
            return_type: MethodReturnType::None,
            body: Some(setter.body()),
        });
        let Expression::Function(function) = value else {
            panic!("expected a function expression");
        };
        let Pattern::Recovered(parameter) = &function.params[0] else {
            panic!("expected a recovered parameter, got {:?}", function.params);
        };
        assert_eq!(get_text(source, &parameter.recovered), "missing");
        assert_eq!(parameter.span, Span::empty(16));
    }
}
