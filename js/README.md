# JavaScript API

`index.js` is the JavaScript API that matches `@glimmer/syntax`. The Rust
parser, built to WebAssembly, parses each template, and `src/transfer` writes
the tree into a binary buffer in the WebAssembly memory. `parser/reader.js`
and `parser/read-nodes.js` read that buffer in place and build the ASTv1
nodes with upstream's parser builders. Rust then frees the buffer.

`parser/read-nodes.js` and `v1/visitor-keys.js` are generated from the AST
types in `src/ast/nodes.rs` by `pnpm codegen`, which runs the tool in
`tasks/codegen`. Run it after changing those types. `cargo test` fails when
the generated files are out of date.

The files in `source/`, `traversal/` and `v1/` (other than the generated
`v1/visitor-keys.js`), and `keywords.js`, `get-template-locals.js`,
`syntax-error.js` and `generation/`, are converted from
`packages/@glimmer/syntax/lib` in the
[ember.js repository](https://github.com/emberjs/ember.js), at commit
`12945a4529`. The types were stripped with Node's `stripTypeScriptTypes`, and
the imports were changed to point at local files. `util.js` has the few
helpers they import from other `@glimmer` packages.

These are the changes from upstream:

- `source/source.js` ends a line at a carriage return that no line feed
  follows, as the Rust parser does. Upstream ends lines only at line feeds.

The ASTv2 exports (`ASTv2`, `normalize`, `node`, `SymbolTable`,
`BlockSymbolTable` and `ProgramSymbolTable`) are not ported, and
`index.js` does not export them.

## Whole gjs and gts files

`glimmerust/gjs` (`gjs/index.js`) works on whole gjs and gts files. The
JavaScript or TypeScript is parsed by a fork of Biome's parser that reads
`<template>` tags, and each template by the Rust Glimmer parser with
recovery. Neither function throws on a syntax error.

- `findTemplateTags(source, { filename })` returns `{ templates, errors }`.
  Each template has the shape of an item of content-tag's
  `Preprocessor.parse` result.
- `parseFile(source, { filename })` returns one ESTree tree for the file, in
  the shape of ember-estree's `toTree`: the JavaScript as oxc-parser gives
  it, and each template as ember-estree gives it. Rust converts Biome's tree
  and the Glimmer trees (`src/estree`), and writes the result into a
  transfer buffer as `src/transfer/estree.rs` describes.
  `estree/read-nodes.js` reads it into plain objects. Nodes that are not
  converted yet have the type `Unconverted`, with their Biome syntax kind in
  `biomeKind`.
- `parseFile(source, { filename: "x.hbs" })` reads the whole file as one
  template, without Biome, and gives a program whose body is that one
  `GlimmerTemplate`, as ember-estree's `templateOnly` gives it. `comments`
  is the template's comment nodes. `findTemplateTags` throws a TypeError for
  an `.hbs` name.
- `parseFile(source, { filename, tokens: true })` also gives
  `program.tokens`, the token list that ESLint reads: typescript-estree's
  tokens outside the templates and ember-estree's tokens for each template.
  Rust builds the list (`src/estree/convert/tokens.rs`) and writes seven
  numbers per token (`src/transfer/tokens.rs`), and `estree/tokens.js`
  makes the objects, with each value a slice of the source. A text node
  token is the `GlimmerTextNode` itself. Each `GlimmerTemplate` gets its
  part of the list as `tokens`, with the same objects.

`estree/read-nodes.js`, `estree/glimmer-visitor-keys.js` and
`estree/visitor-keys.js` are generated from the types in `src/estree/nodes`
by `pnpm codegen`. `estree/visitor-keys.js` has the child keys of every node
type in the tree, which `glimmerust/gjs` exports as `fileVisitorKeys`.
