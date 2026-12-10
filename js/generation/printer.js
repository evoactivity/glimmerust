import { escapeAttrValue, escapeText, sortByLoc } from "./util.js";

export const voidMap = new Set([
  "area",
  "base",
  "br",
  "col",
  "command",
  "embed",
  "hr",
  "img",
  "input",
  "keygen",
  "link",
  "meta",
  "param",
  "source",
  "track",
  "wbr",
]);

export function getVoidTags() {
  return [...voidMap];
}

const NON_WHITESPACE = /^\S/u;

/**
 * Examples when true:
 *  - link
 *  - liNK
 *
 * Examples when false:
 *  - Link (component)
 */
export function isVoidTag(tag) {
  return voidMap.has(tag.toLowerCase()) && tag[0]?.toLowerCase() === tag[0];
}

// A Handlebars ID token: any run of characters that are not syntax. Literal
// keywords and numbers lex as literals, not IDs.
const ID_SEGMENT = /^[^\s!"#%-,./;->@[-^`{-~]+$/u;
const LITERAL_SEGMENT = /^(?:true|false|null|undefined|-?\d+)$/u;

// Upstream prints `original`, which has the brackets of literal segments
// removed, so `{{foo [a b]}}` prints as `{{foo a b}}`. This prints the head
// and tail as https://github.com/emberjs/ember.js/pull/21794 does, so the
// text matches upstream once it lands.
// https://github.com/emberjs/ember.js/issues/21791
function printPath(path) {
  let { head, tail } = path;
  // A node that was not made by the builders has no `head`.
  if (!head || !Array.isArray(tail)) {
    return path.original;
  }

  let printed;
  switch (head.type) {
    case "ThisHead":
      printed = "this";
      break;
    case "AtHead":
      printed = `@${printPathSegment(head.name.slice(1))}`;
      break;
    case "VarHead":
      printed = printVarHead(head.name);
      break;
    default:
      return path.original;
  }

  for (let segment of tail) {
    printed += `.${printPathSegment(segment)}`;
  }
  return printed;
}

// Glimmer joins a slash path such as `namespace/foo` into one head name.
// `{{else}}` is the inverse of a block.
function printVarHead(name) {
  if (name === "else") {
    return "[else]";
  }

  for (let piece of name.split("/")) {
    if (printPathSegment(piece) !== piece) {
      return printPathSegment(name);
    }
  }

  return name;
}

// Wraps a path segment in `[...]` when it is not a plain ID, for example
// `[bar baz]`, `[bar.baz]` or `[0]`. A bare `this` is the `this` head, or is
// dropped or rejected by Handlebars anywhere else, so it gets brackets too.
// #21794 checks `this` only in the tail, so `{{@[this].a}}` prints as
// `{{@this.a}}` (which is `@a`) and `{{foo/[this]}}` as `{{foo/this}}` (an
// error). The `this` check here is the fix posted on #21794:
// https://github.com/emberjs/ember.js/pull/21794#issuecomment-7587714112
function printPathSegment(segment) {
  if (
    segment !== "this" &&
    ID_SEGMENT.test(segment) &&
    !LITERAL_SEGMENT.test(segment)
  ) {
    return segment;
  }

  return `[${segment.replace(/[\\\]]/gu, "\\$&")}]`;
}

// Upstream prints a raw block, `{{{{wrap}}}}...{{{{/wrap}}}}`, as a normal
// block, so the mustaches in its body are no longer text when it is parsed
// again. Raw blocks are the only blocks whose strip flags are empty objects.
// https://github.com/emberjs/ember.js/pull/21879
function isRawBlock(block) {
  let strip = block.openStrip;
  return (
    typeof strip === "object" &&
    strip !== null &&
    Object.keys(strip).length === 0
  );
}

export default class Printer {
  buffer = "";
  // Where the last text and the last `}}` ended, as buffer lengths.
  textEnd = -1;
  textTail = "";
  curliesEnd = -1;
  // Text in a raw block body is printed as it is, as Handlebars reads no
  // mustaches or escapes there.
  rawDepth = 0;
  options;

  constructor(options) {
    this.options = options;
  }

  /*
    This is used by _all_ methods on this Printer class that add to `this.buffer`,
    it allows consumers of the printer to use alternate string representations for
    a given node.

    The primary use case for this are things like source -> source codemod utilities.
    For example, ember-template-recast attempts to always preserve the original string
    formatting in each AST node if no modifications are made to it.
  */
  handledByOverride(node, ensureLeadingWhitespace = false) {
    if (this.options.override !== undefined) {
      let result = this.options.override(node, this.options);
      if (typeof result === "string") {
        if (ensureLeadingWhitespace && NON_WHITESPACE.test(result)) {
          result = ` ${result}`;
        }

        this.buffer += result;
        return true;
      }
    }

    return false;
  }

  Node(node) {
    switch (node.type) {
      case "MustacheStatement":
      case "BlockStatement":
      case "MustacheCommentStatement":
      case "CommentStatement":
      case "TextNode":
      case "ElementNode":
      case "AttrNode":
      case "Block":
      case "Template":
        return this.TopLevelStatement(node);
      case "StringLiteral":
      case "BooleanLiteral":
      case "NumberLiteral":
      case "UndefinedLiteral":
      case "NullLiteral":
      case "PathExpression":
      case "SubExpression":
        return this.Expression(node);
      case "ConcatStatement":
        // should have an AttrNode parent
        return this.ConcatStatement(node);
      case "Hash":
        return this.Hash(node);
      case "HashPair":
        return this.HashPair(node);
      case "ElementModifierStatement":
        return this.ElementModifierStatement(node);
    }
  }

  Expression(expression) {
    switch (expression.type) {
      case "StringLiteral":
      case "BooleanLiteral":
      case "NumberLiteral":
      case "UndefinedLiteral":
      case "NullLiteral":
        return this.Literal(expression);
      case "PathExpression":
        return this.PathExpression(expression);
      case "SubExpression":
        return this.SubExpression(expression);
    }
  }

  Literal(literal) {
    switch (literal.type) {
      case "StringLiteral":
        return this.StringLiteral(literal);
      case "BooleanLiteral":
        return this.BooleanLiteral(literal);
      case "NumberLiteral":
        return this.NumberLiteral(literal);
      case "UndefinedLiteral":
        return this.UndefinedLiteral(literal);
      case "NullLiteral":
        return this.NullLiteral(literal);
    }
  }

  TopLevelStatement(statement) {
    switch (statement.type) {
      case "MustacheStatement":
        return this.MustacheStatement(statement);
      case "BlockStatement":
        return this.BlockStatement(statement);
      case "MustacheCommentStatement":
        return this.MustacheCommentStatement(statement);
      case "CommentStatement":
        return this.CommentStatement(statement);
      case "TextNode":
        return this.TextNode(statement);
      case "ElementNode":
        return this.ElementNode(statement);
      case "Block":
        return this.Block(statement);
      case "Template":
        return this.Template(statement);
      case "AttrNode":
        // should have element
        return this.AttrNode(statement);
    }
  }

  Template(template) {
    this.TopLevelStatements(template.body);
  }

  Block(block) {
    /*
      When processing a template like:

      ```hbs
      {{#if whatever}}
        whatever
      {{else if somethingElse}}
        something else
      {{else}}
        fallback
      {{/if}}
      ```

      The AST still _effectively_ looks like:

      ```hbs
      {{#if whatever}}
        whatever
      {{else}}{{#if somethingElse}}
        something else
      {{else}}
        fallback
      {{/if}}{{/if}}
      ```

      The only way we can tell if that is the case is by checking for
      `block.chained`, but unfortunately when the actual statements are
      processed the `block.body[0]` node (which will always be a
      `BlockStatement`) has no clue that its ancestor `Block` node was
      chained.

      This "forwards" the `chained` setting so that we can check
      it later when processing the `BlockStatement`.
    */
    if (block.chained) {
      let firstChild = block.body[0];
      firstChild.chained = true;
    }

    if (this.handledByOverride(block)) {
      return;
    }

    this.TopLevelStatements(block.body);
  }

  TopLevelStatements(statements) {
    statements.forEach((statement) => this.TopLevelStatement(statement));
  }

  ElementNode(el) {
    if (this.handledByOverride(el)) {
      return;
    }

    this.OpenElementNode(el);
    this.TopLevelStatements(el.children);
    this.CloseElementNode(el);
  }

  OpenElementNode(el) {
    this.buffer += `<${el.tag}`;
    const parts = [...el.attributes, ...el.modifiers, ...el.comments].sort(
      sortByLoc,
    );

    for (const part of parts) {
      this.buffer += " ";
      switch (part.type) {
        case "AttrNode":
          this.AttrNode(part);
          break;
        case "ElementModifierStatement":
          this.ElementModifierStatement(part);
          break;
        case "MustacheCommentStatement":
          this.MustacheCommentStatement(part);
          break;
      }
    }
    if (el.blockParams.length) {
      this.BlockParams(el.blockParams);
    }
    if (el.selfClosing) {
      this.buffer += " /";
    }
    this.buffer += ">";
  }

  CloseElementNode(el) {
    if (el.selfClosing || isVoidTag(el.tag)) {
      return;
    }
    this.buffer += `</${el.tag}>`;
  }

  AttrNode(attr) {
    if (this.handledByOverride(attr)) {
      return;
    }

    let { name, value } = attr;

    this.buffer += name;
    const isAttribute = !name.startsWith("@");
    const shouldElideValue =
      isAttribute && value.type == "TextNode" && value.chars.length === 0;
    if (!shouldElideValue) {
      this.buffer += "=";
      this.AttrNodeValue(value);
    }
  }

  AttrNodeValue(value) {
    if (value.type === "TextNode") {
      let quote = '"';
      if (this.options.entityEncoding === "raw") {
        if (value.chars.includes('"') && !value.chars.includes("'")) {
          quote = "'";
        }
      }
      this.buffer += quote;
      this.TextNode(value, quote);
      this.buffer += quote;
    } else {
      this.Node(value);
    }
  }

  TextNode(text, isInAttr) {
    if (this.handledByOverride(text)) {
      return;
    }

    let chars;
    if (this.options.entityEncoding === "raw") {
      if (isInAttr && text.chars.includes(isInAttr)) {
        chars = escapeAttrValue(text.chars);
      } else {
        chars = text.chars;
      }
    } else if (isInAttr) {
      chars = escapeAttrValue(text.chars);
    } else {
      chars = escapeText(text.chars);
    }

    if (this.rawDepth > 0) {
      this.text(chars);
    } else {
      this.writeText(chars);
    }
  }

  /*
    Upstream writes the text as it is, so the text `{{foo}}` (from the source
    `\{{foo}}`) prints as a live mustache.
    https://github.com/emberjs/ember.js/issues/21791
    This follows the fix in https://github.com/emberjs/ember.js/pull/21794.

    Handlebars reads `\{{` as text, and `\\{{` as `\` and a mustache. A `\`
    anywhere else is text. The entities cover text that has no Handlebars
    form: a `\` before the text `{{`, a `{` before a mustache and a `}`
    after one.
  */
  writeText(chars) {
    let pieces = chars.split("{{");
    let first = pieces[0];

    if (
      (first.startsWith("}") && this.buffer.length === this.curliesEnd) ||
      (first.startsWith("{") && this.tail() === "{")
    ) {
      first = `&#${first.charCodeAt(0)};${first.slice(1)}`;
    }

    this.text(first);

    for (let index = 1; index < pieces.length; index++) {
      this.openCurlies(true);
      this.text(pieces[index]);
    }
  }

  text(chars) {
    if (chars !== "") {
      this.buffer += chars;
      this.textEnd = this.buffer.length;
      this.textTail = chars.slice(-1);
    }
  }

  // The last character, if text wrote it.
  tail() {
    return this.buffer.length === this.textEnd ? this.textTail : "";
  }

  // Writes `{{`, or `\{{` (which is text) when `escaped`, so that the text
  // before it keeps its meaning.
  openCurlies(escaped = false) {
    let tail = this.tail();

    if (tail === "\\") {
      this.buffer = escaped
        ? `${this.buffer.slice(0, -1)}&#92;`
        : `${this.buffer}\\`;
    } else if (tail === "{" && !escaped) {
      this.buffer = `${this.buffer.slice(0, -1)}&#123;`;
    }

    this.buffer += escaped ? "\\{{" : "{{";
  }

  closeCurlies(close) {
    this.buffer += close;
    this.curliesEnd = this.buffer.length;
  }

  MustacheStatement(mustache) {
    if (this.handledByOverride(mustache)) {
      return;
    }

    this.openCurlies();
    this.buffer += mustache.trusting ? "{" : "";

    if (mustache.strip.open) {
      this.buffer += "~";
    }

    this.Expression(mustache.path);
    this.Params(mustache.params);
    this.Hash(mustache.hash);

    if (mustache.strip.close) {
      this.buffer += "~";
    }

    this.closeCurlies(mustache.trusting ? "}}}" : "}}");
  }

  BlockStatement(block) {
    if (this.handledByOverride(block)) {
      return;
    }

    if (isRawBlock(block)) {
      this.RawBlockStatement(block);
      return;
    }

    if (block.chained) {
      this.openCurlies();
      this.buffer += block.inverseStrip.open ? "~else " : "else ";
    } else {
      this.openCurlies();
      this.buffer += block.openStrip.open ? "~#" : "#";
    }

    this.Expression(block.path);
    this.Params(block.params);
    this.Hash(block.hash);
    if (block.program.blockParams.length) {
      this.BlockParams(block.program.blockParams);
    }

    if (block.chained) {
      this.closeCurlies(block.inverseStrip.close ? "~}}" : "}}");
    } else {
      this.closeCurlies(block.openStrip.close ? "~}}" : "}}");
    }

    this.Block(block.program);

    if (block.inverse) {
      if (!block.inverse.chained) {
        this.openCurlies();
        this.buffer += block.inverseStrip.open ? "~else" : "else";
        this.closeCurlies(block.inverseStrip.close ? "~}}" : "}}");
      }

      this.Block(block.inverse);
    }

    if (!block.chained) {
      this.openCurlies();
      this.buffer += block.closeStrip.open ? "~/" : "/";
      this.Expression(block.path);
      this.closeCurlies(block.closeStrip.close ? "~}}" : "}}");
    }
  }

  // A raw block has no block params, `{{else}}` or whitespace control. The
  // mustaches in its body are text, which prints as it was written. Its end
  // tag needs no `openCurlies`, as Handlebars reads no escapes in the body.
  RawBlockStatement(block) {
    this.openCurlies();
    this.buffer += "{{";
    this.Expression(block.path);
    this.Params(block.params);
    this.Hash(block.hash);
    this.buffer += "}}}}";
    this.rawDepth++;
    this.Block(block.program);
    this.rawDepth--;
    this.buffer += "{{{{/";
    this.Expression(block.path);
    this.buffer += "}}}}";
  }

  BlockParams(blockParams) {
    this.buffer += ` as |${blockParams.join(" ")}|`;
  }

  ConcatStatement(concat) {
    if (this.handledByOverride(concat)) {
      return;
    }

    this.buffer += '"';
    concat.parts.forEach((part) => {
      if (part.type === "TextNode") {
        this.TextNode(part, '"');
      } else {
        this.Node(part);
      }
    });
    this.buffer += '"';
  }

  MustacheCommentStatement(comment) {
    if (this.handledByOverride(comment)) {
      return;
    }

    this.openCurlies();
    this.buffer += `!--${comment.value}--}}`;
  }

  ElementModifierStatement(mod) {
    if (this.handledByOverride(mod)) {
      return;
    }

    this.buffer += "{{";
    this.Expression(mod.path);
    this.Params(mod.params);
    this.Hash(mod.hash);
    this.buffer += "}}";
  }

  CommentStatement(comment) {
    if (this.handledByOverride(comment)) {
      return;
    }

    this.buffer += `<!--${comment.value}-->`;
  }

  PathExpression(path) {
    if (this.handledByOverride(path)) {
      return;
    }

    this.buffer += printPath(path);
  }

  SubExpression(sexp) {
    if (this.handledByOverride(sexp)) {
      return;
    }

    this.buffer += "(";
    this.Expression(sexp.path);
    this.Params(sexp.params);
    this.Hash(sexp.hash);
    this.buffer += ")";
  }

  Params(params) {
    // TODO: implement a top level Params AST node (just like the Hash object)
    // so that this can also be overridden
    if (params.length) {
      params.forEach((param) => {
        this.buffer += " ";
        this.Expression(param);
      });
    }
  }

  Hash(hash) {
    if (this.handledByOverride(hash, true)) {
      return;
    }

    hash.pairs.forEach((pair) => {
      this.buffer += " ";
      this.HashPair(pair);
    });
  }

  HashPair(pair) {
    if (this.handledByOverride(pair)) {
      return;
    }

    this.buffer += pair.key;
    this.buffer += "=";
    this.Node(pair.value);
  }

  StringLiteral(str) {
    if (this.handledByOverride(str)) {
      return;
    }

    // Handlebars string literals only unescape `\"`, so other characters
    // (backslashes, newlines) must be written as-is to keep their value.
    // https://github.com/emberjs/ember.js/pull/21873
    this.buffer += `"${str.value.replace(/"/g, '\\"')}"`;
  }

  BooleanLiteral(bool) {
    if (this.handledByOverride(bool)) {
      return;
    }

    this.buffer += String(bool.value);
  }

  NumberLiteral(number) {
    if (this.handledByOverride(number)) {
      return;
    }

    this.buffer += String(number.value);
  }

  UndefinedLiteral(node) {
    if (this.handledByOverride(node)) {
      return;
    }

    this.buffer += "undefined";
  }

  NullLiteral(node) {
    if (this.handledByOverride(node)) {
      return;
    }

    this.buffer += "null";
  }

  print(node) {
    let { options } = this;

    if (options.override) {
      let result = options.override(node, options);

      if (result !== undefined) {
        return result;
      }
    }

    this.buffer = "";
    this.textEnd = -1;
    this.curliesEnd = -1;
    this.Node(node);
    return this.buffer;
  }
}
