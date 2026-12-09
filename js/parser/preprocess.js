// `preprocess`, which parses a template into ASTv1 nodes with the Rust
// parser. This is in upstream's parser/tokenizer-event-handlers.ts.

import print from "../generation/print.js";
import traverse from "../traversal/traverse.js";
import Walker from "../traversal/walker.js";

import { Source } from "../source/source.js";
import publicBuilder from "../v1/public-builders.js";
import { freeTransferBuffer, memory, parseTemplate } from "../wasm.js";
import { readTemplate } from "./read-nodes.js";
import { readParseError, readU8, startReading, stopReading } from "./reader.js";

const syntax = {
  parse: preprocess,
  builders: publicBuilder,
  print,
  traverse,
  Walker,
};

/**
 * Parses a template. With `recover: true`, a template with errors still
 * gives a tree, and the errors are in its `errors` array.
 */
export function preprocess(input, options = {}) {
  let mode = options.mode || "precompile";

  let source;
  if (typeof input === "string") {
    source = new Source(input, options.meta?.moduleName);
  } else if (input instanceof Source) {
    source = input;
  } else {
    throw new TypeError(
      "glimmerust's preprocess takes a string or a Source. A Handlebars tree is not supported.",
    );
  }

  const address = parseTemplate(source.source, {
    mode,
    moduleName: source.module,
    locals: options.locals ?? [],
    ignoreStandalone: options.parseOptions?.ignoreStandalone ?? false,
    recover: options.recover ?? false,
  });
  let failed;
  let result;
  try {
    startReading(memory.buffer, address, source);
    failed = readU8() === 1;
    result = failed ? readParseError() : readTemplate();
  } finally {
    stopReading();
    freeTransferBuffer(address);
  }
  if (failed) {
    throw result;
  }
  let template = result;

  if (options.plugins?.ast) {
    for (const transform of options.plugins.ast) {
      let env = Object.assign({}, options, { syntax }, { plugins: undefined });
      let pluginResult = transform(env);
      traverse(template, pluginResult.visitor);
    }
  }

  return template;
}
