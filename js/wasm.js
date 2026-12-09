// Loads the Rust parser, built by wasm-pack into pkg/node.
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);

export const { parseTemplate } = require("../pkg/node/glimmerust.cjs");
