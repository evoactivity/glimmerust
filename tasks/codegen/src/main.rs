//! Generates the code that moves a tree from Rust to JavaScript: the
//! Glimmer template tree from the AST types in `src/ast/nodes.rs`, and the
//! ESTree tree of a whole gjs or gts file from the types in
//! `src/estree/nodes`.
//!
//! `cargo run -p codegen` writes the generated files, and
//! `cargo run -p codegen -- --check` fails when any of them is out of date.

mod generate;
mod schema;

use schema::Flavour;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const NODES_PATH: &str = "src/ast/nodes.rs";
const RUST_WRITER_PATH: &str = "src/transfer/write_nodes.rs";
const JS_READER_PATH: &str = "js/parser/read-nodes.js";
const VISITOR_KEYS_PATH: &str = "js/v1/visitor-keys.js";
const ESTREE_NODES_PATH: &str = "src/estree/nodes";
const ESTREE_WRITER_PATH: &str = "src/transfer/write_estree.rs";
const ESTREE_READER_PATH: &str = "js/estree/read-nodes.js";
const ESTREE_VISITOR_KEYS_PATH: &str = "js/estree/glimmer-visitor-keys.js";
const ESTREE_FILE_VISITOR_KEYS_PATH: &str = "js/estree/visitor-keys.js";

fn main() -> ExitCode {
    let check = std::env::args().any(|argument| argument == "--check");
    match run(check) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(check: bool) -> Result<(), String> {
    let root = get_workspace_root();
    let outputs = generate_all(&root)?;
    let mut stale = Vec::new();
    for (path, content) in &outputs {
        let full_path = root.join(path);
        let current = std::fs::read_to_string(&full_path).unwrap_or_default();
        if current == *content {
            continue;
        }
        if check {
            stale.push(*path);
        } else {
            std::fs::write(&full_path, content)
                .map_err(|error| format!("cannot write {path}: {error}"))?;
            println!("Wrote {path}");
        }
    }
    if stale.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "These generated files are out of date: {}. Run `pnpm codegen`.",
            stale.join(", ")
        ))
    }
}

fn get_workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Each output path, relative to the workspace root, and its content.
fn generate_all(root: &Path) -> Result<Vec<(&'static str, String)>, String> {
    let nodes = std::fs::read_to_string(root.join(NODES_PATH))
        .map_err(|error| format!("cannot read {NODES_PATH}: {error}"))?;
    let schema = schema::parse_schema(&nodes)?;
    let rust_writer = format_rust(
        root,
        &generate::generate_rust_writer(&schema, Flavour::Glimmer),
    )?;
    let estree_schema = schema::parse_estree_schema(&read_estree_nodes(root)?)?;
    let estree_writer = format_rust(
        root,
        &generate::generate_rust_writer(&estree_schema, Flavour::Estree),
    )?;
    Ok(vec![
        (RUST_WRITER_PATH, rust_writer),
        (JS_READER_PATH, generate::generate_js_reader(&schema)),
        (VISITOR_KEYS_PATH, generate::generate_visitor_keys(&schema)),
        (ESTREE_WRITER_PATH, estree_writer),
        (
            ESTREE_READER_PATH,
            generate::generate_estree_reader(&estree_schema)?,
        ),
        (
            ESTREE_VISITOR_KEYS_PATH,
            generate::generate_estree_visitor_keys(&estree_schema),
        ),
        (
            ESTREE_FILE_VISITOR_KEYS_PATH,
            generate::generate_estree_file_visitor_keys(&estree_schema)?,
        ),
    ])
}

/// The name and source of each file in `src/estree/nodes` other than
/// `mod.rs`, sorted by name, so the generated code has a stable order.
fn read_estree_nodes(root: &Path) -> Result<Vec<(String, String)>, String> {
    let directory = root.join(ESTREE_NODES_PATH);
    let entries = std::fs::read_dir(&directory)
        .map_err(|error| format!("cannot read {ESTREE_NODES_PATH}: {error}"))?;
    let mut names = Vec::new();
    for entry in entries {
        let name = entry
            .map_err(|error| error.to_string())?
            .file_name()
            .to_string_lossy()
            .into_owned();
        if name.ends_with(".rs") && name != "mod.rs" {
            names.push(name);
        }
    }
    names.sort();
    names
        .into_iter()
        .map(|name| {
            let path = directory.join(&name);
            let source = std::fs::read_to_string(&path)
                .map_err(|error| format!("cannot read {name}: {error}"))?;
            Ok((name, source))
        })
        .collect()
}

/// Formats Rust source with rustfmt, so the file passes `cargo fmt --check`.
fn format_rust(root: &Path, source: &str) -> Result<String, String> {
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2021"])
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot run rustfmt: {error}"))?;
    child
        .stdin
        .take()
        .ok_or("cannot write to rustfmt")?
        .write_all(source.as_bytes())
        .map_err(|error| format!("cannot write to rustfmt: {error}"))?;
    let output = child
        .wait_with_output()
        .map_err(|error| format!("rustfmt failed: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "rustfmt failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    String::from_utf8(output.stdout).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_files_are_up_to_date() {
        if let Err(message) = run(true) {
            panic!("{message}");
        }
    }
}
