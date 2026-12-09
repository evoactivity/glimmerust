// Reads the tokens of a whole file, which src/transfer/tokens.rs writes:
// seven numbers for each token, its code, start, end, and the line and column
// of its start and end. Each value is a slice of the source.

import { readU32 } from "../parser/reader.js";
import { getTextNode } from "./reader.js";

// The types of the codes below 10, as `TokenCode` in src/transfer/tokens.rs.
const TYPES = [
  "Boolean",
  "Identifier",
  "Keyword",
  "Null",
  "Numeric",
  "Punctuator",
  "RegularExpression",
  "String",
  "Template",
  "PrivateIdentifier",
];
const REGULAR_EXPRESSION = 6;
const PRIVATE_IDENTIFIER = 9;
const TEMPLATE_WORD = 10;
const TEMPLATE_PUNCTUATOR = 11;
const TEMPLATE_COMMENT = 12;
const TEMPLATE_TEXT = 13;

/**
 * Reads the token list of `source`, and sets the `tokens` of each template
 * in `templates` to its part of the list. The two lists share the objects.
 */
export function readTokens(source, templates) {
  const count = readU32();
  const tokens = new Array(count);
  for (let index = 0; index < count; index++) {
    tokens[index] = readToken(source);
  }
  const templatesByStart = new Map();
  for (const template of templates)
    templatesByStart.set(template.start, template);
  for (let remaining = readU32(); remaining > 0; remaining--) {
    const template = templatesByStart.get(readU32());
    const first = readU32();
    const end = readU32();
    if (template !== undefined) template.tokens = tokens.slice(first, end);
  }
  return tokens;
}

function readToken(source) {
  const code = readU32();
  const start = readU32();
  const end = readU32();
  const startLine = readU32();
  const startColumn = readU32();
  const endLine = readU32();
  const endColumn = readU32();
  if (code === TEMPLATE_TEXT) {
    const node = getTextNode(start);
    if (node !== undefined) return node;
    // A text node of a template that is not in the tree. It is rebuilt
    // with the same fields.
    const value = source.slice(start, end);
    return {
      type: "GlimmerTextNode",
      value,
      chars: value,
      loc: {
        start: { line: startLine, column: startColumn },
        end: { line: endLine, column: endColumn },
      },
      range: [start, end],
      start,
      end,
    };
  }
  if (code === TEMPLATE_WORD || code === TEMPLATE_PUNCTUATOR) {
    return {
      type: code === TEMPLATE_WORD ? "word" : "Punctuator",
      value: source.slice(start, end),
      range: [start, end],
      start,
      end,
      loc: {
        start: { line: startLine, column: startColumn, index: start },
        end: { line: endLine, column: endColumn, index: end },
      },
    };
  }
  const value =
    code === PRIVATE_IDENTIFIER
      ? source.slice(start + 1, end)
      : source.slice(start, end);
  const token = {
    type: code === TEMPLATE_COMMENT ? "Block" : TYPES[code],
    value,
    range: [start, end],
    start,
    end,
    loc: {
      start: { line: startLine, column: startColumn },
      end: { line: endLine, column: endColumn },
    },
  };
  if (code === REGULAR_EXPRESSION) {
    const lastSlash = value.lastIndexOf("/");
    // In typescript-estree's key order.
    token.regex = {
      flags: value.slice(lastSlash + 1),
      pattern: value.slice(1, lastSlash),
    };
  }
  return token;
}
