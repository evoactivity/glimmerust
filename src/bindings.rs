//! JavaScript bindings, built with wasm-pack.

use std::cell::RefCell;

use js_sys::{Array, JsString, Object, Reflect};
use wasm_bindgen::prelude::*;

use crate::estree::{convert_file, convert_tokens};
use crate::gjs::{find_template_tags, parse_file, FileKind, FileOffsets, JsSyntaxError, TagKind};
use crate::parser::{preprocess, Mode, PreprocessOptions};
use crate::transfer::{encode_file, encode_result};
use crate::{find_repairs, scan_content};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = Error)]
    fn js_error(message: &str) -> JsValue;

    #[wasm_bindgen(js_name = TypeError)]
    fn js_type_error(message: &str) -> JsValue;
}

/// Finds where a content tag's content ends. It has the signature of the
/// `findEnd` option that <https://github.com/embroider-build/content-tag/pull/138>
/// proposes; released versions of content-tag do not have that option.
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

/// Finds the `<template>` tags of a gjs or gts file with one parse of its
/// JavaScript, and never throws on syntax errors.
///
/// Returns `{ templates, errors }`. Each of `templates` has the shape of an
/// item of content-tag's `Preprocessor.parse` result. Tags with no closing
/// tag are left out, and Biome's error about them is in `errors`, with the
/// file's other syntax errors, as `{ message, start, end }` in UTF-16 code
/// units. `filename` decides between JavaScript and TypeScript, as
/// [FileKind::for_filename] says. A missing or unsupported name throws a
/// `TypeError`, and so does an `.hbs` name, as an hbs file has no tags.
#[wasm_bindgen(js_name = findTemplateTags)]
pub fn find_template_tags_js(source: &JsString, filename: &JsValue) -> Result<Object, JsValue> {
    let kind = get_file_kind(filename)?;
    if kind == FileKind::Hbs {
        return Err(js_type_error(
            "findTemplateTags reads gjs and gts files. An .hbs file is one template \
             with no <template> tags; parse it with parseFile instead.",
        ));
    }
    let source = String::from(source);
    let (tags, errors) = find_template_tags(&source, kind);
    let offsets = FileOffsets::new(&source);
    let templates = Array::new();
    for tag in tags.iter().filter(|tag| tag.closed) {
        let item = Object::new();
        let kind = match tag.kind {
            TagKind::Expression => "expression",
            TagKind::ClassMember => "class-member",
        };
        Reflect::set(&item, &"type".into(), &kind.into())?;
        Reflect::set(&item, &"tagName".into(), &"template".into())?;
        let contents = &source[tag.content_start..tag.content_end];
        Reflect::set(&item, &"contents".into(), &contents.into())?;
        let ranges = [
            ("range", tag.start, tag.end),
            ("startRange", tag.start, tag.content_start),
            ("contentRange", tag.content_start, tag.content_end),
            ("endRange", tag.content_end, tag.end),
        ];
        for (key, start, end) in ranges {
            Reflect::set(
                &item,
                &key.into(),
                make_range(&offsets, start, end)?.as_ref(),
            )?;
        }
        templates.push(&item);
    }
    let result = Object::new();
    Reflect::set(&result, &"templates".into(), &templates)?;
    let error_list = Array::new();
    for error in &errors {
        error_list.push(make_syntax_error(&offsets, error)?.as_ref());
    }
    Reflect::set(&result, &"errors".into(), &error_list)?;
    Ok(result)
}

/// A range as content-tag gives it, in bytes, characters and UTF-16 units.
fn make_range(offsets: &FileOffsets, start: usize, end: usize) -> Result<Object, JsValue> {
    let range = Object::new();
    let values = [
        ("startByte", start as u32),
        ("endByte", end as u32),
        ("startChar", offsets.chars(start)),
        ("endChar", offsets.chars(end)),
        ("startUtf16Codepoint", offsets.utf16(start)),
        ("endUtf16Codepoint", offsets.utf16(end)),
    ];
    for (key, value) in values {
        Reflect::set(&range, &key.into(), &value.into())?;
    }
    Ok(range)
}

