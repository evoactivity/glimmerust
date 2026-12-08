// Copies of the @glimmer/debug-util functions that the upstream tests import.
// The originals only check their value in debug builds. The tests run as a
// debug build, so these copies always check.

export function unwrap(value) {
  if (value === null || value === undefined) {
    throw new Error(`Expected value to be present`);
  }
  return value;
}

export function expect(value, message) {
  if (value === null || value === undefined) {
    throw new Error(message);
  }
  return value;
}
