// Small helpers that the ported @glimmer/syntax code imports from other
// @glimmer packages. The debug flags are off, as in the published builds.

export const DEBUG = false;
export const LOCAL_DEBUG = false;

export function assert(test, message) {
  if (LOCAL_DEBUG && !test) {
    throw new Error(message || "assertion failure");
  }
}

export function assertNever(
  value,
  description = "unexpected unreachable branch",
) {
  console.log("unreachable", value);
  console.log(`${description} :: ${JSON.stringify(value)} (${value})`);
  throw new Error(`code reached unreachable`);
}

// Upstream marks objects with a type name only when debugging.
export function setLocalDebugType() {}

export function isPresentArray(list) {
  return list ? list.length > 0 : false;
}

export function getFirst(list) {
  return list.length === 0 ? undefined : list[0];
}

export function getLast(list) {
  return list.length === 0 ? undefined : list[list.length - 1];
}

// Upstream logs deprecations only when debugging.
export function deprecate() {}

export function asPresentArray(list) {
  return list;
}

export function unwrap(value) {
  return value;
}
