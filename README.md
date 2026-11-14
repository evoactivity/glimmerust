# glimmerust

Glimmer, in Rust.

This is an experiment. It is not published, and its API will change.

## What it does today

Nothing yet. This repository contains only the project setup.

## Planned

- A boundary scanner. Given the source that follows an opening `<template>`
  tag, it finds where the template's content ends. It understands Glimmer
  comments, mustaches and their strings, HTML attributes and nested
  `<template>` elements, so a `</template>` inside any of those does not end
  the content. [content-tag](https://github.com/embroider-build/content-tag)
  could use it instead of searching for the closing tag.
- Bindings for JavaScript, built with wasm-pack, so the scanner can be used
  from Node and the browser.
- Later, a full Glimmer parser that grows out of the scanner.
