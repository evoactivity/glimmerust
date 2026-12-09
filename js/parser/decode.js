// Builds @glimmer/syntax nodes from the JSON that the Rust parser writes.
// src/transfer/mod.rs describes the format. The nodes are made with the
// same builders upstream's parser uses, so they have the same shape.

import { SourceSpan } from "../source/span.js";
import b from "../v1/parser-builders.js";

// The numbers that start statements and expressions, as in
// `NodeType` in src/transfer/mod.rs.
const MUSTACHE = 1;
const BLOCK = 2;
const COMMENT = 3;
const MUSTACHE_COMMENT = 4;
const ELEMENT = 5;
const TEXT = 6;
const CONCAT = 7;
const PATH = 8;
const SUB_EXPRESSION = 9;
const STRING = 10;
const BOOLEAN = 11;
const NUMBER = 12;
const UNDEFINED = 13;
const NULL = 14;

export class Decoder {
  constructor(source) {
    this.source = source;
  }

  template([body, blockParams, loc, errors]) {
    const template = b.template({
      body: body.map((node) => this.statement(node)),
      blockParams,
      loc: this.span(loc),
    });
    if (errors !== null) {
      template.errors = errors.map((error) => this.error(error));
    }
    return template;
  }

  error([kind, message, code, loc]) {
    const error = new Error(message);
    if (kind === "syntax") {
      error.name = "SyntaxError";
      error.location = this.span(loc);
      error.code = code;
    }
    return error;
  }

  span(data) {
    switch (data.length) {
      case 2:
        return SourceSpan.forCharPositions(this.source, data[0], data[1]);
      case 4:
        return this.source.spanFor({
          start: { line: data[0], column: data[1] },
          end: { line: data[2], column: data[3] },
        });
      default: {
        const [kind, startLine, startColumn, endLine, endColumn, chars] = data;
        if (kind === "InternalsSynthetic") return SourceSpan.synthetic(chars);
        if (kind === "NonExistent") return SourceSpan.NON_EXISTENT;
        return SourceSpan.broken({
          start: { line: startLine, column: startColumn },
          end: { line: endLine, column: endColumn },
        });
      }
    }
  }

  statement(data) {
    switch (data[0]) {
      case MUSTACHE:
        return this.mustache(data);
      case BLOCK: {
        const [, path, params, hash, program, inverse] = data;
        const [openStrip, inverseStrip, closeStrip, loc] = data.slice(6);
        return b.block({
          path: this.expression(path),
          params: params.map((param) => this.expression(param)),
          hash: this.hash(hash),
          defaultBlock: this.block(program),
          elseBlock: inverse === null ? null : this.block(inverse),
          openStrip: strip(openStrip),
          inverseStrip: strip(inverseStrip),
          closeStrip: strip(closeStrip),
          loc: this.span(loc),
        });
      }
      case COMMENT:
        return b.comment({ value: data[1], loc: this.span(data[2]) });
      case MUSTACHE_COMMENT:
        return this.mustacheComment(data);
      case ELEMENT:
        return this.element(data);
      case TEXT:
        return this.text(data);
      default:
        throw new Error(`Unknown statement type ${data[0]}`);
    }
  }

  mustache([, path, params, hash, trusting, stripFlags, loc]) {
    return b.mustache({
      path: this.expression(path),
      params: params.map((param) => this.expression(param)),
      hash: this.hash(hash),
      trusting,
      strip: strip(stripFlags),
      loc: this.span(loc),
    });
  }

  mustacheComment([, value, loc]) {
    return b.mustacheComment({ value, loc: this.span(loc) });
  }

  text([, chars, loc]) {
    return b.text({ chars, loc: this.span(loc) });
  }

  block([body, params, chained, loc]) {
    return b.blockItself({
      body: body.map((node) => this.statement(node)),
      params: params.map((param) => this.varHead(param)),
      chained,
      loc: this.span(loc),
    });
  }

  varHead([name, loc]) {
    return b.var({ name, loc: this.span(loc) });
  }

  element(data) {
    const [, path, selfClosing, attributes, params, modifiers, comments] = data;
    const [children, openTag, closeTag, loc] = data.slice(7);
    return b.element({
      path: this.expression(path),
      selfClosing,
      attributes: attributes.map(([name, value, attributeLoc]) =>
        b.attr({
          name,
          value: this.attributeValue(value),
          loc: this.span(attributeLoc),
        }),
      ),
      params: params.map((param) => this.varHead(param)),
      modifiers: modifiers.map(
        ([modifierPath, modifierParams, hash, modifierLoc]) =>
          b.elementModifier({
            path: this.expression(modifierPath),
            params: modifierParams.map((param) => this.expression(param)),
            hash: this.hash(hash),
            loc: this.span(modifierLoc),
          }),
      ),
      comments: comments.map((comment) => this.mustacheComment(comment)),
      children: children.map((child) => this.statement(child)),
      openTag: this.span(openTag),
      closeTag: closeTag === null ? null : this.span(closeTag),
      loc: this.span(loc),
    });
  }

  attributeValue(data) {
    switch (data[0]) {
      case TEXT:
        return this.text(data);
      case MUSTACHE:
        return this.mustache(data);
      case CONCAT:
        return b.concat({
          parts: data[1].map((part) => this.attributeValue(part)),
          loc: this.span(data[2]),
        });
      default:
        throw new Error(`Unknown attribute value type ${data[0]}`);
    }
  }

  hash([pairs, loc]) {
    return b.hash({
      pairs: pairs.map(([key, value, pairLoc]) =>
        b.pair({ key, value: this.expression(value), loc: this.span(pairLoc) }),
      ),
      loc: this.span(loc),
    });
  }

  expression(data) {
    switch (data[0]) {
      case PATH: {
        const [, [kind, name, headLoc], tail, loc] = data;
        const span = this.span(headLoc);
        const head =
          kind === 0
            ? b.this({ loc: span })
            : kind === 1
              ? b.atName({ name, loc: span })
              : b.var({ name, loc: span });
        return b.path({ head, tail, loc: this.span(loc) });
      }
      case SUB_EXPRESSION: {
        const [, path, params, hash, loc] = data;
        return b.sexpr({
          path: this.expression(path),
          params: params.map((param) => this.expression(param)),
          hash: this.hash(hash),
          loc: this.span(loc),
        });
      }
      case STRING:
        return this.literal("StringLiteral", data[1], data[2]);
      case BOOLEAN:
        return this.literal("BooleanLiteral", data[1], data[2]);
      case NUMBER:
        return this.literal("NumberLiteral", data[1], data[2]);
      case UNDEFINED:
        return this.literal("UndefinedLiteral", undefined, data[1]);
      case NULL:
        return this.literal("NullLiteral", null, data[1]);
      default:
        throw new Error(`Unknown expression type ${data[0]}`);
    }
  }

  literal(type, value, loc) {
    return b.literal({ type, value, loc: this.span(loc) });
  }
}

// Strip flags are 0 to 3, with 1 for `open` and 2 for `close`. A raw block
// has -1, for the empty flags upstream gives it, and a block with no inverse
// has -2 for its inverse, for upstream's default flags.
function strip(flags) {
  if (flags === -1) return {};
  if (flags === -2) return { close: false, open: false };
  return { open: (flags & 1) !== 0, close: (flags & 2) !== 0 };
}
