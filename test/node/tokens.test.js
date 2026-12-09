import chai from "chai";
import { parseFile } from "glimmerust/gjs";

const { expect } = chai;

/** Each token's type and value. */
function getTypesAndValues(source, filename = "a.gts") {
  const { tokens } = parseFile(source, { filename, tokens: true }).program;
  return tokens.map((token) => [token.type, token.value]);
}

describe("parseFile tokens", function () {
  it("gives no tokens unless asked", function () {
    const file = parseFile("const t = <template>hi</template>;", {
      filename: "a.gjs",
    });
    expect(file.program).not.to.have.property("tokens");
    expect(file.program.body[0].declarations[0].init).not.to.have.property(
      "tokens",
    );
  });

  it("gives typescript-estree's token types", function () {
    expect(
      getTypesAndValues(
        "let a = null ?? true; x.class as any; /r/g; 1n; 's'; #p in this",
      ),
    ).to.deep.equal([
      ["Keyword", "let"],
      ["Identifier", "a"],
      ["Punctuator", "="],
      ["Null", "null"],
      ["Punctuator", "??"],
      ["Boolean", "true"],
      ["Punctuator", ";"],
      ["Identifier", "x"],
      ["Punctuator", "."],
      ["Identifier", "class"],
      ["Identifier", "as"],
      ["Identifier", "any"],
      ["Punctuator", ";"],
      ["RegularExpression", "/r/g"],
      ["Punctuator", ";"],
      ["Numeric", "1n"],
      ["Punctuator", ";"],
      ["String", "'s'"],
      ["Punctuator", ";"],
      ["PrivateIdentifier", "p"],
      ["Keyword", "in"],
      ["Keyword", "this"],
    ]);
  });

  it("gives a regular expression its flags and pattern", function () {
    const [token] = parseFile("/a[/]b/gu", { filename: "a.js", tokens: true })
      .program.tokens;
    expect(token).to.deep.equal({
      type: "RegularExpression",
      value: "/a[/]b/gu",
      range: [0, 9],
      start: 0,
      end: 9,
      loc: { start: { line: 1, column: 0 }, end: { line: 1, column: 9 } },
      regex: { flags: "gu", pattern: "a[/]b" },
    });
  });

  it("gives each piece of a template literal as one token", function () {
    expect(getTypesAndValues("`a${b}c${`d`}e`")).to.deep.equal([
      ["Template", "`a${"],
      ["Identifier", "b"],
      ["Template", "}c${"],
      ["Template", "`d`"],
      ["Template", "}e`"],
    ]);
  });

  it("splices in ember-estree's tokens for each template", function () {
    const source = 'x = <template>{{! c }}<p class="a">hi</p></template>;';
    const file = parseFile(source, { filename: "a.gjs", tokens: true });
    const template = file.program.body[0].expression.right;
    const { tokens } = file.program;
    expect(tokens.map((token) => [token.type, token.value])).to.deep.equal([
      ["Identifier", "x"],
      ["Punctuator", "="],
      ["Punctuator", "<template>"],
      ["Block", "{! c }}"],
      ["Punctuator", "<"],
      ["word", "p"],
      ["word", "class"],
      ["Punctuator", "="],
      ["GlimmerTextNode", "a"],
      ["Punctuator", ">"],
      ["GlimmerTextNode", "hi"],
      ["Punctuator", "<"],
      ["Punctuator", "/"],
      ["word", "p"],
      ["Punctuator", ">"],
      ["Punctuator", "</template>"],
      ["Punctuator", ";"],
    ]);
    // The template's own list shares the objects, and a text node token is
    // the node itself.
    expect(template.tokens).to.deep.equal(tokens.slice(2, 16));
    expect(template.tokens[0]).to.equal(tokens[2]);
    expect(tokens[10]).to.equal(template.body[1].children[0]);
    expect(tokens[2]).to.deep.equal({
      type: "Punctuator",
      value: "<template>",
      range: [4, 14],
      start: 4,
      end: 14,
      loc: { start: { line: 1, column: 4 }, end: { line: 1, column: 14 } },
    });
    // A comment token starts one character in, but keeps the comment's loc.
    expect(tokens[3]).to.deep.equal({
      type: "Block",
      value: "{! c }}",
      range: [15, 22],
      start: 15,
      end: 22,
      loc: { start: { line: 1, column: 14 }, end: { line: 1, column: 22 } },
    });
    expect(tokens[5].loc).to.deep.equal({
      start: { line: 1, column: 23, index: 23 },
      end: { line: 1, column: 24, index: 24 },
    });
  });

  it("counts offsets and columns in UTF-16 code units", function () {
    const source = "é = '😀';\nx = <template>😀 {{y}} 😀</template>";
    const { tokens } = parseFile(source, {
      filename: "a.gjs",
      tokens: true,
    }).program;
    expect(
      tokens.slice(0, 4).map((token) => [token.value, token.range]),
    ).to.deep.equal([
      ["é", [0, 1]],
      ["=", [2, 3]],
      ["'😀'", [4, 8]],
      [";", [8, 9]],
    ]);
    const second = tokens
      .slice(7)
      .map((token) => [token.type, token.value, token.range]);
    // The text node starts at the first emoji, so the raw tokens there are
    // dropped.
    expect(second[0]).to.deep.equal(["GlimmerTextNode", "😀 ", [24, 27]]);
    expect(tokens.at(-1).loc).to.deep.equal({
      start: { line: 2, column: 25 },
      end: { line: 2, column: 36 },
    });
  });

  it("gives one punctuator per UTF-16 code unit in a template, as ember-estree does", function () {
    const source = "<template>{{😀}}</template>";
    const { tokens } = parseFile(source, {
      filename: "a.gjs",
      tokens: true,
    }).program;
    const halves = tokens.slice(3, 5);
    expect(halves.map((token) => [token.value, token.range])).to.deep.equal([
      ["\ud83d", [12, 13]],
      ["\ude00", [13, 14]],
    ]);
    expect(halves[1].loc.start).to.deep.equal({
      line: 1,
      column: 13,
      index: 13,
    });
  });

  it("gives no token for the empty value of a valueless attribute", function () {
    for (const filename of ["a.gjs", "a.hbs"]) {
      const source =
        filename === "a.hbs"
          ? '<input disabled class="a" b="">'
          : '<template><input disabled class="a" b=""></template>';
      const file = parseFile(source, { filename, tokens: true });
      const { tokens } = file.program;
      expect(tokens.filter((token) => token.start === token.end)).to.deep.equal(
        [],
      );
      const texts = tokens.filter((token) => token.type === "GlimmerTextNode");
      expect(texts.map((token) => token.chars)).to.deep.equal(["a", ""]);
      const template = file.program.body[0];
      const disabled = template.body[0].attributes[0];
      expect(disabled.value).to.include({ type: "GlimmerTextNode", chars: "" });
    }
  });

  // @glimmer/syntax gives these text parts an empty range, or starts them
  // inside the character reference or at the quote. glimmerust gives each
  // the range of its source. Whitespace text has no token.
  it("gives each text part of an attribute value the range of its source", function () {
    const content =
      '<p a="{{x}}-{{y}}" b="&amp;{{x}}" c="{{x}}&#x41;" d="{{x}}\n" e="\nz{{x}}"></p>';
    for (const filename of ["a.gjs", "a.hbs"]) {
      const source =
        filename === "a.hbs"
          ? content
          : `const t = <template>${content}</template>;`;
      const file = parseFile(source, { filename, tokens: true });
      const element =
        file.program.body[0].declarations?.[0].init.body[0] ??
        file.program.body[0].body[0];
      const parts = element.attributes.flatMap((attribute) =>
        attribute.value.parts.filter((part) => part.type === "GlimmerTextNode"),
      );
      const slice = (node) => source.slice(node.start, node.end);
      expect(parts.map(slice)).to.deep.equal([
        "-",
        "&amp;",
        "&#x41;",
        "\n",
        "\nz",
      ]);
      expect(parts[3].loc.end).to.deep.equal({
        line: parts[3].loc.start.line + 1,
        column: 0,
      });

      const texts = file.program.tokens.filter(
        (token) => token.type === "GlimmerTextNode",
      );
      expect(texts.map(slice)).to.deep.equal(["-", "&amp;", "&#x41;", "\nz"]);
      for (const token of texts) {
        const part = parts.find((node) => node.start === token.start);
        expect(token.range).to.deep.equal(part.range);
        expect(token.loc).to.deep.equal(part.loc);
      }
    }
  });

  it("never throws on a broken file, and keeps the tokens in order", function () {
    for (const source of [
      "x = <template>{{#if}}<p",
      "class { <template>a</template> `b${ ",
      "x = `a${ <template>{{y}}</template> }",
      "@@ #  } ` ${ <template></div></template>",
    ]) {
      const { tokens } = parseFile(source, {
        filename: "a.gts",
        tokens: true,
      }).program;
      let previousStart = 0;
      for (const token of tokens) {
        expect(token.start).to.be.at.least(previousStart);
        expect(token.end).to.be.above(token.start);
        expect(token.end).to.be.at.most(source.length);
        previousStart = token.start;
      }
    }
  });
});
