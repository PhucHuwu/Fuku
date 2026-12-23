import fs from "node:fs";
import path from "node:path";
import { readOutline } from "../src/index.ts";
import { isBlank, plain, type Item } from "../src/model.ts";
import { Package } from "../src/ooxml/package.ts";

const FIXTURES = path.resolve(import.meta.dirname, "../../../fixtures");

export function fixture(name: string): Uint8Array {
  return fs.readFileSync(path.join(FIXTURES, name));
}

/** All text of a file, one line per paragraph or table row. */
export function linesOf(file: Uint8Array): string[] {
  const lines = (items: readonly Item[]): string[] => items.flatMap((item) => (isBlank(item) ? [] : item.type === "table" ? lines(item.rows) : [plain(item)]));
  return readOutline(file).parts.flatMap((part) => lines(part.items));
}

/** Raw XML of every part, for finding text that is not visible in the document. */
export function rawText(file: Uint8Array): string {
  const pkg = Package.open(file);
  return pkg.xmlNames().map((name) => pkg.text(name)).join("\n").normalize("NFC");
}

/** Content without XML tags, so that text split across runs is found too. */
export function hiddenText(file: Uint8Array): string {
  return rawText(file).replace(/<[^>]*>/g, "");
}

export function partText(file: Uint8Array, name: string): string {
  return Package.open(file).text(name);
}
