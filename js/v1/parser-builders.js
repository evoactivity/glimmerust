import { assert } from "../util.js";

import { SourceSpan } from "../source/span.js";
import {
  buildLegacyLiteral,
  buildLegacyMustache,
  buildLegacyPath,
} from "./legacy-interop.js";

const DEFAULT_STRIP = {
  close: false,
  open: false,
};

/**
 * The Parser Builder differentiates from the public builder API by:
 *
 * 1. Offering fewer different ways to instantiate nodes
 * 2. Mandating source locations
 */
class Builders {
  pos({ line, column }) {
    return {
      line,
      column,
    };
  }

  blockItself({ body, params, chained = false, loc }) {
    return {
      type: "Block",
      body,
      params,
      get blockParams() {
        return this.params.map((p) => p.name);
      },
      set blockParams(params) {
        this.params = params.map((name) => {
          return b.var({ name, loc: SourceSpan.synthetic(name) });
        });
      },
      chained,
      loc,
    };
  }

  template({ body, blockParams, loc }) {
    return {
      type: "Template",
      body,
      blockParams,
      loc,
    };
  }

  mustache({ path, params, hash, trusting, loc, strip = DEFAULT_STRIP }) {
    return buildLegacyMustache({
      path,
      params,
      hash,
      trusting,
      strip,
      loc,
    });
  }

  block({
    path,
    params,
    hash,
    defaultBlock,
    elseBlock = null,
    loc,
    openStrip = DEFAULT_STRIP,
    inverseStrip = DEFAULT_STRIP,
    closeStrip = DEFAULT_STRIP,
  }) {
    return {
      type: "BlockStatement",
      path: path,
      params,
      hash,
      program: defaultBlock,
      inverse: elseBlock,
      loc,
      openStrip,
      inverseStrip,
      closeStrip,
    };
  }

  comment({ value, loc }) {
    return {
      type: "CommentStatement",
      value,
      loc,
    };
  }

  mustacheComment({ value, loc }) {
    return {
      type: "MustacheCommentStatement",
      value,
      loc,
    };
  }

  concat({ parts, loc }) {
    return {
      type: "ConcatStatement",
      parts,
      loc,
    };
  }

  element({
    path,
    selfClosing,
    attributes,
    modifiers,
    params,
    comments,
    children,
    openTag,
    closeTag,
    loc,
  }) {
    let _selfClosing = selfClosing;

    return {
      type: "ElementNode",
      path,
      attributes,
      modifiers,
      params,
      comments,
      children,
      openTag,
      closeTag,
      loc,
      get tag() {
        return this.path.original;
      },
      set tag(name) {
        this.path.original = name;
      },
      get blockParams() {
        return this.params.map((p) => p.name);
      },
      set blockParams(params) {
        this.params = params.map((name) => {
          return b.var({ name, loc: SourceSpan.synthetic(name) });
        });
      },
      get selfClosing() {
        return _selfClosing;
      },
      set selfClosing(selfClosing) {
        _selfClosing = selfClosing;

        if (selfClosing) {
          this.closeTag = null;
        } else {
          this.closeTag = SourceSpan.synthetic(`</${this.tag}>`);
        }
      },
    };
  }

  elementModifier({ path, params, hash, loc }) {
    return {
      type: "ElementModifierStatement",
      path,
      params,
      hash,
      loc,
    };
  }

  attr({ name, value, loc }) {
    return {
      type: "AttrNode",
      name: name,
      value: value,
      loc,
    };
  }

  text({ chars, loc }) {
    return {
      type: "TextNode",
      chars,
      loc,
    };
  }

  sexpr({ path, params, hash, loc }) {
    return {
      type: "SubExpression",
      path,
      params,
      hash,
      loc,
    };
  }

  path({ head, tail, loc }) {
    return buildLegacyPath({ head, tail, loc });
  }

  head({ original, loc }) {
    if (original === "this") {
      return this.this({ loc });
    }
    if (original[0] === "@") {
      return this.atName({ name: original, loc });
    } else {
      return this.var({ name: original, loc });
    }
  }

  this({ loc }) {
    return {
      type: "ThisHead",
      get original() {
        return "this";
      },
      loc,
    };
  }

  atName({ name, loc }) {
    let _name = "";

    const node = {
      type: "AtHead",
      get name() {
        return _name;
      },
      set name(value) {
        assert(
          value[0] === "@",
          `call builders.at() with a string that starts with '@'`,
        );
        assert(
          value.indexOf(".") === -1,
          `builder.at() should not be called with a name with dots in it`,
        );
        _name = value;
      },
      get original() {
        return this.name;
      },
      set original(value) {
        this.name = value;
      },
      loc,
    };

    // trigger the assertions
    node.name = name;

    return node;
  }

  var({ name, loc }) {
    let _name = "";

    const node = {
      type: "VarHead",
      get name() {
        return _name;
      },
      set name(value) {
        assert(
          value !== "this",
          `You called builders.var() with 'this'. Call builders.this instead`,
        );
        assert(
          value[0] !== "@",
          `You called builders.var() with '${name}'. Call builders.at('${name}') instead`,
        );
        assert(
          value.indexOf(".") === -1,
          `builder.var() should not be called with a name with dots in it`,
        );
        _name = value;
      },
      get original() {
        return this.name;
      },
      set original(value) {
        this.name = value;
      },
      loc,
    };

    // trigger the assertions
    node.name = name;

    return node;
  }

  hash({ pairs, loc }) {
    return {
      type: "Hash",
      pairs,
      loc,
    };
  }

  pair({ key, value, loc }) {
    return {
      type: "HashPair",
      key,
      value,
      loc,
    };
  }

  literal({ type, value, loc }) {
    return buildLegacyLiteral({ type, value, loc });
  }
}

const b = new Builders();

export default b;
