import { UNKNOWN_POSITION } from "../location.js";
import { BROKEN_KIND, CHAR_OFFSET_KIND, HBS_POSITION_KIND } from "./kinds.js";
import { match, MatchAny } from "./match.js";
import { span } from "./span.js";
export const BROKEN = "BROKEN";
export class SourceOffset {
  data;
  static forHbsPos(source, pos) {
    return new HbsPosition(source, pos, null).wrap();
  }
  static broken(pos = UNKNOWN_POSITION) {
    return new InvisiblePosition(BROKEN_KIND, pos).wrap();
  }
  constructor(data) {
    this.data = data;
  }
  get offset() {
    const charPos = this.data.toCharPos();
    return charPos === null ? null : charPos.offset;
  }
  eql(right) {
    return eql(this.data, right.data);
  }
  until(other) {
    return span(this.data, other.data);
  }
  move(by) {
    const charPos = this.data.toCharPos();
    if (charPos === null) {
      return SourceOffset.broken();
    } else {
      const result = charPos.offset + by;
      if (charPos.source.validate(result)) {
        return new CharPosition(charPos.source, result).wrap();
      } else {
        return SourceOffset.broken();
      }
    }
  }
  collapsed() {
    return span(this.data, this.data);
  }
  toJSON() {
    return this.data.toJSON();
  }
}
export class CharPosition {
  source;
  charPos;
  kind = CHAR_OFFSET_KIND;
  _locPos = null;
  constructor(source, charPos) {
    this.source = source;
    this.charPos = charPos;
  }
  toCharPos() {
    return this;
  }
  toJSON() {
    const hbs = this.toHbsPos();
    return hbs === null ? UNKNOWN_POSITION : hbs.toJSON();
  }
  wrap() {
    return new SourceOffset(this);
  }
  get offset() {
    return this.charPos;
  }
  toHbsPos() {
    let locPos = this._locPos;
    if (locPos === null) {
      const hbsPos = this.source.hbsPosFor(this.charPos);
      if (hbsPos === null) {
        this._locPos = locPos = BROKEN;
      } else {
        this._locPos = locPos = new HbsPosition(
          this.source,
          hbsPos,
          this.charPos,
        );
      }
    }
    return locPos === BROKEN ? null : locPos;
  }
}
export class HbsPosition {
  source;
  hbsPos;
  kind = HBS_POSITION_KIND;
  _charPos;
  constructor(source, hbsPos, charPos = null) {
    this.source = source;
    this.hbsPos = hbsPos;
    this._charPos = charPos === null ? null : new CharPosition(source, charPos);
  }
  toCharPos() {
    let charPos = this._charPos;
    if (charPos === null) {
      const charPosNumber = this.source.charPosFor(this.hbsPos);
      if (charPosNumber === null) {
        this._charPos = charPos = BROKEN;
      } else {
        this._charPos = charPos = new CharPosition(this.source, charPosNumber);
      }
    }
    return charPos === BROKEN ? null : charPos;
  }
  toJSON() {
    return this.hbsPos;
  }
  wrap() {
    return new SourceOffset(this);
  }
  toHbsPos() {
    return this;
  }
}
export class InvisiblePosition {
  kind;
  pos;
  constructor(kind, pos) {
    this.kind = kind;
    this.pos = pos;
  }
  toCharPos() {
    return null;
  }
  toJSON() {
    return this.pos;
  }
  wrap() {
    return new SourceOffset(this);
  }
  get offset() {
    return null;
  }
}
const eql = match((m) =>
  m
    .when(
      HBS_POSITION_KIND,
      HBS_POSITION_KIND,
      ({ hbsPos: left }, { hbsPos: right }) =>
        left.column === right.column && left.line === right.line,
    )
    .when(
      CHAR_OFFSET_KIND,
      CHAR_OFFSET_KIND,
      ({ charPos: left }, { charPos: right }) => left === right,
    )
    .when(
      CHAR_OFFSET_KIND,
      HBS_POSITION_KIND,
      ({ offset: left }, right) => left === right.toCharPos()?.offset,
    )
    .when(
      HBS_POSITION_KIND,
      CHAR_OFFSET_KIND,
      (left, { offset: right }) => left.toCharPos()?.offset === right,
    )
    .when(MatchAny, MatchAny, () => false),
);
