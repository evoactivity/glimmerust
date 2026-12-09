import chai from "chai";
import { fileVisitorKeys, parseFile } from "glimmerust/gjs";
import { startReading, stopReading } from "../../js/parser/reader.js";
import { readUnconverted } from "../../js/estree/read-nodes.js";

const { expect } = chai;

describe("parseFile", function () {
  it("gives a File with an ESTree program in oxc's shape", function () {
    const source = 'import a from "x";\nexport const b = 1;\n';
    const file = parseFile(source, { filename: "a.gjs" });
    expect(file.type).to.equal("File");
    expect(file.errors).to.deep.equal([]);
    expect(file.templateErrors).to.deep.equal([]);
    expect(file.visitorKeys).to.equal(fileVisitorKeys);
    expect(file.program).to.deep.equal({
      type: "Program",
      body: [
        {
          type: "ImportDeclaration",
          specifiers: [
            {
              type: "ImportDefaultSpecifier",
              local: { type: "Identifier", name: "a", start: 7, end: 8 },
              start: 7,
              end: 8,
            },
          ],
          source: {
            type: "Literal",
            value: "x",
            raw: '"x"',
            start: 14,
            end: 17,
          },
          phase: null,
          attributes: [],
          start: 0,
          end: 18,
        },
        {
          type: "ExportNamedDeclaration",
          declaration: {
            type: "VariableDeclaration",
            kind: "const",
            declarations: [
              {
                type: "VariableDeclarator",
                id: { type: "Identifier", name: "b", start: 32, end: 33 },
                init: {
                  type: "Literal",
                  value: 1,
                  raw: "1",
                  start: 36,
                  end: 37,
                },
                start: 32,
                end: 37,
              },
            ],
            start: 26,
            end: 38,
          },
          specifiers: [],
          source: null,
          attributes: [],
          start: 19,
          end: 38,
        },
      ],
      sourceType: "module",
      hashbang: null,
      start: 0,
      end: 39,
      comments: [],
    });
  });

  it("adds the TypeScript properties only in TypeScript files", function () {
    const source = "let a;";
    const [gjs] = parseFile(source, { filename: "a.gjs" }).program.body;
    const [gts] = parseFile(source, { filename: "a.gts" }).program.body;
    expect(gjs.declarations[0].id).to.deep.equal({
      type: "Identifier",
      name: "a",
      start: 4,
      end: 5,
    });
    expect(gts.declare).to.equal(false);
    expect(gts.declarations[0].id).to.deep.equal({
      type: "Identifier",
      decorators: [],
      name: "a",
      optional: false,
      typeAnnotation: null,
      start: 4,
      end: 5,
    });
  });

  it("gives templates ember-estree's shape, with positions in the whole file", function () {
    const source =
      'const t = <template>\n  <p class="a">{{this.b}}</p>\n</template>;';
    const declarator = parseFile(source, { filename: "a.gjs" }).program.body[0]
      .declarations[0];
    const template = declarator.init;
    expect(template.type).to.equal("GlimmerTemplate");
    expect(template.range).to.deep.equal([10, 62]);
    expect(template.loc).to.deep.equal({
      start: { line: 1, column: 10 },
      end: { line: 3, column: 11 },
    });
    expect(template.contents).to.equal('\n  <p class="a">{{this.b}}</p>\n');
    expect(template.errors).to.deep.equal([]);
    // Text that is only whitespace is left out.
    expect(template.body.map((node) => node.type)).to.deep.equal([
      "GlimmerElementNode",
    ]);
    const element = template.body[0];
    expect(element.tag).to.equal("p");
    expect(element.parts[0]).to.deep.include({
      type: "GlimmerElementNodePart",
      name: "p",
    });
    expect(element.parent).to.equal(template);
    const mustache = element.children[0];
    expect(mustache.hash).to.equal(null);
    expect(mustache.path).to.deep.include({
      type: "GlimmerPathExpression",
      original: "this.b",
      tail: ["b"],
      range: [38, 44],
    });
    expect(mustache.path.head.type).to.equal("ThisHead");
    expect(mustache.path.parent).to.equal(mustache);
    expect(Object.keys(mustache)).not.to.include("parent");
  });

  it("collects template errors and never throws on syntax errors", function () {
    const source = "let x = ;\nconst t = <template><div></template>;";
    const file = parseFile(source, { filename: "a.gjs" });
    expect(file.errors).to.have.length(1);
    expect(file.errors[0]).to.include({ start: 8, end: 9 });
    expect(file.templateErrors).to.have.length(1);
    expect(file.templateErrors[0]).to.include({ name: "SyntaxError" });
    const template = file.program.body[1].declarations[0].init;
    expect(template.errors[0]).to.equal(file.templateErrors[0]);
    expect(file.program.body[0].declarations[0].init).to.deep.equal({
      type: "Identifier",
      name: "",
      recovered: "missing",
      start: 7,
      end: 7,
    });
  });

  it("gives stand-ins for broken code and keeps the templates in it", function () {
    const source = "@ class A { <template>x</template> }\nlet a: = 1;";
    const file = parseFile(source, { filename: "a.gts" });
    const [template, statement, declaration] = file.program.body;
    expect(template.type).to.equal("GlimmerTemplate");
    expect(template.contents).to.equal("x");
    expect(statement).to.deep.equal({
      type: "ExpressionStatement",
      expression: {
        type: "Identifier",
        decorators: [],
        name: "",
        optional: false,
        typeAnnotation: null,
        recovered: "bogus",
        start: 0,
        end: 36,
      },
      directive: null,
      recovered: "bogus",
      start: 0,
      end: 36,
    });
    const annotation = declaration.declarations[0].id.typeAnnotation;
    expect(annotation.typeAnnotation).to.deep.include({
      type: "TSTypeReference",
      typeArguments: null,
      recovered: "missing",
      start: 43,
      end: 43,
    });
    expect(file.comments).to.deep.equal([]);
  });

  it("rebuilds a with statement that Biome makes bogus in strict mode", function () {
    const source = "with (a) b;";
    const file = parseFile(source, { filename: "a.gjs" });
    expect(file.errors).to.have.length(1);
    expect(file.errors[0].message).to.equal(
      "`with` statements are not allowed in strict mode",
    );
    expect(file.program.body).to.deep.equal([
      {
        type: "WithStatement",
        object: { type: "Identifier", name: "a", start: 6, end: 7 },
        body: {
          type: "ExpressionStatement",
          expression: { type: "Identifier", name: "b", start: 9, end: 10 },
          start: 9,
          end: 11,
        },
        recovered: "bogus",
        start: 0,
        end: 11,
      },
    ]);
    // Without its `)` it stays a stand-in.
    const broken = parseFile("with (a b;", { filename: "a.gjs" });
    expect(broken.program.body[0]).to.include({
      type: "ExpressionStatement",
      recovered: "bogus",
    });
  });

  it("reads the language from the file name's extension", function () {
    // `x!` is a non-null assertion in TypeScript and an error in JavaScript.
    const source = "x!;";
    for (const filename of ["a.gts", "a.ts", "a.mts", "a.cts"]) {
      const file = parseFile(source, { filename });
      expect(file.errors, filename).to.deep.equal([]);
      expect(file.program.body[0].expression.type, filename).to.equal(
        "TSNonNullExpression",
      );
    }
    for (const filename of ["a.gjs", "a.js", "a.mjs", "a.cjs"]) {
      const file = parseFile(source, { filename });
      expect(file.errors, filename).not.to.deep.equal([]);
      expect(file.program.body[0], filename).not.to.have.property("directive");
    }
  });

  it("throws a TypeError for a missing or unsupported file name", function () {
    expect(() => parseFile("x;", { filename: "image.jpg" })).to.throw(
      TypeError,
      'Expected a filename that ends in .gjs, .js, .mjs or .cjs (JavaScript), .gts, .ts, .mts or .cts (TypeScript) or .hbs (a template), got "image.jpg"',
    );
    expect(() => parseFile("x;", { filename: "Makefile" })).to.throw(
      TypeError,
      'got "Makefile"',
    );
    for (const options of [{}, undefined, { filename: 1 }]) {
      expect(() => parseFile("x;", options)).to.throw(
        TypeError,
        "got no filename",
      );
    }
  });

  it("reads a node with no conversion as Unconverted", function () {
    // No gjs or gts input gives one, as JSX cannot be in these files, so the
    // reader gets the record that the writer gives for a JSX element.
    const kind = new TextEncoder().encode("JSX_SELF_CLOSING_ELEMENT");
    const memory = new ArrayBuffer(4 + kind.length + 8);
    const view = new DataView(memory);
    view.setUint32(0, kind.length, true);
    new Uint8Array(memory).set(kind, 4);
    view.setUint32(4 + kind.length, 4, true);
    view.setUint32(8 + kind.length, 11, true);
    startReading(memory, 0, null);
    try {
      expect(readUnconverted()).to.deep.equal({
        type: "Unconverted",
        biomeKind: "JSX_SELF_CLOSING_ELEMENT",
        start: 4,
        end: 11,
      });
    } finally {
      stopReading();
    }
  });

  describe("template error messages", function () {
    /** The line and column numbers that a message quotes. */
    function getQuotedPosition(message) {
      const syntax = message.match(/@ line (\d+) : column (\d+)\)$/);
      if (syntax) return { line: Number(syntax[1]), column: Number(syntax[2]) };
      const exception = message.match(/ - (\d+):(\d+)$/);
      if (exception)
        return { line: Number(exception[1]), column: Number(exception[2]) };
      const handlebars = message.match(
        /^(?:Parse|Lexical) error on line (\d+)/,
      );
      if (handlebars) return { line: Number(handlebars[1]) };
      throw new Error(`no position in ${JSON.stringify(message)}`);
    }

    /** The character under the `^` of a Handlebars message's excerpt. */
    function getCharacterAtCaret(message) {
      const lines = message.split("\n");
      const caretIndex = lines.findIndex((line) => /^-*\^$/.test(line));
      return lines[caretIndex - 1][lines[caretIndex].length - 1];
    }

    const cases = [
      // Each kind, in a template that starts part-way through the first
      // line, after non-ASCII text.
      [
        'const é = "😀"; const t = <template>{{foo bar=}}</template>;',
        "Parse error on line 1:",
      ],
      [
        'const é = "😀"; const t = <template>{{foo.[bar}}</template>;',
        "Lexical error on line 1.",
      ],
      [
        'const é = "😀"; const t = <template>{{#if a}}y{{/each}}</template>;',
        "if doesn't match each - 1:39",
      ],
      [
        'const é = "😀"; const t = <template><div></template>;',
        "@ line 1 : column 36)",
      ],
      // On a later line, after CRLF line breaks.
      [
        'const é = "😀";\r\nconst t = <template>x\r\n  {{foo bar=}}</template>;',
        "Parse error on line 3:",
      ],
      [
        'const é = "😀";\r\nconst t = <template>x\r\n  {{foo.[bar}}</template>;',
        "Lexical error on line 3.",
      ],
      [
        'const é = "😀";\r\nconst t = <template>x\r\n {{#if a}}y{{/each}}</template>;',
        "if doesn't match each - 3:4",
      ],
      [
        'const é = "😀";\r\nconst t = <template>x\r\n  </span></template>;',
        "@ line 3 : column 2)",
      ],
      // A block that recovery reports as not closed.
      [
        "const t = <template>\n{{#if a}}{{#each b}}</template>;",
        "if is not closed - 2:3",
      ],
      // After a U+2028 in the JavaScript, which ends a line in every loc.
      [
        'const s = "a\u2028b";\nconst t = <template>x\n  </span></template>;',
        "@ line 4 : column 2)",
      ],
    ];

    it("quote the line and column in the file, as loc gives them", function () {
      for (const [source, expected] of cases) {
        const { templateErrors } = parseFile(source, { filename: "a.gjs" });
        expect(templateErrors, source).not.to.deep.equal([]);
        const messages = templateErrors.map((error) => error.message);
        expect(
          messages.some((message) => message.includes(expected)),
          `${source}: ${messages}`,
        ).to.equal(true);
        for (const error of templateErrors) {
          const quoted = getQuotedPosition(error.message);
          expect(quoted.line, error.message).to.equal(error.loc.start.line);
          if ("column" in quoted)
            expect(quoted.column, error.message).to.equal(
              error.loc.start.column,
            );
        }
      }
    });

    it("keep the excerpt's caret under the character it points at", function () {
      for (const [source] of cases) {
        for (const error of parseFile(source, { filename: "a.gjs" })
          .templateErrors) {
          if (!/^(Parse|Lexical) error/.test(error.message)) continue;
          // At the end of the template, the caret is after the excerpt.
          const expected = error.message.endsWith("got 'EOF'")
            ? undefined
            : source[error.start];
          expect(getCharacterAtCaret(error.message), error.message).to.equal(
            expected,
          );
        }
      }
    });

    it("count lines in hbs files as loc does", function () {
      const source =
        "<p>\u2028</p>\r\n{{foo.[bar}}\n<div {{#if a}}{{/if}}></div>";
      const { templateErrors } = parseFile(source, { filename: "a.hbs" });
      expect(
        templateErrors.map((error) => getQuotedPosition(error.message)),
      ).to.deep.equal([{ line: 3 }, { line: 4, column: 5 }]);
      expect(templateErrors.map((error) => error.loc.start)).to.deep.equal([
        { line: 3, column: 6 },
        { line: 4, column: 5 },
      ]);
    });
  });

  it("reads regular expressions and BigInts as values", function () {
    const body = parseFile("/a+/g; 0x10n;", { filename: "a.gjs" }).program.body;
    expect(body[0].expression.value).to.be.instanceOf(RegExp);
    expect(body[0].expression.regex).to.deep.equal({
      pattern: "a+",
      flags: "g",
    });
    expect(body[1].expression.value).to.equal(16n);
    expect(body[1].expression.bigint).to.equal("16");
  });

  it("lists comments with offsets in UTF-16 code units", function () {
    const source =
      "#!/usr/bin/env node\nx; // 😀\n/* é */ <template>{{! a }}</template>";
    expect(parseFile(source, { filename: "a.gjs" }).comments).to.deep.equal([
      { type: "Line", value: "/usr/bin/env node", start: 0, end: 19 },
      { type: "Line", value: " 😀", start: 23, end: 28 },
      { type: "Block", value: " é ", start: 29, end: 36 },
    ]);
    // oxc-parser does not list the hashbang in TypeScript.
    expect(parseFile(source, { filename: "a.gts" }).comments).to.have.length(2);
  });

  it("gives the program the File's comments array, where ESLint reads it", function () {
    const source = "// a\nx; /* b */ <template>{{! c }}</template>";
    for (const filename of ["a.gjs", "a.gts", "a.hbs"]) {
      for (const tokens of [false, true]) {
        const file = parseFile(source, { filename, tokens });
        expect(file.program.comments).to.equal(file.comments);
        expect(file.comments).to.have.length(filename === "a.hbs" ? 1 : 2);
      }
    }
  });

  it("converts statements and module declarations", function () {
    const source =
      "export * as a from 'b';\nexport = c;\nfor (const d of e) { if (d) break; }";
    const body = parseFile(source, { filename: "a.gts" }).program.body;
    expect(body.map((node) => node.type)).to.deep.equal([
      "ExportAllDeclaration",
      "TSExportAssignment",
      "ForOfStatement",
    ]);
    expect(body[0]).to.deep.include({ exportKind: "value", start: 0, end: 23 });
    expect(body[2].left).to.deep.include({
      type: "VariableDeclaration",
      kind: "const",
    });
    expect(body[2].body.body[0].consequent).to.deep.equal({
      type: "BreakStatement",
      label: null,
      start: 64,
      end: 70,
    });
  });

  it("gives mapped type modifiers oxc-parser's values", function () {
    const source =
      "let a: { [K in T]: V }; let b: { readonly [K in T]?: V }; let c: { -readonly [K in T]+?: V };";
    const types = parseFile(source, { filename: "a.gts" }).program.body.map(
      (statement) => statement.declarations[0].id.typeAnnotation.typeAnnotation,
    );
    expect(
      types.map(({ optional, readonly }) => [optional, readonly]),
    ).to.deep.equal([
      [false, null],
      [true, true],
      ["+", "-"],
    ]);
  });
});
