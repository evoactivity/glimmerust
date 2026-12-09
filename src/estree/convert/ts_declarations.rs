//! TypeScript declarations: interfaces, type aliases, enums, modules and
//! `declare` statements.

use biome_js_syntax::{
    self as biome, AnyJsBindingPattern, AnyJsModuleSource, AnyTsEnumMemberName,
    AnyTsExternalModuleDeclarationBody, AnyTsIdentifierBinding, AnyTsModuleName, JsSyntaxKind,
    JsSyntaxNode, TsDeclareStatement, TsExternalModuleDeclaration, TsGlobalDeclaration,
};
use biome_rowan::{AstNode, AstNodeList, AstSeparatedList, SyntaxResult};

use super::Converter;
use crate::estree::nodes::*;
use crate::estree::values::{Span, Text};

impl Converter<'_> {
    /// `declare` before a declaration, which sets `declare: true` on it and
    /// starts its span at `declare`.
    pub(super) fn convert_declare_statement(&self, statement: &TsDeclareStatement) -> Declaration {
        let mut declaration =
            self.convert_required(statement.declaration(), statement.syntax(), 1, |clause| {
                self.convert_declaration_clause(clause)
            });
        mark_declared(&mut declaration, self.span(statement.syntax()));
        declaration
    }

    pub(super) fn convert_enum(&self, declaration: &biome::TsEnumDeclaration) -> Declaration {
        let node = declaration.syntax();
        let span = self.span(node);
        let members = declaration.members();
        Declaration::TsEnum(Box::new(TsEnumDeclaration {
            id: self.convert_required(declaration.id(), node, 2, |id| {
                self.convert_binding_pattern(&AnyJsBindingPattern::AnyJsBinding(id.clone()))
            }),
            body: TsEnumBody {
                // A member that Biome could not parse is left out, as there
                // is no stand-in for it.
                members: members
                    .iter()
                    .filter_map(Result::ok)
                    .map(|member| self.convert_enum_member(&member))
                    .collect(),
                span: self.get_braces_span(
                    &declaration.l_curly_token(),
                    &declaration.r_curly_token(),
                    span,
                ),
            },
            r#const: declaration.const_token().is_some(),
            declare: false,
            span,
        }))
    }

    fn convert_enum_member(&self, member: &biome::TsEnumMember) -> TsEnumMember {
        let (id, computed) = match member.name() {
            Ok(AnyTsEnumMemberName::TsLiteralEnumMemberName(name)) => (
                self.convert_required(name.value(), name.syntax(), 0, |token| match token.kind() {
                    JsSyntaxKind::JS_STRING_LITERAL => {
                        Expression::String(Box::new(self.make_string_literal(token)))
                    }
                    _ => Expression::Identifier(Box::new(self.make_identifier(token))),
                }),
                false,
            ),
            Ok(AnyTsEnumMemberName::JsComputedMemberName(name)) => {
                (self.convert_computed_member_name(&name), true)
            }
            Err(_) => (self.missing(member.syntax(), 0), false),
        };
        TsEnumMember {
            id,
            initializer: member
                .initializer()
                .map(|initializer| self.convert_initializer(&initializer)),
            computed,
            span: self.span(member.syntax()),
        }
    }

    /// `module "name" { }`, or `declare module "name";` with no body.
    pub(super) fn convert_external_module(
        &self,
        declaration: &TsExternalModuleDeclaration,
    ) -> Declaration {
        let node = declaration.syntax();
        let id = match declaration.source() {
            Ok(AnyJsModuleSource::JsModuleSource(source)) => match source.value_token() {
                Ok(token) => TsModuleName::String(Box::new(self.make_string_literal(&token))),
                Err(_) => TsModuleName::Name(self.missing(source.syntax(), 0)),
            },
            // Only in GritQL patterns.
            Ok(AnyJsModuleSource::JsMetavariable(source)) => {
                TsModuleName::Name(Pattern::Unconverted(self.unconverted(source.syntax())))
            }
            Err(_) => TsModuleName::Name(self.missing(node, 1)),
        };
        let kind = Text::Owned("module".into());
        let span = self.span(node);
        match declaration.body() {
            Some(AnyTsExternalModuleDeclarationBody::TsModuleBlock(block)) => {
                Declaration::TsModule(Box::new(TsModuleDeclaration {
                    id,
                    body: self.convert_module_block(&block),
                    kind,
                    declare: false,
                    global: false,
                    span,
                }))
            }
            Some(AnyTsExternalModuleDeclarationBody::TsEmptyExternalModuleDeclarationBody(_))
            | None => Declaration::TsBodilessModule(Box::new(TsBodilessModuleDeclaration {
                id,
                kind,
                declare: false,
                global: false,
                span,
            })),
        }
    }

    /// `global { }`, whose `id` is an identifier `global`.
    pub(super) fn convert_global(&self, declaration: &TsGlobalDeclaration) -> Declaration {
        let node = declaration.syntax();
        Declaration::TsModule(Box::new(TsModuleDeclaration {
            id: TsModuleName::Name(self.convert_required(
                declaration.global_token(),
                node,
                0,
                |token| Pattern::Identifier(Box::new(self.make_identifier(token))),
            )),
            body: self.convert_required_module_block(declaration.body(), node, 1),
            kind: Text::Owned("global".into()),
            declare: false,
            global: true,
            span: self.span(node),
        }))
    }

    /// An interface, which can also follow `export default`.
    pub(super) fn convert_interface(
        &self,
        declaration: &biome::TsInterfaceDeclaration,
    ) -> Declaration {
        let node = declaration.syntax();
        let span = self.span(node);
        Declaration::TsInterface(Box::new(TsInterfaceDeclaration {
            id: self.convert_required(declaration.id(), node, 1, |id| {
                self.convert_ts_identifier_binding(id)
            }),
            type_parameters: declaration
                .type_parameters()
                .map(|parameters| self.convert_type_parameters(&parameters)),
            extends: declaration
                .extends_clause()
                .map(|clause| {
                    self.convert_heritage_list(&clause.types())
                        .into_iter()
                        .map(|item| TsInterfaceHeritage {
                            expression: item.name,
                            type_arguments: item.type_arguments,
                            span: item.span,
                        })
                        .collect()
                })
                .unwrap_or_default(),
            body: TsInterfaceBody {
                body: declaration
                    .members()
                    .iter()
                    .map(|member| self.convert_type_member(&member))
                    .collect(),
                span: self.get_braces_span(
                    &declaration.l_curly_token(),
                    &declaration.r_curly_token(),
                    span,
                ),
            },
            declare: false,
            span,
        }))
    }

    /// `namespace a.b { }` or `module a { }`.
    pub(super) fn convert_module_declaration(
        &self,
        declaration: &biome::TsModuleDeclaration,
    ) -> Declaration {
        let node = declaration.syntax();
        let kind = match declaration.module_or_namespace() {
            Ok(token) if token.kind() == JsSyntaxKind::NAMESPACE_KW => "namespace",
            _ => "module",
        };
        Declaration::TsModule(Box::new(TsModuleDeclaration {
            id: match declaration.name() {
                Ok(name) => self.convert_module_name(&name),
                Err(_) => TsModuleName::Name(self.missing(node, 1)),
            },
            body: self.convert_required_module_block(declaration.body(), node, 2),
            kind: Text::Owned(kind.into()),
            declare: false,
            global: false,
            span: self.span(node),
        }))
    }

    fn convert_module_name(&self, name: &AnyTsModuleName) -> TsModuleName {
        match name {
            AnyTsModuleName::AnyTsIdentifierBinding(binding) => {
                TsModuleName::Name(self.convert_ts_identifier_binding(binding))
            }
            AnyTsModuleName::TsQualifiedModuleName(name) => {
                TsModuleName::Qualified(Box::new(TsQualifiedModuleName {
                    left: match name.left() {
                        Ok(left) => self.convert_module_name(&left),
                        Err(_) => TsModuleName::Name(self.missing(name.syntax(), 0)),
                    },
                    right: self.convert_required(name.right(), name.syntax(), 2, |right| {
                        self.convert_required(right.value_token(), right.syntax(), 0, |token| {
                            Pattern::Identifier(Box::new(self.make_identifier(token)))
                        })
                    }),
                    span: self.span(name.syntax()),
                }))
            }
        }
    }

    fn convert_required_module_block(
        &self,
        block: SyntaxResult<biome::TsModuleBlock>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> TsModuleBlock {
        match block {
            Ok(block) => self.convert_module_block(&block),
            Err(_) => TsModuleBlock {
                body: Vec::new(),
                recovered: Some(Text::Owned("missing".into())),
                span: Span::empty(self.get_missing_offset(parent, slot)),
            },
        }
    }

    fn convert_module_block(&self, block: &biome::TsModuleBlock) -> TsModuleBlock {
        TsModuleBlock {
            body: self.convert_module_items(&block.items()),
            recovered: None,
            span: self.span(block.syntax()),
        }
    }

    pub(super) fn convert_type_alias(
        &self,
        declaration: &biome::TsTypeAliasDeclaration,
    ) -> Declaration {
        let node = declaration.syntax();
        Declaration::TsTypeAlias(Box::new(TsTypeAliasDeclaration {
            id: self.convert_required(declaration.binding_identifier(), node, 1, |id| {
                self.convert_ts_identifier_binding(id)
            }),
            type_parameters: declaration
                .type_parameters()
                .map(|parameters| self.convert_type_parameters(&parameters)),
            type_annotation: self
                .convert_required(declaration.ty(), node, 4, |ty| self.convert_ts_type(ty)),
            declare: false,
            span: self.span(node),
        }))
    }

    /// The name of an interface, type alias or module.
    fn convert_ts_identifier_binding(&self, binding: &AnyTsIdentifierBinding) -> Pattern {
        match binding {
            AnyTsIdentifierBinding::TsIdentifierBinding(binding) => {
                self.convert_required(binding.name_token(), binding.syntax(), 0, |token| {
                    Pattern::Identifier(Box::new(self.make_identifier(token)))
                })
            }
            // Only in GritQL patterns.
            AnyTsIdentifierBinding::JsMetavariable(_) => {
                Pattern::Unconverted(self.unconverted(binding.syntax()))
            }
        }
    }
}

