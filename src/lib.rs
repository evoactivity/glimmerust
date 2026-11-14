//! Glimmer template scanning and parsing, in Rust.

mod bindings;
mod html;
mod scan;

pub use scan::{scan_content, ScanError, ScanErrorKind};
