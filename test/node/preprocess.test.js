import chai from "chai";
import { preprocess, src } from "../../js/index.js";

const { expect } = chai;

describe("preprocess", function () {
  it("builds the tree with glimmerust's own location classes", function () {
    const template = preprocess("<p>{{name}}</p>");
    const [element] = template.body;
    expect(element.tag).to.equal("p");
    expect(element.loc).to.be.an.instanceOf(src.SourceSpan);
    expect(element.children[0].path.original).to.equal("name");
  });

  it("counts offsets in UTF-16 code units", function () {
    const template = preprocess("😀<b></b>");
    const [, element] = template.body;
    expect(element.loc.getStart().offset).to.equal(2);
    expect(element.loc.startPosition.column).to.equal(2);
  });

  it("gives raw blocks empty strip flags, as upstream does", function () {
    const [block] = preprocess("{{{{raw}}}}x{{{{/raw}}}}").body;
    expect(block.openStrip).to.deep.equal({});
    expect(block.inverseStrip).to.deep.equal({});
    expect(block.closeStrip).to.deep.equal({});
  });

  it("throws a SyntaxError with the location and code", function () {
    let error;
    try {
      preprocess("<div>", { meta: { moduleName: "app/x" } });
    } catch (caught) {
      error = caught;
    }
    expect(error.name).to.equal("SyntaxError");
    expect(error.code).to.equal("<div>");
    expect(error.location.module).to.equal("app/x");
    expect(error.message).to.contain("Unclosed element `div`");
  });

  it("has no errors array without recovery", function () {
    expect(preprocess("<p></p>")).to.not.have.property("errors");
  });

  it("recovers from errors when asked to", function () {
    const template = preprocess("<div>{{x}", { recover: true });
    expect(template.body[0].tag).to.equal("div");
    expect(template.body[0].children[0].chars).to.equal("{{x}");
    expect(
      template.errors.map((error) => error.message.split(":")[0]),
    ).to.deep.equal(["Parse error on line 1", "Unclosed element `div`"]);
  });

  it("gives a recovered tree an empty errors array when there are none", function () {
    expect(preprocess("<p></p>", { recover: true }).errors).to.deep.equal([]);
  });

  it("ends a line at a lone carriage return", function () {
    const [, element] = preprocess("a\r<b></b>").body;
    expect(element.loc.startPosition).to.deep.equal({ line: 2, column: 0 });
    expect(element.loc.getStart().offset).to.equal(2);
  });
});
