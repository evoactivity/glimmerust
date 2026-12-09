import chai from "chai";
import { findTemplateTags } from "glimmerust/gjs";

const { expect } = chai;

function range(startByte, endByte, startChar, endChar, startUtf16, endUtf16) {
  return {
    startByte,
    endByte,
    startChar,
    endChar,
    startUtf16Codepoint: startUtf16,
    endUtf16Codepoint: endUtf16,
  };
}

describe("findTemplateTags", function () {
  it("gives content-tag's result shape, counting bytes, characters and UTF-16 units", function () {
    const source =
      "const é = <template>hi 😀</template>;\nclass A { <template>x</template> }";
    const { templates, errors } = findTemplateTags(source, {
      filename: "a.gjs",
    });
    expect(errors).to.deep.equal([]);
    // The same values as content-tag 4.2.0 gives for this source.
    expect(templates).to.deep.equal([
      {
        type: "expression",
        tagName: "template",
        contents: "hi 😀",
        range: range(11, 39, 10, 35, 10, 36),
        startRange: range(11, 21, 10, 20, 10, 20),
        contentRange: range(21, 28, 20, 24, 20, 25),
        endRange: range(28, 39, 24, 35, 25, 36),
      },
      {
        type: "class-member",
        tagName: "template",
        contents: "x",
        range: range(51, 73, 47, 69, 48, 70),
        startRange: range(51, 61, 47, 57, 48, 58),
        contentRange: range(61, 62, 57, 58, 58, 59),
        endRange: range(62, 73, 58, 69, 59, 70),
      },
    ]);
  });

  it("returns JavaScript syntax errors instead of throwing", function () {
    const source = "let x = ;\nconst a = <template>a</template>;";
    const { templates, errors } = findTemplateTags(source, {
      filename: "a.gjs",
    });
    expect(templates.map((tag) => tag.contents)).to.deep.equal(["a"]);
    expect(errors).to.have.length(1);
    expect(errors[0].start).to.equal(8);
    expect(errors[0].end).to.equal(9);
    expect(errors[0].message).to.be.a("string");
  });

  it("leaves out a tag with no closing tag and reports it", function () {
    const { templates, errors } = findTemplateTags(
      "const a = <template>{{a}}",
      {
        filename: "a.gjs",
      },
    );
    expect(templates).to.deep.equal([]);
    expect(errors.length).to.be.greaterThan(0);
  });

  it("reads TypeScript unless the file name is JavaScript", function () {
    const source = "const a: number = <template>x</template>;";
    expect(findTemplateTags(source).errors).to.deep.equal([]);
    expect(
      findTemplateTags(source, { filename: "a.gts" }).errors,
    ).to.deep.equal([]);
    expect(
      findTemplateTags(source, { filename: "a.gjs" }).errors,
    ).not.to.deep.equal([]);
  });
});
