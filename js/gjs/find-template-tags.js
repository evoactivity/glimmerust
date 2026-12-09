// Finds the `<template>` tags of a gjs or gts file.

import { findTemplateTags as findTags } from "../wasm.js";

/**
 * Finds the `<template>` tags of a gjs or gts file with one parse of its
 * JavaScript. Unlike content-tag's `Preprocessor.parse`, it never throws on a
 * syntax error.
 *
 * Returns `{ templates, errors }`. Each of `templates` has the shape of an
 * item of content-tag's result: `{ type, tagName, contents, range,
 * startRange, contentRange, endRange }`. A tag with no closing tag is left
 * out. `errors` lists every syntax error in the file, including a missing
 * closing tag, as `{ message, start, end }` in UTF-16 code units.
 *
 * `options.filename` is required and decides the language. Names that end
 * in `.gjs`, `.js`, `.mjs` or `.cjs` are JavaScript, and names that end in
 * `.gts`, `.ts`, `.mts` or `.cts` are TypeScript. Any other name, or none,
 * throws a TypeError.
 */
export function findTemplateTags(source, options) {
  if (typeof source !== "string") {
    throw new TypeError("findTemplateTags takes the source as a string");
  }
  return findTags(source, options?.filename);
}
