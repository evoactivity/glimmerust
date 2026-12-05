# glimmerust

> **Experimental.** This is a spike to support a discussion about fault
> tolerant templates in Glint. It is not published to npm or crates.io, its
> API will change, and it may be replaced or abandoned.

glimmerust reads Glimmer templates in Rust. Today it does two things.

- It finds where the content of a `<template>` tag ends, so that a
  `</template>` inside a comment or a string does not end the tag early.
  content-tag can call it for this.
- It lists the text to insert into a half typed template so that
  `@glimmer/syntax` can parse it. Glint uses this to keep completions and
  errors working while a template is being typed.

It is not a full Glimmer parser.

## Boundary scanner

`scan_content` finds where the content of a content tag such as `<template>`
ends. It takes the source that follows the opening tag, and the tag's name. It
returns the length in bytes of the content, which is the offset of the `<` of
the matching closing tag.

```rust
let src = "{{!-- </template> --}}<p>hi</p></template> rest";
assert_eq!(glimmerust::scan_content(src, "template"), Ok(31));
```

It reads the content the way `@glimmer/syntax` reads a template, so a closing
tag in any of these places does not end the content:

- a mustache's strings and escaped names, such as `{{t "</template>"}}`
- a comment, such as `{{!-- </template> --}}` or `{{! </template> }}`
- an HTML comment, such as `<!-- </template> -->`
- a `<style>`, `<script>` or `<title>` element
- a nested element with the same name, such as `<template id="row">`

A self-closing element such as `<template />` is not counted as nested. Tag
names are case-sensitive, so `<Template>` is a component, not a nested
`<template>`.

It differs from `@glimmer/syntax` in one place. A closing tag in a quoted
attribute value, such as `title="</template>"`, ends the content. A quote is
often left open while a template is being typed, and the scanner cannot tell
that from a value that contains the closing tag. If it read on, an open quote
would run to the next quote in the file, which can be in the code after the
content tag or in a later content tag. To put the closing tag in an attribute
value, write it in a mustache, as in `title={{"</template>"}}`.

When the end cannot be found, it returns a `ScanError` that says which part
was left open and where it starts.

### Templates that are being typed

An editor sees templates while they are being typed, with a tag or a mustache
left open, such as `<Demo @foo="x" @na`. Read strictly, the `</template>` that
follows is then part of that tag. When the strict scan cannot find the end,
the scanner tries again with four more rules:

- A `<` inside a tag, outside quotes, ends the tag.
- A `<` inside a mustache, outside a string, ends the mustache.
- A `>` inside a mustache, outside a string, ends the mustache, together with
  a `/` just before it, as in `<Demo @name={{@name />`. A `>` straight after
  the `{{` is a partial, as in `{{>name}}`, so it does not end it.
- A string in a mustache that has no closing quote ends at the end of its
  line, or at a `<`.

These rules only apply when the strict scan has failed, so they never change
the end of a template that the strict scan can read. When the second scan
also fails,
the error from the strict scan is returned, unless the second scan read to the
end without finding the closing tag. Then the closing tag is what is missing,
and the strict scan only failed on the code that follows the template, so the
missing closing tag is reported.

### Repairing templates that are being typed

`find_repairs` takes a whole template and returns the text that closes each
part left open, and where to insert it. An editor can parse the repaired
template to offer completions in a tag that is still being typed, anywhere in
the template.

```rust
use glimmerust::{find_repairs, Repair};

assert_eq!(
    find_repairs("<Demo @na\n<p>more</p>"),
    [Repair {
        offset: 10,
        text: "/>".into(),
        start: 0,
        end: 9,
        message: "The `Demo` tag is not closed".into(),
        placeholder: false,
    }]
);
```

It is for a template that `@glimmer/syntax` rejects. It does not first check
that the template is broken, so parse the template first and only repair it
when that fails. A valid template can contain text that these rules read as
left open, such as a `<` on a new line inside a quoted attribute value.

It uses the rules of the recovery scan to find where a part ends, except that
any tag after a new line ends a quoted attribute value. Then it closes the
part:

- A tag gets `/>`, or `>` for an end tag. An unclosed attribute value is
  closed with its quote first.
- A mustache gets `}}`, or `}}}` for a triple mustache. A closing brace that
  was already typed is not repeated, so `{{foo}` gets one `}`. An unclosed
  string in a mustache is closed with its quote at the end of its line.
- A comment gets `--}}`, `}}` or `-->`. An HTML comment keeps the dashes that
  were already typed, so `<!-- a -` gets `->` and `<!` gets `---->`.
- An element whose end tag is missing, such as `<p>`, gets its end tag. It
  goes just before the end tag of an element that contains it, such as
  `</div>` in `<div><p></div>`, or else at the end of the template. A void
  element such as `<br>` needs no end tag.
- An end tag with no element to close, such as a `</p>` with no `<p>` before
  it, is turned into a comment. It gets two repairs with the same `start`,
  `end` and `message`, which insert `<!--` before it and `-->` after it. A
  `{{/name}}` with no block to close gets `{{!--` and `--}}` in the same way.
  This also covers an end tag or a `{{/name}}` that is still being typed, such
  as `</di`.
- A block whose `{{/name}}` is missing, such as `{{#if x}}`, gets it, in the
  same way as an element gets its end tag. Glimmer requires elements and
  blocks to nest inside each other, so an end tag closes the blocks inside its
  element first, and a `{{/name}}` closes the elements inside its block first.

