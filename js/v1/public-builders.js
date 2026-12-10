import { asPresentArray, isPresentArray } from "../util.js";
import { deprecate, assert } from "../util.js";

import { isVoidTag } from "../generation/printer.js";
import { SYNTHETIC_LOCATION } from "../source/location.js";
import { Source } from "../source/source.js";
import { SourceSpan } from "../source/span.js";
import b from "./parser-builders.js";

let _SOURCE;

function SOURCE() {
  if (!_SOURCE) {
    _SOURCE = new Source("", "(synthetic)");
  }

  return _SOURCE;
}

// const SOURCE = new Source('', '(tests)');

// Statements

function buildMustache(
  path,
  params = [],
  hash = buildHash([]),
  trusting = false,
  loc,
  strip,
) {
  return b.mustache({
    path: buildPath(path),
    params,
    hash,
    trusting,
    strip,
    loc: buildLoc(loc || null),
  });
}

function buildBlock(
  path,
  params,
  hash,
  _defaultBlock,
  _elseBlock = null,
  loc,
  openStrip,
  inverseStrip,
  closeStrip,
) {
  let defaultBlock;
  let elseBlock = null;

  if (_defaultBlock.type === "Template") {
    deprecate(`b.program is deprecated. Use b.blockItself instead.`);
    defaultBlock = b.blockItself({
      params: buildBlockParams(_defaultBlock.blockParams),
      body: _defaultBlock.body,
      loc: _defaultBlock.loc,
    });
  } else {
    defaultBlock = _defaultBlock;
  }

  if (_elseBlock?.type === "Template") {
    deprecate(`b.program is deprecated. Use b.blockItself instead.`);
    assert(
      _elseBlock.blockParams.length === 0,
      "{{else}} block cannot have block params",
    );

    elseBlock = b.blockItself({
      params: [],
      body: _elseBlock.body,
      loc: _elseBlock.loc,
    });
  } else {
    elseBlock = _elseBlock;
  }

  return b.block({
    path: buildPath(path),
    params: params || [],
    hash: hash || buildHash([]),
    defaultBlock,
    elseBlock,
    loc: buildLoc(loc || null),
    openStrip,
    inverseStrip,
    closeStrip,
  });
}

function buildElementModifier(path, params, hash, loc) {
  return b.elementModifier({
    path: buildPath(path),
    params: params || [],
    hash: hash || buildHash([]),
    loc: buildLoc(loc || null),
  });
}

function buildComment(value, loc) {
  return b.comment({
    value: value,
    loc: buildLoc(loc || null),
  });
}

function buildMustacheComment(value, loc) {
  return b.mustacheComment({
    value: value,
    loc: buildLoc(loc || null),
  });
}

function buildConcat(parts, loc) {
  if (!isPresentArray(parts)) {
    throw new Error(`b.concat requires at least one part`);
  }

  return b.concat({
    parts,
    loc: buildLoc(loc || null),
  });
}

// Nodes

function buildElement(tag, options = {}) {
  let {
    attrs,
    blockParams,
    modifiers,
    comments,
    children,
    openTag,
    closeTag: _closeTag,
    loc,
  } = options;

  // this is used for backwards compat, prior to `selfClosing` being part of the ElementNode AST
  let path;
  let selfClosing;

  if (typeof tag === "string") {
    if (tag.endsWith("/")) {
      path = buildPath(tag.slice(0, -1));
      selfClosing = true;
    } else {
      path = buildPath(tag);
    }
  } else if ("type" in tag) {
    // eslint-disable-next-line @typescript-eslint/no-unnecessary-condition -- supports JS users
    assert(tag.type === "PathExpression", `Invalid tag type ${tag.type}`);
    path = tag;
  } else if ("path" in tag) {
    // eslint-disable-next-line @typescript-eslint/no-unnecessary-condition -- supports JS users
    assert(
      tag.path.type === "PathExpression",
      `Invalid tag type ${tag.path.type}`,
    );
    path = tag.path;
    selfClosing = tag.selfClosing;
  } else {
    path = buildPath(tag.name);
    selfClosing = tag.selfClosing;
  }

  if (selfClosing) {
    assert(
      _closeTag === null || _closeTag === undefined,
      "Cannot build a self-closing tag with a closeTag source location",
    );
  }

  let params = blockParams?.map((param) => {
    if (typeof param === "string") {
      return buildVar(param);
    } else {
      return param;
    }
  });

  let closeTag = null;

  if (_closeTag) {
    closeTag = buildLoc(_closeTag);
  } else if (_closeTag === undefined) {
    closeTag = selfClosing || isVoidTag(path.original) ? null : buildLoc(null);
  }

  return b.element({
    path,
    selfClosing: selfClosing || false,
    attributes: attrs || [],
    params: params || [],
    modifiers: modifiers || [],
    comments: comments || [],
    children: children || [],
    openTag: buildLoc(openTag || null),
    closeTag,
    loc: buildLoc(loc || null),
  });
}

function buildAttr(name, value, loc) {
  return b.attr({
    name: name,
    value: value,
    loc: buildLoc(loc || null),
  });
}

function buildText(chars = "", loc) {
  return b.text({
    chars,
    loc: buildLoc(loc || null),
  });
}

// Expressions

function buildSexpr(path, params = [], hash = buildHash([]), loc) {
  return b.sexpr({
    path: buildPath(path),
    params,
    hash,
    loc: buildLoc(loc || null),
  });
}

