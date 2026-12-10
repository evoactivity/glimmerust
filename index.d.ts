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
 * `@glimmer/syntax` does. It has the signature of the `findEnd` option that
 * https://github.com/embroider-build/content-tag/pull/138 proposes;
 * released versions of content-tag do not have that option.
 *
 * Returns the index in `source` of the `<` of the closing tag. Indexes are
 * UTF-16 code units, as in any JavaScript string.
 *
 * When the end cannot be found, throws an `Error` with an `offset`: the index
 * where the part that was left open starts. When the closing tag itself is
 * missing, that is the end of `source`.
 *
 * The error also has a `code` that says what was left open, such as
 * `"missing-closing-tag"` or `"unclosed-mustache"`. The proposed content-tag
 * option reports a `"missing-closing-tag"` on the opening tag, whatever its
 * `offset`.
 */
export function findEnd(source: string, openTag: OpenTag): number;

interface Repair {
  /** The index in the template where `text` is inserted. */
  offset: number;
  /**
   * The text to insert. It closes the part left open, such as `"/>"` or
   * `"}}"`, or it is a placeholder.
   */
  text: string;
  /** The index where the part left open starts, such as the `<` of a tag. */
  start: number;
  /**
   * The index where the part left open ends, without whitespace at its end.
   * For an element it is the end of its start tag, and for anything else it
   * is `offset`.
   */
  end: number;
  /** Says what was left open, such as ``The `Demo` tag is not closed``. */
  message: string;
  /**
   * Whether `text` is a placeholder. It is the name `ɵ`, which stands for a
   * name or a value that was not typed yet, as after the dot of `{{this.`.
   */
  placeholder: boolean;
}

/**
 * Finds the text that would close the parts of a template that are still
 * being typed, such as `<Demo @na` or `{{this.na`.
 *
 * Inserting each `text` at its `offset` closes every unclosed element, tag,
 * attribute value, mustache and comment, and puts a placeholder where a name
 * or a value is missing. The repairs are sorted by `offset`.
 * Offsets are UTF-16 code units, as in any JavaScript string.
 *
 * This is for a template that `@glimmer/syntax` rejects. A valid template can
 * contain text that is read here as left open, so parse the template first
 * and only repair it when that fails.
 */
export function findRepairs(template: string): Repair[];
