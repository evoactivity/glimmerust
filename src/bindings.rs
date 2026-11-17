//! JavaScript bindings, built with wasm-pack.

use js_sys::{Array, JsString, Object, Reflect};
use wasm_bindgen::prelude::*;

use crate::{find_repairs, scan_content, ScanErrorKind};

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
/// where the unclosed part starts. When the closing tag itself is missing,
/// that is the opening tag, at `openTag.start` if it is given, or else the
/// end of `source`.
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

    // The opening tag's start is optional, so a bad value is ignored.
    let open_start = Reflect::get(open_tag, &"start".into())?
        .as_f64()
        .filter(|open| *open >= 0.0 && open.fract() == 0.0 && *open <= content_start as f64);

    match scan_content(&source[start..], &name) {
        Ok(length) => Ok(byte_to_utf16(&source, start + length) as f64),
        Err(err) => {
            let error = js_error(&err.message(&name));
            let offset = match (err.kind, open_start) {
                (ScanErrorKind::MissingClosingTag, Some(open)) => open,
                _ => byte_to_utf16(&source, start + err.offset) as f64,
            };
            Reflect::set(&error, &"offset".into(), &offset.into())?;
            Reflect::set(&error, &"code".into(), &err.kind.code().into())?;
            Err(error)
        }
    }
}

/// Finds the text that would close the parts of a template that are still
/// being typed, such as `<Demo @na` or `{{this.na`.
///
/// Returns an array of `{ offset, text, start, end, message }`, sorted by
/// `offset`. Inserting each `text` at its `offset` in `template` closes every
/// unclosed element, tag, attribute value, mustache and comment. `start` and
/// `end` are where the part that was left open starts and ends, and `message`
/// says what it is. A template that is already complete gives an
/// empty array. Offsets are UTF-16 code units, as in any JavaScript string.
#[wasm_bindgen(js_name = findRepairs)]
pub fn find_repairs_js(template: &JsString) -> Result<Array, JsValue> {
    let template = String::from(template);
    let result = Array::new();
    for repair in find_repairs(&template) {
        let item = Object::new();
        let offset = byte_to_utf16(&template, repair.offset) as f64;
        Reflect::set(&item, &"offset".into(), &offset.into())?;
        Reflect::set(&item, &"text".into(), &repair.text.into())?;
        let start = byte_to_utf16(&template, repair.start) as f64;
        Reflect::set(&item, &"start".into(), &start.into())?;
        let end = byte_to_utf16(&template, repair.end) as f64;
        Reflect::set(&item, &"end".into(), &end.into())?;
        Reflect::set(&item, &"message".into(), &repair.message.into())?;
        result.push(&item);
    }
    Ok(result)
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
