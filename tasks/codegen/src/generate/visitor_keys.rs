//! Generates `js/v1/visitor-keys.js`, the child keys that `traverse` visits
//! for each node type, from the fields marked `transfer(visit)`.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use super::{to_camel_case, GENERATED_NOTICE};
use crate::schema::{EnumDef, FieldType, Schema, StructDef, TypeDef};

pub fn generate_visitor_keys(schema: &Schema) -> String {
    let mut out = format!("// {GENERATED_NOTICE}\n\nconst visitorKeys = {{\n");
    for struct_def in schema
        .structs()
        .filter(|struct_def| struct_def.has_visitor_keys)
    {
        let keys: Vec<String> = struct_def
            .fields
            .iter()
            .filter(|field| field.visit)
            .map(|field| format!("\"{}\"", to_camel_case(&field.name)))
            .collect();
        let _ = writeln!(out, "  {}: [{}],", struct_def.name, keys.join(", "));
    }
    out.push_str("};\n\nexport default visitorKeys;\n");
    out
}

/// Generates `js/estree/glimmer-visitor-keys.js`, the child keys of each
/// Glimmer node type of the ESTree tree, from the fields marked
/// `transfer(visit)` on the structs with `parent_links`.
pub fn generate_estree_visitor_keys(schema: &Schema) -> String {
    let notice = GENERATED_NOTICE.replace("src/ast/nodes.rs", "src/estree/nodes");
    let mut out = format!("// {notice}\n\nconst glimmerVisitorKeys = {{\n");
    let mut written = Vec::new();
    for struct_def in schema
        .structs()
        .filter(|struct_def| struct_def.parent_links)
    {
        let type_name = struct_def.get_type_name();
        if written.contains(&type_name) {
            continue;
        }
        written.push(type_name);
        let keys: Vec<String> = struct_def
            .fields
            .iter()
            .filter(|field| field.visit)
            .map(|field| format!("\"{}\"", to_camel_case(&field.name)))
            .collect();
        let _ = writeln!(out, "  {type_name}: [{}],", keys.join(", "));
    }
    out.push_str("};\n\nexport default glimmerVisitorKeys;\n");
    out
}

/// Generates `js/estree/visitor-keys.js`, the child keys of every node type
/// in the tree of a whole file: each struct with a `type` that can be in a
/// `Program`. A Glimmer struct with `parent_links` lists the fields marked
/// `visit`, as ember-estree does. Any other struct lists the fields that
/// hold nodes, in field order, apart from those marked `no_visit` or
/// `skip`. Field order follows oxc-parser, and so does the key order.
/// Structs with the same `type` give one entry, which must list the keys of
/// each of them in the same order.
pub fn generate_estree_file_visitor_keys(schema: &Schema) -> Result<String, String> {
    let structs: HashMap<&str, &StructDef> = schema
        .structs()
        .map(|struct_def| (struct_def.name.as_str(), struct_def))
        .collect();
    let enums: HashMap<&str, &EnumDef> = schema
        .types
        .iter()
        .filter_map(|type_def| match type_def {
            TypeDef::Enum(enum_def) => Some((enum_def.name.as_str(), enum_def)),
            TypeDef::Struct(_) => None,
        })
        .collect();
    let reachable = find_reachable_structs(&structs, &enums, "Program")?;
    let mut entries: Vec<(&str, Vec<String>)> = Vec::new();
    for struct_def in schema.structs() {
        if struct_def.no_type || !reachable.contains(struct_def.name.as_str()) {
            continue;
        }
        let keys: Vec<String> = struct_def
            .fields
            .iter()
            .filter(|field| {
                if struct_def.parent_links {
                    field.visit
                } else {
                    !field.skip
                        && !field.no_visit
                        && holds_nodes(&structs, &enums, get_innermost_name(&field.field_type))
                }
            })
            .map(|field| to_camel_case(&field.name))
            .collect();
        let type_name = struct_def.get_type_name();
        match entries.iter_mut().find(|(name, _)| *name == type_name) {
            Some((_, merged)) => merge_keys(merged, &keys).map_err(|key| {
                format!(
                    "{} lists the visitor key {key} of {type_name} in another order",
                    struct_def.name
                )
            })?,
            None => entries.push((type_name, keys)),
        }
    }
    let notice = GENERATED_NOTICE.replace("src/ast/nodes.rs", "src/estree/nodes");
    let mut out = format!("// {notice}\n\nconst visitorKeys = {{\n");
    for (type_name, keys) in entries {
        let keys: Vec<String> = keys.iter().map(|key| format!("\"{key}\"")).collect();
        let _ = writeln!(out, "  {type_name}: [{}],", keys.join(", "));
    }
    out.push_str("};\n\nexport default visitorKeys;\n");
    Ok(out)
}

