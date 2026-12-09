# Benchmark

`bench/index.js` times glimmerust's JS `preprocess` and `print` against upstream `@glimmer/syntax`.

## Running it

Build the wasm first with `pnpm build`, then:

```sh
pnpm bench path/to/corpus.json
```

The corpus is a JSON file holding an array of template strings.

Options:

- `--rounds 10` sets how many timed rounds to run.
- `--warmup 3` sets how many untimed rounds run first, so the JIT has compiled the code before timing starts.
- `--upstream-source path` points at a build of upstream's source. The default is `packages/@glimmer/syntax/dist/es/index.js` in a local ember.js checkout. If it does not load, the benchmark runs without it.

## Libraries

- `@glimmer/syntax 0.97.0` is the npm package in `node_modules`.
- `@glimmer/syntax source` is the build of current upstream source.
- `glimmerust` is `js/index.js` in this repository.

## Operations

Each operation runs once over every template in the corpus per round.

- `preprocess, precompile mode` calls `preprocess(template, { mode: "precompile" })`.
- `preprocess, codemod mode` calls `preprocess(template, { mode: "codemod" })`.
- `print(preprocess), codemod mode` parses in codemod mode and prints the tree back to a string.

There are extra glimmerust rows:

- `glimmerust, recover: true` parses with `{ recover: true }`, which returns a tree with an `errors` array instead of throwing.
- `glimmerust, wasm call only` calls `parseTemplate` from `js/wasm.js` directly. It times the Rust parser and the writing of the tree into the transfer buffer, but not the reading of that buffer into JS nodes. The difference between this row and the `glimmerust` row is the time spent building JS nodes. If the wasm export changes, edit `callWasmParser` in `bench/index.js`.

## Reading the output

A template that throws in any library is left out of that operation for every library, so every row in a table times the same templates. The heading of each table says how many templates were timed and how many were left out.

- `skipped` is the number of templates that throw in that library. The extra glimmerust rows run over the same templates as the rest of their table, so they skip none.
- `median ms` is the median time of one round over all timed templates, in milliseconds.
- `min ms` and `max ms` are the fastest and slowest rounds. A wide gap means the machine was busy or the garbage collector ran.
- `templates/s` is the number of timed templates divided by the median time.
- `vs 0.97.0` and `vs source` divide the row's median time by that upstream library's median time. Below `1.00x` is faster than upstream, above `1.00x` is slower.

The last table lists the three slowest templates for each library in precompile mode. Each template is timed alone, and the best of three runs is shown. `corpus index` is the template's position in the corpus array. One slow template can make up most of a total, so check this table before reading too much into the ratios.
