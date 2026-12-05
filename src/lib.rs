//! Glimmer template scanning and parsing, in Rust.

mod bindings;
mod html;
mod scan;

pub use scan::{find_repairs, scan_content, Repair, ScanError, ScanErrorKind, PLACEHOLDER};
