// The JavaScript API that matches @glimmer/syntax.
//
// ASTv2 is not ported yet, so its exports come from the real
// @glimmer/syntax package.
export {
  ASTv2,
  BlockSymbolTable,
  node,
  normalize,
  ProgramSymbolTable,
  SymbolTable,
} from "@glimmer/syntax";

export { preprocess } from "./parser/preprocess.js";
export * as src from "./source/api.js";
export { SourceSlice } from "./source/slice.js";
export { hasSpan, loc, maybeLoc, SpanList } from "./source/span-list.js";
export { default as builders } from "./v1/public-builders.js";
export { default as print } from "./generation/print.js";
export { getVoidTags, isVoidTag } from "./generation/printer.js";
export { getTemplateLocals } from "./get-template-locals.js";
export { isKeyword, KEYWORDS_TYPES } from "./keywords.js";
export { cannotRemoveNode, cannotReplaceNode } from "./traversal/errors.js";
export { default as WalkerPath } from "./traversal/path.js";
export { default as traverse } from "./traversal/traverse.js";
export { default as Walker } from "./traversal/walker.js";
/** @deprecated use WalkerPath instead */
export { default as Path } from "./traversal/walker.js";
export { default as visitorKeys } from "./v1/visitor-keys.js";
export { sortByLoc } from "./generation/util.js";
export { generateSyntaxError } from "./syntax-error.js";
