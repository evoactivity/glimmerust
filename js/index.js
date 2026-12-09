// The JavaScript API that matches @glimmer/syntax.
//
// The parts that are not yet ported are re-exported from the real
// @glimmer/syntax package, so that the upstream tests in test/upstream run.
// Each is replaced by glimmerust's own code as the port goes on. The named
// exports below take the place of those with the same names.
export * from "@glimmer/syntax";

export { preprocess } from "./parser/preprocess.js";
export * as src from "./source/api.js";
export { SourceSlice } from "./source/slice.js";
export { hasSpan, loc, maybeLoc, SpanList } from "./source/span-list.js";
export { default as builders } from "./v1/public-builders.js";
export { isVoidTag, getVoidTags } from "./generation/void-tags.js";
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
