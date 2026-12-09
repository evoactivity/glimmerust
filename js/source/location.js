import { isPresentArray } from "../util.js";

export const UNKNOWN_POSITION = Object.freeze({
  line: 1,
  column: 0,
});

export const SYNTHETIC_LOCATION = Object.freeze({
  source: "(synthetic)",
  start: UNKNOWN_POSITION,
  end: UNKNOWN_POSITION,
});

/** @deprecated */
export const SYNTHETIC = SYNTHETIC_LOCATION;

export const TEMPORARY_LOCATION = Object.freeze({
  source: "(temporary)",
  start: UNKNOWN_POSITION,
  end: UNKNOWN_POSITION,
});

export const NON_EXISTENT_LOCATION = Object.freeze({
  source: "(nonexistent)",
  start: UNKNOWN_POSITION,
  end: UNKNOWN_POSITION,
});

export const BROKEN_LOCATION = Object.freeze({
  source: "(broken)",
  start: UNKNOWN_POSITION,
  end: UNKNOWN_POSITION,
});

export function isLocatedWithPositionsArray(location) {
  return isPresentArray(location) && location.every(isLocatedWithPositions);
}

export function isLocatedWithPositions(location) {
  return location.loc !== undefined;
}
