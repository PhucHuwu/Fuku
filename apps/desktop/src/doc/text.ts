// Reads and writes the text of a document, in the language that it is written in.
import type { Node } from "prosemirror-model";
import * as latexText from "./latex";
import * as markdownText from "./markdown";
import type { Told } from "../api";
import { newOrigin, schema, type Paper } from "./schema";

/** `lines` are those that the core tells about a document, see `toldText`. */
export type Language = "markdown" | "latex" | "lines";

export const languageOf = (name: string): Language => (name.endsWith(".pdf") ? "latex" : "markdown");

const CELLS = " | ";
/** Where a line ends within a cell. */
const BREAK = "\u2028";
/** Where the names of the columns end. */
const NAMED = "\u2029";

export const toldText = ({ text, names }: Told) => (names.length > 0 ? names.join(CELLS) + NAMED + text : text);

function readLines(all: string): Paper {
  const { paragraph, table, row, cell, head, doc, line_break } = schema.nodes;
  const words = (text: string) => {
    const lines = text.split(BREAK).filter((line) => line.trim());
    return lines.flatMap((line, at) => [...(at > 0 ? [line_break!.create()] : []), schema.text(line.trim())]);
  };
  const [text, names] = all.split(NAMED).reverse() as [string, string?];
  const blocks: Node[] = [];
  // A row alone is easier to read from top to bottom.
  if (names !== undefined) {
    const cells = text.split(CELLS);
    const all = names.split(CELLS).map((name, at) => [name, cells[at] ?? ""] as const);
    const rows = all.filter(([, text]) => text.trim()).map(([name, text]) => [head!.create(null, words(name)), cell!.create(null, words(text))]);
    if (rows.length > 0)
      blocks.push(
        table!.create(
          { origin: newOrigin() },
          rows.map((cells) => row!.create({ origin: newOrigin() }, cells)),
        ),
      );
    return { doc: doc!.create(null, blocks.length > 0 ? blocks : [paragraph!.create()]), sources: new Map(), lead: "" };
  }
  let rows: Node[] = [];
  const close = () => {
    if (rows.length > 0) blocks.push(table!.create({ origin: newOrigin() }, rows));
    rows = [];
  };
  for (const line of text.split("\n").filter((line) => line.trim())) {
    const cells = line.split(CELLS);
    if (cells.length < 2 || (rows.length > 0 && rows[0]!.childCount !== cells.length)) close();
    if (cells.length < 2) blocks.push(paragraph!.create({ origin: newOrigin() }, words(line)));
    else
      rows.push(
        row!.create(
          { origin: newOrigin() },
          cells.map((text) => cell!.create(null, words(text))),
        ),
      );
  }
  close();
  return { doc: doc!.create(null, blocks.length > 0 ? blocks : [paragraph!.create()]), sources: new Map(), lead: "" };
}

const READ = { markdown: markdownText.read, latex: latexText.read, lines: readLines };

/** The documents that were read last. Several parts of the app show the same one. */
const known: { text: string; language: Language; paper: Paper }[] = [];
const MOST = 6;

export function read(text: string, language: Language): Paper {
  const at = known.findIndex((one) => one.text === text && one.language === language);
  const [found] = at < 0 ? [{ text, language, paper: READ[language](text) }] : known.splice(at, 1);
  known.push(found!);
  if (known.length > MOST) known.shift();
  return found!.paper;
}

/** The text of a document that was read and then changed. `slides` is whether it is a presentation. */
export const write = (doc: Node, paper: Paper, language: Language, slides = false): string =>
  language === "latex" ? latexText.write(doc, paper) : markdownText.write(doc, paper, slides);
