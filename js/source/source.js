import { DEBUG } from "../util.js";
import { assert } from "../util.js";
import { setLocalDebugType } from "../util.js";
import { SourceOffset, SourceSpan } from "./span.js";
export class Source {
  source;
  module;
  static from(source, options = {}) {
    return new Source(source, options.meta?.moduleName);
  }
  #newlineOffsets;
  constructor(source, module = "an unknown module") {
    this.source = source;
    this.module = module;
    setLocalDebugType("syntax:source", this);
    this.#newlineOffsets = computeNewlineOffsets(source);
  }
  validate(offset) {
    return offset >= 0 && offset <= this.source.length;
  }
  slice(start, end) {
    return this.source.slice(start, end);
  }
  offsetFor(line, column) {
    return SourceOffset.forHbsPos(this, {
      line,
      column,
    });
  }
  spanFor({ start, end }) {
    return SourceSpan.forHbsLoc(this, {
      start: {
        line: start.line,
        column: start.column,
      },
      end: {
        line: end.line,
        column: end.column,
      },
    });
  }
  hbsPosFor(offset) {
    if (offset < 0 || offset > this.source.length) return null;
    const lineIdx = lowerBound(this.#newlineOffsets, offset);
    return {
      line: lineIdx + 1,
      column: offset - this.#lineStartFor(lineIdx),
    };
  }
  charPosFor({ line, column }) {
    const lineIdx = line - 1;
    if (lineIdx < 0 || lineIdx > this.#newlineOffsets.length || column < 0)
      return null;
    const lineStart = lineIdx === 0 ? 0 : this.#newlineOffsets[lineIdx - 1] + 1;
    const lineEnd = this.#newlineOffsets[lineIdx] ?? this.source.length;
    const target = lineStart + column;
    if (target <= lineEnd) {
      if (DEBUG) {
        const roundTrip = this.hbsPosFor(target);
        assert(roundTrip !== null, `the returned offset failed to round-trip`);
        assert(roundTrip.line === line, `line round-trip mismatch`);
        assert(roundTrip.column === column, `column round-trip mismatch`);
      }
      return target;
    }
    return lineEnd;
  }
  #lineStartFor(lineIdx) {
    if (lineIdx === 0) return 0;
    const prevNl = this.#newlineOffsets[lineIdx - 1];
    return prevNl === undefined ? 0 : prevNl + 1;
  }
}
// A line ends at each "\n", and at each "\r" that no "\n" follows. Upstream
// only counts "\n", so its positions after a lone "\r" disagree with the
// Handlebars parser's. Glimmerust counts both, as its Rust parser does.
function computeNewlineOffsets(source) {
  const offsets = [];
  for (const match of source.matchAll(/\r\n|\r|\n/g)) {
    offsets.push(match.index + match[0].length - 1);
  }
  return offsets;
}
function lowerBound(arr, target) {
  let lo = 0;
  let hi = arr.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (arr[mid] < target) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}
