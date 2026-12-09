# JavaScript API

`index.js` is the JavaScript API that matches `@glimmer/syntax`. The Rust
parser, built to WebAssembly, parses each template. `parser/decode.js` then
builds the ASTv1 nodes from the JSON that `src/transfer` writes.

The files in `source/`, `traversal/` and `v1/`, and `keywords.js`,
`get-template-locals.js`, `syntax-error.js` and `generation/`, are
converted from
`packages/@glimmer/syntax/lib` in the
[ember.js repository](https://github.com/emberjs/ember.js), at commit
`12945a4529`. The types were stripped with Node's `stripTypeScriptTypes`, and
the imports were changed to point at local files. `util.js` has the few
helpers they import from other `@glimmer` packages.

These are the changes from upstream:

- `source/source.js` ends a line at a carriage return that no line feed
  follows, as the Rust parser does. Upstream ends lines only at line feeds.

The ASTv2 exports are not ported, and are re-exported from the real
`@glimmer/syntax` package.
