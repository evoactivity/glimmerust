import chai from "chai";
import { readFileSync } from "node:fs";
import { visitorKeys as upstreamVisitorKeys } from "@glimmer/syntax";
import { fileVisitorKeys, glimmerVisitorKeys, parseFile } from "glimmerust/gjs";
import oxcVisitorKeys from "./fixtures/oxc-visitor-keys.js";

const { expect } = chai;

// ember-estree's `glimmerVisitorKeys`, built as its src/transforms.js builds
// them from the @glimmer/syntax visitor keys.
function buildEmberEstreeGlimmerKeys() {
  const keys = {};
  for (const [type, typeKeys] of Object.entries(upstreamVisitorKeys)) {
    keys[`Glimmer${type}`] = typeKeys;
  }
  keys.GlimmerElementNode = [
    ...keys.GlimmerElementNode,
    "blockParamNodes",
    "parts",
  ];
  keys.GlimmerProgram = ["body", "blockParamNodes"];
  keys.GlimmerTemplate = ["body"];
  return keys;
}

// The types that neither oxc-parser nor ember-estree has keys for. None has
// children.
const typesWithoutReference = [
  "GlimmerElementNodePart",
  "GlimmerBlockParam",
  "ThisHead",
  "AtHead",
  "VarHead",
  // An element's `path`, which ember-estree does not visit.
  "PathExpression",
  "Hashbang",
  "Unconverted",
];

// oxc-parser's types that a gjs or gts file cannot give.
const oxcTypesNeverProduced = [
  "JSXAttribute",
  "JSXClosingElement",
  "JSXClosingFragment",
  "JSXElement",
  "JSXEmptyExpression",
  "JSXExpressionContainer",
  "JSXFragment",
  "JSXIdentifier",
  "JSXMemberExpression",
  "JSXNamespacedName",
  "JSXOpeningElement",
  "JSXOpeningFragment",
  "JSXSpreadAttribute",
  "JSXSpreadChild",
  "JSXText",
  "TSIntrinsicKeyword",
  "TSJSDocNonNullableType",
  "TSJSDocNullableType",
  "TSJSDocUnknownType",
  "V8IntrinsicExpression",
];

// Every `type` that the generated reader can give, apart from the comment
// types `Line` and `Block`, which are in `File.comments` and not in the tree.
function readTransferTypes() {
  const reader = readFileSync(
    new URL("../../js/estree/read-nodes.js", import.meta.url),
    "utf8",
  );
  const types = new Set();
  for (const match of reader.matchAll(/type: "(\w+)"/g)) {
    types.add(match[1]);
  }
  types.delete("Line");
  types.delete("Block");
  return [...types];
}

describe("fileVisitorKeys", function () {
  it("is the visitorKeys that parseFile returns", function () {
    const file = parseFile("x;", { filename: "a.gjs" });
    expect(file.visitorKeys).to.equal(fileVisitorKeys);
  });

  it("has ember-estree's keys for every Glimmer type", function () {
    const emberEstreeKeys = buildEmberEstreeGlimmerKeys();
    expect(glimmerVisitorKeys).to.deep.equal(emberEstreeKeys);
    for (const [type, keys] of Object.entries(emberEstreeKeys)) {
      expect(fileVisitorKeys[type], type).to.deep.equal(keys);
    }
  });

  it("has oxc-parser's keys, in oxc-parser's order, for every other type", function () {
    const emberEstreeKeys = buildEmberEstreeGlimmerKeys();
    for (const [type, keys] of Object.entries(fileVisitorKeys)) {
      if (type in emberEstreeKeys) continue;
      if (typesWithoutReference.includes(type)) {
        expect(keys, type).to.deep.equal([]);
        continue;
      }
      expect(oxcVisitorKeys, type).to.have.property(type);
      expect(keys, type).to.deep.equal(oxcVisitorKeys[type]);
    }
  });

  it("leaves out only oxc-parser's types that a gjs or gts file cannot give", function () {
    const missing = Object.keys(oxcVisitorKeys).filter(
      (type) => !(type in fileVisitorKeys),
    );
    expect(missing.sort()).to.deep.equal([...oxcTypesNeverProduced].sort());
  });

  it("has an entry for every node type the transfer can produce", function () {
    const types = readTransferTypes();
    expect(types).to.include("Program");
    for (const type of types) {
      expect(fileVisitorKeys, type).to.have.property(type);
    }
  });
});
