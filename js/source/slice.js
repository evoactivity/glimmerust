import * as src from "./api.js";

export class SourceSlice {
  static synthetic(chars) {
    let offsets = src.SourceSpan.synthetic(chars);
    return new SourceSlice({ loc: offsets, chars: chars });
  }

  static load(source, slice) {
    return new SourceSlice({
      loc: src.SourceSpan.load(source, slice[1]),
      chars: slice[0],
    });
  }

  chars;
  loc;

  constructor(options) {
    this.loc = options.loc;
    this.chars = options.chars;
  }

  getString() {
    return this.chars;
  }

  serialize() {
    return [this.chars, this.loc.serialize()];
  }
}
