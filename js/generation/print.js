import Printer from "./printer.js";

export default function build(
  ast,
  options = { entityEncoding: "transformed" },
) {
  // eslint-disable-next-line @typescript-eslint/no-unnecessary-condition -- JS users
  if (!ast) {
    return "";
  }

  let printer = new Printer(options);
  return printer.print(ast);
}
