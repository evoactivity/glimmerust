// Parses a whole gjs or gts file into one ESTree tree.

import {
  readList,
  readString,
  readU32,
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
import { finishFile, startFile } from "./reader.js";

/**
 * The child keys of each Glimmer node type, as ember-estree gives them,
 * including its `GlimmerProgram` entry, which no node has.
 */
export const glimmerVisitorKeys = {
  ...generatedGlimmerVisitorKeys,
  GlimmerProgram: ["body", "blockParamNodes"],
};

/** Whether a file name is TypeScript, as `FileKind::for_filename` decides. */
function isTypeScript(filename) {
  return ![".gjs", ".js", ".mjs", ".cjs"].some((extension) =>
    filename.endsWith(extension),
  );
}

/**
 * Parses a gjs or gts file into one ESTree tree, in the shape ember-estree's
 * `toTree` gives: a `File` with the `program`, the JavaScript syntax `errors`
 * and the `templateErrors` of every template. It never throws on a syntax
 * error.
 *
 * `filename` decides the language. Names that end in `.gjs`, `.js`, `.mjs`
 * or `.cjs` are JavaScript, and any other name, or none, is TypeScript.
 */
export function parseFile(source, options = {}) {
  if (typeof source !== "string") {
    throw new TypeError("parseFile takes the source as a string");
  }
  const typescript = isTypeScript(options.filename ?? "");
  const address = parseFileInWasm(source, typescript);
  let program;
  let comments;
  let errors;
  let templates;
  try {
    startReading(memory.buffer, address, { source });
    startFile(typescript);
    program = readProgram();
    comments = readList(readComment);
    errors = readList(readSyntaxError);
  } finally {
    templates = finishFile();
    stopReading();
    freeTransferBuffer(address);
  }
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
    visitorKeys: glimmerVisitorKeys,
    templateErrors,
  };
}

function readSyntaxError() {
  const message = readString();
  const start = readU32();
  const end = readU32();
  return { message, start, end };
}
