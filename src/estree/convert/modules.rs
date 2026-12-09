//! Imports and exports.

use biome_js_syntax::{
    AnyJsBinding, AnyJsCombinedSpecifier, AnyJsDeclarationClause, AnyJsExportClause,
    AnyJsExportDefaultDeclaration, AnyJsExportNamedSpecifier, AnyJsImportClause,
    AnyJsLiteralExportName, AnyJsModuleSource, AnyJsNamedImportSpecifier, JsDefaultImportSpecifier,
    JsExport, JsImport, JsImportAssertion, JsNamedImportSpecifiers, JsNamespaceImportSpecifier,
    JsReferenceIdentifier, JsSyntaxKind, JsSyntaxNode, JsSyntaxToken,
};
use biome_rowan::{AstNode, AstSeparatedList, SyntaxResult};

use super::Converter;
use crate::estree::nodes::*;
use crate::estree::values::Text;

/// The parts of an import clause, which differ in which ones they have.
struct ImportParts {
    specifiers: Vec<ImportDeclarationSpecifier>,
    source: SyntaxResult<AnyJsModuleSource>,
    assertion: Option<JsImportAssertion>,
    type_token: Option<JsSyntaxToken>,
    phase_token: Option<JsSyntaxToken>,
}

impl Converter<'_> {
    pub(super) fn convert_import(&self, import: &JsImport) -> Statement {
        let Ok(clause) = import.import_clause() else {
            return Statement::Unconverted(self.missing(import.syntax()));
        };
        let parts = match &clause {
            AnyJsImportClause::JsImportBareClause(clause) => ImportParts {
                specifiers: Vec::new(),
                source: clause.source(),
                assertion: clause.assertion(),
                type_token: None,
                phase_token: None,
            },
            AnyJsImportClause::JsImportDefaultClause(clause) => ImportParts {
                specifiers: vec![
                    self.convert_default_specifier(clause.default_specifier(), clause.syntax())
                ],
                source: clause.source(),
                assertion: clause.assertion(),
                type_token: clause.type_token(),
                phase_token: clause.phase_token(),
            },
            AnyJsImportClause::JsImportNamedClause(clause) => ImportParts {
                specifiers: match clause.named_specifiers() {
                    Ok(named) => self.convert_named_specifiers(&named),
                    Err(_) => vec![ImportDeclarationSpecifier::Unconverted(
                        self.missing(clause.syntax()),
                    )],
                },
                source: clause.source(),
                assertion: clause.assertion(),
                type_token: clause.type_token(),
                phase_token: None,
            },
            AnyJsImportClause::JsImportNamespaceClause(clause) => ImportParts {
                specifiers: vec![match clause.namespace_specifier() {
                    Ok(specifier) => self.convert_namespace_specifier(&specifier),
                    Err(_) => {
                        ImportDeclarationSpecifier::Unconverted(self.missing(clause.syntax()))
                    }
                }],
                source: clause.source(),
                assertion: clause.assertion(),
                type_token: clause.type_token(),
                phase_token: clause.phase_token(),
            },
            AnyJsImportClause::JsImportCombinedClause(clause) => {
                let mut specifiers = vec![
                    self.convert_default_specifier(clause.default_specifier(), clause.syntax())
                ];
                match clause.specifier() {
                    Ok(AnyJsCombinedSpecifier::JsNamedImportSpecifiers(named)) => {
                        specifiers.extend(self.convert_named_specifiers(&named))
                    }
                    Ok(AnyJsCombinedSpecifier::JsNamespaceImportSpecifier(namespace)) => {
                        specifiers.push(self.convert_namespace_specifier(&namespace))
                    }
                    Err(_) => specifiers.push(ImportDeclarationSpecifier::Unconverted(
                        self.missing(clause.syntax()),
                    )),
                }
                ImportParts {
                    specifiers,
                    source: clause.source(),
                    assertion: clause.assertion(),
                    type_token: None,
                    phase_token: None,
                }
            }
        };
        let Some(source) = self.convert_module_source(parts.source) else {
            return Statement::Unconverted(self.unconverted(import.syntax()));
        };
        Statement::Import(Box::new(ImportDeclaration {
            specifiers: parts.specifiers,
            source,
            phase: parts.phase_token.map(|token| self.token_text(&token)),
            attributes: self.convert_import_attributes(parts.assertion),
            import_kind: self.get_import_kind(parts.type_token),
            span: self.span(import.syntax()),
        }))
    }

    fn convert_default_specifier(
        &self,
        specifier: SyntaxResult<JsDefaultImportSpecifier>,
        parent: &JsSyntaxNode,
    ) -> ImportDeclarationSpecifier {
        let Ok(specifier) = specifier else {
            return ImportDeclarationSpecifier::Unconverted(self.missing(parent));
        };
        match self.convert_local_name(specifier.local_name()) {
            Some(local) => ImportDeclarationSpecifier::Default(Box::new(ImportDefaultSpecifier {
                local,
                span: self.span(specifier.syntax()),
            })),
            None => ImportDeclarationSpecifier::Unconverted(self.unconverted(specifier.syntax())),
        }
    }

    fn convert_namespace_specifier(
        &self,
        specifier: &JsNamespaceImportSpecifier,
    ) -> ImportDeclarationSpecifier {
        match self.convert_local_name(specifier.local_name()) {
            Some(local) => {
                ImportDeclarationSpecifier::Namespace(Box::new(ImportNamespaceSpecifier {
                    local,
                    span: self.span(specifier.syntax()),
                }))
            }
            None => ImportDeclarationSpecifier::Unconverted(self.unconverted(specifier.syntax())),
        }
    }

    fn convert_named_specifiers(
        &self,
        named: &JsNamedImportSpecifiers,
    ) -> Vec<ImportDeclarationSpecifier> {
        named
            .specifiers()
            .iter()
            .map(|specifier| match specifier {
                Ok(AnyJsNamedImportSpecifier::JsNamedImportSpecifier(specifier)) => {
                    let imported = specifier
                        .name()
                        .ok()
                        .and_then(|name| self.convert_export_name(&name));
                    match (imported, self.convert_local_name(specifier.local_name())) {
                        (Some(imported), Some(local)) => {
                            ImportDeclarationSpecifier::Named(Box::new(ImportSpecifier {
                                imported,
                                local,
                                import_kind: self.get_import_kind(specifier.type_token()),
                                span: self.span(specifier.syntax()),
                            }))
                        }
                        _ => ImportDeclarationSpecifier::Unconverted(
                            self.unconverted(specifier.syntax()),
                        ),
                    }
                }
                Ok(AnyJsNamedImportSpecifier::JsShorthandNamedImportSpecifier(specifier)) => {
                    match self.convert_local_name(specifier.local_name()) {
                        Some(local) => {
                            ImportDeclarationSpecifier::Named(Box::new(ImportSpecifier {
                                imported: ModuleExportName::Identifier(Box::new(local.clone())),
                                local,
                                import_kind: self.get_import_kind(specifier.type_token()),
                                span: self.span(specifier.syntax()),
                            }))
                        }
                        None => ImportDeclarationSpecifier::Unconverted(
                            self.unconverted(specifier.syntax()),
                        ),
                    }
                }
                Ok(specifier) => {
                    ImportDeclarationSpecifier::Unconverted(self.unconverted(specifier.syntax()))
                }
                Err(_) => ImportDeclarationSpecifier::Unconverted(self.missing(named.syntax())),
            })
            .collect()
    }

    fn convert_local_name(&self, binding: SyntaxResult<AnyJsBinding>) -> Option<Identifier> {
        self.convert_binding(&binding.ok()?)
    }

    /// A name in an import or export: an identifier, or a string.
    fn convert_export_name(&self, name: &AnyJsLiteralExportName) -> Option<ModuleExportName> {
        let AnyJsLiteralExportName::JsLiteralExportName(name) = name else {
            return None;
        };
        let token = name.value().ok()?;
        Some(if token.kind() == JsSyntaxKind::JS_STRING_LITERAL {
            ModuleExportName::String(Box::new(self.make_string_literal(&token)))
        } else {
            ModuleExportName::Identifier(Box::new(self.make_identifier(&token)))
        })
    }

    fn convert_reference_name(
        &self,
        reference: &JsReferenceIdentifier,
    ) -> Option<ModuleExportName> {
        let token = reference.value_token().ok()?;
        Some(ModuleExportName::Identifier(Box::new(
            self.make_identifier(&token),
        )))
    }

    fn convert_module_source(
        &self,
        source: SyntaxResult<AnyJsModuleSource>,
    ) -> Option<StringLiteral> {
        match source.ok()? {
            AnyJsModuleSource::JsModuleSource(source) => {
                Some(self.make_string_literal(&source.value_token().ok()?))
            }
            AnyJsModuleSource::JsMetavariable(_) => None,
        }
    }

    fn convert_import_attributes(
        &self,
        assertion: Option<JsImportAssertion>,
    ) -> Vec<ImportAttribute> {
        let Some(assertion) = assertion else {
            return Vec::new();
        };
        assertion
            .assertions()
            .iter()
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let biome_js_syntax::AnyJsImportAssertionEntry::JsImportAssertionEntry(entry) =
                    entry
                else {
                    return None;
                };
                let key_token = entry.key().ok()?;
                let key = if key_token.kind() == JsSyntaxKind::JS_STRING_LITERAL {
                    ModuleExportName::String(Box::new(self.make_string_literal(&key_token)))
                } else {
                    ModuleExportName::Identifier(Box::new(self.make_identifier(&key_token)))
                };
                Some(ImportAttribute {
                    key,
                    value: self.make_string_literal(&entry.value_token().ok()?),
                    span: self.span(entry.syntax()),
                })
            })
            .collect()
    }

    pub(super) fn convert_export(&self, export: &JsExport) -> Statement {
        let span = self.span(export.syntax());
        let Ok(clause) = export.export_clause() else {
            return Statement::Unconverted(self.missing(export.syntax()));
        };
        let unconverted = || Statement::Unconverted(self.unconverted(export.syntax()));
        match &clause {
            AnyJsExportClause::AnyJsDeclarationClause(declaration) => {
                // oxc gives `"type"` for interfaces, type aliases and
                // `declare` declarations, which Biome reads as
                // `TsExportDeclareClause`.
                let is_type = matches!(
                    declaration,
                    AnyJsDeclarationClause::TsInterfaceDeclaration(_)
                        | AnyJsDeclarationClause::TsTypeAliasDeclaration(_)
                );
                let export_kind = Text::Owned(if is_type { "type" } else { "value" }.into());
                let declaration = match declaration {
                    AnyJsDeclarationClause::JsVariableDeclarationClause(clause) => {
                        match clause.declaration() {
                            Ok(declaration) => Declaration::Variable(Box::new(
                                self.convert_variable_declaration(&declaration, clause.syntax()),
                            )),
                            Err(_) => Declaration::Unconverted(self.missing(clause.syntax())),
                        }
                    }
                    AnyJsDeclarationClause::JsClassDeclaration(class) => {
                        Declaration::Class(Box::new(self.convert_class_declaration(class)))
                    }
                    other => Declaration::Unconverted(self.unconverted(other.syntax())),
                };
                Statement::ExportNamed(Box::new(ExportNamedDeclaration {
                    declaration: Some(declaration),
                    specifiers: Vec::new(),
                    source: None,
                    export_kind,
                    attributes: Vec::new(),
                    span,
                }))
            }
            AnyJsExportClause::JsExportDefaultDeclarationClause(clause) => {
                let declaration = match clause.declaration() {
                    Ok(AnyJsExportDefaultDeclaration::JsClassExportDefaultDeclaration(class)) => {
                        ExportDefaultValue::Class(Box::new(
                            self.convert_class_export_default(&class),
                        ))
                    }
                    Ok(other) => ExportDefaultValue::Expression(Expression::Unconverted(
                        self.unconverted(other.syntax()),
                    )),
                    Err(_) => ExportDefaultValue::Expression(Expression::Unconverted(
                        self.missing(clause.syntax()),
                    )),
                };
                Statement::ExportDefault(Box::new(ExportDefaultDeclaration {
                    declaration,
                    export_kind: self.get_import_kind(None),
                    span,
                }))
            }
            AnyJsExportClause::JsExportDefaultExpressionClause(clause) => {
                let expression =
                    self.convert_required_expression(clause.expression(), clause.syntax());
                Statement::ExportDefault(Box::new(ExportDefaultDeclaration {
                    declaration: ExportDefaultValue::Expression(expression),
                    export_kind: self.get_import_kind(None),
                    span,
                }))
            }
            AnyJsExportClause::JsExportNamedClause(clause) => {
                let mut specifiers = Vec::new();
                for specifier in clause.specifiers().iter() {
                    let Ok(specifier) = specifier else {
                        return unconverted();
                    };
                    let (local, exported, type_token) = match &specifier {
                        AnyJsExportNamedSpecifier::JsExportNamedShorthandSpecifier(shorthand) => {
                            let Some(name) = shorthand
                                .name()
                                .ok()
                                .and_then(|name| self.convert_reference_name(&name))
                            else {
                                return unconverted();
                            };
                            (name.clone(), name, shorthand.type_token())
                        }
                        AnyJsExportNamedSpecifier::JsExportNamedSpecifier(named) => {
                            let local = named
                                .local_name()
                                .ok()
                                .and_then(|name| self.convert_reference_name(&name));
                            let exported = named
                                .exported_name()
                                .ok()
                                .and_then(|name| self.convert_export_name(&name));
                            let (Some(local), Some(exported)) = (local, exported) else {
                                return unconverted();
                            };
                            (local, exported, named.type_token())
                        }
                    };
                    specifiers.push(ExportSpecifier {
                        local,
                        exported,
                        export_kind: self.get_import_kind(type_token),
                        span: self.span(specifier.syntax()),
                    });
                }
                Statement::ExportNamed(Box::new(ExportNamedDeclaration {
                    declaration: None,
                    specifiers,
                    source: None,
                    export_kind: self.get_import_kind(clause.type_token()),
                    attributes: Vec::new(),
                    span,
                }))
            }
            AnyJsExportClause::JsExportNamedFromClause(clause) => {
                let mut specifiers = Vec::new();
                for specifier in clause.specifiers().iter() {
                    let Ok(specifier) = specifier else {
                        return unconverted();
                    };
                    let Some(local) = specifier
                        .source_name()
                        .ok()
                        .and_then(|name| self.convert_export_name(&name))
                    else {
                        return unconverted();
                    };
                    let exported = match specifier.export_as() {
                        Some(export_as) => match export_as
                            .exported_name()
                            .ok()
                            .and_then(|name| self.convert_export_name(&name))
                        {
                            Some(exported) => exported,
                            None => return unconverted(),
                        },
                        None => local.clone(),
                    };
                    specifiers.push(ExportSpecifier {
                        local,
                        exported,
                        export_kind: self.get_import_kind(specifier.type_token()),
                        span: self.span(specifier.syntax()),
                    });
                }
                let Some(source) = self.convert_module_source(clause.source()) else {
                    return unconverted();
                };
                Statement::ExportNamed(Box::new(ExportNamedDeclaration {
                    declaration: None,
                    specifiers,
                    source: Some(source),
                    export_kind: self.get_import_kind(clause.type_token()),
                    attributes: self.convert_import_attributes(clause.assertion()),
                    span,
                }))
            }
            _ => unconverted(),
        }
    }
}
