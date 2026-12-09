// Compares the speed of glimmerust's preprocess and print with upstream
// @glimmer/syntax. Run with `pnpm bench <corpus.json>`; see bench/README.md.

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { parseArgs } from "node:util";

import * as upstreamPackage from "@glimmer/syntax";
import * as glimmerust from "../js/index.js";
import { freeTransferBuffer, parseTemplate } from "../js/wasm.js";

const UPSTREAM_SOURCE_PATH =
  "/Users/liam/Work/GitHub/ember.js/packages/@glimmer/syntax/dist/es/index.js";

// The raw call into the Rust parser, without building JS nodes. If the wasm
// export is renamed, change only this function.
function callWasmParser(template, mode) {
  const address = parseTemplate(template, {
    mode,
    moduleName: "an unknown module",
    locals: [],
    ignoreStandalone: false,
    recover: false,
  });
  freeTransferBuffer(address);
}

const { values: options, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    rounds: { type: "string", default: "10" },
    warmup: { type: "string", default: "3" },
    "upstream-source": { type: "string", default: UPSTREAM_SOURCE_PATH },
  },
});

if (positionals.length !== 1) {
  console.error(
    "Usage: pnpm bench <corpus.json> [--rounds 10] [--warmup 3] [--upstream-source path]",
  );
  console.error("The corpus is a JSON array of template strings.");
  process.exit(1);
}

const corpusPath = resolve(positionals[0]);
const corpus = JSON.parse(readFileSync(corpusPath, "utf8"));
if (!Array.isArray(corpus) || corpus.some((item) => typeof item !== "string")) {
  console.error(`${corpusPath} is not a JSON array of strings.`);
  process.exit(1);
}

const roundCount = Number(options.rounds);
const warmupCount = Number(options.warmup);

const libraries = [{ label: "@glimmer/syntax 0.97.0", api: upstreamPackage }];
try {
  const upstreamSource = await import(options["upstream-source"]);
  libraries.push({ label: "@glimmer/syntax source", api: upstreamSource });
} catch (error) {
  console.warn(
    `Skipping the upstream source build, it did not load from ${options["upstream-source"]}: ${error.message}`,
  );
}
libraries.push({ label: "glimmerust", api: glimmerust });

const operations = [
  {
    name: "preprocess, precompile mode",
    run: (api, template) => api.preprocess(template, { mode: "precompile" }),
  },
  {
    name: "preprocess, codemod mode",
    run: (api, template) => api.preprocess(template, { mode: "codemod" }),
  },
  {
    name: "print(preprocess), codemod mode",
    run: (api, template) =>
      api.print(api.preprocess(template, { mode: "codemod" })),
  },
];

// Extra glimmerust rows. Each one runs over the same templates as the
// operation it is listed under, so the numbers line up.
const glimmerustExtras = {
  "preprocess, precompile mode": [
    {
      label: "glimmerust, recover: true",
      run: (template) =>
        glimmerust.preprocess(template, { mode: "precompile", recover: true }),
    },
    {
      label: "glimmerust, wasm call only",
      run: (template) => callWasmParser(template, "precompile"),
    },
  ],
  "preprocess, codemod mode": [
    {
      label: "glimmerust, wasm call only",
      run: (template) => callWasmParser(template, "codemod"),
    },
  ],
};

function throwsError(run, template) {
  try {
    run(template);
    return false;
  } catch {
    return true;
  }
}

// Builds the timed cases. A template that throws in any library is left out
// of that operation for every library, so all rows time the same templates.
function buildCases() {
  const cases = [];
  for (const operation of operations) {
    const skippedByLibrary = new Map();
    const failingTemplates = new Set();
    for (const library of libraries) {
      const run = (template) => operation.run(library.api, template);
      let skipped = 0;
      for (const template of corpus) {
        if (throwsError(run, template)) {
          skipped++;
          failingTemplates.add(template);
        }
      }
      skippedByLibrary.set(library.label, skipped);
    }
    // Positions in the corpus, kept because a corpus can hold duplicates.
    const corpusIndexes = corpus.flatMap((template, index) =>
      failingTemplates.has(template) ? [] : [index],
    );
    const templates = corpusIndexes.map((index) => corpus[index]);

    for (const library of libraries) {
      cases.push({
        operation: operation.name,
        label: library.label,
        skipped: skippedByLibrary.get(library.label),
        templates,
        corpusIndexes,
        run: (template) => operation.run(library.api, template),
        timings: [],
      });
    }
    for (const extra of glimmerustExtras[operation.name] ?? []) {
      cases.push({
        operation: operation.name,
        label: extra.label,
        skipped: 0,
        templates,
        corpusIndexes,
        run: extra.run,
        timings: [],
      });
    }
  }
  return cases;
}

