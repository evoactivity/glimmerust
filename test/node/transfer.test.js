import chai from "chai";
import { visitorKeys as upstreamVisitorKeys } from "@glimmer/syntax";
import { preprocess, visitorKeys } from "../../js/index.js";

const { expect } = chai;

describe("reading the tree from the transfer buffer", function () {
  it("generates the same visitor keys as upstream, in the same order", function () {
    expect(JSON.stringify(Object.entries(visitorKeys))).to.equal(
      JSON.stringify(Object.entries(upstreamVisitorKeys)),
    );
  });

  it("reads text that is a slice of the source", function () {
    const [text] = preprocess("hello 😀 there").body;
    expect(text.chars).to.equal("hello 😀 there");
  });

  it("reads strings that are not in the source from their bytes", function () {
    const short = "é&amp;";
    const long = `${"é".repeat(40)}&amp;`;
    const longAscii = `${"a".repeat(40)}&amp;`;
    expect(preprocess(short).body[0].chars).to.equal("é&");
    expect(preprocess(long).body[0].chars).to.equal(`${"é".repeat(40)}&`);
    expect(preprocess(longAscii).body[0].chars).to.equal(`${"a".repeat(40)}&`);
    expect(preprocess("x", { locals: ["outside"] }).blockParams).to.deep.equal([
      "outside",
    ]);
  });

  it("reads string escapes and every kind of literal", function () {
    const [mustache] = preprocess(`{{f "a\\"b" true 1.5 null undefined}}`).body;
    expect(
      mustache.params.map((param) => [param.type, param.value]),
    ).to.deep.equal([
      ["StringLiteral", 'a"b'],
      ["BooleanLiteral", true],
      ["NumberLiteral", 1.5],
      ["NullLiteral", null],
      ["UndefinedLiteral", undefined],
    ]);
  });

  it("reads values that may be missing", function () {
    const [element] = preprocess("<br>").body;
    expect(element.closeTag).to.equal(null);
    const [withoutElse] = preprocess("{{#if a}}b{{/if}}").body;
    expect(withoutElse.inverse).to.equal(null);
    expect(withoutElse.inverseStrip).to.deep.equal({
      close: false,
      open: false,
    });
    expect(Object.keys(withoutElse.inverseStrip)).to.deep.equal([
      "close",
      "open",
    ]);
    const [withElse] = preprocess("{{#if a}}b{{else}}c{{/if}}").body;
    expect(withElse.inverse.body[0].chars).to.equal("c");
  });

  it("reads a parse failure as a plain Error", function () {
    expect(() => preprocess("{{")).to.throw(Error, /^Parse error on line 1/);
    try {
      preprocess("{{");
    } catch (error) {
      expect(error.name).to.equal("Error");
    }
  });

  it("reads a Handlebars parse error with a hash and a location", function () {
    const error = catchError(() => preprocess("😀\n{{a b=}}"));
    expect(error.name).to.equal("Error");
    expect(error.message).to.match(/^Parse error on line 2:/);
    expect(error.hash).to.deep.equal({ text: "}}", token: "CLOSE", line: 1 });
    expect(describeLocation(error.location)).to.deep.equal([2, 6, 2, 8, "}}"]);
  });

  it("reads a Handlebars lexical error with a hash and a location", function () {
    const error = catchError(() => preprocess("a\n\n{{foo.[bar}}"));
    expect(error.message).to.match(/^Lexical error on line 3\./);
    expect(error.hash).to.deep.equal({ text: "", token: null, line: 2 });
    expect(describeLocation(error.location)).to.deep.equal([3, 6, 3, 6, ""]);
  });

  it("reads a Handlebars exception with its line and column", function () {
    const error = catchError(() => preprocess("é😀{{#a}}\n{{/b}}"));
    expect(error.message).to.equal("a doesn't match b - 1:6");
    expect(error.hash).to.equal(undefined);
    expect({
      lineNumber: error.lineNumber,
      endLineNumber: error.endLineNumber,
      column: error.column,
      endColumn: error.endColumn,
    }).to.deep.equal({
      lineNumber: 1,
      endLineNumber: 1,
      column: 6,
      endColumn: 7,
    });
    expect(describeLocation(error.location)).to.deep.equal([1, 6, 1, 7, "a"]);
  });

  it("reads a Handlebars exception that has no location", function () {
    const error = catchError(() =>
      preprocess('{{#*inline "x"}}a{{else}}b{{/inline}}'),
    );
    expect(error.message).to.equal("Unexpected inverse block on decorator");
    expect(error.lineNumber).to.equal(undefined);
    expect(error.location).to.equal(undefined);
  });

  it("gives Handlebars errors locations when recovering", function () {
    const { errors } = preprocess("{{#a}}{{#b}}x", { recover: true });
    expect(errors.map((error) => error.message.split("\n")[0])).to.deep.equal([
      "Parse error on line 1:",
      "a is not closed - 1:3",
    ]);
    const [parseError, unclosed] = errors;
    expect(parseError.hash).to.deep.equal({ text: "", token: "EOF", line: 0 });
    expect(describeLocation(parseError.location)).to.deep.equal([
      1,
      13,
      1,
      13,
      "",
    ]);
    expect([
      unclosed.lineNumber,
      unclosed.column,
      unclosed.endColumn,
    ]).to.deep.equal([1, 3, 4]);
    expect(describeLocation(unclosed.location)).to.deep.equal([
      1,
      3,
      1,
      4,
      "a",
    ]);
  });

  it("reads the buffer after the WebAssembly memory grows", function () {
    const large = `<p>${"x".repeat(4_000_000)}&amp;</p>`;
    const [element] = preprocess(large).body;
    expect(element.children[0].chars.length).to.equal(4_000_001);
    expect(preprocess("<b></b>").body[0].tag).to.equal("b");
  });
});

function catchError(callback) {
  try {
    callback();
  } catch (error) {
    return error;
  }
  throw new Error("expected an error");
}

/** The start and end lines and columns of a span, and its text. */
function describeLocation(location) {
  const { startPosition: start, endPosition: end } = location;
  return [start.line, start.column, end.line, end.column, location.asString()];
}