/// Adds the keys that `merged` does not have yet, each after the key that
/// comes before it in `keys`. Gives the first key whose order differs.
fn merge_keys(merged: &mut Vec<String>, keys: &[String]) -> Result<(), String> {
    let mut insert_at = 0;
    for key in keys {
        match merged.iter().position(|existing| existing == key) {
            Some(position) if position < insert_at => return Err(key.clone()),
            Some(position) => insert_at = position + 1,
            None => {
                merged.insert(insert_at, key.clone());
                insert_at += 1;
            }
        }
    }
    Ok(())
}

/// The names of the structs that can be in the tree under `root`, through
/// any field that is transferred.
fn find_reachable_structs<'a>(
    structs: &HashMap<&'a str, &'a StructDef>,
    enums: &HashMap<&'a str, &'a EnumDef>,
    root: &'a str,
) -> Result<HashSet<&'a str>, String> {
    let mut reachable = HashSet::new();
    let mut seen_enums = HashSet::new();
    let mut pending = vec![root];
    while let Some(name) = pending.pop() {
        if let Some(struct_def) = structs.get(name) {
            if !reachable.insert(name) {
                continue;
            }
            for field in struct_def.fields.iter().filter(|field| !field.skip) {
                pending.push(get_innermost_name(&field.field_type));
            }
        } else if let Some(enum_def) = enums.get(name) {
            if seen_enums.insert(name) {
                for variant in &enum_def.variants {
                    pending.push(get_innermost_name(&variant.field_type));
                }
            }
        }
    }
    if reachable.is_empty() {
        return Err(format!("there is no {root} struct"));
    }
    Ok(reachable)
}

/// Whether a value of the named type is a node or holds nodes: a struct
/// with a `type`, or an enum with such a variant.
fn holds_nodes(
    structs: &HashMap<&str, &StructDef>,
    enums: &HashMap<&str, &EnumDef>,
    name: &str,
) -> bool {
    if let Some(struct_def) = structs.get(name) {
        return !struct_def.no_type;
    }
    enums.get(name).is_some_and(|enum_def| {
        enum_def.variants.iter().any(|variant| {
            let variant_name = get_innermost_name(&variant.field_type);
            variant_name != name && holds_nodes(structs, enums, variant_name)
        })
    })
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
    use crate::schema::parse_estree_schema;

    fn generate(source: &str) -> Result<String, String> {
        let schema = parse_estree_schema(&[("a.rs".into(), source.into())])?;
        generate_estree_file_visitor_keys(&schema)
    }

    #[test]
    fn lists_the_fields_that_hold_nodes_and_merges_types() {
        let out = generate(
            r#"
            pub struct Program { pub body: Vec<Statement>, pub hashbang: Option<Hashbang>, pub span: Span }
            #[cfg_attr(any(), transfer(no_type))]
            pub struct Value { pub raw: Text }
            pub struct Hashbang { pub value: Text, pub span: Span }
            pub enum Statement { A(Box<Block>), B(Box<OtherBlock>) }
            #[cfg_attr(any(), transfer(type_name = "BlockStatement"))]
            pub struct Block { pub body: Vec<Statement>, pub value: Value, pub span: Span }
            #[cfg_attr(any(), transfer(type_name = "BlockStatement"))]
            pub struct OtherBlock {
                pub label: Option<Hashbang>,
                pub body: Vec<Statement>,
                #[cfg_attr(any(), transfer(no_visit))]
                pub other: Option<Hashbang>,
                pub span: Span,
            }
            pub struct Unused { pub body: Vec<Statement>, pub span: Span }
            "#,
        )
        .expect("the keys generate");
        assert!(out.contains("  Program: [\"body\", \"hashbang\"],\n"));
        assert!(out.contains("  BlockStatement: [\"label\", \"body\"],\n"));
        assert!(out.contains("  Hashbang: [],\n"));
        assert!(!out.contains("Unused"));
        assert!(!out.contains("Value"));
    }

    #[test]
    fn rejects_types_whose_keys_are_in_another_order() {
        let error = generate(
            r#"
            pub struct Program { pub body: Vec<Statement>, pub span: Span }
            pub enum Statement { A(Box<A>), B(Box<B>) }
            #[cfg_attr(any(), transfer(type_name = "X"))]
            pub struct A { pub left: Statement, pub right: Statement, pub span: Span }
            #[cfg_attr(any(), transfer(type_name = "X"))]
            pub struct B { pub right: Statement, pub left: Statement, pub span: Span }
            "#,
        )
        .expect_err("the order differs");
        assert!(error.contains("in another order"), "{error}");
    }
}