fn make_syntax_error(offsets: &FileOffsets, error: &JsSyntaxError) -> Result<Object, JsValue> {
    let item = Object::new();
    Reflect::set(&item, &"message".into(), &error.message.as_str().into())?;
    Reflect::set(&item, &"start".into(), &offsets.utf16(error.start).into())?;
    Reflect::set(&item, &"end".into(), &offsets.utf16(error.end).into())?;
    Ok(item)
}

thread_local! {
    /// The transfer buffers that JavaScript has not freed yet.
    static TRANSFER_BUFFERS: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
}

/// Parses a template and writes the tree, or the error that stopped parsing,
/// into a buffer in the WebAssembly memory, as [crate::transfer] describes.
/// Returns the address of the buffer. JavaScript reads it in place, then
/// passes the address to `freeTransferBuffer`.
///
/// `options` is `{ mode, moduleName, locals, ignoreStandalone, recover }`.
#[wasm_bindgen(js_name = parseTemplate)]
pub fn parse_template(source: &JsString, options: &JsValue) -> Result<u32, JsValue> {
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
    let buffer = encode_result(&preprocess(&source, &preprocess_options), &source);
    Ok(store_transfer_buffer(buffer))
}

/// Parses a whole gjs or gts file into its ESTree program, and writes the
/// program and the JavaScript syntax errors into a buffer in the WebAssembly
/// memory, as `src/transfer/estree.rs` describes. Returns the address of
/// the buffer, which JavaScript frees with `freeTransferBuffer`.
///
/// `filename` decides between JavaScript, TypeScript and an hbs template,
/// as [FileKind::for_filename] says, and the buffer starts with the choice.
/// A missing or unsupported name throws a `TypeError`. With `tokens`, the
/// buffer ends with the tokens of the whole file.
#[wasm_bindgen(js_name = parseFile)]
pub fn parse_file_js(source: &JsString, filename: &JsValue, tokens: bool) -> Result<u32, JsValue> {
    let kind = get_file_kind(filename)?;
    let source = String::from(source);
    let file = parse_file(&source, kind);
    let converted = convert_file(&file, &source);
    let tokens = tokens.then(|| convert_tokens(&file, &source));
    Ok(store_transfer_buffer(encode_file(
        &converted,
        kind,
        &file.errors,
        tokens.as_ref(),
        &source,
    )))
}

/// The kind of file that `filename` names. A value that is not a string
/// counts as no name.
fn get_file_kind(filename: &JsValue) -> Result<FileKind, JsValue> {
    FileKind::for_filename(filename.as_string().as_deref())
        .map_err(|error| js_type_error(&error.to_string()))
}

/// Keeps a buffer until `freeTransferBuffer` is called, and returns its
/// address, which is 32 bits in wasm32.
fn store_transfer_buffer(buffer: Vec<u8>) -> u32 {
    let address = buffer.as_ptr() as usize as u32;
    TRANSFER_BUFFERS.with(|buffers| buffers.borrow_mut().push(buffer));
    address
}

/// Frees the buffer at `address`, which `parseTemplate` returned.
#[wasm_bindgen(js_name = freeTransferBuffer)]
pub fn free_transfer_buffer(address: u32) {
    TRANSFER_BUFFERS.with(|buffers| {
        buffers
            .borrow_mut()
            .retain(|buffer| buffer.as_ptr() as usize as u32 != address)
    });
}

/// The `WebAssembly.Memory` that transfer buffers are written into.
#[wasm_bindgen(js_name = getMemory)]
pub fn get_memory() -> JsValue {
    wasm_bindgen::memory()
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

#[cfg(test)]
mod tests {
    use super::*;

    fn count_transfer_buffers() -> usize {
        TRANSFER_BUFFERS.with(|buffers| buffers.borrow().len())
    }

    #[test]
    fn frees_a_transfer_buffer_by_its_address() {
        let first = store_transfer_buffer(vec![1, 2, 3]);
        let second = store_transfer_buffer(vec![4, 5, 6]);
        assert_eq!(count_transfer_buffers(), 2);
        free_transfer_buffer(first);
        assert_eq!(count_transfer_buffers(), 1);
        free_transfer_buffer(first);
        assert_eq!(count_transfer_buffers(), 1);
        free_transfer_buffer(second);
        assert_eq!(count_transfer_buffers(), 0);
    }
}
