//! Generates `js/v1/visitor-keys.js`, the child keys that `traverse` visits
//! for each node type, from the fields marked `transfer(visit)`.

use std::fmt::Write;

use super::{to_camel_case, GENERATED_NOTICE};
use crate::schema::Schema;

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
