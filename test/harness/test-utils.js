// Copies of the @glimmer-workspace/test-utils functions that the upstream
// tests import.

export function syntaxErrorFor(message, code, moduleName, line, column) {
  let quotedCode = code
    ? `\n\n|\n|  ${code.split("\n").join("\n|  ")}\n|\n\n`
    : "";

  let error = new Error(
    `${message}: ${quotedCode}(error occurred in '${moduleName}' @ line ${line} : column ${column})`,
  );

  error.name = "SyntaxError";

  return error;
}

function isPresent(value) {
  return value !== null && value !== undefined;
}

export function guardArray(desc, options) {
  let [message, list] = Object.entries(desc)[0];

  let array = Array.from(list);
  let condition;

  if (typeof options?.min === "number") {
    if (array.length < options.min) {
      throw Error(
        `Guard Failed: expected to have at least ${options.min} (of ${message}), but got ${array.length}`,
      );
    }

    array = array.slice(0, options.min);
    condition = isPresent;
    message = `${message}: ${options.min} present elements`;
  } else if (options?.condition) {
    condition = options.condition;
  } else {
    condition = isPresent;
    message = `${message}: all are present`;
  }

  let succeeds = array.every(condition);

  if (succeeds) {
    QUnit.assert.ok(succeeds, message);
  } else {
    throw Error(`Guard Failed: ${message}`);
  }

  return array;
}
