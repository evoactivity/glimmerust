//! Functions, arrow functions and parameters.

use biome_js_syntax::{
    AnyJsConstructorParameter, AnyJsFormalParameter, AnyJsParameter, JsArrowFunctionExpression,
    JsConstructorParameters, JsFunctionBody, JsFunctionDeclaration,
    JsFunctionExportDefaultDeclaration, JsFunctionExpression, JsParameters, JsSyntaxNode,
    JsSyntaxToken, TsDeclareFunctionDeclaration, TsDeclareFunctionExportDefaultDeclaration,
    TsReturnTypeAnnotation, TsTypeAnnotation, TsTypeParameters,
};
use biome_rowan::{AstNode, SyntaxResult};

use super::Converter;
use crate::estree::nodes::*;

/// The parts of a method, getter, setter or constructor, of a class or an
/// object, that become its function value. The classes and expressions
/// families build it, and [Converter::convert_method_function] converts it.
#[expect(dead_code, reason = "the classes and expressions families build it")]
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
#[expect(dead_code, reason = "the classes and expressions families build it")]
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
#[expect(dead_code, reason = "the classes and expressions families build it")]
pub(super) enum MethodReturnType {
    None,
    Return(TsReturnTypeAnnotation),
    Getter(TsTypeAnnotation),
}

impl Converter<'_> {
    pub(super) fn convert_function_declaration(
        &self,
        function: &JsFunctionDeclaration,
    ) -> Declaration {
        Declaration::Unconverted(self.unconverted(function.syntax()))
    }

    /// `declare function f(): void;`, or an overload, which has no body.
    pub(super) fn convert_declare_function(
        &self,
        function: &TsDeclareFunctionDeclaration,
    ) -> Declaration {
        Declaration::Unconverted(self.unconverted(function.syntax()))
    }

    /// The function of `export default function`, whose `id` can be `None`.
    pub(super) fn convert_function_export_default(
        &self,
        function: &JsFunctionExportDefaultDeclaration,
    ) -> Declaration {
        Declaration::Unconverted(self.unconverted(function.syntax()))
    }

    /// An overload of `export default function`, which has no body.
    pub(super) fn convert_declare_function_export_default(
        &self,
        function: &TsDeclareFunctionExportDefaultDeclaration,
    ) -> Declaration {
        Declaration::Unconverted(self.unconverted(function.syntax()))
    }

    pub(super) fn convert_function_expression(
        &self,
        function: &JsFunctionExpression,
    ) -> Expression {
        Expression::Unconverted(self.unconverted(function.syntax()))
    }

    pub(super) fn convert_arrow_function(
        &self,
        function: &JsArrowFunctionExpression,
    ) -> Expression {
        Expression::Unconverted(self.unconverted(function.syntax()))
    }

    /// The `FunctionExpression` value of a method, getter, setter or
    /// constructor, or `TSEmptyBodyFunctionExpression` when it has no body.
    #[expect(dead_code, reason = "the classes and expressions families call it")]
    pub(super) fn convert_method_function(&self, parts: MethodParts) -> Expression {
        Expression::Unconverted(self.unconverted(&parts.member))
    }

    #[expect(
        dead_code,
        reason = "the functions family calls it for parameter lists"
    )]
    pub(super) fn convert_parameter(&self, parameter: &AnyJsParameter) -> Pattern {
        match parameter {
            AnyJsParameter::AnyJsFormalParameter(parameter) => {
                self.convert_formal_parameter(parameter)
            }
            // Functions family.
            AnyJsParameter::JsRestParameter(_) | AnyJsParameter::TsThisParameter(_) => {
                Pattern::Unconverted(self.unconverted(parameter.syntax()))
            }
        }
    }

    #[expect(dead_code, reason = "the functions family calls it for constructors")]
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
            // Functions family.
            AnyJsConstructorParameter::JsRestParameter(_) => {
                Pattern::Unconverted(self.unconverted(parameter.syntax()))
            }
        }
    }

    /// A parameter, which is also the parameter of a setter.
    #[expect(dead_code, reason = "the functions family calls it")]
    pub(super) fn convert_formal_parameter(&self, parameter: &AnyJsFormalParameter) -> Pattern {
        match parameter {
            AnyJsFormalParameter::JsBogusParameter(bogus) => self.bogus(bogus.syntax()),
            // Functions family.
            AnyJsFormalParameter::JsFormalParameter(_)
            // Only in GritQL patterns.
            | AnyJsFormalParameter::JsMetavariable(_) => {
                Pattern::Unconverted(self.unconverted(parameter.syntax()))
            }
        }
    }
}
