// Parses a whole gjs or gts file into one ESTree tree.

import {
  readList,
  readString,
  readU32,
  readU8,
  startReading,
  stopReading,
} from "../parser/reader.js";
import {
  freeTransferBuffer,
  memory,
  parseFile as parseFileInWasm,
} from "../wasm.js";
import generatedGlimmerVisitorKeys from "./glimmer-visitor-keys.js";
import { readComment, readProgram } from "./read-nodes.js";
import { finishFile, getTemplates, startFile } from "./reader.js";
import { readTokens } from "./tokens.js";
import generatedVisitorKeys from "./visitor-keys.js";

/**
 * The child keys of each Glimmer node type, as ember-estree gives them,
 * including its `GlimmerProgram` entry, which no node has.
 */
export const glimmerVisitorKeys = {
  ...generatedGlimmerVisitorKeys,
  GlimmerProgram: ["body", "blockParamNodes"],
};

/**
 * The child keys of every node type that `parseFile` can give, in the order
 * that ESLint should visit them. ESTree and TypeScript-ESTree types have
 * oxc-parser's keys, and Glimmer types have ember-estree's.
 */
export const fileVisitorKeys = {
  ...generatedVisitorKeys,
  GlimmerProgram: glimmerVisitorKeys.GlimmerProgram,
};

/**
 * Parses a gjs or gts file into one ESTree tree, in the shape ember-estree's
 * `toTree` gives: a `File` with the `program`, the JavaScript syntax `errors`
 * and the `templateErrors` of every template. It never throws on a syntax
 * error.
 *
 * `options.filename` is required and decides the language. Names that end
 * in `.gjs`, `.js`, `.mjs` or `.cjs` are JavaScript, and names that end in
 * `.gts`, `.ts`, `.mts` or `.cts` are TypeScript. Any other name, or none,
 * throws a TypeError.
 *
 * With `options.tokens`, `program.tokens` is the token list of the whole
 * file that ESLint reads, and each GlimmerTemplate's `tokens` is its part
 * of that list.
 */
export function parseFile(source, options) {
  if (typeof source !== "string") {
    throw new TypeError("parseFile takes the source as a string");
  }
  const withTokens = options?.tokens === true;
  const address = parseFileInWasm(source, options?.filename, withTokens);
  let typescript;
  let program;
  let comments;
  let errors;
  let templates;
  let tokens = null;
  try {
    startReading(memory.buffer, address, { source });
    // The first byte says whether Rust read the file as TypeScript.
    typescript = readU8() === 1;
    startFile(typescript, withTokens);
    program = readProgram();
    comments = readList(readComment);
    errors = readList(readSyntaxError);
    templates = getTemplates();
    if (readU8() === 1) tokens = readTokens(source, templates);
  } finally {
    templates = finishFile();
    stopReading();
    freeTransferBuffer(address);
  }
  if (tokens !== null) program.tokens = tokens;
  const templateErrors = [];
  for (const template of templates) {
    templateErrors.push(...template.errors);
  }
  return {
    type: "File",
    program,
    comments,
    errors,
    start: program.start,
    end: program.end,
    visitorKeys: fileVisitorKeys,
    templateErrors,
  };
}

function readSyntaxError() {
  const message = readString();
  const start = readU32();
  const end = readU32();
  return { message, start, end };
}
