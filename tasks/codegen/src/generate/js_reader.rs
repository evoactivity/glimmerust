//! Generates `js/parser/read-nodes.js`, which reads each AST type from the
//! transfer buffer with the functions of `js/parser/reader.js`, and builds
//! the nodes with upstream's parser builders.

use std::collections::BTreeSet;
use std::fmt::Write;

use super::{to_camel_case, GENERATED_NOTICE};
use crate::schema::{EnumDef, FieldType, Schema, StructDef, TypeDef};

pub fn generate_js_reader(schema: &Schema) -> String {
    let mut body = String::new();
    let mut imports = BTreeSet::new();
    for type_def in &schema.types {
        match type_def {
            TypeDef::Struct(struct_def) => read_struct(&mut body, &mut imports, struct_def),
            TypeDef::Enum(enum_def) => read_enum(&mut body, &mut imports, enum_def),
        }
    }
    let mut out = format!("// {GENERATED_NOTICE}\n");
    out.push_str("// Reads the nodes that src/transfer/write_nodes.rs writes.\n\n");
    out.push_str("import b from \"../v1/parser-builders.js\";\n");
    out.push_str("import {\n");
    for name in &imports {
        let _ = writeln!(out, "  {name},");
    }
    out.push_str("} from \"./reader.js\";\n");
    out.push_str(&body);
    out
}

fn read_struct(out: &mut String, imports: &mut BTreeSet<&'static str>, struct_def: &StructDef) {
    let _ = writeln!(out, "\nexport function read{}() {{", struct_def.name);
    let mut arguments = Vec::new();
    let mut assignments = Vec::new();
    if struct_def.pass_type {
        arguments.push(format!("type: \"{}\"", struct_def.name));
    }
    if let Some(value) = &struct_def.js_value {
        arguments.push(format!("value: {value}"));
    }
    for field in &struct_def.fields {
        if field.skip {
            continue;
        }
        let variable = to_camel_case(&field.name);
        let reader = if field.empty_if.is_some() || field.default_if_none.is_some() {
            // The writer already chose the flags, so they read as any others.
            get_reader(&FieldType::Named("StripFlags".into()), imports)
        } else {
            get_reader(&field.field_type, imports)
        };
        let _ = writeln!(out, "  const {variable} = {reader};");
        if field.assign_if_some {
            assignments.push(variable);
        } else {
            match &field.rename {
                Some(argument) => arguments.push(format!("{argument}: {variable}")),
                None => arguments.push(variable),
            }
        }
    }
    let call = format!(
        "b.{}({{\n{}  }})",
        struct_def.builder,
        format_arguments(&arguments)
    );
    if assignments.is_empty() {
        let _ = writeln!(out, "  return {call};");
    } else {
        let _ = writeln!(out, "  const node = {call};");
        for variable in assignments {
            let _ = writeln!(
                out,
                "  if ({variable} !== null) node.{variable} = {variable};"
            );
        }
        out.push_str("  return node;\n");
    }
    out.push_str("}\n");
}

fn format_arguments(arguments: &[String]) -> String {
    arguments
        .iter()
        .map(|argument| format!("    {argument},\n"))
        .collect()
}

fn read_enum(out: &mut String, imports: &mut BTreeSet<&'static str>, enum_def: &EnumDef) {
    imports.insert("readU8");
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
fn get_reader(field_type: &FieldType, imports: &mut BTreeSet<&'static str>) -> String {
    match field_type {
        FieldType::Named(name) => {
            let built_in = match name.as_str() {
                "String" => Some("readString"),
                "bool" => Some("readBool"),
                "f64" => Some("readF64"),
                "SourceSpan" => Some("readSpan"),
                "StripFlags" => Some("readStripFlags"),
                "ParseError" => Some("readParseError"),
                _ => None,
            };
            match built_in {
                Some(function) => {
                    imports.insert(function);
                    format!("{function}()")
                }
                None => format!("read{name}()"),
            }
        }
        FieldType::Vec(item_type) => {
            imports.insert("readList");
            let item_reader = get_reader(item_type, imports);
            // `readList` takes the function itself, so drop the call.
            match item_reader.strip_suffix("()") {
                Some(function) if !function.contains('(') => format!("readList({function})"),
                _ => format!("readList(() => {item_reader})"),
            }
        }
        FieldType::Option(inner_type) => {
            imports.insert("readU8");
            format!(
                "readU8() === 0 ? null : {}",
                get_reader(inner_type, imports)
            )
        }
    }
}
