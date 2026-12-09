//! Turns the Rust source of the AST types into a [Schema].

use syn::{Fields, GenericArgument, Item, PathArguments, Type};

use super::attributes::read_transfer_attributes;
use super::{
    EnumDef, FieldDef, FieldType, Flavour, Schema, StructDef, TypeDef, VariantDef, BUILT_IN_TYPES,
    ESTREE_BUILT_IN_TYPES,
};

/// Reads the Glimmer schema from `src/ast/nodes.rs`.
pub fn parse_schema(source: &str) -> Result<Schema, String> {
    let mut types = Vec::new();
    read_items(source, Flavour::Glimmer, &mut types)?;
    let schema = Schema { types };
    check_names(&schema, BUILT_IN_TYPES)?;
    Ok(schema)
}

/// Reads the ESTree schema from the files of `src/estree/nodes`, given as
/// their names and sources, in the order given.
pub fn parse_estree_schema(sources: &[(String, String)]) -> Result<Schema, String> {
    let mut types = Vec::new();
    for (name, source) in sources {
        read_items(source, Flavour::Estree, &mut types)
            .map_err(|error| format!("{name}: {error}"))?;
    }
    let schema = Schema { types };
    check_names(&schema, ESTREE_BUILT_IN_TYPES)?;
    check_spans(&schema)?;
    Ok(schema)
}

fn read_items(source: &str, flavour: Flavour, types: &mut Vec<TypeDef>) -> Result<(), String> {
    let file = syn::parse_file(source).map_err(|error| error.to_string())?;
    for item in &file.items {
        match item {
            Item::Struct(item) => types.push(TypeDef::Struct(read_struct(item, flavour)?)),
            Item::Enum(item) => types.push(TypeDef::Enum(read_enum(item)?)),
            _ => {}
        }
    }
    Ok(())
}

fn read_struct(item: &syn::ItemStruct, flavour: Flavour) -> Result<StructDef, String> {
    let name = item.ident.to_string();
    let attributes = read_transfer_attributes(&item.attrs).map_err(|error| error.to_string())?;
    if attributes.has_field_keys() {
        return Err(format!("{name} has a field attribute on the struct"));
    }
    let builder = match flavour {
        Flavour::Glimmer => attributes
            .builder
            .ok_or_else(|| format!("{name} needs `transfer(builder = \"...\")`"))?,
        Flavour::Estree => {
            if attributes.builder.is_some() || attributes.pass_type || attributes.js_value.is_some()
            {
                return Err(format!(
                    "{name} has a Glimmer attribute in the ESTree schema"
                ));
            }
            String::new()
        }
    };
    let is_estree_key = attributes.type_name.is_some()
        || attributes.js_fields.is_some()
        || attributes.parent_links
        || attributes.no_type
        || attributes.js_hook.is_some();
    if flavour == Flavour::Glimmer && is_estree_key {
        return Err(format!(
            "{name} has an ESTree attribute in the Glimmer schema"
        ));
    }
    let Fields::Named(named) = &item.fields else {
        return Err(format!("{name} must have named fields"));
    };
    let mut fields = Vec::new();
    for field in &named.named {
        let field_name = field.ident.as_ref().map(|ident| ident.to_string());
        let field_name = field_name.ok_or_else(|| format!("{name} has an unnamed field"))?;
        let attributes =
            read_transfer_attributes(&field.attrs).map_err(|error| error.to_string())?;
        if attributes.has_struct_keys() {
            return Err(format!("{name}.{field_name} has a struct attribute"));
        }
        if flavour == Flavour::Glimmer
            && (attributes.ts || attributes.parent || attributes.no_visit)
        {
            return Err(format!("{name}.{field_name} has an ESTree attribute"));
        }
        if attributes.visit && attributes.no_visit {
            return Err(format!(
                "{name}.{field_name} has both `visit` and `no_visit`"
            ));
        }
        fields.push(FieldDef {
            field_type: read_type(&field.ty)
                .ok_or_else(|| format!("{name}.{field_name} has a type the tool cannot read"))?,
            name: field_name,
            skip: attributes.skip,
            visit: attributes.visit,
            no_visit: attributes.no_visit,
            rename: attributes.rename,
            empty_if: attributes.empty_if,
            default_if_none: attributes.default_if_none,
            assign_if_some: attributes.assign_if_some,
            ts: attributes.ts,
            parent: attributes.parent,
        });
    }
    let struct_def = StructDef {
        name,
        builder,
        type_name: attributes.type_name,
        js_fields: attributes.js_fields,
        parent_links: attributes.parent_links,
        no_type: attributes.no_type,
        js_hook: attributes.js_hook,
        pass_type: attributes.pass_type,
        js_value: attributes.js_value,
        has_visitor_keys: !attributes.no_visitor_keys,
        fields,
    };
    check_field_references(&struct_def)?;
    Ok(struct_def)
}