/// Sets `declare: true` on a declaration after `declare`, and starts its
/// span at `declare`, as oxc does.
pub(super) fn mark_declared(declaration: &mut Declaration, span: Span) {
    match declaration {
        Declaration::Variable(declaration) => {
            declaration.declare = true;
            declaration.span = span;
        }
        Declaration::Class(declaration) => {
            declaration.declare = true;
            declaration.span = span;
        }
        Declaration::Function(declaration) => {
            declaration.declare = true;
            declaration.span = span;
        }
        Declaration::TsDeclareFunction(declaration) => {
            declaration.declare = true;
            declaration.span = span;
        }
        Declaration::TsInterface(declaration) => {
            declaration.declare = true;
            declaration.span = span;
        }
        Declaration::TsTypeAlias(declaration) => {
            declaration.declare = true;
            declaration.span = span;
        }
        Declaration::TsEnum(declaration) => {
            declaration.declare = true;
            declaration.span = span;
        }
        Declaration::TsModule(declaration) => {
            declaration.declare = true;
            declaration.span = span;
        }
        Declaration::TsBodilessModule(declaration) => {
            declaration.declare = true;
            declaration.span = span;
        }
        // `declare import a = b` is not valid TypeScript, and oxc has no
        // `declare` key on `TSImportEqualsDeclaration`.
        Declaration::TsImportEquals(_) => {}
        Declaration::Recovered(_) | Declaration::Unconverted(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::convert_file;
    use crate::estree::nodes::*;
    use crate::estree::values::{Span, Text};
    use crate::gjs::{parse_file, FileKind};

    fn convert(source: &str) -> Program {
        convert_file(&parse_file(source, FileKind::Gts), source).program
    }

    fn get_text<'a>(source: &'a str, text: &'a Text) -> &'a str {
        match text {
            Text::Source(span) => &source[span.start as usize..span.end as usize],
            Text::Owned(text) => text,
        }
    }

    fn get_declaration(statement: &Statement) -> &Declaration {
        match statement {
            Statement::Declaration(declaration) => declaration,
            other => panic!("expected a declaration, got {other:?}"),
        }
    }

    fn get_module(statement: &Statement) -> &TsModuleDeclaration {
        match get_declaration(statement) {
            Declaration::TsModule(module) => module,
            other => panic!("expected a module, got {other:?}"),
        }
    }

    #[test]
    fn converts_interfaces_and_type_aliases() {
        let source = "interface I<T> extends A, B.C<T> { a: string }\ntype X<T> = string;";
        let program = convert(source);
        let Declaration::TsInterface(interface) = get_declaration(&program.body[0]) else {
            panic!("expected an interface");
        };
        assert!(matches!(interface.id, Pattern::Identifier(_)));
        assert!(interface.type_parameters.is_some());
        assert_eq!(interface.extends.len(), 2);
        assert!(matches!(
            interface.extends[1].expression,
            TsHeritageName::Member(_)
        ));
        assert_eq!(interface.extends[1].span, Span::new(26, 32));
        assert_eq!(interface.body.body.len(), 1);
        assert_eq!(interface.body.span, Span::new(33, 46));
        let Declaration::TsTypeAlias(alias) = get_declaration(&program.body[1]) else {
            panic!("expected a type alias");
        };
        assert!(!alias.declare);
        assert_eq!(alias.span, Span::new(47, 66));
    }

    #[test]
    fn converts_enums() {
        let source = "const enum E { A = 1, \"b\", [`c`] }";
        let program = convert(source);
        let Declaration::TsEnum(declaration) = get_declaration(&program.body[0]) else {
            panic!("expected an enum");
        };
        assert!(declaration.r#const);
        assert_eq!(declaration.body.span, Span::new(13, 34));
        let members = &declaration.body.members;
        assert!(matches!(members[0].id, Expression::Identifier(_)));
        assert!(matches!(
            members[0].initializer,
            Some(Expression::Numeric(_))
        ));
        assert!(matches!(members[1].id, Expression::String(_)));
        assert!(members[2].computed);
        assert_eq!(members[2].span, Span::new(27, 32));
    }

    #[test]
    fn converts_modules() {
        let source =
            "namespace a.b { x; }\nmodule \"m\" {}\ndeclare module \"n\";\ndeclare global {}";
        let program = convert(source);
        let module = get_module(&program.body[0]);
        assert_eq!(get_text(source, &module.kind), "namespace");
        let TsModuleName::Qualified(name) = &module.id else {
            panic!("expected a qualified name");
        };
        assert_eq!(name.span, Span::new(10, 13));
        assert_eq!(module.body.body.len(), 1);
        assert_eq!(module.body.span, Span::new(14, 20));
        let module = get_module(&program.body[1]);
        assert_eq!(get_text(source, &module.kind), "module");
        assert!(matches!(module.id, TsModuleName::String(_)));
        let Declaration::TsBodilessModule(module) = get_declaration(&program.body[2]) else {
            panic!("expected a module without a body");
        };
        assert!(module.declare);
        assert_eq!(module.span, Span::new(35, 54));
        let module = get_module(&program.body[3]);
        assert!(module.global && module.declare);
        assert_eq!(get_text(source, &module.kind), "global");
        assert!(matches!(
            module.id,
            TsModuleName::Name(Pattern::Identifier(_))
        ));
    }

    #[test]
    fn marks_declared_declarations() {
        let source = "declare const x: number;\ndeclare class A {}\ndeclare enum E {}";
        let program = convert(source);
        let Declaration::Variable(variable) = get_declaration(&program.body[0]) else {
            panic!("expected a variable declaration");
        };
        assert!(variable.declare);
        assert_eq!(variable.span, Span::new(0, 24));
        let Declaration::Class(class) = get_declaration(&program.body[1]) else {
            panic!("expected a class");
        };
        assert!(class.declare);
        assert_eq!(class.span, Span::new(25, 43));
        let Declaration::TsEnum(declaration) = get_declaration(&program.body[2]) else {
            panic!("expected an enum");
        };
        assert!(declaration.declare);
        assert_eq!(declaration.span, Span::new(44, 61));
    }

    #[test]
    fn recovers_missing_parts_of_declarations() {
        let source = "type A = ;\nnamespace b\nenum { C }";
        let program = convert(source);
        let Declaration::TsTypeAlias(alias) = get_declaration(&program.body[0]) else {
            panic!("expected a type alias");
        };
        let TsType::Recovered(ty) = &alias.type_annotation else {
            panic!("expected a recovered type");
        };
        assert_eq!(get_text(source, &ty.recovered), "missing");
        assert_eq!(ty.span, Span::empty(8));
        let module = get_module(&program.body[1]);
        assert_eq!(
            module
                .body
                .recovered
                .as_ref()
                .map(|text| get_text(source, text)),
            Some("missing")
        );
        assert_eq!(module.body.span, Span::empty(22));
        let Declaration::TsEnum(declaration) = get_declaration(&program.body[2]) else {
            panic!("expected an enum, got {:?}", program.body[2]);
        };
        let Pattern::Recovered(id) = &declaration.id else {
            panic!("expected a recovered name");
        };
        assert_eq!(id.span, Span::empty(27));
    }
}
