import chai from "chai";
import { parseFile } from "glimmerust/gjs";

const { expect } = chai;

const BREAKS = {
  "\\n": "\n",
  "\\r\\n": "\r\n",
  "\\r": "\r",
  "U+2028": "\u{2028}",
  "U+2029": "\u{2029}",
};

/**
 * The line and column of a UTF-16 offset, with lines that end at `\r\n`,
 * `\r`, `\n`, U+2028 and U+2029, as ESLint counts them.
 */
function getPosition(source, offset) {
  let line = 1;
  let lineStart = 0;
  for (let index = 0; index < offset; index++) {
    const character = source[index];
    if (character === "\r" && source[index + 1] === "\n") continue;
    if (
      character === "\n" ||
      character === "\r" ||
      character === "\u{2028}" ||
      character === "\u{2029}"
    ) {
      line++;
      lineStart = index + 1;
    }
  }
  return { line, column: offset - lineStart };
}

function expectLoc(source, loc, start, end, where) {
  expect(loc.start, `${where} start`).to.deep.include(
    getPosition(source, start),
  );
  expect(loc.end, `${where} end`).to.deep.include(getPosition(source, end));
}

/** Checks the `loc` of every node under `node` that has a range. */
function checkNodeLocs(source, node, seen = new Set()) {
  if (!node || typeof node !== "object" || seen.has(node)) return 0;
  seen.add(node);
  let checked = 0;
  if (Array.isArray(node)) {
    for (const item of node) checked += checkNodeLocs(source, item, seen);
    return checked;
  }
  if (node.loc && typeof node.start === "number") {
    expectLoc(source, node.loc, node.start, node.end, node.type);
    checked++;
  }
  if (node.type === "GlimmerElementNode") {
    const openEnd = source.indexOf(">", node.start) + 1;
    expectLoc(source, node.openTag, node.start, openEnd, "openTag");
    if (node.closeTag) {
      const closeStart = source.lastIndexOf("</", node.end);
      expectLoc(source, node.closeTag, closeStart, node.end, "closeTag");
    }
    checked++;
  }
  for (const key of Object.keys(node)) {
    if (key === "loc" || key === "tokens") continue;
    checked += checkNodeLocs(source, node[key], seen);
  }
  return checked;
}

function makeScript(lineBreak) {
  return [
    "const a = 1; // one",
    "/* two",
    "three */",
    "const t = <template>",
    '  <p class="b">{{! four',
    "  five }}</p>",
    "  {{#if a}}",
    "    <!-- six",
    "    seven -->{{a}}",
    "  {{/if}}",
    "  <div></span>",
    "</template>;",
    "`eight",
    "nine`;",
    "a;",
  ].join(lineBreak);
}

function makeTemplate(lineBreak) {
  return [
    '<p class="b">{{! one',
    "  two }}</p>",
    "{{#if a}}",
    "  <!-- three",
    "  four -->{{a}}",
    "{{/if}}",
    "<div></span>",
    "five",
  ].join(lineBreak);
}

describe("parseFile line breaks", function () {
  for (const [name, lineBreak] of Object.entries(BREAKS)) {
    for (const filename of ["a.gjs", "a.gts", "a.hbs"]) {
      it(`ends lines at ${name} in ${filename}`, function () {
        const source =
          filename === "a.hbs"
            ? makeTemplate(lineBreak)
            : makeScript(lineBreak);
        const file = parseFile(source, { filename, tokens: true });
        const lineCount = filename === "a.hbs" ? 8 : 15;

        expect(checkNodeLocs(source, file.program)).to.be.above(10);

        const { tokens } = file.program;
        expect(tokens.length).to.be.above(10);
        for (const token of tokens) {
          // A template comment's range starts one character after the
          // comment, and its loc is the comment's.
          const start =
            token.type === "Block" ? token.range[0] - 1 : token.range[0];
          expectLoc(source, token.loc, start, token.range[1], token.type);
        }
        expect(tokens.at(-1).loc.end.line).to.equal(lineCount);
        const commentTokens = tokens.filter((token) => token.type === "Block");
        expect(commentTokens).to.have.length(2);

        expect(file.templateErrors).to.have.length.above(0);
        for (const error of file.templateErrors) {
          if (error.loc)
            expectLoc(source, error.loc, error.start, error.end, "error");
        }
        const templateComments =
          filename === "a.hbs"
            ? file.comments
            : file.program.body[1].declarations[0].init;
        expect(checkNodeLocs(source, templateComments)).to.be.above(0);
      });
    }
  }
});