fn read_enum(item: &syn::ItemEnum) -> Result<EnumDef, String> {
    let name = item.ident.to_string();
    let mut variants = Vec::new();
    for variant in &item.variants {
        let variant_name = variant.ident.to_string();
        let field_type = match &variant.fields {
            Fields::Unnamed(unnamed) if unnamed.unnamed.len() == 1 => {
                read_type(&unnamed.unnamed[0].ty)
            }
            _ => None,
        };
        let field_type = field_type
            .ok_or_else(|| format!("{name}::{variant_name} must hold exactly one value"))?;
        variants.push(VariantDef {
            name: variant_name,
            field_type,
        });
    }
    Ok(EnumDef { name, variants })
}

/// Reads a type such as `Vec<Statement>`. `Box` is left out, as it makes no
/// difference to the transfer. Paths such as `crate::parser::ParseError` are
/// read by their last segment.
fn read_type(rust_type: &Type) -> Option<FieldType> {
    let Type::Path(type_path) = rust_type else {
        return None;
    };
    let segment = type_path.path.segments.last()?;
    let name = segment.ident.to_string();
    let argument = match &segment.arguments {
        PathArguments::None => return Some(FieldType::Named(name)),
        PathArguments::AngleBracketed(arguments) if arguments.args.len() == 1 => {
            match &arguments.args[0] {
                GenericArgument::Type(argument) => read_type(argument)?,
                _ => return None,
            }
        }
        _ => return None,
    };
    match name.as_str() {
        "Box" => Some(argument),
        "Vec" => Some(FieldType::Vec(Box::new(argument))),
        "Option" => Some(FieldType::Option(Box::new(argument))),
        _ => None,
    }
}

fn check_field_references(struct_def: &StructDef) -> Result<(), String> {
    let get_field = |name: &str| struct_def.fields.iter().find(|field| field.name == name);
    let strip_flags = FieldType::Named("StripFlags".into());
    for field in &struct_def.fields {
        let label = format!("{}.{}", struct_def.name, field.name);
        if (field.empty_if.is_some() || field.default_if_none.is_some())
            && field.field_type != strip_flags
        {
            return Err(format!(
                "{label} uses a strip flags attribute on another type"
            ));
        }
        if let Some(name) = &field.empty_if {
            match get_field(name) {
                Some(other) if other.field_type == FieldType::Named("bool".into()) => {}
                _ => return Err(format!("{label}: `empty_if` must name a bool field")),
            }
        }
        if let Some(name) = &field.default_if_none {
            match get_field(name) {
                Some(other) if matches!(other.field_type, FieldType::Option(_)) => {}
                _ => {
                    return Err(format!(
                        "{label}: `default_if_none` must name an Option field"
                    ))
                }
            }
        }
        if field.assign_if_some && !matches!(field.field_type, FieldType::Option(_)) {
            return Err(format!("{label}: `assign_if_some` needs an Option field"));
        }
    }
    Ok(())
}

