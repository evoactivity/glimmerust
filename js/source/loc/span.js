import { assert } from "../../util.js";
import { LOCAL_DEBUG } from "../../util.js";
import { assertNever } from "../../util.js";
import { BROKEN_LOCATION, NON_EXISTENT_LOCATION } from "../location.js";
import { SourceSlice } from "../slice.js";
import {
  BROKEN_KIND,
  CHAR_OFFSET_KIND,
  HBS_POSITION_KIND,
  INTERNAL_SYNTHETIC_KIND,
  isInvisible,
  NON_EXISTENT_KIND,
} from "./kinds.js";
import { IsInvisible, match, MatchAny } from "./match.js";
import {
  BROKEN,
  CharPosition,
  HbsPosition,
  InvisiblePosition,
} from "./offset.js";
export class SourceSpan {
  data;
  static get NON_EXISTENT() {
    return new InvisibleSpan(NON_EXISTENT_KIND, NON_EXISTENT_LOCATION).wrap();
  }
  static load(source, serialized) {
    if (typeof serialized === "number") {
      return SourceSpan.forCharPositions(source, serialized, serialized);
    } else if (typeof serialized === "string") {
      return SourceSpan.synthetic(serialized);
    } else if (Array.isArray(serialized)) {
      return SourceSpan.forCharPositions(source, serialized[0], serialized[1]);
    } else if (serialized === NON_EXISTENT_KIND) {
      return SourceSpan.NON_EXISTENT;
    } else if (serialized === BROKEN_KIND) {
      return SourceSpan.broken(BROKEN_LOCATION);
    }
    assertNever(serialized);
  }
  static forHbsLoc(source, loc) {
    const start = new HbsPosition(source, loc.start);
    const end = new HbsPosition(source, loc.end);
    return new HbsSpan(
      source,
      {
        start,
        end,
      },
      loc,
    ).wrap();
  }
  static forCharPositions(source, startPos, endPos) {
    const start = new CharPosition(source, startPos);
    const end = new CharPosition(source, endPos);
    return new CharPositionSpan(source, {
      start,
      end,
    }).wrap();
  }
  static synthetic(chars) {
    return new InvisibleSpan(
      INTERNAL_SYNTHETIC_KIND,
      NON_EXISTENT_LOCATION,
      chars,
    ).wrap();
  }
  static broken(pos = BROKEN_LOCATION) {
    return new InvisibleSpan(BROKEN_KIND, pos).wrap();
  }
  isInvisible;
  constructor(data) {
    this.data = data;
    this.isInvisible = isInvisible(data.kind);
  }
  getStart() {
    return this.data.getStart().wrap();
  }
  getEnd() {
    return this.data.getEnd().wrap();
  }
  get loc() {
    const span = this.data.toHbsSpan();
    return span === null ? BROKEN_LOCATION : span.toHbsLoc();
  }
  get module() {
    return this.data.getModule();
  }
  get startPosition() {
    return this.loc.start;
  }
  get endPosition() {
    return this.loc.end;
  }
  toJSON() {
    return this.loc;
  }
  withStart(other) {
    return span(other.data, this.data.getEnd());
  }
  withEnd(other) {
    return span(this.data.getStart(), other.data);
  }
  asString() {
    return this.data.asString();
  }
  toSlice(expected) {
    const chars = this.data.asString();
    assert(
      expected === undefined || expected === chars,
      `unexpectedly found ${JSON.stringify(chars)} when slicing source, ` +
        `but expected ${JSON.stringify(expected)}`,
    );
    return new SourceSlice({
      loc: this,
      chars: expected || chars,
    });
  }
  get start() {
    return this.loc.start;
  }
  set start(position) {
    this.data.locDidUpdate({
      start: position,
    });
  }
  get end() {
    return this.loc.end;
  }
  set end(position) {
    this.data.locDidUpdate({
      end: position,
    });
  }
  get source() {
    return this.module;
  }
  collapse(where) {
    switch (where) {
      case "start":
        return this.getStart().collapsed();
      case "end":
        return this.getEnd().collapsed();
    }
  }
  extend(other) {
    return span(this.data.getStart(), other.data.getEnd());
  }
  serialize() {
    return this.data.serialize();
  }
  slice({ skipStart = 0, skipEnd = 0 }) {
    return span(
      this.getStart().move(skipStart).data,
      this.getEnd().move(-skipEnd).data,
    );
  }
  sliceStartChars({ skipStart = 0, chars }) {
    return span(
      this.getStart().move(skipStart).data,
      this.getStart().move(skipStart + chars).data,
    );
  }
  sliceEndChars({ skipEnd = 0, chars }) {
    return span(
      this.getEnd().move(skipEnd - chars).data,
      this.getStart().move(-skipEnd).data,
    );
  }
}
class CharPositionSpan {
  source;
  charPositions;
  kind = CHAR_OFFSET_KIND;
  #locPosSpan = null;
  constructor(source, charPositions) {
    this.source = source;
    this.charPositions = charPositions;
  }
  wrap() {
    return new SourceSpan(this);
  }
  asString() {
    return this.source.slice(
      this.charPositions.start.charPos,
      this.charPositions.end.charPos,
    );
  }
  getModule() {
    return this.source.module;
  }
  getStart() {
    return this.charPositions.start;
  }
  getEnd() {
    return this.charPositions.end;
  }
  locDidUpdate() {
    if (LOCAL_DEBUG) {
      console.warn(
        `updating a location that came from a CharPosition span doesn't work reliably. Don't try to update locations after the plugin phase`,
      );
    }
  }
  toHbsSpan() {
    let locPosSpan = this.#locPosSpan;
    if (locPosSpan === null) {
      const start = this.charPositions.start.toHbsPos();
      const end = this.charPositions.end.toHbsPos();
      if (start === null || end === null) {
        locPosSpan = this.#locPosSpan = BROKEN;
      } else {
        locPosSpan = this.#locPosSpan = new HbsSpan(this.source, {
          start,
          end,
        });
      }
    }
    return locPosSpan === BROKEN ? null : locPosSpan;
  }
  serialize() {
    const {
      start: { charPos: start },
      end: { charPos: end },
    } = this.charPositions;
    if (start === end) {
      return start;
    } else {
      return [start, end];
    }
  }
  toCharPosSpan() {
    return this;
  }
}
export class HbsSpan {
  source;
  hbsPositions;
  kind = HBS_POSITION_KIND;
  #charPosSpan = null;
  #providedHbsLoc;
  constructor(source, hbsPositions, providedHbsLoc = null) {
    this.source = source;
    this.hbsPositions = hbsPositions;
    this.#providedHbsLoc = providedHbsLoc;
  }
  serialize() {
    const charPos = this.toCharPosSpan();
    return charPos === null ? BROKEN_KIND : charPos.wrap().serialize();
  }
  wrap() {
    return new SourceSpan(this);
  }
  updateProvided(pos, edge) {
    if (this.#providedHbsLoc) {
      this.#providedHbsLoc[edge] = pos;
    }
    this.#charPosSpan = null;
    this.#providedHbsLoc = {
      start: pos,
      end: pos,
    };
  }
  locDidUpdate({ start, end }) {
    if (start !== undefined) {
      this.updateProvided(start, "start");
      this.hbsPositions.start = new HbsPosition(this.source, start, null);
    }
    if (end !== undefined) {
      this.updateProvided(end, "end");
      this.hbsPositions.end = new HbsPosition(this.source, end, null);
    }
  }
  asString() {
    const span = this.toCharPosSpan();
    return span === null ? "" : span.asString();
  }
  getModule() {
    return this.source.module;
  }
  getStart() {
    return this.hbsPositions.start;
  }
  getEnd() {
    return this.hbsPositions.end;
  }
  toHbsLoc() {
    return {
      start: this.hbsPositions.start.hbsPos,
      end: this.hbsPositions.end.hbsPos,
    };
  }
  toHbsSpan() {
    return this;
  }
  toCharPosSpan() {
    let charPosSpan = this.#charPosSpan;
    if (charPosSpan === null) {
      const start = this.hbsPositions.start.toCharPos();
      const end = this.hbsPositions.end.toCharPos();
      if (start && end) {
        charPosSpan = this.#charPosSpan = new CharPositionSpan(this.source, {
          start,
          end,
        });
      } else {
        charPosSpan = this.#charPosSpan = BROKEN;
        return null;
      }
    }
    return charPosSpan === BROKEN ? null : charPosSpan;
  }
}
class InvisibleSpan {
  kind;
  loc;
  string;
  constructor(kind, loc, string = null) {
    this.kind = kind;
    this.loc = loc;
    this.string = string;
  }
  serialize() {
    switch (this.kind) {
      case BROKEN_KIND:
      case NON_EXISTENT_KIND:
        return this.kind;
      case INTERNAL_SYNTHETIC_KIND:
        return this.string || "";
    }
  }
  wrap() {
    return new SourceSpan(this);
  }
  asString() {
    return this.string || "";
  }
  locDidUpdate({ start, end }) {
    if (start !== undefined) {
      this.loc.start = start;
    }
    if (end !== undefined) {
      this.loc.end = end;
    }
  }
  getModule() {
    return "an unknown module";
  }
  getStart() {
    return new InvisiblePosition(this.kind, this.loc.start);
  }
  getEnd() {
    return new InvisiblePosition(this.kind, this.loc.end);
  }
  toCharPosSpan() {
    return this;
  }
  toHbsSpan() {
    return null;
  }
  toHbsLoc() {
    return BROKEN_LOCATION;
  }
}
export const span = match((m) =>
  m
    .when(HBS_POSITION_KIND, HBS_POSITION_KIND, (left, right) =>
      new HbsSpan(left.source, {
        start: left,
        end: right,
      }).wrap(),
    )
    .when(CHAR_OFFSET_KIND, CHAR_OFFSET_KIND, (left, right) =>
      new CharPositionSpan(left.source, {
        start: left,
        end: right,
      }).wrap(),
    )
    .when(CHAR_OFFSET_KIND, HBS_POSITION_KIND, (left, right) => {
      const rightCharPos = right.toCharPos();
      if (rightCharPos === null) {
        return new InvisibleSpan(BROKEN_KIND, BROKEN_LOCATION).wrap();
      } else {
        return span(left, rightCharPos);
      }
    })
    .when(HBS_POSITION_KIND, CHAR_OFFSET_KIND, (left, right) => {
      const leftCharPos = left.toCharPos();
      if (leftCharPos === null) {
        return new InvisibleSpan(BROKEN_KIND, BROKEN_LOCATION).wrap();
      } else {
        return span(leftCharPos, right);
      }
    })
    .when(IsInvisible, MatchAny, (left) =>
      new InvisibleSpan(left.kind, BROKEN_LOCATION).wrap(),
    )
    .when(MatchAny, IsInvisible, (_, right) =>
      new InvisibleSpan(right.kind, BROKEN_LOCATION).wrap(),
    ),
);
