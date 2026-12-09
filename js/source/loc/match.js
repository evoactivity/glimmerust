import { isPresentArray } from "../../util.js";
import { assert } from "../../util.js";

import {
  BROKEN_KIND,
  INTERNAL_SYNTHETIC_KIND,
  NON_EXISTENT_KIND,
} from "./kinds.js";

/**
 * This file implements the DSL used by span and offset in places where they need to exhaustively
 * consider all combinations of states (Handlebars offsets, character offsets and invisible/broken
 * offsets).
 *
 * It's probably overkill, but it makes the code that uses it clear. It could be refactored or
 * removed.
 */

export const MatchAny = "MATCH_ANY";

export const IsInvisible = "IS_INVISIBLE";

class WhenList {
  _whens;

  constructor(whens) {
    this._whens = whens;
  }

  first(kind) {
    for (const when of this._whens) {
      const value = when.match(kind);
      if (isPresentArray(value)) {
        return value[0];
      }
    }

    return null;
  }
}

class When {
  _map = new Map();

  get(pattern, or) {
    let value = this._map.get(pattern);

    if (value) {
      return value;
    }

    value = or();

    this._map.set(pattern, value);

    return value;
  }

  add(pattern, out) {
    this._map.set(pattern, out);
  }

  match(kind) {
    const pattern = patternFor(kind);

    const out = [];

    const exact = this._map.get(pattern);
    const fallback = this._map.get(MatchAny);

    if (exact) {
      out.push(exact);
    }

    if (fallback) {
      out.push(fallback);
    }

    return out;
  }
}

export function match(callback) {
  return callback(new Matcher()).validate();
}

class Matcher {
  _whens = new When();

  /**
   * You didn't exhaustively match all possibilities.
   */
  validate() {
    return (left, right) => this.matchFor(left.kind, right.kind)(left, right);
  }

  matchFor(left, right) {
    const nesteds = this._whens.match(left);

    assert(
      isPresentArray(nesteds),
      `no match defined for (${left}, ${right}) and no AnyMatch defined either`,
    );

    const callback = new WhenList(nesteds).first(right);

    assert(
      callback !== null,
      `no match defined for (${left}, ${right}) and no AnyMatch defined either`,
    );

    return callback;
  }

  // This big block is the bulk of the heavy lifting in this file. It facilitates exhaustiveness
  // checking so that matchers can ensure they've actually covered all the cases (and TypeScript
  // will treat it as an exhaustive match).

  when(
    left,
    right,

    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    callback,
  ) {
    this._whens.get(left, () => new When()).add(right, callback);

    return this;
  }
}

function patternFor(kind) {
  switch (kind) {
    case BROKEN_KIND:
    case INTERNAL_SYNTHETIC_KIND:
    case NON_EXISTENT_KIND:
      return IsInvisible;
    default:
      return kind;
  }
}
