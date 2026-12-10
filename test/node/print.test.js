import chai from "chai";
import { builders as b, preprocess, print } from "../../js/index.js";

const { expect } = chai;

function reprint(template) {
  return print(preprocess(template));
}

describe("print", function () {
  describe("path segments", function () {
    it("keeps the brackets of a segment that cannot be written bare", function () {
      for (const template of [
        "{{foo [a b]}}",
        "{{foo.[bar baz]}}",
        "{{[a b]}}",
        "{{@[a b].c}}",
        "{{foo.[a.b]}}",
        "{{foo.[a\\]b]}}",
        "{{foo.[]}}",
        "{{foo/[a b]}}",
      ]) {
        expect(reprint(template)).to.equal(template);
      }
    });

    it("keeps the brackets in every position a path can be in", function () {
      for (const template of [
        "{{foo (bar [a b]) k=[c d]}}",
        "{{foo k=(bar x=[a b])}}",
        "{{#[a b] x}}y{{/[a b]}}",
        "{{#if a}}x{{else [a b] y}}z{{/if}}",
        "<div {{[a b] [c d]}} class={{[x y]}}></div>",
        '<div class="a {{[x y]}}"></div>',
        "<Foo @arg={{foo.[a b]}} />",
      ]) {
        expect(reprint(template)).to.equal(template);
      }
    });

    it("writes simple segments bare", function () {
      expect(reprint("{{foo.[bar]}}")).to.equal("{{foo.bar}}");
      expect(reprint("{{[foo-bar]}}")).to.equal("{{foo-bar}}");
      for (const template of [
        "{{this}}",
        "{{this.foo}}",
        "{{@foo.bar}}",
        "{{namespace/foo}}",
        "{{foo.0.bar}}",
        "{{foo.true.bar}}",
      ]) {
        expect(reprint(template)).to.equal(template);
      }
    });

    it("keeps the brackets of a segment that would read as a literal or keyword", function () {
      for (const template of [
        "{{[true]}}",
        "{{[null]}}",
        "{{[undefined]}}",
        "{{[0]}}",
        "{{foo.[0]}}",
        "{{foo.[-1]}}",
        "{{foo.[this]}}",
        "{{[this]/foo}}",
        "{{@[this].a}}",
        "{{[else]}}",
      ]) {
        expect(reprint(template)).to.equal(template);
      }
    });

    it("writes a bracketed `this` as a segment after the `this` head", function () {
      // `{{[this]}}` and `{{this.[this]}}` give the same tree.
      expect(reprint("{{[this]}}")).to.equal("{{this.[this]}}");
    });

    it("prints a path made with the builders", function () {
      const path = b.path("foo");
      path.tail = ["bar baz"];
      expect(print(b.mustache(path))).to.equal("{{foo.[bar baz]}}");
    });
  });

  describe("raw blocks", function () {
    it("prints a raw block as a raw block", function () {
      for (const template of [
        "{{{{wrap}}}}hi{{{{/wrap}}}}",
        "{{{{wrap}}}}{{{{/wrap}}}}",
        "{{{{wrap}}}}hi {{this.x}}{{{{/wrap}}}}",
        "{{{{wrap k=2}}}}x{{{{/wrap}}}}",
        '{{{{wrap a "b" k=(c d)}}}}x{{{{/wrap}}}}',
        "{{{{wrap}}}}<b>{{x}}</b>{{{{/wrap}}}}",
        '{{{{wrap}}}}<b class="{{x}}">y</b>{{{{/wrap}}}}',
        "<div>{{{{wrap}}}}{{x}}{{{{/wrap}}}}</div>",
        "{{{{wrap}}}}a {{{{raw}}}}{{x}}{{{{/raw}}}} b{{{{/wrap}}}}",
      ]) {
        expect(reprint(template)).to.equal(template);
      }
    });

    it("keeps the mustaches in the body as text", function () {
      const printed = reprint("{{{{wrap}}}}hi {{this.x}}{{{{/wrap}}}}");
      const [block] = preprocess(printed).body;
      expect(block.openStrip).to.deep.equal({});
      expect(block.program.body.map((node) => node.type)).to.deep.equal([
        "TextNode",
      ]);
      expect(block.program.body[0].chars).to.equal("hi {{this.x}}");
    });

    it("prints the body as written in codemod mode", function () {
      const template = '{{{{wrap}}}}{{&z}} {{x "&lt;"}}{{{{/wrap}}}}';
      const ast = preprocess(template, { mode: "codemod" });
      expect(print(ast, { entityEncoding: "raw" })).to.equal(template);
    });

    it("prints a block made with the builders as a normal block", function () {
      const block = b.block(b.path("wrap"), [], null, b.blockItself());
      expect(print(block)).to.equal("{{#wrap}}{{/wrap}}");
    });
  });
});
