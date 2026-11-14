//! Glimmer template scanning and parsing, in Rust.

mod html;
mod scan;

pub use scan::{scan_content, ScanError, ScanErrorKind};