A part that is still open at the end of the template is closed there.

Some parts cannot be read however they are closed, because a name or a value
was not typed yet. Each of these gets a placeholder, which is the name `ɵ`.
Its repair has `placeholder` set, so an editor can tell the name was not
typed, and offer completions there. A placeholder goes:

- after a `.` that ends a path, such as `{{this.`, which becomes `{{this.ɵ}}`
- after an `@` with no name, such as `{{@`
- after the `=` of a hash pair with no value, such as `{{foo a=`
- after a name that follows a hash pair, such as the `b` of `{{foo a=1 b`,
  together with an `=`, because only hash pairs can follow a hash pair
- in a subexpression with nothing in it, such as `{{foo (`
- in block params with no name, such as `{{#each xs as |` or `<Foo as |`

A subexpression that is still open gets its `)`, and block params that are
still open get their `|`.

A part with nothing in it yet is turned into a comment or into text, so the
rest of the template can still be read:

- A mustache with nothing in it, such as `{{` or `{{#`, gets `{{!--` before
  it and `--}}` after it. In an attribute value, where `@glimmer/syntax`
  rejects a comment, it gets a `\` before it, which turns it into text.
- A `<` or `</` with no tag name gets `<!--` before it and `-->` after it.

A `{` or a `\` just before an inserted mustache would change how the
mustache is read. An empty comment, `<!---->`, is inserted between them.

Each repair also has a `start` and an `end`, where the part that was left open
starts and ends, and a `message` that says what it is. For an element, the
part is its start tag, and for a block it is its opening mustache. An editor can show these as the error,
which is clearer than the error `@glimmer/syntax` gives. That error is often
at the next tag, where it first notices that something is wrong.

### From JavaScript

The package exports `findEnd(source, openTag)`, built with wasm-pack. It
matches the `findEnd` option that content-tag takes for each tag, so it can be
passed to it directly:

```js
import { Preprocessor } from "content-tag";
import { findEnd } from "glimmerust";

const p = new Preprocessor({ tags: { template: { findEnd } } });
```

`openTag` is `{ name, contentStart }`. It returns the index of the `<` of the
closing tag. Indexes are UTF-16 code units, as in any JavaScript string. When
the end cannot be found, it throws an `Error` with an `offset`, the index where
the part that was left open starts, and a `code` that says what was left open,
such as `"unclosed-mustache"`. When the closing tag itself is missing, the
`code` is `"missing-closing-tag"` and the `offset` is the end of `source`.
content-tag reports that error on the opening tag.

It also exports `findRepairs(template)`, which returns `find_repairs` as an
array of `{ offset, text, start, end, message, placeholder }`, with offsets
in UTF-16 code units.

Build it with `pnpm build`, which runs wasm-pack for Node and the browser, and
test it with `pnpm test`.

### How it works

`@glimmer/syntax` runs the Handlebars lexer from `@handlebars/parser` first,
and then reads the text between mustaches with `simple-html-tokenizer`. Both
`@glimmer/syntax` and `@handlebars/parser` now live in the
[Ember monorepo](https://github.com/emberjs/ember.js), whose copy of the
Handlebars lexer and grammar is the same as the upstream
`handlebars-lang/handlebars-parser`. The scanner does the same in one pass:

- `src/scan.rs` follows the Handlebars lexer. Every `{{` starts a mustache, a
  comment or a raw block, which is read in full, unless a backslash escapes
  it.
- `src/html.rs` follows the states of `simple-html-tokenizer` for the text in
  between, except for a closing tag in a quoted attribute value. A mustache
  inside a tag changes the HTML state the way it does in `@glimmer/syntax`.

Existing Rust HTML tokenizers such as `html5ever` and `html5gum` follow the
HTML standard instead. They lowercase tag names, which loses the difference
between `<Template>` and `<template>`, and they read some comments and
elements differently from `simple-html-tokenizer`.

### Known differences from `@glimmer/syntax`

These only change how whitespace and text are read. They cannot move the end
of the content in a template that `@glimmer/syntax` accepts.

- Whitespace control with `~`, and the removal of whitespace around blocks
  that stand on their own line, are not applied.
- Character references such as `&lt;` are not decoded.
- The doctype states are read as one state that ends at `>`.

The scanner follows `simple-html-tokenizer` 1.0.0, which `ember-source` uses
from 7.5. Up to 7.4, `ember-source` uses 0.5.11. The only difference is a
`<` or `</` followed by something other than a letter, `@` or `:`, such as
`1 < 2` in text. Both versions read what follows as the start of a tag, in
slightly different ways. `@glimmer/syntax` does not reject this: it silently
drops a tag that is still open at the end of the text. So for text like this
the two versions could find different ends. The comparison test does not
cover it, because its fragments do not contain a bare `<`.

## Tests

- `cargo test` runs the Rust tests for each construct the scanner reads.
- `pnpm test` runs the JavaScript tests, and two tests that compare with
  `@glimmer/syntax`.
  - One builds 4000 templates from fragments, many of which hide a
    `</template>`. For each one that `@glimmer/syntax` accepts as a whole
    template, the first `</template>` before which the content is a whole
    template must be where `findEnd` says the content ends.
  - The other cuts generated templates off at every position. Each cut off
    template that `@glimmer/syntax` rejects must be accepted once the repairs
    from `findRepairs` are inserted.

## Planned

- A full Glimmer parser that grows out of the scanner.
