import { asPresentArray } from "../util.js";
import { deprecate } from "../util.js";

import b from "./public-builders.js";

export function buildLegacyMustache({
  path,
  params,
  hash,
  trusting,
  strip,
  loc,
}) {
  const node = {
    type: "MustacheStatement",
    path,
    params,
    hash,
    trusting,
    strip,
    loc,
  };

  Object.defineProperty(node, "escaped", {
    enumerable: false,
    get() {
      deprecate(
        `The escaped property on mustache nodes is deprecated, use trusting instead`,
      );
      return !this.trusting;
    },
    set(value) {
      deprecate(
        `The escaped property on mustache nodes is deprecated, use trusting instead`,
      );
      this.trusting = !value;
    },
  });

  return node;
}

export function buildLegacyPath({ head, tail, loc }) {
  const node = {
    type: "PathExpression",
    head,
    tail,
    get original() {
      const head = this.head.original;
      return this.tail.length === 0 ? head : `${head}.${this.tail.join(".")}`;
    },
    set original(value) {
      let [head, ...tail] = asPresentArray(value.split("."));
      this.head = b.head(head, this.head.loc);
      this.tail = tail;
    },
    loc,
  };

  Object.defineProperty(node, "parts", {
    enumerable: false,
    get() {
      deprecate(
        `The parts property on path nodes is deprecated, use head and tail instead`,
      );
      let parts = asPresentArray(this.original.split("."));

      if (parts[0] === "this") {
        // parts does not include `this`
        parts.shift();
      } else if (parts[0].startsWith("@")) {
        // parts does not include leading `@`
        parts[0] = parts[0].slice(1);
      }

      return Object.freeze(parts);
    },
    set(values) {
      deprecate(
        `The parts property on mustache nodes is deprecated, use head and tail instead`,
      );

      let parts = [...values];

      // you are not supposed to already have `this` or `@` in the parts, but since this is
      // deprecated anyway, we will infer what you meant and allow it
      if (parts[0] !== "this" && !parts[0]?.startsWith("@")) {
        if (this.head.type === "ThisHead") {
          parts.unshift("this");
        } else if (this.head.type === "AtHead") {
          parts[0] = `@${parts[0]}`;
        }
      }

      this.original = parts.join(".");
    },
  });

  Object.defineProperty(node, "this", {
    enumerable: false,
    get() {
      deprecate(
        `The this property on path nodes is deprecated, use head.type instead`,
      );
      return this.head.type === "ThisHead";
    },
  });

  Object.defineProperty(node, "data", {
    enumerable: false,
    get() {
      deprecate(
        `The data property on path nodes is deprecated, use head.type instead`,
      );
      return this.head.type === "AtHead";
    },
  });

  return node;
}

export function buildLegacyLiteral({ type, value, loc }) {
  const node = {
    type,
    value,
    loc,
  };

  Object.defineProperty(node, "original", {
    enumerable: false,
    get() {
      deprecate(
        `The original property on literal nodes is deprecated, use value instead`,
      );
      return this.value;
    },
    set(value) {
      deprecate(
        `The original property on literal nodes is deprecated, use value instead`,
      );
      this.value = value;
    },
  });

  return node;
}
