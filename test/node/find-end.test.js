import chai from "chai";
import { findEnd } from "glimmerust";

const { expect } = chai;

// The source is a JS file with one `<template>`, followed by more code. Returns
// the content findEnd finds.
function contentOf(template) {
  const source = `export const T = <template>${template}</template>;\nconst after = 1;`;
  const contentStart = source.indexOf("<template>") + "<template>".length;
  const end = findEnd(source, { name: "template", contentStart });
  return source.slice(contentStart, end);
}

describe("findEnd", function () {
  it("finds the closing tag", function () {
    expect(contentOf("<p>hi</p>")).to.equal("<p>hi</p>");
  });

  it("ends at a closing tag in a quoted attribute value", function () {
    expect(contentOf('<div title="</template>"></div>a')).to.equal(
      '<div title="',
    );
  });

  it("skips closing tags in comments and strings", function () {
    for (const template of [
      "{{!-- </template> --}}a",
      "{{! </template> }}a",
      '{{t "</template>"}}a',
      '<div title={{"</template>"}}></div>a',
      "<!-- </template> -->a",
      "<style></template></style>a",
    ]) {
      expect(contentOf(template), template).to.equal(template);
    }
  });

  it("matches nested templates", function () {
    const template = '<table><template id="row"><tr></tr></template></table>';
    expect(contentOf(template)).to.equal(template);
  });

  it("is not thrown off by an unclosed element", function () {
    const template =
      '\n  <table><template id="row"><tr></tr></template></table>\n  <p>\n';
    expect(contentOf(template)).to.equal(template);
  });

  it("finds the end of a template while a component tag is being typed", function () {
    const template =
      '\n  <table><template id="row"><tr></tr></template></table>\n  {{!-- </template> --}}\n  <Demo @foo="</template" @na\n';
    expect(contentOf(template)).to.equal(template);
  });

  it("uses UTF-16 indexes", function () {
    const source = "let ü = '💩';\nlet x = <template>💩</template>";
    const contentStart = source.indexOf("<template>") + "<template>".length;
    const end = findEnd(source, { name: "template", contentStart });
    expect(source.slice(contentStart, end)).to.equal("💩");
    expect(source.slice(end)).to.equal("</template>");
  });

  it("uses the open tag's name", function () {
    const source = "let x = <style>a</template>b</style>";
    const contentStart = source.indexOf(">") + 1;
    const end = findEnd(source, { name: "style", contentStart });
    expect(source.slice(contentStart, end)).to.equal("a</template>b");
  });

  it("throws with the offset of the part that is not closed", function () {
    const source = "let x = <template>a {{!-- </template>\nconst y = 1;";
    const contentStart = source.indexOf("<template>") + "<template>".length;
    try {
      findEnd(source, { name: "template", contentStart });
      expect.fail("findEnd should throw");
    } catch (err) {
      expect(err.message).to.match(/This comment is not closed/);
      expect(err.offset).to.equal(source.indexOf("{{!--"));
      expect(err.code).to.equal("unclosed-mustache-comment");
    }
  });

  it("names the tag when its closing tag is missing", function () {
    const source = "let x = <template>a";
    try {
      findEnd(source, { name: "template", contentStart: 18 });
      expect.fail("findEnd should throw");
    } catch (err) {
      expect(err.message).to.equal("The closing `</template>` tag is missing");
      expect(err.offset).to.equal(source.length);
    }
  });

  it("gives a missing closing tag its own code", function () {
    const source = [
      "class Demo {",
      "  <template>{{this.args.name}}",
      "}",
      "export const Row = <template>",
      '  <table><template id="row"><tr></tr></template></table>',
      "</template>;",
    ].join("\n");
    const contentStart = source.indexOf("<template>") + "<template>".length;
    try {
      findEnd(source, { name: "template", contentStart });
      expect.fail("findEnd should throw");
    } catch (err) {
      expect(err.message).to.equal("The closing `</template>` tag is missing");
      expect(err.code).to.equal("missing-closing-tag");
    }
  });

  it("throws a TypeError for a bad open tag", function () {
    expect(() => findEnd("x", { contentStart: 0 })).to.throw(TypeError);
    expect(() => findEnd("x", { name: "template", contentStart: -1 })).to.throw(
      TypeError,
    );
    expect(() => findEnd("x", { name: "template", contentStart: 5 })).to.throw(
      TypeError,
    );
  });
});
