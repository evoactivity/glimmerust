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
   * are JavaScript, and names that end in `.gts`, `.ts`, `.mts` or `.cts`
   * are TypeScript. Any other name throws a `TypeError`.
   */
  filename: string;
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

export interface File {
  type: "File";
  program: Node;
  /**
   * Every comment outside the templates, in source order. In a gjs file the
   * hashbang is the first, as a `Line` comment, as oxc-parser gives it.
   */
  comments: Comment[];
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
 */
export function parseFile(source: string, options: FileOptions): File;

/** The child keys of each Glimmer node type, as ember-estree gives them. */
export const glimmerVisitorKeys: Record<string, string[]>;

/**
 * The child keys of every node type that `parseFile` can give, in the order
 * that ESLint should visit them: oxc-parser's keys for the ESTree and
 * TypeScript-ESTree types, and {@link glimmerVisitorKeys} for the Glimmer
 * types. `parseFile` returns this object as `visitorKeys`.
 */
export const fileVisitorKeys: Record<string, string[]>;
