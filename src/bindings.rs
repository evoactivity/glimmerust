//! JavaScript bindings, built with wasm-pack.

use js_sys::{Array, JsString, Object, Reflect};
use wasm_bindgen::prelude::*;

use crate::parser::{preprocess, Mode, PreprocessOptions};
use crate::transfer::{encode_error, encode_template};
use crate::{find_repairs, scan_content};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = Error)]
    fn js_error(message: &str) -> JsValue;

    #[wasm_bindgen(js_name = TypeError)]
    fn js_type_error(message: &str) -> JsValue;
}

/// Finds where a content tag's content ends. This matches the `findEnd` option
/// that content-tag takes for each tag, so it can be passed to it directly.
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

    match scan_content(&source[start..], &name) {
        Ok(length) => Ok(byte_to_utf16(&source, start + length) as f64),
        Err(err) => {
            let error = js_error(&err.message(&name));
            let offset = byte_to_utf16(&source, start + err.offset) as f64;
            Reflect::set(&error, &"offset".into(), &offset.into())?;
            Reflect::set(&error, &"code".into(), &err.kind.code().into())?;
            Err(error)
        }
    }
}

/// Finds the text that would close the parts of a template that are still
/// being typed, such as `<Demo @na` or `{{this.na`.
///
/// Returns an array of `{ offset, text, start, end, message, placeholder }`,
/// sorted by `offset`. Inserting each `text` at its `offset` in `template` closes every
/// unclosed element, tag, attribute value, mustache and comment. `start` and
/// `end` are where the part that was left open starts and ends, and `message`
/// says what it is. Offsets are UTF-16 code units, as in any JavaScript
/// string. See [find_repairs] for when to use it.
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
        Reflect::set(&item, &"placeholder".into(), &repair.placeholder.into())?;
        result.push(&item);
    }
    Ok(result)
}

/// Parses a template into the format that `js/parse.js` reads, which is
/// JSON of `[0, template]`, or `[1, error]` when parsing fails. See
/// [crate::transfer] for the format.
///
/// `options` is `{ mode, moduleName, locals, ignoreStandalone, recover }`.
#[wasm_bindgen(js_name = parseTemplate)]
pub fn parse_template(source: &JsString, options: &JsValue) -> Result<String, JsValue> {
    let source = String::from(source);
    let get = |key: &str| Reflect::get(options, &key.into());
    let mut preprocess_options = PreprocessOptions {
        mode: match get("mode")?.as_string().as_deref() {
            Some("codemod") => Mode::Codemod,
            _ => Mode::Precompile,
        },
        module_name: get("moduleName")?.as_string(),
        recover: get("recover")?.is_truthy(),
        ..Default::default()
    };
    preprocess_options.parse_options.ignore_standalone = get("ignoreStandalone")?.is_truthy();
    let locals = get("locals")?;
    if Array::is_array(&locals) {
        preprocess_options.locals = Array::from(&locals)
            .iter()
            .filter_map(|local| local.as_string())
            .collect();
    }
    Ok(match preprocess(&source, &preprocess_options) {
        Ok(template) => format!("[0,{}]", encode_template(&template, &source)),
        Err(error) => format!("[1,{}]", encode_error(&error, &source)),
    })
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
