//! Imports and exports.

use biome_js_syntax::{
    AnyJsBinding, AnyJsCombinedSpecifier, AnyJsDeclarationClause, AnyJsExportClause,
    AnyJsExportDefaultDeclaration, AnyJsExportNamedSpecifier, AnyJsImportAssertionEntry,
    AnyJsImportClause, AnyJsLiteralExportName, AnyJsModuleSource, AnyJsNamedImportSpecifier,
    JsDefaultImportSpecifier, JsExport, JsImport, JsImportAssertion, JsNamedImportSpecifiers,
    JsNamespaceImportSpecifier, JsReferenceIdentifier, JsSyntaxKind, JsSyntaxNode, JsSyntaxToken,
    TsImportEqualsDeclaration,
};
use biome_rowan::{AstNode, AstSeparatedList, SyntaxResult};

use super::{Converter, RecoverSlot};
use crate::estree::nodes::*;
use crate::estree::values::Text;

/// The parts of an import clause, which differ in which ones they have.
struct ImportParts {
    specifiers: Vec<ImportDeclarationSpecifier>,
    source: SyntaxResult<AnyJsModuleSource>,
    /// The index of `source` in the clause.
    source_slot: usize,
    assertion: Option<JsImportAssertion>,
    type_token: Option<JsSyntaxToken>,
    phase_token: Option<JsSyntaxToken>,
}

