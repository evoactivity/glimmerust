/*
 * wasm-pack's generated types are not precise enough.
 * This file must be kept in sync with ./index.d.cts by hand.
 */

interface OpenTag {
  /** The content tag's name, such as `"template"`. */
  name: string;
  /** The index just after the opening tag, where the content starts. */
  contentStart: number;
}

/**
 * Finds where a content tag's content ends, reading the content the way
 * `@glimmer/syntax` does. This matches content-tag's `parser.findEnd` option.
 *
 * Returns the index in `source` of the `<` of the closing tag. Indexes are
 * UTF-16 code units, as in any JavaScript string.
 *
 * When the end cannot be found, throws an `Error` with an `offset`: the index
 * where the part that was left open starts.
 */
export function findEnd(source: string, openTag: OpenTag): number;
