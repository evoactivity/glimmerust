//! Generates the code that moves a template tree from Rust to JavaScript,
//! from the AST types in `src/ast/nodes.rs`.
//!
//! `cargo run -p codegen` writes the generated files, and
//! `cargo run -p codegen -- --check` fails when any of them is out of date.

mod generate;
mod schema;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const NODES_PATH: &str = "src/ast/nodes.rs";
const RUST_WRITER_PATH: &str = "src/transfer/write_nodes.rs";
const JS_READER_PATH: &str = "js/parser/read-nodes.js";
const VISITOR_KEYS_PATH: &str = "js/v1/visitor-keys.js";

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
    let rust_writer = format_rust(root, &generate::generate_rust_writer(&schema))?;
    Ok(vec![
        (RUST_WRITER_PATH, rust_writer),
        (JS_READER_PATH, generate::generate_js_reader(&schema)),
        (VISITOR_KEYS_PATH, generate::generate_visitor_keys(&schema)),
    ])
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
