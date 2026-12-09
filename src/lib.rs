//! Glimmer template scanning and parsing, in Rust.

pub mod ast;
mod bindings;
pub mod estree;
pub mod gjs;
pub mod handlebars;
pub mod html;
pub mod parser;
mod scan;
pub mod source;
pub mod transfer;

pub use scan::{find_repairs, scan_content, Repair, ScanError, ScanErrorKind, PLACEHOLDER};
