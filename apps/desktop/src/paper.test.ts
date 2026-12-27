import { describe, expect, it } from "vitest";
import type { DocumentPaper, WordBlock } from "./api";
import { chaptersOf, depthOf, diagramAt, withWays } from "./paper";

const text = (text: string) => ({ kind: "text", text, bold: true });
const line = (lines: string | null, ...words: string[]) => ({ kind: "line", lines, label: null, pieces: words.map(text) });
const paper = (...body: object[]) =>
  ({
    pages: [{ body: body as WordBlock[] }],
    labels: { "[1, dòng 2]": { path: "a.txt", first: 2, last: 2 } },
  }) as unknown as DocumentPaper;
const pieces = (block: WordBlock) => (block.kind === "line" ? block.pieces.map((piece) => (piece.kind === "text" ? [piece.text, piece.cite?.path] : [])) : []);

describe("withWays", () => {
  it("makes a piece of each citation, with the look of its text", () => {
    const [body] = withWays(paper(line("1-1", "Trước [1, dòng 2] sau [9, dòng 1]."))).pages.map(({ body }) => body);
    expect(pieces(body![0]!)).toEqual([["Trước "], ["[1, dòng 2]", "a.txt"], [" sau [9, dòng 1]."]].map(([words, path]) => [words, path]));
    expect(body![0]).toMatchObject({ pieces: [{ bold: true }, { bold: true }, { bold: true }] });
  });

  it("knows the lines of a table, and the citations in its cells", () => {
    const row = (lines: string | null, words: string) => ({ lines, cells: [{ blocks: [line(lines, words)] }] });
    const table = withWays(paper({ kind: "table", rows: [row("3-3", "A"), row("5-5", "[1, dòng 2]")] })).pages[0]!.body[0]!;
    expect(table).toMatchObject({ lines: [3, 5], rows: [{}, { cells: [{ blocks: [{ pieces: [{ cite: { first: 2 } }] }] }] }] });
  });
});

describe("what a line was made from", () => {
  const source = ["# Tên", "", "## Phạm vi [[a.txt:2]]", "", "- Ý", "", "  ```usecase", "  A -> UC01", "    UC01: Mượn", "  ```", "```js", "x", "```"];

  it("finds headings", () => {
    expect([depthOf(source, "1-1"), depthOf(source, "3-3"), depthOf(source, "5-5"), depthOf(source, null)]).toEqual([1, 2, null, null]);
    expect(chaptersOf(withWays(paper(line("1-1", "Tên"), line(null, "Mục lục"), line("3-3", "Phạm vi [1, dòng 2]"))), source)).toEqual([
      { text: "Tên", level: 0, lines: "1-1" },
      { text: "Phạm vi", level: 1, lines: "3-3" },
    ]);
  });

  it("finds diagrams, but no other code", () => {
    expect(diagramAt(source, "7-10")).toEqual({ kind: "usecase", text: "A -> UC01\n  UC01: Mượn" });
    expect(diagramAt(source, "11-13")).toBeNull();
    expect(diagramAt(source, "5-5")).toBeNull();
  });
});
