# glimmerust

> **Alpha.** The API **WILL** change between alpha releases.

glimmerust parses the files of Ember's Glimmer components, which are `.gjs`
and `.gts` files with JavaScript or TypeScript and `<template>` tags, and
`.hbs` templates. It
parses a whole file into one ESTree tree with the templates in it, and it
keeps going after a syntax error, so a file that is being typed still gives
a tree. It also has a JavaScript API that matches `@glimmer/syntax`.

The parsers are written in Rust and compiled to WebAssembly. The JavaScript
and TypeScript parser is [Biome](https://biomejs.dev)'s, from a
[fork](https://github.com/evoactivity/biome/tree/glimmer-template) that reads
`<template>` tags. The template parser is a port of `@glimmer/syntax`,
`@handlebars/parser` and `simple-html-tokenizer`.

## Install

```sh
pnpm install glimmerust@alpha
```

glimmerust needs Node 22 or later.

The package has three entry points:

- `glimmerust/gjs` parses whole `.gjs`, `.gts` and `.hbs` files into ESTree.
- `glimmerust/syntax` has the API of `@glimmer/syntax`, such as
  `preprocess`, `print`, `traverse` and `builders`.
- `glimmerust` finds where a `<template>` tag ends, and finds the text that
  closes a template that is still being typed.

`glimmerust/gjs` and `glimmerust/syntax` are ES modules that load the Node
build of the WebAssembly, so they run in Node only. The root entry point has
a Node build, which works with `import` and `require`, and a browser build.

## glimmerust/gjs

### parseFile

`parseFile(source, { filename, tokens })` parses a file and returns a
`File` node.

```js
import { parseFile } from "glimmerust/gjs";

const source = `import Component from "@glimmer/component";

export default class Hello extends Component {
  <template>Hello {{@name}}!</template>
}
`;

const file = parseFile(source, { filename: "hello.gjs" });

file.program.body[1].declaration.body.body[0].type; // "GlimmerTemplate"
file.errors; // []
file.templateErrors; // []
```

The `filename` is required, and its extension decides the language:

- `.gjs`, `.js`, `.mjs` and `.cjs` are JavaScript.
- `.gts`, `.ts`, `.mts` and `.cts` are TypeScript.
- `.hbs` is one template. The program's `body` is one `GlimmerTemplate`
  that covers the whole file.

Any other extension throws a `TypeError`. `parseFile` never throws on a
syntax error.

The `File` has these properties:

- `program` is the `Program`. The JavaScript and TypeScript nodes have the
  shape that [oxc-parser](https://oxc.rs) gives: ESTree, with
  TypeScript-ESTree for TypeScript. The templates are `GlimmerTemplate` nodes
  with the shape that
  [ember-estree](https://github.com/NullVoxPopuli/ember-estree) gives. Their
  node types start with `Glimmer`, such as `GlimmerElementNode`, apart from
  the heads of paths: `AtHead`, `ThisHead` and `VarHead`.
- `comments` lists the comments outside templates. It is the same array as
  `program.comments`.
- `errors` lists the JavaScript and TypeScript syntax errors, each as
  `{ message, start, end }`.
- `templateErrors` lists the errors in the templates, each with a `message`
  as `@glimmer/syntax` gives it. An error that has a place in the file also
  has `range`, `start`, `end` and `loc`.
- `visitorKeys` is the same object as `fileVisitorKeys`.

Every node has `start` and `end`, which are offsets in UTF-16 code units, as
in any JavaScript string. Template nodes also have `range` and `loc`, as
ember-estree gives them.

When part of the code cannot be parsed, the tree still has a node there. It
has `recovered: "missing"` when the code is missing, or `recovered: "bogus"`
when the code is there but cannot be read as that node:

```js
const file = parseFile("const x = ;", { filename: "broken.gjs" });

file.program.body[0].declarations[0].init;
// { type: "Identifier", name: "", recovered: "missing", start: 9, end: 9 }
file.errors;
// [{ message: "Expected an expression, or an assignment but instead found ';'.", start: 10, end: 11 }]
```

A template with errors also gives a tree, and its errors are in
`templateErrors`.

A part of the code that glimmerust cannot convert to ESTree yet becomes a
node of type `Unconverted`, with Biome's name for it in `biomeKind`. Please
report one if you see it.

With `tokens: true`, `program.tokens` lists the tokens of the whole file for
ESLint, with typescript-estree's tokens outside templates and ember-estree's
tokens in templates. Each `GlimmerTemplate` also gets its own
part of the list as `tokens`.

### findTemplateTags

`findTemplateTags(source, { filename })` finds the `<template>` tags in a
`.gjs` or `.gts` file. Each tag has the shape of an item of content-tag's
`Preprocessor.parse` result. A tag with no closing tag is left out, and its
error is in `errors`. It throws a `TypeError` for an `.hbs` file, which has no
tags.

```js
import { findTemplateTags } from "glimmerust/gjs";

const { templates, errors } = findTemplateTags(source, {
  filename: "hello.gjs",
});

templates[0].type; // "class-member"
templates[0].contents; // "Hello {{@name}}!"
templates[0].contentRange.startUtf16Codepoint; // 104
```

### fileVisitorKeys

`fileVisitorKeys` lists the child keys of every node type that `parseFile`
can give, in the order to visit them. Pass it to ESLint as `visitorKeys`, or
use it to walk the tree. `glimmerVisitorKeys` lists the keys of the template
node types only.

`glimmerust/gjs` has TypeScript types.

## glimmerust/syntax

`glimmerust/syntax` has the same exports as `@glimmer/syntax`, apart from
ASTv2, and it passes `@glimmer/syntax`'s own tests, taken from the ember.js
repository at commit `3389069521`. The parser runs in WebAssembly. The rest,
such as the printer, the traversal and the builders, is `@glimmer/syntax`'s
JavaScript.

```js
import { builders as b, preprocess, print, traverse } from "glimmerust/syntax";

const ast = preprocess(`<h1 class="title">{{@title}}</h1>`);

traverse(ast, {
  PathExpression(node) {
    if (node.original === "@title") return b.path("@heading");
  },
});

print(ast); // '<h1 class="title">{{@heading}}</h1>'
```

`preprocess` also takes `recover: true`. A template with errors then gives a
tree, and the errors are in the template's `errors` array, instead of being
thrown:

```js
const template = preprocess("<div {{on 'click'", { recover: true });

template.body[0].type; // "ElementNode"
template.errors.length; // 2
```

`glimmerust/syntax` differs from `@glimmer/syntax` in these ways:

- ASTv2 is not ported, so `ASTv2`, `normalize`, `node`, `SymbolTable`,
  `BlockSymbolTable` and `ProgramSymbolTable` are missing.
- `preprocess` takes a string or a `Source`, but not a Handlebars AST.
- There are no TypeScript types for `glimmerust/syntax` yet.

glimmerust fixes some bugs that `@glimmer/syntax` has. Each fix is reported
upstream, and some are merged upstream:

- A lone carriage return is a line break everywhere, so positions after it
  are right ([ember.js#21875](https://github.com/emberjs/ember.js/pull/21875)).
- A one-character text part in an attribute value gets its range
  ([ember.js#21871](https://github.com/emberjs/ember.js/issues/21871)).
- Block params on an end tag, such as `</div as |a|>`, give the error for
  attributes on an end tag, where `@glimmer/syntax` throws a `TypeError`
  ([ember.js#21876](https://github.com/emberjs/ember.js/pull/21876)).
- A bracketed block param, such as `{{#each list as |[x]|}}`, is rejected as
  it is in an angle bracket component, where `@glimmer/syntax` throws a
  `TypeError`
  ([ember.js#21877](https://github.com/emberjs/ember.js/pull/21877),
  [handlebars-parser#41](https://github.com/handlebars-lang/handlebars-parser/issues/41)).
- A path with an empty head and a tail, such as `{{[].foo}}`, is rejected.
  `@glimmer/syntax` reads it as `{{foo}}`
  ([ember.js#21880](https://github.com/emberjs/ember.js/pull/21880),
  [handlebars-parser#42](https://github.com/handlebars-lang/handlebars-parser/issues/42)).
- `print` keeps the brackets of a path segment such as `{{foo.[a b]}}`, and
  keeps `\{{` escapes
  ([ember.js#21791](https://github.com/emberjs/ember.js/issues/21791),
  [ember.js#21794](https://github.com/emberjs/ember.js/pull/21794)).
- `print` writes a raw block, `{{{{raw}}}}...{{{{/raw}}}}`, as a raw block
  ([ember.js#21879](https://github.com/emberjs/ember.js/pull/21879)).
- The HTML tokenizer has the fixes of `simple-html-tokenizer` 1.0.1.

## glimmerust

The root entry point exports two functions for content-tag and for editors.
Both take offsets in UTF-16 code units. It has TypeScript types.

`findEnd(source, openTag)` finds where the content of a `<template>` tag
ends. It reads the content the way `@glimmer/syntax` does, so a
`</template>` in a comment or a string does not end it. `openTag` is
`{ name, contentStart }`, and it returns the index of the `<` of the closing
tag:

```js
import { findEnd } from "glimmerust";

const source = "<template>{{!-- </template> --}}<p>hi</p></template>";

findEnd(source, { name: "template", contentStart: 10 }); // 41
```

When the end cannot be found, it throws an `Error` with a `code`, such as
`"unclosed-mustache"` or `"missing-closing-tag"`, and an `offset`, where the
part that was left open starts. It has the signature of the `findEnd` option
that [content-tag#138](https://github.com/embroider-build/content-tag/pull/138)
proposes. Released versions of content-tag do not have that option.

`findRepairs(template)` takes a template that `@glimmer/syntax` rejects and
lists the text that closes each part that was left open, such as an unclosed
tag or mustache, and where to insert it. An editor can parse the repaired
template to offer completions while a template is being typed:

```js
import { findRepairs } from "glimmerust";

findRepairs("<Demo @na\n<p>more</p>");
// [{ offset: 10, text: "/>", start: 0, end: 9,
//    message: "The `Demo` tag is not closed", placeholder: false }]
```

A repair with `placeholder: true` inserts the name `ɵ` where a name or a
value was not typed yet, as after the `.` of `{{this.`. Parse the template
first and only repair it when that fails, as a valid template can contain
text that `findRepairs` reads as left open.

## Building from source

The Rust crate is not published on crates.io. To build the package, you need
the Rust toolchain in `rust-toolchain`, wasm-pack and pnpm:

```sh
pnpm install
pnpm build    # wasm-pack builds pkg/node and pkg/standalone
pnpm test     # the JavaScript tests and @glimmer/syntax's tests
cargo test    # the Rust tests
```

`js/README.md` describes how the JavaScript API reads the parser's output.

## Licence

MIT. The package contains code from Biome, ember.js, Handlebars.js,
simple-html-tokenizer and other projects. Their notices and licences are in
`THIRD-PARTY-NOTICES.md`.
