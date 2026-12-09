//! Generates `js/estree/read-nodes.js`, which reads each ESTree type from the
//! transfer buffer with the functions of `js/estree/reader.js`, and builds
//! each node as a plain object.

use std::collections::BTreeSet;
use std::fmt::Write;

use super::{to_camel_case, GENERATED_NOTICE};
use crate::schema::{EnumDef, FieldDef, FieldType, Schema, StructDef, TypeDef};

/// Property names that a field cannot have, because the reader gives them
/// to every node or uses them itself. `loc` and `range` are also taken in a
/// struct with a `GlimmerSpan`.
const TAKEN_NAMES: &[&str] = &["type", "start", "end", "node"];

/// Names that cannot be a local variable in a module. A field with one of
/// these names is read into a variable with `_` after the name. Modules
/// are strict, so `arguments` and `eval` are in the list too.
const RESERVED_WORDS: &[&str] = &[
    "arguments",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "eval",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "let",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

pub fn generate_estree_reader(schema: &Schema) -> Result<String, String> {
    let mut body = String::new();
    let mut imports = BTreeSet::new();
    for type_def in &schema.types {
        match type_def {
            TypeDef::Struct(struct_def) => read_struct(&mut body, &mut imports, struct_def)?,
            TypeDef::Enum(enum_def) => read_enum(&mut body, &mut imports, enum_def),
        }
    }
    let notice = GENERATED_NOTICE.replace("src/ast/nodes.rs", "src/estree/nodes");
    let mut out = format!("// {notice}\n");
    out.push_str("// Reads the nodes that src/transfer/write_estree.rs writes.\n\n");
    out.push_str("import {\n");
    for name in &imports {
        let _ = writeln!(out, "  {name},");
    }
    out.push_str("} from \"./reader.js\";\n");
    out.push_str(&body);
    Ok(out)
}

/// A field's property in the object, and the code that builds its value.
struct Property {
    /// The code that goes in the object literal, such as `name` or
    /// `range: [start, end]`.
    entries: Vec<String>,
    ts: bool,
}

fn read_struct(
    out: &mut String,
    imports: &mut BTreeSet<String>,
    struct_def: &StructDef,
) -> Result<(), String> {
    let _ = writeln!(out, "\nexport function read{}() {{", struct_def.name);
    let mut properties = Vec::new();
    let mut assignments = Vec::new();
    let mut parent_fields = Vec::new();
    let has_glimmer_span = struct_def
        .fields
        .iter()
        .any(|field| get_named_type(&field.field_type) == Some("GlimmerSpan"));
    for field in &struct_def.fields {
        if field.skip {
            continue;
        }
        let key = to_camel_case(&field.name);
        let is_glimmer_key = key == "loc" || key == "range";
        if TAKEN_NAMES.contains(&key.as_str()) || (has_glimmer_span && is_glimmer_key) {
            return Err(format!(
                "{}.{} has a name the reader gives to every node",
                struct_def.name, field.name
            ));
        }
        let variable = if RESERVED_WORDS.contains(&key.as_str()) {
            format!("{key}_")
        } else {
            key.clone()
        };
        if let Some(entries) = read_span(out, imports, field)? {
            if field.assign_if_some {
                assignments.push(format!(
                    "if (start !== null) {{\n    {}\n  }}",
                    entries
                        .iter()
                        .map(|entry| format!("node.{};", to_assignment(entry)))
                        .collect::<Vec<_>>()
                        .join("\n    ")
                ));
            } else {
                properties.push(Property {
                    entries,
                    ts: field.ts,
                });
            }
            continue;
        }
        let reader = get_reader(&field.field_type, imports);
        let _ = writeln!(out, "  const {variable} = {reader};");
        if field.visit || field.parent {
            parent_fields.push(variable.clone());
        }
        let entry = if variable == key {
            key.clone()
        } else {
            format!("{key}: {variable}")
        };
        if field.assign_if_some {
            assignments.push(format!("if ({variable} !== null) node.{key} = {variable};"));
        } else {
            properties.push(Property {
                entries: vec![entry],
                ts: field.ts,
            });
        }
    }
    let mut first = Vec::new();
    if !struct_def.no_type {
        first.push(format!("type: \"{}\"", struct_def.get_type_name()));
    }
    if let Some(js_fields) = &struct_def.js_fields {
        add_helper_imports(js_fields, imports);
        first.push(js_fields.clone());
    }
    let format_object = |include_ts: bool| -> String {
        let entries: Vec<&str> = first
            .iter()
            .map(String::as_str)
            .chain(
                properties
                    .iter()
                    .filter(|property| include_ts || !property.ts)
                    .flat_map(|property| property.entries.iter().map(String::as_str)),
            )
            .collect();
        format!("{{ {} }}", entries.join(", "))
    };
    let object = if properties.iter().any(|property| property.ts) {
        imports.insert("isTs".into());
        format!(
            "isTs\n    ? {}\n    : {}",
            format_object(true),
            format_object(false)
        )
    } else {
        format_object(true)
    };
    let links_parents = struct_def.parent_links && !parent_fields.is_empty();
    if let Some(hook) = &struct_def.js_hook {
        imports.insert(hook.clone());
        assignments.push(format!("{hook}(node);"));
    }
    if assignments.is_empty() && !links_parents {
        let _ = writeln!(out, "  return {object};");
    } else {
        let _ = writeln!(out, "  const node = {object};");
        for assignment in assignments {
            let _ = writeln!(out, "  {assignment}");
        }
        if links_parents {
            imports.insert("setParents".into());
            for variable in parent_fields {
                let _ = writeln!(out, "  setParents({variable}, node);");
            }
        }
        out.push_str("  return node;\n");
    }
    out.push_str("}\n");
    Ok(())
}

/// The name of a named type, or of the type in an `Option`.
fn get_named_type(field_type: &FieldType) -> Option<&str> {
    match field_type {
        FieldType::Named(name) => Some(name),
        FieldType::Option(inner) => get_named_type(inner),
        FieldType::Vec(_) => None,
    }
}

/// `range: [start, end]` becomes `range = [start, end]`, and `start` becomes
/// `start = start`.
fn to_assignment(entry: &str) -> String {
    match entry.split_once(": ") {
        Some((key, value)) => format!("{key} = {value}"),
        None => format!("{entry} = {entry}"),
    }
}

/// Reads a `Span` or `GlimmerSpan` field into `start`, `end` and `loc`, and
/// returns the properties it gives. Returns `None` for other fields.
fn read_span(
    out: &mut String,
    imports: &mut BTreeSet<String>,
    field: &FieldDef,
) -> Result<Option<Vec<String>>, String> {
    let (name, optional) = match &field.field_type {
        FieldType::Named(name) => (name.as_str(), false),
        FieldType::Option(inner) => match inner.as_ref() {
            FieldType::Named(name) => (name.as_str(), true),
            _ => return Ok(None),
        },
        FieldType::Vec(_) => return Ok(None),
    };
    let has_loc = match name {
        "Span" => false,
        "GlimmerSpan" => true,
        _ => return Ok(None),
    };
    if optional != field.assign_if_some {
        return Err(format!(
            "the span {} must be an Option exactly when it has `assign_if_some`",
            field.name
        ));
    }
    imports.insert("readU32".into());
    let mut reads = vec!["start = readU32();", "end = readU32();"];
    if has_loc {
        imports.insert("readLoc".into());
        reads.push("loc = readLoc();");
    }
    if optional {
        imports.insert("readU8".into());
        let names = if has_loc {
            "start = null, end = null, loc = null"
        } else {
            "start = null, end = null"
        };
        let _ = writeln!(out, "  let {names};");
        let _ = writeln!(
            out,
            "  if (readU8() !== 0) {{\n    {}\n  }}",
            reads.join("\n    ")
        );
    } else {
        for read in reads {
            let _ = writeln!(out, "  const {read}");
        }
    }
    let mut entries = Vec::new();
    if has_loc {
        entries.push("loc".to_owned());
        entries.push("range: [start, end]".to_owned());
    }
    entries.push("start".to_owned());
    entries.push("end".to_owned());
    Ok(Some(entries))
}

/// Imports the functions that `js_fields` calls, which are the names that
/// start with a lowercase letter and are followed by `(`. Others, such as
/// `BigInt`, are globals.
fn add_helper_imports(js_fields: &str, imports: &mut BTreeSet<String>) {
    let bytes = js_fields.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index].is_ascii_alphabetic() && (index == 0 || !is_name_byte(bytes[index - 1])) {
            let start = index;
            while index < bytes.len() && is_name_byte(bytes[index]) {
                index += 1;
            }
            if bytes.get(index) == Some(&b'(') && bytes[start].is_ascii_lowercase() {
                imports.insert(js_fields[start..index].to_owned());
            }
        } else {
            index += 1;
        }
    }
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

