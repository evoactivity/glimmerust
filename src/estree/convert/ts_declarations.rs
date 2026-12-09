//! TypeScript declarations: interfaces, type aliases, enums, modules and
//! `declare` statements.

use biome_js_syntax::{
    TsDeclareStatement, TsEnumDeclaration, TsExternalModuleDeclaration, TsGlobalDeclaration,
    TsInterfaceDeclaration, TsModuleDeclaration, TsTypeAliasDeclaration,
};
use biome_rowan::AstNode;

use super::Converter;
use crate::estree::nodes::*;

impl Converter<'_> {
    /// `declare` before a declaration, which sets `declare: true` on it.
    pub(super) fn convert_declare_statement(&self, statement: &TsDeclareStatement) -> Declaration {
        Declaration::Unconverted(self.unconverted(statement.syntax()))
    }

    pub(super) fn convert_enum(&self, declaration: &TsEnumDeclaration) -> Declaration {
        Declaration::Unconverted(self.unconverted(declaration.syntax()))
    }

    /// `module "name" { }`.
    pub(super) fn convert_external_module(
        &self,
        declaration: &TsExternalModuleDeclaration,
    ) -> Declaration {
        Declaration::Unconverted(self.unconverted(declaration.syntax()))
    }

    /// `global { }`.
    pub(super) fn convert_global(&self, declaration: &TsGlobalDeclaration) -> Declaration {
        Declaration::Unconverted(self.unconverted(declaration.syntax()))
    }

    /// An interface, which can also follow `export default`.
    pub(super) fn convert_interface(&self, declaration: &TsInterfaceDeclaration) -> Declaration {
        Declaration::Unconverted(self.unconverted(declaration.syntax()))
    }

    /// `namespace a.b { }` or `module a { }`.
    pub(super) fn convert_module_declaration(
        &self,
        declaration: &TsModuleDeclaration,
    ) -> Declaration {
        Declaration::Unconverted(self.unconverted(declaration.syntax()))
    }

    pub(super) fn convert_type_alias(&self, declaration: &TsTypeAliasDeclaration) -> Declaration {
        Declaration::Unconverted(self.unconverted(declaration.syntax()))
    }
}