function timeOneRound(benchCase) {
  const start = process.hrtime.bigint();
  for (const template of benchCase.templates) {
    benchCase.run(template);
  }
  return Number(process.hrtime.bigint() - start) / 1e6;
}

function getMedian(numbers) {
  const sorted = [...numbers].sort((first, second) => first - second);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 0
    ? (sorted[middle - 1] + sorted[middle]) / 2
    : sorted[middle];
}

function formatRatio(time, baseline) {
  return baseline ? `${(time / baseline).toFixed(2)}x` : "";
}

const corpusBytes = corpus.reduce(
  (total, template) => total + Buffer.byteLength(template),
  0,
);
console.log(`Corpus: ${corpusPath}`);
console.log(
  `${corpus.length} templates, ${(corpusBytes / 1024).toFixed(0)} KiB. Node ${process.version}.`,
);
console.log(`${warmupCount} warm-up rounds, ${roundCount} timed rounds.\n`);

const cases = buildCases();

for (let round = 0; round < warmupCount; round++) {
  for (const benchCase of cases) timeOneRound(benchCase);
}
// Each round runs every case once, so slow drift in the machine affects all
// cases alike.
for (let round = 0; round < roundCount; round++) {
  for (const benchCase of cases) {
    benchCase.timings.push(timeOneRound(benchCase));
  }
}

const baselineLabels = libraries
  .map((library) => library.label)
  .filter((label) => label !== "glimmerust");

// Prints rows of strings as a table. The first column is left aligned and
// the others right aligned.
function printTable(header, rows) {
  const widths = header.map((_, column) =>
    Math.max(...[header, ...rows].map((row) => row[column].length)),
  );
  const formatRow = (row) =>
    row
      .map((cell, column) =>
        column === 0
          ? cell.padEnd(widths[column])
          : cell.padStart(widths[column]),
      )
      .join("  ");
  console.log(formatRow(header));
  console.log(widths.map((width) => "-".repeat(width)).join("  "));
  for (const row of rows) console.log(formatRow(row));
}

for (const operation of operations) {
  const operationCases = cases.filter(
    (benchCase) => benchCase.operation === operation.name,
  );
  const medianByLabel = new Map(
    operationCases.map((benchCase) => [
      benchCase.label,
      getMedian(benchCase.timings),
    ]),
  );
  const timedCount = operationCases[0].templates.length;
  console.log(
    `${operation.name} (${timedCount} templates timed, ${corpus.length - timedCount} left out)\n`,
  );

  const header = [
    "library",
    "skipped",
    "median ms",
    "min ms",
    "max ms",
    "templates/s",
    ...baselineLabels.map(
      (label) => `vs ${label.replace("@glimmer/syntax ", "")}`,
    ),
  ];
  const rows = operationCases.map((benchCase) => {
    const median = medianByLabel.get(benchCase.label);
    return [
      benchCase.label,
      String(benchCase.skipped),
      median.toFixed(1),
      Math.min(...benchCase.timings).toFixed(1),
      Math.max(...benchCase.timings).toFixed(1),
      Math.round(timedCount / (median / 1000)).toLocaleString("en-US"),
      ...baselineLabels.map((label) =>
        formatRatio(median, medianByLabel.get(label)),
      ),
    ];
  });
  printTable(header, rows);
  console.log();
}

// One slow template can decide the totals above, so list the slowest
// templates for the first operation. Each template is timed alone, best of
// three runs.
const slowestCount = 3;
const firstOperation = operations[0].name;
console.log(`Slowest templates for ${firstOperation}, best of 3 runs each\n`);
const slowestRows = [];
for (const benchCase of cases) {
  if (benchCase.operation !== firstOperation) continue;
  const templateTimes = benchCase.corpusIndexes.map((corpusIndex) => {
    const template = corpus[corpusIndex];
    let best = Infinity;
    for (let run = 0; run < 3; run++) {
      const start = process.hrtime.bigint();
      benchCase.run(template);
      best = Math.min(best, Number(process.hrtime.bigint() - start) / 1e6);
    }
    return { corpusIndex, template, milliseconds: best };
  });
  templateTimes.sort(
    (first, second) => second.milliseconds - first.milliseconds,
  );
  for (const { corpusIndex, template, milliseconds } of templateTimes.slice(
    0,
    slowestCount,
  )) {
    slowestRows.push([
      benchCase.label,
      String(corpusIndex),
      Buffer.byteLength(template).toLocaleString("en-US"),
      milliseconds.toFixed(2),
    ]);
  }
}
printTable(["library", "corpus index", "bytes", "ms"], slowestRows);
