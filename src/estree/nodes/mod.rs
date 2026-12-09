//! The ESTree nodes of a whole gjs or gts file, in the shape that
//! oxc-parser gives for JavaScript and TypeScript, and that ember-estree
//! gives for Glimmer templates.
//!
//! These types are the source for the code that moves the tree to
//! JavaScript. `pnpm codegen` (the tool in `tasks/codegen`) reads every file
//! in this folder other than this one, in the order of their names, and
//! writes `src/transfer/write_estree.rs`, `js/estree/read-nodes.js`,
//! `js/estree/glimmer-visitor-keys.js` and `js/estree/visitor-keys.js`. Run
//! it after changing a type here.
//!
//! Each struct becomes a plain object with its `type` first, then a property
//! for each field, in field order and in camel case. A `Span` field gives
//! `start` and `end`, and a `GlimmerSpan` field gives `loc`, `range`, `start`
//! and `end`. The built-in value types are in `src/estree/values.rs`.
//!
//! The tool reads `#[cfg_attr(any(), transfer(...))]` attributes. `any()` is
//! always false, so the compiler ignores them. On a struct, the keys are:
//!
//! - `type_name = "Name"` is the `type`, when it is not the struct name.
//! - `js_fields = "key: expression"` adds JavaScript properties just after
//!   `type`. The expression can use the fields by their camel case names,
//!   and call functions that `js/estree/reader.js` exports.
//! - `no_type` leaves out `type`, for objects that are not nodes.
//! - `js_hook = "name"` calls that function of `js/estree/reader.js` with
//!   each node built.
//! - `parent_links` sets a non-enumerable `parent` on the nodes in the
//!   fields marked `visit` or `parent`, as ember-estree does for Glimmer
//!   nodes. Its visited fields are its entry in the Glimmer visitor keys.
//!
//! On a field, the keys are:
//!
//! - `ts` gives the property only in TypeScript files. It is still written
//!   to the buffer, so give it its default value in JavaScript files.
//! - `visit` lists the field in the Glimmer visitor keys.
//! - `no_visit` leaves a field that holds nodes out of the visitor keys of
//!   the whole tree (`js/estree/visitor-keys.js`), as oxc-parser does for
//!   `Program.hashbang`. Without it, a struct without `parent_links` lists
//!   every field that holds nodes, in field order.
//! - `parent` sets `parent` on the field's nodes, without listing it.
//! - `assign_if_some` adds the property only when it is not `None`.
//! - `skip` leaves the field out of the transfer.
//!
//! [Unconverted] stands for a Biome node that has no conversion yet. The
//! structs in `recovery.rs` stand for the children that Biome could not
//! parse.
//!
//! Each family of nodes has its own file. The enums that several families
//! add variants to have a comment line per family where its variants go, so
//! that merges touch different lines. Variant order is the order of the
//! tags in the transfer buffer, which `pnpm codegen` follows.

mod classes;
mod comments;
mod expressions;
mod functions;
mod glimmer;
mod literals;
mod modules;
mod patterns;
mod program;
mod recovery;
mod statements;
mod ts_declarations;
mod ts_types;
mod unconverted;

pub use classes::*;
pub use comments::*;
pub use expressions::*;
pub use functions::*;
pub use glimmer::*;
pub use literals::*;
pub use modules::*;
pub use patterns::*;
pub use program::*;
pub use recovery::*;
pub use statements::*;
pub use ts_declarations::*;
pub use ts_types::*;
pub use unconverted::*;
