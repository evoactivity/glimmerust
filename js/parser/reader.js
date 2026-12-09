// Reads the values of the transfer buffer that src/transfer writes, in place
// in the WebAssembly memory. src/transfer/mod.rs describes the format. The
// generated read-nodes.js reads the nodes with these functions.

import { SourceSpan } from "../source/span.js";

// The string header that says the string is a slice of the source, as
// `SOURCE_SLICE` in src/transfer/writer.rs.
const SOURCE_SLICE = 0xffffffff;

// The first byte of a span, as `SpanForm` in src/transfer/spans.rs.
const OFFSETS = 0;
const LINES_AND_COLUMNS = 1;

// Invisible span kinds, in the order src/transfer/spans.rs writes them.
const BROKEN = 0;
const INTERNALS_SYNTHETIC = 1;

// Special strip flags, as in src/transfer/writer.rs.
const EMPTY_STRIP_FLAGS = 4;
const DEFAULT_STRIP_FLAGS = 5;

// Shorter strings are decoded by hand when they are ASCII, which is faster
// than `TextDecoder` for the short names that most strings are.
const SHORT_STRING_LENGTH = 32;

const textDecoder = new TextDecoder();

let bytes = null;
let view = null;
let position = 0;
let source = null;

/**
 * Starts reading the buffer at `start` in `memory`, the ArrayBuffer of the
 * WebAssembly memory. `templateSource` is the `Source` that was parsed.
 */
export function startReading(memory, start, templateSource) {
  bytes = new Uint8Array(memory);
  view = new DataView(memory);
  position = start;
  source = templateSource;
}

/** Drops the references to the memory and the source. */
export function stopReading() {
  bytes = null;
  view = null;
  source = null;
}

export function readU8() {
  return bytes[position++];
}

export function readU32() {
  const value = view.getUint32(position, true);
  position += 4;
  return value;
}

export function readBool() {
  return bytes[position++] !== 0;
}

export function readF64() {
  const value = view.getFloat64(position, true);
  position += 8;
  return value;
}

/** Reads a count, then that many items with `readItem`. */
export function readList(readItem) {
  const items = [];
  for (let count = readU32(); count > 0; count--) {
    items.push(readItem());
  }
  return items;
}

export function readString() {
  const length = readU32();
  if (length === SOURCE_SLICE) {
    const start = readU32();
    const end = readU32();
    return source.source.slice(start, end);
  }
  const start = position;
  position += length;
  if (length <= SHORT_STRING_LENGTH) {
    let text = "";
    for (let index = start; index < position; index++) {
      const byte = bytes[index];
      if (byte >= 0x80) {
        return textDecoder.decode(bytes.subarray(start, position));
      }
      text += String.fromCharCode(byte);
    }
    return text;
  }
  return textDecoder.decode(bytes.subarray(start, position));
}

export function readSpan() {
  const form = readU8();
  if (form === OFFSETS) {
    const start = readU32();
    const end = readU32();
    return SourceSpan.forCharPositions(source, start, end);
  }
  if (form === LINES_AND_COLUMNS) {
    return source.spanFor(readLocation());
  }
  return readInvisibleSpan();
}

function readInvisibleSpan() {
  const kind = readU8();
  const location = readLocation();
  const chars = readU8() === 0 ? null : readString();
  if (kind === INTERNALS_SYNTHETIC) return SourceSpan.synthetic(chars);
  if (kind === BROKEN) return SourceSpan.broken(location);
  return SourceSpan.NON_EXISTENT;
}

function readLocation() {
  const startLine = readU32();
  const startColumn = readU32();
  const endLine = readU32();
  const endColumn = readU32();
  return {
    start: { line: startLine, column: startColumn },
    end: { line: endLine, column: endColumn },
  };
}

export function readStripFlags() {
  const flags = readU8();
  if (flags === EMPTY_STRIP_FLAGS) return {};
  if (flags === DEFAULT_STRIP_FLAGS) return { close: false, open: false };
  return { open: (flags & 1) !== 0, close: (flags & 2) !== 0 };
}

// The first byte of an error, as `ErrorForm` in src/transfer/errors.rs.
const SYNTAX_ERROR = 0;
const HANDLEBARS_ERROR = 2;

// The kind of a Handlebars error, as `HandlebarsErrorForm` in
// src/transfer/errors.rs.
const LEXICAL_ERROR = 0;
const PARSE_ERROR = 1;

/**
 * Reads an error, which is a SyntaxError with a location, an error from the
 * Handlebars parser, or a plain Error.
 */
export function readParseError() {
  const form = readU8();
  const error = new Error(readString());
  if (form === SYNTAX_ERROR) {
    const code = readString();
    error.name = "SyntaxError";
    error.location = readSpan();
    error.code = code;
  } else if (form === HANDLEBARS_ERROR) {
    readHandlebarsErrorDetails(error);
  }
  return error;
}

/**
 * Gives a Handlebars error the properties that `@handlebars/parser` gives
 * it, as far as the port knows them, and a `location` like a syntax error's.
 * Lines count from 1 and columns from 0, as Jison counts them.
 */
function readHandlebarsErrorDetails(error) {
  let location;
  let start;
  let end;
  if (readBool()) {
    location = readSpan();
    start = { line: readU32(), column: readU32() };
    end = { line: readU32(), column: readU32() };
  }
  const kind = readU8();
  if (kind === LEXICAL_ERROR || kind === PARSE_ERROR) {
    // Jison's `hash.line` counts the line breaks the lexer has read, which
    // is the end line of the token it stopped at, counted from 0.
    const line = end === undefined ? undefined : end.line - 1;
    if (kind === LEXICAL_ERROR) {
      error.hash = { text: "", token: null, line };
    } else {
      const token = readString();
      error.hash = { text: location?.asString() ?? "", token, line };
    }
  } else if (location !== undefined) {
    error.lineNumber = start.line;
    error.endLineNumber = end.line;
    error.column = start.column;
    error.endColumn = end.column;
  }
  if (location !== undefined) {
    error.location = location;
  }
}
