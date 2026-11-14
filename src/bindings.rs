//! JavaScript bindings, built with wasm-pack.

use js_sys::{JsString, Reflect};
use wasm_bindgen::prelude::*;

use crate::scan_content;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = Error)]
    fn js_error(message: &str) -> JsValue;

    #[wasm_bindgen(js_name = TypeError)]
    fn js_type_error(message: &str) -> JsValue;
}

/// Finds where a content tag's content ends. This matches content-tag's
/// `parser.findEnd` option, so it can be passed to it directly.
///
/// `source` is the whole file, and `openTag` is `{ name, contentStart }`, where
/// `contentStart` is the index just after the opening tag. Returns the index
/// of the `<` of the closing tag. Indexes are UTF-16 code units, as in any
/// JavaScript string.
///
/// When the end cannot be found, throws an `Error` with an `offset`, the index
/// where the unclosed part starts.
#[wasm_bindgen(js_name = findEnd)]
pub fn find_end(source: &JsString, open_tag: &JsValue) -> Result<f64, JsValue> {
    let name = Reflect::get(open_tag, &"name".into())?
        .as_string()
        .ok_or_else(|| js_type_error("`openTag.name` must be a string"))?;
    let content_start = Reflect::get(open_tag, &"contentStart".into())?
        .as_f64()
        .filter(|start| *start >= 0.0 && start.fract() == 0.0)
        .ok_or_else(|| js_type_error("`openTag.contentStart` must be an index"))?
        as usize;

    let source = String::from(source);
    let start = utf16_to_byte(&source, content_start)
        .ok_or_else(|| js_type_error("`openTag.contentStart` is not an index in `source`"))?;

    match scan_content(&source[start..], &name) {
        Ok(length) => Ok(byte_to_utf16(&source, start + length) as f64),
        Err(err) => {
            let error = js_error(&err.message(&name));
            let offset = byte_to_utf16(&source, start + err.offset) as f64;
            Reflect::set(&error, &"offset".into(), &offset.into())?;
            Err(error)
        }
    }
}

fn byte_to_utf16(source: &str, byte: usize) -> usize {
    if source.is_ascii() {
        byte
    } else {
        source[..byte].encode_utf16().count()
    }
}

// Returns `None` for an index past the end, or in the middle of a character.
fn utf16_to_byte(source: &str, index: usize) -> Option<usize> {
    if source.is_ascii() {
        return (index <= source.len()).then_some(index);
    }
    let mut utf16 = 0;
    for (byte, c) in source.char_indices() {
        if utf16 == index {
            return Some(byte);
        }
        if utf16 > index {
            return None;
        }
        utf16 += c.len_utf16();
    }
    (utf16 == index).then_some(source.len())
}
