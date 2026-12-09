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
