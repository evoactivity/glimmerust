// Node module hooks for running the upstream tests in test/upstream.
//
// The upstream tests import packages from the ember.js monorepo, and import
// local files without a file extension. These hooks send each of those
// imports to a file in this repository.

import { registerHooks } from "node:module";
import { fileURLToPath, pathToFileURL } from "node:url";
import { existsSync } from "node:fs";

const upstreamDirectory = new URL("../upstream/", import.meta.url).href;

const packageFiles = {
  "@glimmer/syntax": new URL("../../js/index.js", import.meta.url).href,
  "@glimmer/util": new URL("./glimmer-util.js", import.meta.url).href,
  "@glimmer/debug-util": new URL("./debug-util.js", import.meta.url).href,
  "@glimmer-workspace/test-utils": new URL("./test-utils.js", import.meta.url)
    .href,
};

registerHooks({
  resolve(specifier, context, nextResolve) {
    if (!context.parentURL?.startsWith(upstreamDirectory)) {
      return nextResolve(specifier, context);
    }

    if (specifier in packageFiles) {
      return { url: packageFiles[specifier], shortCircuit: true };
    }

    if (specifier.startsWith(".") && !/\.[cm]?[jt]s$/.test(specifier)) {
      let url = new URL(`${specifier}.ts`, context.parentURL);
      if (existsSync(fileURLToPath(url))) {
        return {
          url: pathToFileURL(fileURLToPath(url)).href,
          shortCircuit: true,
        };
      }
    }

    return nextResolve(specifier, context);
  },
});
