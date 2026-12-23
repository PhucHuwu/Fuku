// Shared model for Word and Excel. Labelling, matching and self-checks only work on this model,
// so they do not need to know the original file type.

/** A paragraph in Word, or the content of a cell in Excel. */
export interface Paragraph {
  type: "p";
  id: string;
  text: string;
  /** Short description of the look: style name, list type, bold. Tells headings from content. */
  look: string;
  /** Heading level, 1 is the top level. */
  heading?: number;
  list?: "bullet" | "number";
  /** List level, 0 is outermost. */
  level?: number;
  /** Items with the same `listId` are numbered consecutively. */
  listId?: string;
  bold?: boolean;
  /** Content that is not text, such as a picture or an Excel formula. */
  fixed?: keyof typeof FIXED_NAMES;
  /** For footnotes: the paragraph the note is attached to. */
  anchor?: string;
}

export interface Cell {
  type: "cell";
  id: string;
  items: Block[];
}

export interface Row {
  type: "row";
  id: string;
  cells: Cell[];
}

export interface Table {
  type: "table";
  id: string;
  rows: Row[];
}

export type Block = Paragraph | Table;
export type Item = Block | Row;

/** A continuous flow of content: body, header, footer, text box, or a sheet. */
export interface Part {
  id: string;
  title: string;
  items: Item[];
  /** Notes for people and agents, e.g. that the sheet has a chart. */
  notes?: string[];
}

export interface Outline {
  kind: "docx" | "xlsx";
  parts: Part[];
  /** Things about the sample the user should know. */
  warnings: string[];
}

export const FIXED_NAMES = { image: "hình", box: "khung chữ", toc: "mục lục", formula: "công thức", other: "đối tượng nhúng" } as const;

/** The sample cannot be used. The message can be shown to the user as is. */
export class TemplateError extends Error {
  override name = "TemplateError";
}

export interface CleanText {
  text: string;
  /** Where each character is in the original string: character i spans [start[i], end[i]). */
  start: number[];
  end: number[];
}

/**
 * Normalises text for comparison: composed Unicode, collapsed whitespace, no invisible characters.
 * Keeps the original positions so that edits hit the right place in the file.
 */
export function cleanWithMap(raw: string): CleanText {
  const start: number[] = [];
  const end: number[] = [];
  let text = "";
  let gap: { value: string; start: number; end: number } | undefined;
  for (const match of raw.matchAll(/[^\p{M}]\p{M}*|\p{M}+/gsu)) {
    const cluster = match[0];
    const from = match.index;
    const to = from + cluster.length;
    if (/^[\u200b\u00ad\ufeff\u2060]$/.test(cluster)) continue;
    if (/^\s$/.test(cluster)) {
      const newline = cluster === "\n";
      if (!gap) gap = { value: newline ? "\n" : " ", start: from, end: to };
      else {
        if (newline) gap.value = gap.value === " " ? "\n" : gap.value + "\n";
        gap.end = to;
      }
      continue;
    }
    if (gap && text) {
      for (const char of gap.value) {
        text += char;
        start.push(gap.start);
        end.push(gap.end);
      }
    }
    gap = undefined;
    for (const unit of cluster.normalize("NFC").split("")) {
      text += unit;
      start.push(from);
      end.push(to);
    }
  }
  return { text, start, end };
}

export function clean(raw: string): string {
  return cleanWithMap(raw).text;
}

/** Looser comparison: real samples are inconsistent about case and trailing punctuation. */
export function loose(text: string): string {
  return clean(text).toLowerCase().replace(/\s+/g, " ").replace(/[\s:.;,]+$/, "");
}

export function isBlank(item: Item): boolean {
  if (item.type === "p") return !item.fixed && clean(item.text) === "";
  if (item.type === "row") return item.cells.every((cell) => cell.items.every(isBlank));
  return false;
}

/** Joins the text of an item into one line, for messages. */
export function plain(item: Item | Cell): string {
  if (item.type === "p") return item.fixed ? `(${FIXED_NAMES[item.fixed]})` : clean(item.text);
  if (item.type === "cell") return item.items.map(plain).filter(Boolean).join(" ⏎ ");
  if (item.type === "row") return item.cells.map(plain).join(" | ");
  return item.rows.map(plain).join(" // ");
}

export function shorten(text: string, max = 90): string {
  const line = text.replace(/\n+/g, " ⏎ ");
  return line.length > max ? `${line.slice(0, max - 1).trimEnd()}…` : line;
}

/** Walks all items, including those inside tables. */
export function* walk(items: readonly (Item | Cell)[]): Generator<Item | Cell> {
  for (const item of items) {
    yield item;
    if (item.type === "table") yield* walk(item.rows);
    else if (item.type === "row") yield* walk(item.cells);
    else if (item.type === "cell") yield* walk(item.items);
  }
}
