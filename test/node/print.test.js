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
        "{{[foo/a b]}}",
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
        "{{foo.[0].bar}}",
        "{{foo.[true].bar}}",
        "{{foo.[this]}}",
        "{{@[this].a}}",
        "{{[foo/this]}}",
        "{{[else]}}",
      ]) {
        expect(reprint(template)).to.equal(template);
      }
    });

    // These follow https://github.com/emberjs/ember.js/pull/21794, so that
    // the text matches upstream once it lands.
    it("prints segments with the same text as upstream", function () {
      expect(reprint("{{foo.0.bar}}")).to.equal("{{foo.[0].bar}}");
      expect(reprint("{{[true].x}}")).to.equal("{{[true].x}}");
      expect(reprint("{{foo/[a b]}}")).to.equal("{{[foo/a b]}}");
      expect(reprint("{{[this]/foo}}")).to.equal("{{[this/foo]}}");
      expect(reprint("{{foo/[this]}}")).to.equal("{{[foo/this]}}");
      // Every `\` inside brackets is escaped, which Handlebars reads back as
      // one `\`.
      expect(reprint("{{[a\\b]}}")).to.equal("{{[a\\\\b]}}");
    });

    it("writes a bracketed `this` as a segment after the `this` head", function () {
      // `{{[this]}}` and `{{this.[this]}}` give the same tree.
      expect(reprint("{{[this]}}")).to.equal("{{this.[this]}}");
    });

    // From https://github.com/emberjs/ember.js/pull/21794. `array.[0]` and
    // `this.list.[1]` printed as `array.[[0\]]` and `this.list.[[1\]]` when
    // `b.path()` kept the brackets in the segment.
    it("reads segment literals in b.path() as the parser does", function () {
      for (const source of [
        "this.list.[1]",
        "array.[0]",
        "foo.[true]",
        "foo.[bar baz]",
        "foo.[bar.baz]",
        "foo.[a\\]b]",
        "[foo bar]",
        "@[foo bar].baz",
      ]) {
        const template = `{{${source}}}`;
        const built = b.path(source);
        const parsed = preprocess(template).body[0].path;
        expect(
          { head: built.head.original, tail: built.tail },
          source,
        ).to.deep.equal({ head: parsed.head.original, tail: parsed.tail });
        expect(print(b.mustache(built)), source).to.equal(template);
      }
    });

    it("prints a path made with the builders", function () {
      const path = b.path("foo");
      path.tail = ["bar baz"];
      expect(print(b.mustache(path))).to.equal("{{foo.[bar baz]}}");
    });
  });

  // The cases from https://github.com/emberjs/ember.js/pull/21794.
  describe("escaped mustaches", function () {
    const templates = [
      "\\{{escaped}}",
      "\\\\{{live}}",
      "\\\\\\{{live}}",
      "a \\{{foo}} b",
      '<p title="\\{{x}}">a \\{{y}} b</p>',
      '<p class="a \\{{x}} {{y}}">\\{{a}}\\{{b}} {{c}} \\{{d</p>',
      "{{#if x}}\\{{a}}{{else}}b\\\\{{/if}}",
      "a\\\\{{!-- c --}}",
      "a\\\\{{#if x}}b\\\\{{else if y}}c\\\\{{else}}d\\\\{{/if}}",
      '<div class="a\\\\{{x}}b&#123;{{y}}"></div>',
      "\\{{{{x}}",
      "{{#if x}}&#125;a{{else if y}}&#125;b{{else}}&#125;c{{/if}}&#125;",
      // A `}` after a comment needs no entity.
      "{{!-- c --}}}",
    ];

    it("keeps `\\{{` as text and `\\\\{{` as a mustache", function () {
      for (const template of templates) {
        expect(reprint(template)).to.equal(template);
      }
    });

    it("keeps them in codemod mode", function () {
      for (const template of templates) {
        const ast = preprocess(template, {
          mode: "codemod",
          parseOptions: { ignoreStandalone: true },
        });
        expect(print(ast, { entityEncoding: "raw" })).to.equal(template);
      }
    });

    it("writes an entity for text that Handlebars cannot write next to a mustache", function () {
      const mustache = () => b.mustache(b.path("x"));
      const cases = [
        [[b.text("a\\"), mustache()], "a\\\\{{x}}"],
        [[b.text("a{"), mustache()], "a&#123;{{x}}"],
        [[mustache(), b.text("}a")], "{{x}}&#125;a"],
        [[b.text("a\\{{b")], "a&#92;\\{{b"],
        [[b.text("a\\"), b.text("{{b")], "a&#92;\\{{b"],
        [[b.text("{{{"), mustache()], "\\{{&#123;{{x}}"],
        [[b.text("a{"), b.text("{b}}")], "a{&#123;b}}"],
        [[b.text("a{"), b.text("{{b")], "a{\\{{b"],
        [[mustache(), b.text(""), b.text("}")], "{{x}}&#125;"],
      ];
      for (const [body, expected] of cases) {
        expect(print(b.template(body))).to.equal(expected);
      }
    });
  });

  // https://github.com/emberjs/ember.js/pull/21873. The round-trip templates
  // are in test/upstream/generation/print-test.ts.
  describe("string literals", function () {
    it('writes a built value as it is, with only `"` escaped', function () {
      for (const [value, expected] of [
        ["line one\nline two", '"line one\nline two"'],
        ['say "hi"', '"say \\"hi\\""'],
        ['a\\"b', '"a\\\\"b"'],
      ]) {
        const parts = [
          [b.mustache(b.path("foo"), [b.string(value)]), `{{foo ${expected}}}`],
          [
            b.mustache(
              b.path("foo"),
              [],
              b.hash([b.pair("k", b.string(value))]),
            ),
            `{{foo k=${expected}}}`,
          ],
          [
            b.mustache(b.path("foo"), [
              b.sexpr(b.path("bar"), [b.string(value)]),
            ]),
            `{{foo (bar ${expected})}}`,
          ],
          [
            b.element("div", {
              attrs: [
                b.attr("title", b.mustache(b.path("foo"), [b.string(value)])),
              ],
            }),
            `<div title={{foo ${expected}}}></div>`,
          ],
        ];
        for (const [node, printed] of parts) {
          expect(print(node), JSON.stringify(value)).to.equal(printed);
        }

        const [mustache] = preprocess(`{{foo ${expected}}}`).body;
        expect(mustache.params[0].value).to.equal(value);
      }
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
        "{{{{wrap}}}}\\{{x}} \\\\{{y}} a{{{z}}}{{{{/wrap}}}}",
        '{{{{wrap}}}}<b title="\\{{x}}">\\{{y}}</b>{{{{/wrap}}}}',
        "\\\\{{{{wrap}}}}x{{{{/wrap}}}}",
        "{{x}}{{{{wrap}}}}}{{{{/wrap}}}}}",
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
