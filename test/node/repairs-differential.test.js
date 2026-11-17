import chai from "chai";
import { preprocess } from "@glimmer/syntax";
import { findRepairs } from "glimmerust";

const { expect } = chai;

// Whether @glimmer/syntax reads `template` in full. Without codemod mode it
// silently drops a tag that is still open at the end.
function isComplete(template) {
  let ast;
  try {
    ast = preprocess(template, { mode: "codemod" });
  } catch {
    return false;
  }
  const last = ast.body.at(-1);
  if (!last) return template.length === 0;
  const end = last.loc.endPosition;
  const templateEnd = ast.loc.endPosition;
  return end.line === templateEnd.line && end.column === templateEnd.column;
}

function repaired(template) {
  let result = "";
  let last = 0;
  for (const { offset, text } of findRepairs(template)) {
    result += template.slice(last, offset) + text;
    last = offset;
  }
  return result + template.slice(last);
}

const fragments = [
  "text ",
  "\n  ",
  "<p>para</p>",
  "<div class={{this.cls}}>",
  "</div>",
  "{{this.value}}",
  "{{{this.html}}}",
  '{{t "a string"}}',
  "{{! a comment }}",
  "{{!-- a long comment --}}",
  "<!-- an html comment -->",
  '<div title="a b"></div>',
  "<div title='a > b'></div>",
  "{{#if this.x}}",
  "{{else}}",
  "{{/if}}",
  "{{#each this.items as |item|}}{{item}}{{/each}}",
  "<MyComponent @arg={{this.x}} {{on 'click' this.go}} />",
  '<Demo @name="x" @other={{hash a=1 b="two"}}>hi</Demo>',
  "<br>",
  "<input disabled />",
];

// Where a template was cut off in a way that inserting text cannot repair.
// What was typed so far is not valid even once it is closed.
const cannotRepair = [
  // A mustache with nothing in it yet, such as `{{` or `{{#`.
  /\{\{\{?~?[#/^>&]?\s*$/,
  // One brace of a `{{` that is being typed.
  /(^|[^{])\{$/,
  // A path or a hash pair that is not finished, such as `this.` or `a=`.
  /\{\{[^}]*[.=]$/,
  // Block params that are not finished, such as `as |item`.
  /\bas(\s+\|[^|}]*)?$/,
  // A tag with no name yet, or an end tag that is being typed.
  /<$/,
  /<\/[^>]*$/,
  // A closing mustache that is being typed, such as `{{/ea`.
  /\{\{~?\/[^}]*$/,
  // A hash pair followed by a name with no `=` yet, such as `a=1 b`.
  /\{\{[^}]*=\S+\s+[^\s=}"']+$/,
];

// A small deterministic random number generator, so the test is repeatable.
function generator(seed) {
  return () => {
    seed = (seed * 1103515245 + 12345) & 0x7fffffff;
    return seed / 0x7fffffff;
  };
}

describe("findRepairs makes cut off templates readable", function () {
  it("for every place a generated template can be cut off", function () {
    this.timeout(120_000);
    const random = generator(7);
    let checked = 0;
    const failures = [];
    for (let i = 0; i < 400; i++) {
      const count = 1 + Math.floor(random() * 5);
      let template = "";
      for (let j = 0; j < count; j++) {
        template += fragments[Math.floor(random() * fragments.length)];
      }
      if (!isComplete(template)) continue;
      for (let length = 1; length < template.length; length++) {
        const cut = template.slice(0, length);
        if (isComplete(cut)) continue;
        if (cannotRepair.some((pattern) => pattern.test(cut))) continue;
        checked++;
        const result = repaired(cut);
        if (!isComplete(result) && failures.length < 10) {
          failures.push(
            `${JSON.stringify(cut)} became ${JSON.stringify(result)}`,
          );
        }
      }
    }
    expect(failures).to.eql([]);
    // Make sure enough cut off templates were checked to mean something.
    expect(checked).to.be.greaterThan(2000);
  });
});
