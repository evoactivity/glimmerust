# Changelog

## 0.1.0-alpha.0

The first alpha release on npm.

- `glimmerust/gjs` parses `.gjs`, `.gts` and `.hbs` files into one ESTree
  tree, with the JavaScript and TypeScript in oxc-parser's shape and the
  templates in ember-estree's shape. It recovers from syntax errors, and can
  give the token list that ESLint reads. It also finds the `<template>` tags
  of a file.
- `glimmerust/syntax` has the API of `@glimmer/syntax`, apart from ASTv2, with
  a parser written in Rust and an option to recover from errors.
- `glimmerust` exports `findEnd`, which finds where a `<template>` tag ends,
  and `findRepairs`, which finds the text that closes a template that is
  still being typed.
