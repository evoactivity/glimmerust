//! Imports and exports.

use biome_js_syntax::{
    AnyJsBinding, AnyJsBindingPattern, AnyJsCombinedSpecifier, AnyJsDeclarationClause,
    AnyJsExportClause, AnyJsExportDefaultDeclaration, AnyJsExportNamedSpecifier,
    AnyJsImportAssertionEntry, AnyJsImportClause, AnyJsLiteralExportName, AnyJsModuleSource,
    AnyJsNamedImportSpecifier, AnyTsModuleReference, AnyTsName, JsDefaultImportSpecifier, JsExport,
    JsImport, JsImportAssertion, JsName, JsNamedImportSpecifiers, JsNamespaceImportSpecifier,
    JsReferenceIdentifier, JsSyntaxKind, JsSyntaxNode, JsSyntaxToken, TsImportEqualsDeclaration,
};
use biome_rowan::{AstNode, AstNodeList, AstSeparatedList, SyntaxResult};

use super::{Converter, RecoverSlot};
use crate::estree::nodes::{self, *};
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
    fn convert_module_source<Recovered: RecoverSlot>(
        &self,
        source: SyntaxResult<AnyJsModuleSource>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> Result<StringLiteral, Recovered> {
        match source.map_err(|_| self.missing(parent, slot))? {
            AnyJsModuleSource::JsModuleSource(source) => match source.value_token() {
                Ok(token) => Ok(self.make_string_literal(&token)),
                Err(_) => Err(self.missing(source.syntax(), 0)),
            },
            // Only in GritQL patterns.
            AnyJsModuleSource::JsMetavariable(source) => Err(self.bogus(source.syntax())),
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

    /// An export. Its span starts at `export`, after any decorators, which
    /// oxc gives to the class that follows.
    pub(super) fn convert_export(&self, export: &JsExport) -> Statement {
        let mut statement = self.convert_export_clause(export);
        let decorators = export.decorators();
        if !decorators.is_empty() {
            let decorators = self.convert_decorators(&decorators);
            let class = match &mut statement {
                Statement::ExportNamed(export) => match &mut export.declaration {
                    Some(Declaration::Class(class)) => Some(class),
                    _ => None,
                },
                Statement::ExportDefault(export) => match &mut export.declaration {
                    ExportDefaultValue::Declaration(Declaration::Class(class)) => Some(class),
                    _ => None,
                },
                _ => None,
            };
            if let Some(class) = class {
                class.decorators.splice(0..0, decorators);
            }
        }
        statement
    }

    fn convert_export_clause(&self, export: &JsExport) -> Statement {
        let mut span = self.span(export.syntax());
        if let Ok(token) = export.export_token() {
            span.start = self.token_span(&token).start;
        }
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
            AnyJsExportClause::JsExportFromClause(clause) => {
                let exported = match clause.export_as() {
                    Some(export_as) => match self.convert_export_name(
                        export_as.exported_name(),
                        export_as.syntax(),
                        1,
                    ) {
                        Ok(exported) => Some(exported),
                        Err(recovered) => return recovered,
                    },
                    None => None,
                };
                let source = match self.convert_module_source(clause.source(), clause.syntax(), 4) {
                    Ok(source) => source,
                    Err(statement) => return statement,
                };
                Statement::ExportAll(Box::new(ExportAllDeclaration {
                    exported,
                    source,
                    attributes: self.convert_import_attributes(clause.assertion()),
                    export_kind: self.get_import_kind(clause.type_token()),
                    span,
                }))
            }
            AnyJsExportClause::TsExportAssignmentClause(clause) => {
                Statement::TsExportAssignment(Box::new(TsExportAssignment {
                    expression: self.convert_required_expression(
                        clause.expression(),
                        clause.syntax(),
                        1,
                    ),
                    span,
                }))
            }
            AnyJsExportClause::TsExportAsNamespaceClause(clause) => {
                let id = match self.convert_name(clause.name(), clause.syntax(), 2) {
                    Ok(id) => id,
                    Err(recovered) => return recovered,
                };
                Statement::TsNamespaceExport(Box::new(TsNamespaceExportDeclaration { id, span }))
            }
            AnyJsExportClause::TsExportDeclareClause(clause) => {
                // oxc gives `"type"` for every `declare` export.
                let declaration = match clause.declaration() {
                    Ok(declaration) => {
                        let mut declaration = self.convert_declaration_clause(&declaration);
                        self.mark_declare(&mut declaration, self.span(clause.syntax()).start);
                        declaration
                    }
                    Err(_) => self.missing(clause.syntax(), 1),
                };
                Statement::ExportNamed(Box::new(ExportNamedDeclaration {
                    declaration: Some(declaration),
                    specifiers: Vec::new(),
                    source: None,
                    export_kind: Text::Owned("type".into()),
                    attributes: Vec::new(),
                    span,
                }))
            }
        }
    }

    /// Sets `declare: true` on a declaration after `declare`, and starts
    /// its span at `declare`, as oxc does.
    fn mark_declare(&self, declaration: &mut Declaration, start: u32) {
        match declaration {
            Declaration::Variable(variable) => {
                variable.declare = true;
                variable.span.start = start;
            }
            Declaration::Class(class) => {
                class.declare = true;
                class.span.start = start;
            }
            // The other families' declarations stay placeholders until
            // they convert them.
            Declaration::TsImportEquals(_)
            | Declaration::Recovered(_)
            | Declaration::Unconverted(_) => {}
        }
    }

    /// An identifier from a name, or the stand-in for the whole statement
    /// when the name is missing.
    fn convert_name<Recovered: RecoverSlot>(
        &self,
        name: SyntaxResult<JsName>,
        parent: &JsSyntaxNode,
        slot: usize,
    ) -> Result<Identifier, Recovered> {
        let name = name.map_err(|_| self.missing(parent, slot))?;
        let token = name
            .value_token()
            .map_err(|_| self.missing(name.syntax(), 0))?;
        Ok(self.make_identifier(&token))
    }

    /// The declaration after `export`.
    fn convert_declaration_clause(&self, declaration: &AnyJsDeclarationClause) -> Declaration {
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

    /// `import a = require("b")` or `import a = b.c`. A missing part of
    /// the reference gives the stand-in for the whole declaration, as a
    /// missing import source does.
    pub(super) fn convert_import_equals(
        &self,
        declaration: &TsImportEqualsDeclaration,
    ) -> Declaration {
        let node = declaration.syntax();
        let id = self.convert_required(declaration.id(), node, 2, |binding| {
            self.convert_binding_pattern(&AnyJsBindingPattern::AnyJsBinding(binding.clone()))
        });
        let module_reference = match self.convert_module_reference(declaration) {
            Ok(reference) => reference,
            Err(recovered) => return recovered,
        };
        Declaration::TsImportEquals(Box::new(nodes::TsImportEqualsDeclaration {
            id,
            module_reference,
            import_kind: self.get_import_kind(declaration.type_token()),
            span: self.span(node),
        }))
    }

    fn convert_module_reference(
        &self,
        declaration: &TsImportEqualsDeclaration,
    ) -> Result<TsModuleReference, Declaration> {
        let reference = declaration
            .module_reference()
            .map_err(|_| self.missing(declaration.syntax(), 4))?;
        Ok(match reference {
            AnyTsModuleReference::TsExternalModuleReference(reference) => {
                let expression =
                    self.convert_module_source(reference.source(), reference.syntax(), 2)?;
                TsModuleReference::External(Box::new(TsExternalModuleReference {
                    expression,
                    span: self.span(reference.syntax()),
                }))
            }
            AnyTsModuleReference::AnyTsName(name) => match self.convert_entity_name(&name)? {
                TsModuleEntityName::Identifier(identifier) => {
                    TsModuleReference::Identifier(identifier)
                }
                TsModuleEntityName::QualifiedName(name) => TsModuleReference::QualifiedName(name),
            },
        })
    }

    /// `a` or `a.b.c` after `import x =`.
    fn convert_entity_name(&self, name: &AnyTsName) -> Result<TsModuleEntityName, Declaration> {
        match name {
            AnyTsName::JsReferenceIdentifier(reference) => {
                let token = reference
                    .value_token()
                    .map_err(|_| self.missing(reference.syntax(), 0))?;
                Ok(TsModuleEntityName::Identifier(Box::new(
                    self.make_identifier(&token),
                )))
            }
            AnyTsName::TsQualifiedName(qualified) => {
                let node = qualified.syntax();
                let left = qualified.left().map_err(|_| self.missing(node, 0))?;
                Ok(TsModuleEntityName::QualifiedName(Box::new(
                    TsModuleQualifiedName {
                        left: self.convert_entity_name(&left)?,
                        right: self.convert_name(qualified.right(), node, 2)?,
                        span: self.span(node),
                    },
                )))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::estree::convert::convert_file;
    use crate::estree::values::Span;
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

    fn get_source(source: &str, span: Span) -> &str {
        &source[span.start as usize..span.end as usize]
    }

    fn assert_recovered(statement: &Statement, span: Span) {
        match statement {
            Statement::Recovered(statement) => {
                assert_eq!(get_text("", &statement.recovered), "missing");
                assert_eq!(statement.span, span);
            }
            other => panic!("expected a recovered statement, got {other:?}"),
        }
    }

    #[test]
    fn converts_export_all() {
        let source = "export * from 'a';\nexport type * as b from 'c' with { type: 'json' };\nexport * as 'd e' from 'f';";
        let program = convert(source, FileKind::Gts);
        let Statement::ExportAll(export) = &program.body[0] else {
            panic!("expected an export all");
        };
        assert!(export.exported.is_none());
        assert_eq!(get_text(source, &export.export_kind), "value");
        assert_eq!(get_source(source, export.span), "export * from 'a';");
        let Statement::ExportAll(export) = &program.body[1] else {
            panic!("expected an export all");
        };
        assert!(
            matches!(&export.exported, Some(ModuleExportName::Identifier(name)) if get_text(source, &name.name) == "b")
        );
        assert_eq!(get_text(source, &export.export_kind), "type");
        assert_eq!(export.attributes.len(), 1);
        let Statement::ExportAll(export) = &program.body[2] else {
            panic!("expected an export all");
        };
        assert!(
            matches!(&export.exported, Some(ModuleExportName::String(name)) if get_text(source, &name.value) == "d e")
        );
    }

    #[test]
    fn converts_typescript_exports() {
        let source = "export = a;\nexport as namespace B;\nexport declare const c: number;";
        let program = convert(source, FileKind::Gts);
        let Statement::TsExportAssignment(assignment) = &program.body[0] else {
            panic!("expected an export assignment");
        };
        assert_eq!(get_source(source, assignment.span), "export = a;");
        assert!(matches!(&assignment.expression, Expression::Identifier(_)));
        let Statement::TsNamespaceExport(namespace) = &program.body[1] else {
            panic!("expected a namespace export");
        };
        assert_eq!(get_text(source, &namespace.id.name), "B");
        let Statement::ExportNamed(export) = &program.body[2] else {
            panic!("expected a named export");
        };
        assert_eq!(get_text(source, &export.export_kind), "type");
        let Some(Declaration::Variable(declaration)) = &export.declaration else {
            panic!("expected a variable declaration");
        };
        assert!(declaration.declare);
        // The declaration starts at `declare`, as oxc's does.
        assert_eq!(
            get_source(source, declaration.span),
            "declare const c: number;"
        );
    }

    #[test]
    fn converts_import_equals() {
        let source = "import a = require('b');\nimport type c = d.e.f;\nexport import g = h;";
        let program = convert(source, FileKind::Gts);
        let Statement::Declaration(Declaration::TsImportEquals(import)) = &program.body[0] else {
            panic!("expected an import equals");
        };
        assert!(matches!(&import.id, Pattern::Identifier(id) if get_text(source, &id.name) == "a"));
        assert_eq!(get_text(source, &import.import_kind), "value");
        let TsModuleReference::External(reference) = &import.module_reference else {
            panic!("expected an external reference");
        };
        assert_eq!(get_source(source, reference.span), "require('b')");
        assert_eq!(get_text(source, &reference.expression.value), "b");
        let Statement::Declaration(Declaration::TsImportEquals(import)) = &program.body[1] else {
            panic!("expected an import equals");
        };
        assert_eq!(get_text(source, &import.import_kind), "type");
        let TsModuleReference::QualifiedName(name) = &import.module_reference else {
            panic!("expected a qualified name");
        };
        assert_eq!(get_source(source, name.span), "d.e.f");
        assert_eq!(get_text(source, &name.right.name), "f");
        let TsModuleEntityName::QualifiedName(left) = &name.left else {
            panic!("expected a qualified name");
        };
        assert!(
            matches!(&left.left, TsModuleEntityName::Identifier(id) if get_text(source, &id.name) == "d")
        );
        let Statement::ExportNamed(export) = &program.body[2] else {
            panic!("expected a named export");
        };
        assert!(matches!(
            &export.declaration,
            Some(Declaration::TsImportEquals(import))
                if matches!(&import.module_reference, TsModuleReference::Identifier(_))
        ));
    }

    #[test]
    fn gives_decorators_before_export_to_the_class() {
        let source = "@a export @b class A {}\n@c export default class {}";
        let program = convert(source, FileKind::Gts);
        let Statement::ExportNamed(export) = &program.body[0] else {
            panic!("expected a named export");
        };
        // The export starts at `export`.
        assert_eq!(get_source(source, export.span), "export @b class A {}");
        let Some(Declaration::Class(class)) = &export.declaration else {
            panic!("expected a class");
        };
        let spans: Vec<&str> = class
            .decorators
            .iter()
            .map(|decorator| get_source(source, decorator.span))
            .collect();
        assert_eq!(spans, ["@a", "@b"]);
        let Statement::ExportDefault(export) = &program.body[1] else {
            panic!("expected a default export");
        };
        assert_eq!(get_source(source, export.span), "export default class {}");
        let ExportDefaultValue::Declaration(Declaration::Class(class)) = &export.declaration else {
            panic!("expected a class");
        };
        assert_eq!(class.decorators.len(), 1);
    }

    #[test]
    fn recovers_missing_parts_of_module_items() {
        // A missing source or name gives a stand-in for the whole item.
        let program = convert("export * from;", FileKind::Gts);
        assert_recovered(&program.body[0], Span::empty(13));
        let program = convert("export as namespace;", FileKind::Gts);
        assert_recovered(&program.body[0], Span::empty(19));
        let program = convert("import a = ;", FileKind::Gts);
        let Statement::Declaration(Declaration::Recovered(statement)) = &program.body[0] else {
            panic!(
                "expected a recovered declaration, got {:?}",
                program.body[0]
            );
        };
        assert_eq!(statement.span, Span::empty(10));
        let program = convert("import a = b.;", FileKind::Gts);
        let Statement::Declaration(Declaration::Recovered(statement)) = &program.body[0] else {
            panic!(
                "expected a recovered declaration, got {:?}",
                program.body[0]
            );
        };
        assert_eq!(statement.span, Span::empty(13));
        let program = convert("export =;", FileKind::Gts);
        let Statement::TsExportAssignment(assignment) = &program.body[0] else {
            panic!("expected an export assignment, got {:?}", program.body[0]);
        };
        assert!(
            matches!(&assignment.expression, Expression::Recovered(identifier) if identifier.span == Span::empty(8))
        );
    }
}