function buildHead(original, loc) {
  let [head, ...tail] = asPresentArray(splitPath(original));
  let headNode = b.head({ original: head, loc: buildLoc(loc || null) });
  return b.path({ head: headNode, tail, loc: buildLoc(loc || null) });
}

// Splits a path the way Handlebars reads it: `[...]` is one segment, dots
// included, with `\\` and `\]` unescaped. Upstream splits on every `.` and
// keeps the brackets, which the printer would then bracket again.
// From https://github.com/emberjs/ember.js/pull/21794
function splitPath(original) {
  let segments = [];
  let segment = "";
  let index = 0;

  while (index < original.length) {
    let char = original[index];
    let atStart = segment === "" || (segments.length === 0 && segment === "@");

    if (char === "[" && atStart) {
      let end = index + 1;
      while (end < original.length && original[end] !== "]") {
        end += original[end] === "\\" ? 2 : 1;
      }
      segment += original.slice(index + 1, end).replace(/\\([\\\]])/gu, "$1");
      index = end + 1;
    } else if (char === ".") {
      segments.push(segment);
      segment = "";
      index++;
    } else {
      segment += char;
      index++;
    }
  }

  segments.push(segment);
  return segments;
}

function buildThis(loc) {
  return b.this({ loc: buildLoc(loc || null) });
}

function buildAtName(name, loc) {
  return b.atName({ name, loc: buildLoc(loc || null) });
}

function buildVar(name, loc) {
  return b.var({ name, loc: buildLoc(loc || null) });
}

function buildHeadFromString(original, loc) {
  return b.head({ original, loc: buildLoc(loc || null) });
}

function buildCleanPath(head, tail = [], loc) {
  return b.path({ head, tail, loc: buildLoc(loc || null) });
}

function buildPath(path, loc) {
  let span = buildLoc(loc || null);

  if (typeof path !== "string") {
    if ("type" in path) {
      return path;
    } else {
      assert(
        path.head.indexOf(".") === -1,
        `builder.path({ head, tail }) should not be called with a head with dots in it`,
      );

      let { head, tail } = path;

      return b.path({
        head: b.head({
          original: head,
          loc: span.sliceStartChars({ chars: head.length }),
        }),
        tail,
        loc: buildLoc(loc || null),
      });
    }
  }

  let { head, tail } = buildHead(path, span);

  return b.path({ head, tail, loc: span });
}

function buildLiteral(type, value, loc) {
  return b.literal({
    type,
    value,
    loc: buildLoc(loc || null),
  });
}

// Miscellaneous

function buildHash(pairs = [], loc) {
  return b.hash({
    pairs,
    loc: buildLoc(loc || null),
  });
}

function buildPair(key, value, loc) {
  return b.pair({
    key,
    value,
    loc: buildLoc(loc || null),
  });
}

function buildProgram(body, blockParams, loc) {
  deprecate(
    `b.program is deprecated. Use b.template or b.blockItself instead.`,
  );

  if (blockParams && blockParams.length) {
    return buildBlockItself(body, blockParams, false, loc);
  } else {
    return buildTemplate(body, [], loc);
  }
}

function buildBlockParams(params) {
  return params.map((p) =>
    typeof p === "string"
      ? b.var({ name: p, loc: SourceSpan.synthetic(p) })
      : p,
  );
}

function buildBlockItself(body = [], params = [], chained = false, loc) {
  return b.blockItself({
    body,
    params: buildBlockParams(params),
    chained,
    loc: buildLoc(loc || null),
  });
}

function buildTemplate(body = [], blockParams = [], loc) {
  return b.template({
    body,
    blockParams,
    loc: buildLoc(loc || null),
  });
}

function buildPosition(line, column) {
  return b.pos({
    line,
    column,
  });
}

function buildLoc(...args) {
  if (args.length === 1) {
    let loc = args[0];

    if (loc && typeof loc === "object") {
      return SourceSpan.forHbsLoc(SOURCE(), loc);
    } else {
      return SourceSpan.forHbsLoc(SOURCE(), SYNTHETIC_LOCATION);
    }
  } else {
    let [startLine, startColumn, endLine, endColumn, _source] = args;
    let source = _source ? new Source("", _source) : SOURCE();

    return SourceSpan.forHbsLoc(source, {
      start: {
        line: startLine,
        column: startColumn,
      },
      end: {
        line: endLine || startLine,
        column: endColumn || startColumn,
      },
    });
  }
}

export default {
  mustache: buildMustache,
  block: buildBlock,
  comment: buildComment,
  mustacheComment: buildMustacheComment,
  element: buildElement,
  elementModifier: buildElementModifier,
  attr: buildAttr,
  text: buildText,
  sexpr: buildSexpr,

  concat: buildConcat,
  hash: buildHash,
  pair: buildPair,
  literal: buildLiteral,
  program: buildProgram,
  blockItself: buildBlockItself,
  template: buildTemplate,
  loc: buildLoc,
  pos: buildPosition,

  path: buildPath,

  fullPath: buildCleanPath,
  head: buildHeadFromString,
  at: buildAtName,
  var: buildVar,
  this: buildThis,

  string: literal("StringLiteral"),
  boolean: literal("BooleanLiteral"),
  number: literal("NumberLiteral"),
  undefined() {
    return buildLiteral("UndefinedLiteral", undefined);
  },
  null() {
    return buildLiteral("NullLiteral", null);
  },
};

function literal(type) {
  return function (value, loc) {
    return buildLiteral(type, value, loc);
  };
}
