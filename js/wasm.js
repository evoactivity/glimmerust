// Loads the Rust parser, built by wasm-pack into pkg/node.
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);

const wasm = require("../pkg/node/glimmerust.cjs");

export const {
  parseTemplate,
  freeTransferBuffer,
  findTemplateTags,
  parseFile,
} = wasm;

// The `WebAssembly.Memory` object stays the same, but its `buffer` is
// replaced when the memory grows, so read `buffer` after each parse.
export const memory = wasm.getMemory();
