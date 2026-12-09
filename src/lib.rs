//! Glimmer template scanning and parsing, in Rust.

mod bindings;
pub mod handlebars;
pub mod html;
mod scan;
pub mod source;

pub use scan::{find_repairs, scan_content, Repair, ScanError, ScanErrorKind, PLACEHOLDER};