fn read_enum(out: &mut String, imports: &mut BTreeSet<String>, enum_def: &EnumDef) {
    imports.insert("readU8".into());
    let _ = writeln!(out, "\nexport function read{}() {{", enum_def.name);
    out.push_str("  switch (readU8()) {\n");
    for (tag, variant) in enum_def.variants.iter().enumerate() {
        let reader = get_reader(&variant.field_type, imports);
        let _ = writeln!(out, "    case {tag}:\n      return {reader};");
    }
    let _ = writeln!(
        out,
        "    default:\n      throw new Error(\"Unknown {} in the transfer buffer\");",
        enum_def.name
    );
    out.push_str("  }\n}\n");
}

/// A JavaScript expression that reads one value.
fn get_reader(field_type: &FieldType, imports: &mut BTreeSet<String>) -> String {
    match field_type {
        FieldType::Named(name) => {
            let built_in = match name.as_str() {
                "String" | "Text" => Some("readString"),
                "bool" => Some("readBool"),
                "f64" => Some("readF64"),
                "Loc" => Some("readLoc"),
                "StripCode" => Some("readStripFlags"),
                _ => None,
            };
            match built_in {
                Some(function) => {
                    imports.insert(function.into());
                    format!("{function}()")
                }
                None => format!("read{name}()"),
            }
        }
        FieldType::Vec(item_type) => {
            imports.insert("readList".into());
            let item_reader = get_reader(item_type, imports);
            match item_reader.strip_suffix("()") {
                Some(function) if !function.contains('(') => format!("readList({function})"),
                _ => format!("readList(() => {item_reader})"),
            }
        }
        FieldType::Option(inner_type) => {
            imports.insert("readU8".into());
            format!(
                "readU8() === 0 ? null : {}",
                get_reader(inner_type, imports)
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::parse_estree_schema;

    fn generate(source: &str) -> String {
        let sources = vec![("test.rs".to_owned(), source.to_owned())];
        let schema = parse_estree_schema(&sources).expect("the schema parses");
        generate_estree_reader(&schema).expect("the reader generates")
    }

    #[test]
    fn builds_typescript_properties_only_in_typescript() {
        let out = generate(
            r#"
            pub struct Identifier {
                pub name: Text,
                #[cfg_attr(any(), transfer(ts))]
                pub optional: bool,
                pub span: Span,
            }
            "#,
        );
        assert!(out.contains(
            "isTs\n    ? { type: \"Identifier\", name, optional, start, end }\n    : { type: \"Identifier\", name, start, end }"
        ));
    }

    #[test]
    fn gives_glimmer_spans_a_range_and_loc_and_links_parents() {
        let out = generate(
            r#"
            #[cfg_attr(any(), transfer(type_name = "GlimmerHash", parent_links))]
            pub struct Hash {
                #[cfg_attr(any(), transfer(visit))]
                pub pairs: Vec<Pair>,
                pub span: GlimmerSpan,
            }
            #[cfg_attr(any(), transfer(js_fields = "value: makeValue(raw)"))]
            pub struct Pair { pub raw: String, pub r#static: bool }
            "#,
        );
        assert!(
            out.contains("{ type: \"GlimmerHash\", pairs, loc, range: [start, end], start, end }")
        );
        assert!(out.contains("setParents(pairs, node);"));
        assert!(out.contains("{ type: \"Pair\", value: makeValue(raw), raw, static: static_ }"));
        assert!(out.contains("  makeValue,\n"));
    }
}