impl Converter<'_> {
    pub(super) fn convert_import(&self, import: &JsImport) -> Statement {
        let Ok(clause) = import.import_clause() else {
            return self.missing(import.syntax(), 1);
        };
        let parts = match &clause {
            AnyJsImportClause::JsImportBareClause(clause) => ImportParts {
                specifiers: Vec::new(),
                source: clause.source(),
                source_slot: 0,
                assertion: clause.assertion(),
                type_token: None,
                phase_token: None,
            },
            AnyJsImportClause::JsImportDefaultClause(clause) => ImportParts {
                specifiers: vec![self.convert_default_specifier(
                    clause.default_specifier(),
                    clause.syntax(),
                    2,
                )],
                source: clause.source(),
                source_slot: 4,
                assertion: clause.assertion(),
                type_token: clause.type_token(),
                phase_token: clause.phase_token(),
            },
            AnyJsImportClause::JsImportNamedClause(clause) => ImportParts {
                specifiers: match clause.named_specifiers() {
                    Ok(named) => self.convert_named_specifiers(&named),
                    Err(_) => vec![self.missing(clause.syntax(), 1)],
                },
                source: clause.source(),
                source_slot: 3,
                assertion: clause.assertion(),
                type_token: clause.type_token(),
                phase_token: None,
            },
            AnyJsImportClause::JsImportNamespaceClause(clause) => ImportParts {
                specifiers: vec![self.convert_required(
                    clause.namespace_specifier(),
                    clause.syntax(),
                    2,
                    |specifier| self.convert_namespace_specifier(specifier),
                )],
                source: clause.source(),
                source_slot: 4,
                assertion: clause.assertion(),
                type_token: clause.type_token(),
                phase_token: clause.phase_token(),
            },
            AnyJsImportClause::JsImportCombinedClause(clause) => {
                let mut specifiers = vec![self.convert_default_specifier(
                    clause.default_specifier(),
                    clause.syntax(),
                    0,
                )];
                match clause.specifier() {
                    Ok(AnyJsCombinedSpecifier::JsNamedImportSpecifiers(named)) => {
                        specifiers.extend(self.convert_named_specifiers(&named))
                    }
                    Ok(AnyJsCombinedSpecifier::JsNamespaceImportSpecifier(namespace)) => {
                        specifiers.push(self.convert_namespace_specifier(&namespace))
                    }
                    Err(_) => specifiers.push(self.missing(clause.syntax(), 2)),
                }
                ImportParts {
                    specifiers,
                    source: clause.source(),
                    source_slot: 4,
                    assertion: clause.assertion(),
                    type_token: None,
                    phase_token: None,
                }
            }
        };
        let source =
            match self.convert_module_source(parts.source, clause.syntax(), parts.source_slot) {
                Ok(source) => source,
                Err(statement) => return statement,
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
        slot: usize,
    ) -> ImportDeclarationSpecifier {
        let Ok(specifier) = specifier else {
            return self.missing(parent, slot);
        };
        match self.convert_local_name(specifier.local_name(), specifier.syntax(), 0) {
            Ok(local) => ImportDeclarationSpecifier::Default(Box::new(ImportDefaultSpecifier {
                local,
                span: self.span(specifier.syntax()),
            })),
            Err(recovered) => recovered,
        }
    }

    fn convert_namespace_specifier(
        &self,
        specifier: &JsNamespaceImportSpecifier,
    ) -> ImportDeclarationSpecifier {
        match self.convert_local_name(specifier.local_name(), specifier.syntax(), 2) {
            Ok(local) => {
                ImportDeclarationSpecifier::Namespace(Box::new(ImportNamespaceSpecifier {
                    local,
                    span: self.span(specifier.syntax()),
                }))
            }
            Err(recovered) => recovered,
        }
    }

    fn convert_named_specifiers(
        &self,
        named: &JsNamedImportSpecifiers,
    ) -> Vec<ImportDeclarationSpecifier> {
        let list = named.specifiers();
        list.iter()
            .enumerate()
            .map(|(index, specifier)| match specifier {
                Ok(AnyJsNamedImportSpecifier::JsNamedImportSpecifier(specifier)) => {
                    let imported =
                        match self.convert_export_name(specifier.name(), specifier.syntax(), 1) {
                            Ok(imported) => imported,
                            Err(recovered) => return recovered,
                        };
                    let local = match self.convert_local_name(
                        specifier.local_name(),
                        specifier.syntax(),
                        3,
                    ) {
                        Ok(local) => local,
                        Err(recovered) => return recovered,
                    };
                    ImportDeclarationSpecifier::Named(Box::new(ImportSpecifier {
                        imported,
                        local,
                        import_kind: self.get_import_kind(specifier.type_token()),
                        span: self.span(specifier.syntax()),
                    }))
                }
                Ok(AnyJsNamedImportSpecifier::JsShorthandNamedImportSpecifier(specifier)) => {
                    match self.convert_local_name(specifier.local_name(), specifier.syntax(), 1) {
                        Ok(local) => ImportDeclarationSpecifier::Named(Box::new(ImportSpecifier {
                            imported: ModuleExportName::Identifier(Box::new(local.clone())),
                            local,
                            import_kind: self.get_import_kind(specifier.type_token()),
                            span: self.span(specifier.syntax()),
                        })),
                        Err(recovered) => recovered,
                    }
                }
                Ok(AnyJsNamedImportSpecifier::JsBogusNamedImportSpecifier(bogus)) => {
                    self.bogus(bogus.syntax())
                }
                Err(_) => self.missing(list.syntax(), 2 * index),
            })
            .collect()
    }

    /// The local name of an import specifier, or the stand-in for the
    /// specifier when the name is missing or bogus.
    fn convert_local_name<Recovered: RecoverSlot>(
        &self,
        binding: SyntaxResult<AnyJsBinding>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> Result<Identifier, Recovered> {
        let binding = binding.map_err(|_| self.missing(parent, slot))?;
        match &binding {
            AnyJsBinding::JsIdentifierBinding(identifier) => match identifier.name_token() {
                Ok(token) => Ok(self.make_identifier(&token)),
                Err(_) => Err(self.missing(identifier.syntax(), 0)),
            },
            AnyJsBinding::JsBogusBinding(_) | AnyJsBinding::JsMetavariable(_) => {
                Err(self.bogus(parent))
            }
        }
    }

    /// A name in an import or export: an identifier, or a string.
    fn convert_export_name<Recovered: RecoverSlot>(
        &self,
        name: SyntaxResult<AnyJsLiteralExportName>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> Result<ModuleExportName, Recovered> {
        let name = name.map_err(|_| self.missing(parent, slot))?;
        let AnyJsLiteralExportName::JsLiteralExportName(name) = name else {
            return Err(self.bogus(parent));
        };
        let token = name.value().map_err(|_| self.missing(name.syntax(), 0))?;
        Ok(if token.kind() == JsSyntaxKind::JS_STRING_LITERAL {
            ModuleExportName::String(Box::new(self.make_string_literal(&token)))
        } else {
            ModuleExportName::Identifier(Box::new(self.make_identifier(&token)))
        })
    }

    fn convert_reference_name(
        &self,
        reference: SyntaxResult<JsReferenceIdentifier>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> Result<ModuleExportName, AnyExportSpecifier> {
        let reference = reference.map_err(|_| self.missing(parent, slot))?;
        let token = reference
            .value_token()
            .map_err(|_| self.missing(reference.syntax(), 0))?;
        Ok(ModuleExportName::Identifier(Box::new(
            self.make_identifier(&token),
        )))
    }

    /// The source of an import or export, or the stand-in for the whole
    /// statement when the source is missing.
    fn convert_module_source(
        &self,
        source: SyntaxResult<AnyJsModuleSource>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> Result<StringLiteral, Statement> {
        match source.map_err(|_| self.missing(parent, slot))? {
            AnyJsModuleSource::JsModuleSource(source) => match source.value_token() {
                Ok(token) => Ok(self.make_string_literal(&token)),
                Err(_) => Err(self.missing(source.syntax(), 0)),
            },
            AnyJsModuleSource::JsMetavariable(source) => {
                Err(Statement::Unconverted(self.unconverted(source.syntax())))
            }
        }
    }

    fn convert_import_attributes(
        &self,
        assertion: Option<JsImportAssertion>,
    ) -> Vec<ImportAttribute> {
        let Some(assertion) = assertion else {
            return Vec::new();
        };
        // An attribute that is missing a part is left out.
        assertion
            .assertions()
            .iter()
            .filter_map(|entry| {
                let AnyJsImportAssertionEntry::JsImportAssertionEntry(entry) = entry.ok()? else {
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
            return self.missing(export.syntax(), 2);
        };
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
                Statement::ExportNamed(Box::new(ExportNamedDeclaration {
                    declaration: Some(self.convert_declaration_clause(declaration)),
                    specifiers: Vec::new(),
                    source: None,
                    export_kind,
                    attributes: Vec::new(),
                    span,
                }))
            }
            AnyJsExportClause::JsExportDefaultDeclarationClause(clause) => {
                let declaration = match clause.declaration() {
                    Ok(declaration) => ExportDefaultValue::Declaration(
                        self.convert_default_declaration(&declaration),
                    ),
                    Err(_) => ExportDefaultValue::Expression(self.missing(clause.syntax(), 1)),
                };
                Statement::ExportDefault(Box::new(ExportDefaultDeclaration {
                    declaration,
                    export_kind: self.get_import_kind(None),
                    span,
                }))
            }
            AnyJsExportClause::JsExportDefaultExpressionClause(clause) => {
                let expression =
                    self.convert_required_expression(clause.expression(), clause.syntax(), 1);
                Statement::ExportDefault(Box::new(ExportDefaultDeclaration {
                    declaration: ExportDefaultValue::Expression(expression),
                    export_kind: self.get_import_kind(None),
                    span,
                }))
            }
            AnyJsExportClause::JsExportNamedClause(clause) => {
                let list = clause.specifiers();
                let specifiers = list
                    .iter()
                    .enumerate()
                    .map(|(index, specifier)| {
                        let Ok(specifier) = specifier else {
                            return self.missing(list.syntax(), 2 * index);
                        };
                        let node = specifier.syntax();
                        let (local, exported, type_token) = match &specifier {
                            AnyJsExportNamedSpecifier::JsExportNamedShorthandSpecifier(
                                shorthand,
                            ) => {
                                let name =
                                    match self.convert_reference_name(shorthand.name(), node, 1) {
                                        Ok(name) => name,
                                        Err(recovered) => return recovered,
                                    };
                                (name.clone(), name, shorthand.type_token())
                            }
                            AnyJsExportNamedSpecifier::JsExportNamedSpecifier(named) => {
                                let local = match self.convert_reference_name(
                                    named.local_name(),
                                    node,
                                    1,
                                ) {
                                    Ok(local) => local,
                                    Err(recovered) => return recovered,
                                };
                                let exported = match self.convert_export_name(
                                    named.exported_name(),
                                    node,
                                    3,
                                ) {
                                    Ok(exported) => exported,
                                    Err(recovered) => return recovered,
                                };
                                (local, exported, named.type_token())
                            }
                        };
                        AnyExportSpecifier::Specifier(Box::new(ExportSpecifier {
                            local,
                            exported,
                            export_kind: self.get_import_kind(type_token),
                            span: self.span(node),
                        }))
                    })
                    .collect();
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
                let list = clause.specifiers();
                let specifiers = list
                    .iter()
                    .enumerate()
                    .map(|(index, specifier)| {
                        let Ok(specifier) = specifier else {
                            return self.missing(list.syntax(), 2 * index);
                        };
                        let node = specifier.syntax();
                        let local = match self.convert_export_name(specifier.source_name(), node, 1)
                        {
                            Ok(local) => local,
                            Err(recovered) => return recovered,
                        };
                        let exported = match specifier.export_as() {
                            Some(export_as) => match self.convert_export_name(
                                export_as.exported_name(),
                                export_as.syntax(),
                                1,
                            ) {
                                Ok(exported) => exported,
                                Err(recovered) => return recovered,
                            },
                            None => local.clone(),
                        };
                        AnyExportSpecifier::Specifier(Box::new(ExportSpecifier {
                            local,
                            exported,
                            export_kind: self.get_import_kind(specifier.type_token()),
                            span: self.span(node),
                        }))
                    })
                    .collect();
                let source = match self.convert_module_source(clause.source(), clause.syntax(), 5) {
                    Ok(source) => source,
                    Err(statement) => return statement,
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
            // Modules family.
            AnyJsExportClause::JsExportFromClause(_)
            | AnyJsExportClause::TsExportAsNamespaceClause(_)
            | AnyJsExportClause::TsExportAssignmentClause(_)
            | AnyJsExportClause::TsExportDeclareClause(_) => {
                Statement::Unconverted(self.unconverted(export.syntax()))
            }
        }
    }

    /// The declaration after `export`.
    pub(super) fn convert_declaration_clause(
        &self,
        declaration: &AnyJsDeclarationClause,
    ) -> Declaration {
        match declaration {
            AnyJsDeclarationClause::JsVariableDeclarationClause(clause) => {
                self.convert_required(clause.declaration(), clause.syntax(), 0, |declaration| {
                    Declaration::Variable(Box::new(
                        self.convert_variable_declaration(declaration, clause.syntax()),
                    ))
                })
            }
            // Classes family.
            AnyJsDeclarationClause::JsClassDeclaration(class) => {
                Declaration::Class(Box::new(self.convert_class_declaration(class)))
            }
            // Functions family.
            AnyJsDeclarationClause::JsFunctionDeclaration(function) => {
                self.convert_function_declaration(function)
            }
            AnyJsDeclarationClause::TsDeclareFunctionDeclaration(function) => {
                self.convert_declare_function(function)
            }
            // TS declarations family.
            AnyJsDeclarationClause::TsEnumDeclaration(declaration) => {
                self.convert_enum(declaration)
            }
            AnyJsDeclarationClause::TsExternalModuleDeclaration(declaration) => {
                self.convert_external_module(declaration)
            }
            AnyJsDeclarationClause::TsGlobalDeclaration(declaration) => {
                self.convert_global(declaration)
            }
            AnyJsDeclarationClause::TsInterfaceDeclaration(declaration) => {
                self.convert_interface(declaration)
            }
            AnyJsDeclarationClause::TsModuleDeclaration(declaration) => {
                self.convert_module_declaration(declaration)
            }
            AnyJsDeclarationClause::TsTypeAliasDeclaration(declaration) => {
                self.convert_type_alias(declaration)
            }
            // Modules family.
            AnyJsDeclarationClause::TsImportEqualsDeclaration(declaration) => {
                self.convert_import_equals(declaration)
            }
        }
    }

    /// The class, function or interface after `export default`.
    fn convert_default_declaration(
        &self,
        declaration: &AnyJsExportDefaultDeclaration,
    ) -> Declaration {
        match declaration {
            // Classes family.
            AnyJsExportDefaultDeclaration::JsClassExportDefaultDeclaration(class) => {
                Declaration::Class(Box::new(self.convert_class_export_default(class)))
            }
            // Functions family.
            AnyJsExportDefaultDeclaration::JsFunctionExportDefaultDeclaration(function) => {
                self.convert_function_export_default(function)
            }
            AnyJsExportDefaultDeclaration::TsDeclareFunctionExportDefaultDeclaration(function) => {
                self.convert_declare_function_export_default(function)
            }
            // TS declarations family.
            AnyJsExportDefaultDeclaration::TsInterfaceDeclaration(declaration) => {
                self.convert_interface(declaration)
            }
        }
    }

    /// `import a = require("b")` or `import a = b.c`.
    pub(super) fn convert_import_equals(
        &self,
        declaration: &TsImportEqualsDeclaration,
    ) -> Declaration {
        Declaration::Unconverted(self.unconverted(declaration.syntax()))
    }
}