/// An ESTree struct has at most one span, because each span gives the same
/// properties, such as `start` and `end`.
fn check_spans(schema: &Schema) -> Result<(), String> {
    for struct_def in schema.structs() {
        let spans = struct_def
            .fields
            .iter()
            .filter(|field| {
                let name = get_innermost_name(&field.field_type);
                name == "Span" || name == "GlimmerSpan"
            })
            .count();
        if spans > 1 {
            return Err(format!("{} has more than one span", struct_def.name));
        }
    }
    Ok(())
}

/// Every named type must be defined in the schema or be built in.
fn check_names(schema: &Schema, built_in_types: &[&str]) -> Result<(), String> {
    let defined: Vec<&str> = schema
        .types
        .iter()
        .map(|type_def| match type_def {
            TypeDef::Struct(struct_def) => struct_def.name.as_str(),
            TypeDef::Enum(enum_def) => enum_def.name.as_str(),
        })
        .collect();
    let mut used = Vec::new();
    for type_def in &schema.types {
        match type_def {
            TypeDef::Struct(struct_def) => {
                used.extend(struct_def.fields.iter().map(|field| &field.field_type))
            }
            TypeDef::Enum(enum_def) => {
                used.extend(enum_def.variants.iter().map(|variant| &variant.field_type))
            }
        }
    }
    for field_type in used {
        let name = get_innermost_name(field_type);
        if !defined.contains(&name) && !built_in_types.contains(&name) {
            return Err(format!("the type {name} is not defined in the schema"));
        }
    }
    Ok(())
}

fn get_innermost_name(field_type: &FieldType) -> &str {
    match field_type {
        FieldType::Named(name) => name,
        FieldType::Vec(inner) | FieldType::Option(inner) => get_innermost_name(inner),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get_error(source: &str) -> String {
        match parse_schema(source) {
            Ok(_) => panic!("the schema should not parse"),
            Err(message) => message,
        }
    }

    #[test]
    fn reads_types_and_transfer_attributes() {
        let schema = parse_schema(
            r#"
            #[cfg_attr(any(), transfer(builder = "pair"))]
            pub struct HashPair {
                #[cfg_attr(any(), transfer(visit, rename = "other"))]
                pub value: Option<Vec<Box<Expression>>>,
            }
            pub enum Expression { Pair(Box<HashPair>) }
            "#,
        )
        .expect("the schema parses");
        let pair = schema.structs().next().expect("one struct");
        assert_eq!(pair.builder, "pair");
        let field = &pair.fields[0];
        assert!(field.visit);
        assert_eq!(field.rename.as_deref(), Some("other"));
        let expression = FieldType::Named("Expression".into());
        let list = FieldType::Vec(Box::new(expression));
        assert_eq!(field.field_type, FieldType::Option(Box::new(list)));
    }

    #[test]
    fn rejects_unknown_keys_and_types() {
        let unknown_key = r#"
            #[cfg_attr(any(), transfer(builder = "a", colour))]
            pub struct A { pub loc: SourceSpan }
        "#;
        assert!(get_error(unknown_key).contains("unknown transfer attribute key"));
        let unknown_type = r#"
            #[cfg_attr(any(), transfer(builder = "a"))]
            pub struct A { pub other: Missing }
        "#;
        assert!(get_error(unknown_type).contains("Missing"));
        let no_builder = "pub struct A { pub loc: SourceSpan }";
        assert!(get_error(no_builder).contains("builder"));
    }

    #[test]
    fn checks_the_fields_that_strip_flag_attributes_name() {
        let source = r#"
            #[cfg_attr(any(), transfer(builder = "a"))]
            pub struct A {
                #[cfg_attr(any(), transfer(empty_if = "missing"))]
                pub strip: StripFlags,
            }
        "#;
        assert!(get_error(source).contains("must name a bool field"));
    }
}
