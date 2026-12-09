//! The AST types that the generators work from, read from `src/ast/nodes.rs`.

mod attributes;
mod parse;

pub use parse::{parse_estree_schema, parse_schema};

/// The types that are written by hand-written code on both sides, rather than
/// by generated code.
pub const BUILT_IN_TYPES: &[&str] = &[
    "String",
    "bool",
    "f64",
    "SourceSpan",
    "StripFlags",
    "ParseError",
];

/// The built-in types of the ESTree schema, written by the hand-written
/// parts of `src/transfer` and read by `js/estree/reader.js`.
/// `src/estree/values.rs` defines them.
pub const ESTREE_BUILT_IN_TYPES: &[&str] = &[
    "String",
    "bool",
    "f64",
    "Text",
    "Span",
    "GlimmerSpan",
    "Loc",
    "StripCode",
];

/// Which set of AST types a schema describes, which decides the attributes
/// it may use and the code generated for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flavour {
    /// The Glimmer template tree in `src/ast/nodes.rs`, read in JavaScript
    /// with upstream's builders.
    Glimmer,
    /// The ESTree nodes in `src/estree/nodes`, read in JavaScript as plain
    /// objects.
    Estree,
}

pub struct Schema {
    /// The types in the order they appear in the source file.
    pub types: Vec<TypeDef>,
}

pub enum TypeDef {
    Struct(StructDef),
    Enum(EnumDef),
}

pub struct StructDef {
    pub name: String,
    /// The method of `js/v1/parser-builders.js` that builds the node. Every
    /// Glimmer struct has one, and no ESTree struct does.
    pub builder: String,
    /// The ESTree `type`, when it differs from the struct name.
    pub type_name: Option<String>,
    /// JavaScript properties, such as `value: null`, that the ESTree reader
    /// puts just after `type`. They can use the values read for the fields.
    pub js_fields: Option<String>,
    /// The ESTree reader sets `parent` on the nodes of the fields marked
    /// `visit` or `parent`, as ember-estree does for Glimmer nodes.
    pub parent_links: bool,
    /// The ESTree object has no `type`, as for a regular expression's
    /// `regex`.
    pub no_type: bool,
    /// A function of `js/estree/reader.js` that the ESTree reader calls
    /// with each node it builds.
    pub js_hook: Option<String>,
    /// Whether the builder is given the struct's name as `type`.
    pub pass_type: bool,
    /// A JavaScript expression given to the builder as `value`, for nodes
    /// that have no `value` field in Rust.
    pub js_value: Option<String>,
    /// Whether the node has an entry in `visitorKeys`.
    pub has_visitor_keys: bool,
    pub fields: Vec<FieldDef>,
}

pub struct FieldDef {
    pub name: String,
    pub field_type: FieldType,
    /// The field is not written to the buffer.
    pub skip: bool,
    /// The field is listed in `visitorKeys`.
    pub visit: bool,
    /// The field holds ESTree nodes but is not one of the visitor keys of
    /// the whole file's tree, as oxc-parser leaves it out.
    pub no_visit: bool,
    /// The name of the builder argument, when it differs from the field name.
    pub rename: Option<String>,
    /// A `bool` field of the same struct. When it is true, the strip flags
    /// are written as empty flags.
    pub empty_if: Option<String>,
    /// An `Option` field of the same struct. When it is `None`, the strip
    /// flags are written as upstream's default flags.
    pub default_if_none: Option<String>,
    /// The field is not given to the builder. It is set on the built node,
    /// and only when it is not `None`.
    pub assign_if_some: bool,
    /// The ESTree property is only there in TypeScript files.
    pub ts: bool,
    /// The ESTree reader sets `parent` on this field's nodes, without
    /// listing the field in the visitor keys.
    pub parent: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FieldType {
    /// A struct or enum of the schema, or one of [BUILT_IN_TYPES].
    Named(String),
    Vec(Box<FieldType>),
    Option(Box<FieldType>),
}

pub struct EnumDef {
    pub name: String,
    pub variants: Vec<VariantDef>,
}

pub struct VariantDef {
    pub name: String,
    pub field_type: FieldType,
}

impl Schema {
    pub fn structs(&self) -> impl Iterator<Item = &StructDef> {
        self.types.iter().filter_map(|type_def| match type_def {
            TypeDef::Struct(struct_def) => Some(struct_def),
            TypeDef::Enum(_) => None,
        })
    }
}

impl StructDef {
    /// The ESTree `type`.
    pub fn get_type_name(&self) -> &str {
        self.type_name.as_deref().unwrap_or(&self.name)
    }

    pub fn has_loc(&self) -> bool {
        self.fields.iter().any(|field| {
            field.name == "loc" && field.field_type == FieldType::Named("SourceSpan".into())
        })
    }
}
