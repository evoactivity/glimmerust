import chai from "chai";
import { preprocess } from "@glimmer/syntax";
import { findEnd } from "glimmerust";

const { expect } = chai;

// The reference: the first `</template>` where the content before it is a
// complete template, according to @glimmer/syntax.
function isCompleteTemplate(content) {
  let ast;
  try {
    ast = preprocess(content, { mode: "codemod" });
  } catch {
    return false;
  }
  const last = ast.body.at(-1);
  if (!last) return content.length === 0;
  const end = last.loc.endPosition;
  const templateEnd = ast.loc.endPosition;
  return end.line === templateEnd.line && end.column === templateEnd.column;
}

function referenceEnd(source, contentStart) {
  let candidate = source.indexOf("</template>", contentStart);
  while (candidate !== -1) {
    if (isCompleteTemplate(source.slice(contentStart, candidate))) {
      return candidate;
    }
    candidate = source.indexOf("</template>", candidate + 1);
  }
  return -1;
}

// Pieces of Glimmer, many of which hide a `</template>` or contain a nested
// `<template>`.
const fragments = [
  "text ",
  "\n  ",
  "<p>para</p>",
  "<div class={{this.cls}}>",
  "</div>",
  "{{this.value}}",
  "{{{this.html}}}",
  '{{t "</template>"}}',
  "{{t '</template>' key=\"}}\"}}",
  "{{!-- </template> --}}",
  "{{!-- <template> --}}",
  "{{! a comment }}",
  "<!-- </template> -->",
  '<div title="</template>"></div>',
  "<div title='a > b'></div>",
  "<style>p { color: red } </template></style>",
  '<script>"</template>"</script>',
  '<template id="row"><tr></tr></template>',
  "<template/>",
  "<template />",
  "<Template>component</Template>",
  "{{#if this.x}}",
  "{{else}}",
  "{{/if}}",
  "{{#each this.items as |item|}}{{item}}{{/each}}",
  "<MyComponent @arg={{this.x}} {{on 'click' this.go}} />",
  "\\{{escaped}}",
  "&lt;&gt;",
  "💩ü",
];

// A small deterministic random number generator, so the test is repeatable.
function generator(seed) {
  return () => {
    seed = (seed * 1103515245 + 12345) & 0x7fffffff;
    return seed / 0x7fffffff;
  };
}

describe("findEnd matches @glimmer/syntax", function () {
  it("on generated templates that @glimmer/syntax accepts", function () {
    this.timeout(60_000);
    const random = generator(42);
    let compared = 0;
    for (let i = 0; i < 4000; i++) {
      const count = 1 + Math.floor(random() * 6);
      let template = "";
      for (let j = 0; j < count; j++) {
        template += fragments[Math.floor(random() * fragments.length)];
      }
      const source = `export const T = <template>${template}</template>;\nconst after = "</template>";`;
      const contentStart = source.indexOf("<template>") + "<template>".length;
      const reference = referenceEnd(source, contentStart);
      if (reference === -1) continue;
      compared++;
      let actual;
      try {
        actual = findEnd(source, { name: "template", contentStart });
      } catch (err) {
        actual = err.message;
      }
      expect(actual, `template: ${JSON.stringify(template)}`).to.equal(
        reference,
      );
    }
    // Make sure the generator produced enough valid templates to mean
    // something.
    expect(compared).to.be.greaterThan(1000);
  });
});
