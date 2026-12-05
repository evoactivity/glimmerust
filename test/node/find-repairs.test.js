import chai from "chai";
import { preprocess } from "@glimmer/syntax";
import { findRepairs } from "glimmerust";

const { expect } = chai;

function repaired(template) {
  let result = "";
  let last = 0;
  for (const { offset, text } of findRepairs(template)) {
    result += template.slice(last, offset) + text;
    last = offset;
  }
  return result + template.slice(last);
}

describe("findRepairs", function () {
  it("gives nothing for a complete template", function () {
    expect(findRepairs('<Demo @name="one" />{{this.x}}')).to.deep.equal([]);
  });

  it("closes a tag that is being typed in the middle of a template", function () {
    expect(findRepairs("<Demo @na\n<p>more</p>")).to.deep.equal([
      {
        offset: 10,
        text: "/>",
        start: 0,
        end: 9,
        message: "The `Demo` tag is not closed",
        placeholder: false,
      },
    ]);
  });

  it("marks the name it inserts where one is missing", function () {
    const repairs = findRepairs("<p>😀</p>{{this.");
    expect(repairs.map(({ text, placeholder }) => [text, placeholder])).to.eql([
      ["ɵ", true],
      ["}}", false],
    ]);
    expect(repairs[0]).to.include({
      offset: 16,
      start: 11,
      end: 16,
      message: "A name is missing after `.`",
    });
  });

  it("gives offsets in UTF-16 code units", function () {
    const template = "<p>😀</p><Demo @na\n<p>more</p>";
    const [{ offset, start }] = findRepairs(template);
    expect(template.slice(0, offset)).to.equal("<p>😀</p><Demo @na\n");
    expect(template.slice(start, offset)).to.equal("<Demo @na\n");
  });

  it("gives templates that @glimmer/syntax reads in full", function () {
    for (const template of [
      "<Demo @na\n<p>more</p>",
      '<Demo @name="on\n  <p>more</p>',
      "<p>{{this.na</p>",
      "<p>{{this.</p>",
      "<Foo @a={{this.\n<p>more</p>",
      '<div class="a {{this.',
      "{{#if @",
      "{{foo a=",
      "{{foo a=1 b",
      "{{foo (bar this.",
      "{{#each this.items as |",
      "<Foo as |",
      "<Foo as |item\n<p>more</p>",
      "<p>{{</p>",
      "<p>{{#</p>",
      '<div class="a {{',
      "<Foo @a={{ />",
      "<div {{",
      "<p>a <</p>",
      "<p>a</",
      "{{#if x}}{",
      "<Demo @foo={{this.na\n<p>more</p>",
      '<Demo @na\n<p>{{this.x</p>\n<Other @a="b',
      "a {{!-- b",
      "a <!-- b",
      "<!-- {{ -->",
      "\n  <p>\n\n  <p>after</p>\n",
      "<div><span><p></div>",
      "<div><Demo @na",
      "<div><p>a</p\n<span></span></div>",
      "{{#each this.items as |item|}}\n  {{item}}\n",
      "<div>{{#if x}}a</div>",
      "{{#if x}}<p>a{{/if}}",
      "{{#let 1 as |a|}}{{#if a}}b{{/let}}",
      "<div>{{#if x\n<p>a</p></div>",
      "{{#if x}}a{{else}}b",
      '\n  {{#if}}\n\n  {{thing\n\n  <Demo @name=""\n\n  <Demo @name={{@name />\n\n  <p>\n\n  <p>after</p>\n',
    ]) {
      const fixed = repaired(template);
      const ast = preprocess(fixed, { mode: "codemod" });
      const last = ast.body.at(-1);
      expect(last.loc.getEnd().offset, fixed).to.equal(fixed.length);
    }
  });
});
