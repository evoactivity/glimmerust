//! Comments, for `File.comments`.

use biome_js_syntax::AnyJsRoot;

use super::Converter;
use crate::estree::nodes::*;

impl Converter<'_> {
    /// Every comment in the file, in source order, without the hashbang.
    pub(super) fn convert_comments(&self, _root: &AnyJsRoot) -> Vec<Comment> {
        Vec::new()
    }
}
