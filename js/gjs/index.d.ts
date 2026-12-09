/** A range as content-tag gives it, in UTF-8 bytes, characters and UTF-16 code units. */
export interface Range {
  startByte: number;
  endByte: number;
  startChar: number;
  endChar: number;
  startUtf16Codepoint: number;
  endUtf16Codepoint: number;
}

/** A `<template>` tag, in the shape of an item of content-tag's `Preprocessor.parse` result. */
export interface TemplateTag {
  type: "expression" | "class-member";
  tagName: "template";
  contents: string;
  range: Range;
  startRange: Range;
  contentRange: Range;
  endRange: Range;
}

/** A syntax error in the JavaScript or TypeScript, with offsets in UTF-16 code units. */
export interface JsSyntaxError {
  message: string;
  start: number;
  end: number;
}

export interface FileOptions {
  /**
   * Decides the language. Names that end in `.gjs`, `.js`, `.mjs` or `.cjs`
   * are JavaScript, names that end in `.gts`, `.ts`, `.mts` or `.cts` are
   * TypeScript, and names that end in `.hbs` are one template. Any other
   * name throws a `TypeError`. `findTemplateTags` also throws one for an
   * `.hbs` name, as an hbs file has no tags.
   */
  filename: string;
}

export interface ParseFileOptions extends FileOptions {
  /**
   * Builds `program.tokens`, the token list that ESLint reads, and the
   * `tokens` of each `GlimmerTemplate`. Off by default.
   */
  tokens?: boolean;
}

/**
 * Finds the `<template>` tags of a gjs or gts file with one parse of its
 * JavaScript. It never throws on a syntax error, but throws a `TypeError`
 * when `options.filename` is missing or has an unsupported extension. A tag
 * with no closing tag is left out of `templates`, and its error is in
 * `errors`.
 */
export function findTemplateTags(
  source: string,
  options: FileOptions,
): { templates: TemplateTag[]; errors: JsSyntaxError[] };

export interface Position {
  line: number;
  column: number;
}

export interface Node {
  type: string;
  start: number;
  end: number;
  [key: string]: unknown;
}

/** An error that a template parser recovered from, with its place in the whole file when it has one. */
export interface TemplateError {
  name: string;
  /**
   * The message as `@glimmer/syntax` or `@handlebars/parser` gives it, with
   * each line and column it quotes counted in the whole file, as `loc`
   * counts them. The excerpt of a Handlebars error shows the template.
   */
  message: string;
  code?: string;
  range?: [number, number];
  start?: number;
  end?: number;
  loc?: { start: Position; end: Position };
}

/**
 * A comment in the JavaScript or TypeScript, as oxc-parser gives it. The
 * value is the text after `//` or between `/*` and `*\/`. Comments in
 * templates are part of the template's tree instead.
 */
export interface Comment {
  type: "Line" | "Block";
  value: string;
  start: number;
  end: number;
}

/** A line and column, with the offset as `index` in template words and punctuators. */
export interface TokenPosition extends Position {
  index?: number;
}

/**
 * A token. Outside templates the types are typescript-estree's. In a
 * template the tokens are ember-estree's: `<template>` and `</template>` are
 * `Punctuator`s, a run of ASCII letters and digits is a `word`, each other
 * character that is not a space, tab, line feed, carriage return or vertical
 * tab is a `Punctuator` (one per UTF-16 code unit), and a comment is a
 * `Block` whose range starts one character after the comment. A text node
 * that is not only whitespace, or that is an attribute's value, is in the
 * list as the `GlimmerTextNode` itself. The empty value of an attribute
 * with no value, such as `disabled`, has no source text and is not a token,
 * so no token is empty.
 */
export interface Token {
  type:
    | "Boolean"
    | "Identifier"
    | "Keyword"
    | "Null"
    | "Numeric"
    | "Punctuator"
    | "RegularExpression"
    | "String"
    | "Template"
    | "PrivateIdentifier"
    | "word"
    | "Block";
  /** The token's text. A `PrivateIdentifier`'s value leaves out the `#`. */
  value: string;
  range: [number, number];
  start: number;
  end: number;
  loc: { start: TokenPosition; end: TokenPosition };
  /** Set on `RegularExpression` tokens. */
  regex?: { flags: string; pattern: string };
}

export interface Program extends Node {
  type: "Program";
  /**
   * The same array as {@link File.comments}, where ESLint reads it.
   */
  comments: Array<Comment | Node>;
  /**
   * Every token of the file in source order, with `options.tokens`. Comments
   * outside templates are not tokens. Each `GlimmerTemplate` has the part of
   * the list from its `<template>` to its `</template>` as `tokens`, with
   * the same objects.
   */
  tokens?: Array<Token | Node>;
}

export interface File {
  type: "File";
  program: Program;
  /**
   * Every comment outside the templates, in source order. In a gjs file the
   * hashbang is the first, as a `Line` comment, as oxc-parser gives it. In
   * an hbs file, the template's `GlimmerCommentStatement` and
   * `GlimmerMustacheCommentStatement` nodes, in source order, as
   * ember-estree's `templateOnly` gives them.
   */
  comments: Array<Comment | Node>;
  errors: JsSyntaxError[];
  templateErrors: TemplateError[];
  start: number;
  end: number;
  /** The same object as {@link fileVisitorKeys}. */
  visitorKeys: Record<string, string[]>;
}

/**
 * Parses a gjs or gts file into one ESTree tree: the JavaScript in
 * oxc-parser's shape and each template in ember-estree's shape. Nodes that
 * have no conversion have the type `"Unconverted"`. It never throws on a
 * syntax error, but throws a `TypeError` when `options.filename` is missing
 * or has an unsupported extension. A node that stands in for a part of the code that could not
 * be parsed has `recovered: "missing"` or `recovered: "bogus"`.
 *
 * An `.hbs` file is one template, which is not read as JavaScript: the
 * program's `body` is its `GlimmerTemplate`, in the shape ember-estree's
 * `templateOnly` gives, whose range is the whole file, and `errors` is empty.
 */
export function parseFile(source: string, options: ParseFileOptions): File;

/** The child keys of each Glimmer node type, as ember-estree gives them. */
export const glimmerVisitorKeys: Record<string, string[]>;

/**
 * The child keys of every node type that `parseFile` can give, in the order
 * that ESLint should visit them: oxc-parser's keys for the ESTree and
 * TypeScript-ESTree types, and {@link glimmerVisitorKeys} for the Glimmer
 * types. `parseFile` returns this object as `visitorKeys`.
 */
export const fileVisitorKeys: Record<string, string[]>;
