import chai from "chai";
import { fileVisitorKeys, parseFile } from "glimmerust/gjs";

const { expect } = chai;

describe("parseFile on an hbs file", function () {
  it("gives a File whose program is the one template", function () {
    const source = "<h1>Hello</h1>\n";
    const file = parseFile(source, { filename: "a/b.hbs" });
    expect(file.type).to.equal("File");
    expect(file.errors).to.deep.equal([]);
    expect(file.templateErrors).to.deep.equal([]);
    expect(file.visitorKeys).to.equal(fileVisitorKeys);
    expect([file.start, file.end]).to.deep.equal([0, source.length]);
    const { body } = file.program;
    expect(body).to.have.length(1);
    const [template] = body;
    expect(template.type).to.equal("GlimmerTemplate");
    expect(template.range).to.deep.equal([0, source.length]);
    expect(template.contents).to.equal(source);
    expect(template.body.map((node) => node.type)).to.deep.equal([
      "GlimmerElementNode",
    ]);
    expect(template.body[0].parent).to.equal(template);
  });

  it("does not read the source as JavaScript", function () {
    const file = parseFile("const x = {{y}};", { filename: "a.hbs" });
    expect(file.errors).to.deep.equal([]);
    expect(file.program.body[0].body.map((node) => node.type)).to.deep.equal([
      "GlimmerTextNode",
      "GlimmerMustacheStatement",
      "GlimmerTextNode",
    ]);
  });

  it("gives the template's errors and never throws", function () {
    const file = parseFile("<div>{{#if}}", { filename: "a.hbs" });
    expect(file.templateErrors).not.to.deep.equal([]);
    expect(file.program.body[0].errors).to.deep.equal(file.templateErrors);
  });

  it("lists the Glimmer comments in source order, as the nodes", function () {
    const file = parseFile("<li {{! a }}>{{! b }}<!-- c --></li>", {
      filename: "a.hbs",
    });
    const [element] = file.program.body[0].body;
    expect(file.comments.map((comment) => comment.type)).to.deep.equal([
      "GlimmerMustacheCommentStatement",
      "GlimmerMustacheCommentStatement",
      "GlimmerCommentStatement",
    ]);
    expect(file.comments[0]).to.equal(element.comments[0]);
    expect(file.comments[1]).to.equal(element.children[0]);
  });

  it("gives the template's tokens, with no tags around them", function () {
    const file = parseFile("{{name}}", { filename: "a.hbs", tokens: true });
    const { tokens } = file.program;
    expect(tokens.map((token) => [token.type, token.value])).to.deep.equal([
      ["Punctuator", "{"],
      ["Punctuator", "{"],
      ["word", "name"],
      ["Punctuator", "}"],
      ["Punctuator", "}"],
    ]);
    expect(file.program.body[0].tokens).to.deep.equal(tokens);
    expect(file.program.body[0].tokens[2]).to.equal(tokens[2]);
  });
});
