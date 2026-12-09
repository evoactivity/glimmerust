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

  it("reads the buffer after the WebAssembly memory grows", function () {
    const large = `<p>${"x".repeat(4_000_000)}&amp;</p>`;
    const [element] = preprocess(large).body;
    expect(element.children[0].chars.length).to.equal(4_000_001);
    expect(preprocess("<b></b>").body[0].tag).to.equal("b");
  });
});
