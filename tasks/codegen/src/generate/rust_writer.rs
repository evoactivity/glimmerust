//! Generates `src/transfer/write_nodes.rs`, which writes each AST type into
//! the transfer buffer with the methods of `src/transfer/writer.rs`.

use std::fmt::Write;

use super::{to_snake_case, GENERATED_NOTICE};
use crate::schema::{EnumDef, FieldDef, FieldType, Flavour, Schema, StructDef, TypeDef};

/// The Rust source, before it is formatted with rustfmt.
pub fn generate_rust_writer(schema: &Schema, flavour: Flavour) -> String {
    let notice = match flavour {
        Flavour::Glimmer => GENERATED_NOTICE.to_owned(),
        Flavour::Estree => GENERATED_NOTICE.replace("src/ast/nodes.rs", "src/estree/nodes"),
    };
    let mut out = format!("// {notice}\n\n");
    match flavour {
        Flavour::Glimmer => {
            out.push_str("//! Writes each AST type into the transfer buffer.\n\n");
            out.push_str("use super::writer::Writer;\nuse crate::ast::*;\n");
        }
        Flavour::Estree => {
            out.push_str("//! Writes each ESTree type into the transfer buffer.\n\n");
            out.push_str("use super::writer::Writer;\nuse crate::estree::*;\n");
        }
    }
    for type_def in &schema.types {
        match type_def {
            TypeDef::Struct(struct_def) => write_struct(&mut out, struct_def),
            TypeDef::Enum(enum_def) => write_enum(&mut out, enum_def),
        }
    }
    out
}

fn write_struct(out: &mut String, struct_def: &StructDef) {
    let name = &struct_def.name;
    let function = to_snake_case(name);
    let _ = writeln!(
        out,
        "\npub(super) fn write_{function}(writer: &mut Writer, node: &{name}) {{"
    );
    let hint = struct_def.has_loc().then_some("Some(&node.loc)");
    for field in &struct_def.fields {
        if field.skip {
            continue;
        }
        let place = Place {
            expression: format!("node.{}", field.name),
            is_reference: false,
        };
        if field.empty_if.is_some() || field.default_if_none.is_some() {
            write_special_strip_flags(out, field, &place);
        } else {
            write_value(out, &field.field_type, &place, hint.unwrap_or("None"));
        }
    }
    out.push_str("}\n");
}

/// Strip flags that upstream writes differently in some cases. The checks
/// are in the order of the attributes' precedence.
fn write_special_strip_flags(out: &mut String, field: &FieldDef, place: &Place) {
    let mut conditions = Vec::new();
    if let Some(flag) = &field.empty_if {
        conditions.push((format!("node.{flag}"), "writer.write_empty_strip_flags();"));
    }
    if let Some(option) = &field.default_if_none {
        conditions.push((
            format!("node.{option}.is_none()"),
            "writer.write_default_strip_flags();",
        ));
    }
    for (index, (condition, statement)) in conditions.iter().enumerate() {
        let keyword = if index == 0 { "if" } else { "} else if" };
        let _ = writeln!(out, "{keyword} {condition} {{ {statement}");
    }
    let _ = writeln!(
        out,
        "}} else {{ writer.write_strip_flags({}); }}",
        place.as_reference()
    );
}

fn write_enum(out: &mut String, enum_def: &EnumDef) {
    let name = &enum_def.name;
    let function = to_snake_case(name);
    let _ = writeln!(
        out,
        "\npub(super) fn write_{function}(writer: &mut Writer, node: &{name}) {{"
    );
    out.push_str("match node {\n");
    for (tag, variant) in enum_def.variants.iter().enumerate() {
        let _ = writeln!(out, "{name}::{}(value) => {{", variant.name);
        let _ = writeln!(out, "writer.write_u8({tag});");
        let place = Place {
            expression: "value".into(),
            is_reference: true,
        };
        write_value(out, &variant.field_type, &place, "None");
        out.push_str("}\n");
    }
    out.push_str("}\n}\n");
}

/// A Rust expression for a value, and whether it is already a reference.
struct Place {
    expression: String,
    is_reference: bool,
}

impl Place {
    fn as_reference(&self) -> String {
        if self.is_reference {
            self.expression.clone()
        } else {
            format!("&{}", self.expression)
        }
    }

    fn as_value(&self) -> String {
        if self.is_reference {
            format!("*{}", self.expression)
        } else {
            self.expression.clone()
        }
    }
}

/// Writes the statements that write one value. `hint` is the span that
/// strings may be found in, as a Rust expression of type
/// `Option<&SourceSpan>`.
fn write_value(out: &mut String, field_type: &FieldType, place: &Place, hint: &str) {
    match field_type {
        FieldType::Named(name) => {
            let statement = match name.as_str() {
                "String" => format!("writer.write_string({}, {hint});", place.as_reference()),
                "bool" => format!("writer.write_bool({});", place.as_value()),
                "f64" => format!("writer.write_f64({});", place.as_value()),
                "SourceSpan" => format!("writer.write_span({});", place.as_reference()),
                "StripFlags" => format!("writer.write_strip_flags({});", place.as_reference()),
                "ParseError" => format!("writer.write_parse_error({});", place.as_reference()),
                "Text" => format!("writer.write_text({});", place.as_reference()),
                "Span" => format!("writer.write_file_span({});", place.as_reference()),
                "GlimmerSpan" => format!("writer.write_glimmer_span({});", place.as_reference()),
                "Loc" => format!("writer.write_loc({});", place.as_reference()),
                "StripCode" => format!("writer.write_u8({}.0);", place.expression),
                _ => format!(
                    "write_{}(writer, {});",
                    to_snake_case(name),
                    place.as_reference()
                ),
            };
            let _ = writeln!(out, "{statement}");
        }
        FieldType::Vec(item_type) => {
            let _ = writeln!(out, "writer.write_length({}.len());", place.expression);
            let _ = writeln!(out, "for item in {} {{", place.as_reference());
            let item = Place {
                expression: "item".into(),
                is_reference: true,
            };
            write_value(out, item_type, &item, hint);
            out.push_str("}\n");
        }
        FieldType::Option(inner_type) => {
            let _ = writeln!(out, "match {} {{", place.as_reference());
            out.push_str("Some(value) => {\nwriter.write_u8(1);\n");
            let value = Place {
                expression: "value".into(),
                is_reference: true,
            };
            write_value(out, inner_type, &value, hint);
            out.push_str("}\nNone => writer.write_u8(0),\n}\n");
        }
    }
}
