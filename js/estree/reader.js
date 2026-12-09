// Reads the values of the ESTree transfer buffer that are not nodes.
// src/transfer/estree.rs describes them. The generated read-nodes.js reads
// the nodes with these functions and those of ../parser/reader.js.

import { readU32 } from "../parser/reader.js";

export {
  readBool,
  readF64,
  readList,
  readString,
  readStripFlags,
  readU32,
  readU8,
} from "../parser/reader.js";

/** Whether the file is TypeScript, which adds properties to some nodes. */
export let isTs = false;

let templates = [];

// The text nodes read, by their start, when tokens are read after the tree.
// A text node of a template is one of its tokens.
let textNodesByStart = null;

// The Glimmer comment nodes read, in an hbs file.
let templateComments = null;

/**
 * Starts reading a file. The templates read are collected until the end,
 * the text nodes too when `withTokens` is true, and the Glimmer comments
 * when `withComments` is true.
 */
export function startFile(typescript, withTokens, withComments) {
  isTs = typescript;
  templates = [];
  textNodesByStart = withTokens ? new Map() : null;
  templateComments = withComments ? [] : null;
}

/** The templates read since `startFile`, in the order read. */
export function getTemplates() {
  return templates;
}

/** Returns the templates read since `startFile`, in the order read. */
export function finishFile() {
  const read = templates;
  templates = [];
  textNodesByStart = null;
  templateComments = null;
  return read;
}

export function addTemplate(template) {
  templates.push(template);
}

export function addTemplateComment(node) {
  if (templateComments !== null) templateComments.push(node);
}

/**
 * The Glimmer comments read since `startFile`, in source order. They are
 * read in tree order, where an element's own comments come after its
 * children.
 */
export function getTemplateComments() {
  return templateComments.sort((a, b) => a.start - b.start);
}

export function addTextNode(node) {
  if (textNodesByStart !== null) textNodesByStart.set(node.start, node);
}

/** The text node that starts at `start`, when `startFile` collected them. */
export function getTextNode(start) {
  return textNodesByStart?.get(start);
}

/** Reads `{ start: { line, column }, end: { line, column } }`. */
export function readLoc() {
  const startLine = readU32();
  const startColumn = readU32();
  const endLine = readU32();
  const endColumn = readU32();
  return {
    start: { line: startLine, column: startColumn },
    end: { line: endLine, column: endColumn },
  };
}

const parentDescriptor = {
  value: null,
  configurable: true,
  enumerable: false,
  writable: true,
};

/**
 * Sets a non-enumerable `parent` on a node, or on each node of an array, as
 * ember-estree does for Glimmer nodes.
 */
export function setParents(value, parent) {
  if (value === null) return;
  parentDescriptor.value = parent;
  if (Array.isArray(value)) {
    for (const node of value) {
      Object.defineProperty(node, "parent", parentDescriptor);
    }
  } else {
    Object.defineProperty(value, "parent", parentDescriptor);
  }
}

/**
 * The `value` of a regular expression literal, or `null` when this engine
 * cannot build it, as in oxc-parser.
 */
export function createRegExp(regex) {
  try {
    return new RegExp(regex.pattern, regex.flags);
  } catch {
    return null;
  }
}

/**
 * Sets a TSMappedType's `optional` and `readonly` to oxc-parser's values.
 * The transfer gives each as a string: `""` for no modifier, `"true"` for
 * one with no sign, or the sign, `"+"` or `"-"`. With no modifier,
 * `optional` is `false` and `readonly` is `null`.
 */
export function setMappedTypeModifiers(node) {
  node.optional = readMappedTypeModifier(node.optional, false);
  node.readonly = readMappedTypeModifier(node.readonly, null);
}

function readMappedTypeModifier(text, none) {
  if (text === "") return none;
  return text === "true" ? true : text;
}
