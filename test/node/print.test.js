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
});
