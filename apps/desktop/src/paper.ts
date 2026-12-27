// A document as its Word file shows it. Its pages know which lines of the document they were made from.
import type { DocumentPaper, WordBlock, WordPiece, WordRow } from "./api";
import { DIAGRAMS } from "./diagrams";
import type { Citation } from "./logic";

/** The first and the last line of something, from what is written there. */
export function linesIn(written: string): [number, number] {
  const [first, last] = written.split("-").map(Number);
  return [first!, last!];
}

/** Text with citations becomes several pieces, so that each citation leads to its place. */
function citing(pieces: WordPiece[], labels: Record<string, Citation>): WordPiece[] {
  return pieces.flatMap((piece): WordPiece[] => {
    if (piece.kind !== "text" || !piece.text.includes("[")) return [piece];
    const parts: WordPiece[] = [];
    let from = 0;
    for (const { 0: label, index } of piece.text.matchAll(/\[\d+, [^\]]+\]/g)) {
      const cite = labels[label];
      if (!cite) continue;
      if (index > from) parts.push({ ...piece, text: piece.text.slice(from, index) });
      parts.push({ ...piece, text: label, cite });
      from = index + label.length;
    }
    if (from < piece.text.length || parts.length === 0) parts.push({ ...piece, text: piece.text.slice(from) });
    return parts;
  });
}

/** From the first row to the last one. Rows that nobody wrote have none. */
function linesOfRows(rows: WordRow[]): [number, number] | undefined {
  const known = rows.flatMap(({ lines }) => (lines ? [linesIn(lines)] : []));
  return known.length > 0 ? [known[0]![0], known.at(-1)![1]] : undefined;
}

/** In a table, a change or a mark is about the whole row. */
const loose = (block: WordBlock): WordBlock => (block.kind === "line" ? { ...block, lines: null } : block);

/** The same pages, with everything in them that leads elsewhere. */
export function withWays(paper: DocumentPaper): DocumentPaper {
  const all = (blocks: WordBlock[]): WordBlock[] =>
    blocks.map((block) => {
      if (block.kind === "line") return { ...block, pieces: citing(block.pieces, paper.labels) };
      const rows = block.rows.map((row) => ({ ...row, cells: row.cells.map((cell) => ({ ...cell, blocks: all(cell.blocks).map(loose) })) }));
      return { ...block, rows, lines: linesOfRows(rows) };
    });
  return { ...paper, pages: paper.pages.map((page) => ({ ...page, body: all(page.body) })) };
}

/** How deep the heading is that something was made from, from 1. Nothing for other text. */
export function depthOf(source: string[], lines: string | null): number | null {
  const signs = lines && /^(#{1,6})\s/.exec(source[linesIn(lines)[0] - 1] ?? "");
  return signs ? signs[1]!.length : null;
}

/** The diagram that something was made from. */
export function diagramAt(source: string[], lines: string | null): { kind: string; text: string } | null {
  if (!lines) return null;
  const [first, last] = linesIn(lines);
  const own = source.slice(first - 1, last);
  const kind = /^\s*(?:```|~~~)\s*([\w-]+)/.exec(own[0] ?? "")?.[1];
  if (!kind || !(kind in DIAGRAMS)) return null;
  const indent = /^\s*/.exec(own[0]!)![0].length;
  const text = own.slice(1, /^\s*(?:```|~~~)\s*$/.test(own.at(-1)!) ? -1 : undefined);
  return {
    kind,
    text: text
      .map((line) => (line.slice(0, indent).trim() ? line : line.slice(indent)))
      .join("\n")
      .trimEnd(),
  };
}

/** What a user reads in some blocks, for the outline. */
export type Chapter = { text: string; level: number; lines: string };

export function chaptersOf({ pages }: DocumentPaper, source: string[]): Chapter[] {
  return pages.flatMap(({ body }) =>
    body.flatMap((block): Chapter[] => {
      if (block.kind !== "line" || !block.lines) return [];
      const depth = depthOf(source, block.lines);
      const text = block.pieces.map((piece) => (piece.kind === "text" && !piece.cite ? piece.text : "")).join("");
      return depth ? [{ text: text.trim(), level: depth - 1, lines: block.lines }] : [];
    }),
  );
}
