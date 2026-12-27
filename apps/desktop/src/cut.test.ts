import { expect, test } from "vitest";
import type { WordBlock, WordCell, WordLine, WordRow } from "./api";
import { cut, pageNumber, sheetsOf, type Tall, type TallRow } from "./cut";

const LINE = 10;
const words = (text: string, note: number | null = null) => ({ kind: "text", text, note }) as unknown as WordLine["pieces"][number];
const line = (text: string, more: Partial<WordLine> = {}) =>
  ({ kind: "line", pieces: [words(text)], keep: [false, false], turned: false, before: 0, after: 0, first: 0, label: null, ...more }) as Extract<
    WordBlock,
    { kind: "line" }
  >;

/** A paragraph with a line for each letter. */
function paragraph(text: string, more: Partial<WordLine> = {}): Tall {
  const ends = [...text].map((_, at) => ({ bottom: (at + 1) * LINE, piece: 0, letter: at + 1 }));
  return { block: line(text, more), height: text.length * LINE + (more.after ?? 0), lines: () => ends };
}

type Entry = string | { text: string; rows?: number; columns?: number };

/** A table with paragraphs as above. The columns are as many as the first row has. */
function table(rows: Entry[][], more: Partial<WordRow>[] = []): Tall {
  const inside = rows.map((row) =>
    row.map((entry) => {
      const { text, rows = 1, columns = 1 } = typeof entry === "string" ? { text: entry } : entry;
      return { rows, columns, blocks: text ? [paragraph(text)] : [] };
    }),
  );
  const talls: TallRow[] = inside.map((row) => ({
    height: Math.max(...row.filter(({ rows }) => rows === 1).map(({ blocks }) => blocks[0]?.height ?? LINE)),
    cells: () => row.map(({ blocks }) => ({ blocks, around: 0 })),
  }));
  const written = inside.map((row, at) => ({
    height: 0,
    head: false,
    whole: false,
    turned: false,
    cells: row.map(({ blocks, ...cell }) => ({ ...cell, blocks: blocks.map(({ block }) => block) }) as WordCell),
    ...more[at],
  }));
  const block = { kind: "table", widths: [], align: "left", indent: 0, rows: written } as unknown as WordBlock;
  return { block, height: talls.reduce((sum, { height }) => sum + height, 0), rows: () => talls };
}

/** What can be read, with `/` between rows, `|` between cells and the number of rows that a cell takes. */
const said = (blocks: Tall[]): string[] =>
  blocks.map(({ block }) => {
    const text = (block: WordBlock): string =>
      block.kind === "line"
        ? block.pieces.map((piece) => (piece.kind === "text" ? piece.text : "")).join("")
        : block.rows.map(({ cells }) => cells.map(({ rows, blocks }) => blocks.map(text).join("") + (rows > 1 ? rows : "")).join("|")).join("/");
    return text(block);
  });
const parts = (blocks: Tall[], lines: number, page = true) => cut(blocks, lines * LINE, page).map(said);

test("a paragraph goes on on the next page, but not with a single line", () => {
  expect(parts([paragraph("abc"), paragraph("defgh")], 5)).toEqual([["abc", "de"], ["fgh"]]);
  expect(parts([paragraph("abc"), paragraph("defgh")], 7)).toEqual([["abc", "def"], ["gh"]]);
  expect(parts([paragraph("abc"), paragraph("defgh")], 4)).toEqual([["abc"], ["defgh"]]);
  expect(parts([paragraph("abc"), paragraph("def")], 5)).toEqual([["abc"], ["def"]]);
  expect(parts([paragraph("abc"), paragraph("defgh", { keep: [false, true] })], 6)).toEqual([["abc"], ["defgh"]]);
});

test("the second part of a paragraph has no number and nothing above it", () => {
  const [[, above], [below]] = cut([paragraph("a"), paragraph("bcdef", { before: 6, after: 8, first: -18, label: words("1.") as never })], 50, true) as [Tall[], Tall[]];
  expect(above!.block).toMatchObject({ before: 6, after: 0, goesOn: true, label: { text: "1." } });
  expect(below!.block).toMatchObject({ before: 0, after: 8, first: 0, label: null });
  expect(below!.lines!().map(({ bottom, letter }) => [bottom, letter])).toEqual([[10, 1]].concat([[20, 2]]).slice(0, below!.lines!().length));
});

test("headings go along with what follows", () => {
  const heading = (text: string) => paragraph(text, { keep: [true, true] });
  expect(parts([paragraph("abc"), heading("H"), heading("I"), paragraph("def")], 6)).toEqual([["abc"], ["H", "I", "def"]]);
  // Even when nothing else is left on the page, the text has to end some day.
  expect(parts([heading("H"), paragraph("defgh", { keep: [false, true] })], 3)).toEqual([["H"], ["defgh"]]);
});

test("the space below the last paragraph does not have to fit", () => {
  expect(parts([paragraph("ab", { after: 9 }), paragraph("cd", { after: 9 })], 4.9)).toEqual([["ab", "cd"], []]);
});

test("something always stands on an empty page, but not in a cell", () => {
  expect(parts([paragraph("a")], 0.5)).toEqual([["a"], []]);
  expect(parts([paragraph("abc")], 0.5)).toEqual([["a"], ["bc"]]);
  expect(parts([paragraph("abc")], 0.5, false)).toEqual([[], ["abc"]]);
  const picture: Tall = { block: line("P"), height: 500 };
  expect(parts([picture, paragraph("a")], 5)).toEqual([["P"], ["a"]]);
});

test("a page ends where it did in Word, if it is about full", () => {
  const turned = paragraph("ef", { turned: true });
  expect(parts([paragraph("abcd"), turned], 7)).toEqual([["abcd"], ["ef"]]);
  expect(parts([paragraph("abcd"), turned], 9)).toEqual([["abcd", "ef"], []]);
});

test("tables are divided between rows, and long rows inside of their cells", () => {
  expect(
    parts(
      [
        table([
          ["a", "b"],
          ["c", "d"],
          ["e", "f"],
        ]),
      ],
      2,
    ),
  ).toEqual([["a|b/c|d"], ["e|f"]]);
  expect(
    parts(
      [
        table([
          ["a", "b"],
          ["c", "defgh"],
        ]),
      ],
      4,
    ),
  ).toEqual([["a|b/c|def"], ["|gh"]]);
  expect(
    parts(
      [
        table(
          [
            ["a", "b"],
            ["c", "defgh"],
          ],
          [{}, { whole: true }],
        ),
      ],
      4,
    ),
  ).toEqual([["a|b"], ["c|defgh"]]);
  expect(
    parts(
      [
        table(
          [
            ["a", "b"],
            ["c", "d"],
            ["e", "f"],
          ],
          [{}, {}, { turned: true }],
        ),
      ],
      3,
    ),
  ).toEqual([["a|b/c|d"], ["e|f"]]);
});

test("the names of the columns stand on every page", () => {
  const rows = table(
    [
      ["H", "I"],
      ["a", "b"],
      ["c", "d"],
      ["e", "f"],
    ],
    [{ head: true }],
  );
  const [first, rest] = cut([rows], 20, true);
  expect(said(first)).toEqual(["H|I/a|b"]);
  expect(said(rest)).toEqual(["H|I/c|d/e|f"]);
  expect(rest[0]!.height).toBe(30);
  expect(parts(rest, 2)).toEqual([["H|I/c|d"], ["H|I/e|f"]]);
  // They do not stand alone at the end of a page.
  expect(parts([paragraph("xyz"), rows], 4)).toEqual([["xyz"], ["H|I/a|b/c|d/e|f"]]);
});

test("cells over several rows go on", () => {
  const rows = table([[{ text: "M", rows: 3 }, "a"], ["b"], ["c"], ["d", "e"]]);
  expect(parts([rows], 2)).toEqual([["M2|a/b"], ["|c/d|e"]]);
  const second = table([
    ["a", { text: "M", rows: 3 }, "x"],
    ["b", "y"],
    ["c", "z"],
  ]);
  expect(parts([second], 1)).toEqual([["a|M|x"], ["b|2|y/c|z"]]);
});

test("notes stand on the page that names them", () => {
  const named = (text: string, note: number): Tall => {
    const tall = paragraph(text);
    return { ...tall, block: line(text, { pieces: [words(text, note)] }) };
  };
  const stretch = { blocks: [paragraph("abc"), named("de", 0), named("fg", 1)], rooms: [70, 70] as [number, number] };
  const sheets = sheetsOf([stretch], [10, 20], 5);
  expect(sheets.map(({ blocks, notes, first }) => [said(blocks), notes, first])).toEqual([
    [["abc", "de"], [0], true],
    [["fg"], [1], false],
  ]);
});

test("each stretch begins on a new page, and an empty one is a page", () => {
  const rooms: [number, number] = [20, 30];
  const sheets = sheetsOf(
    [
      { blocks: [paragraph("abcdefg")], rooms },
      { blocks: [], rooms },
    ],
    [],
    0,
  );
  expect(sheets.map(({ stretch, blocks }) => [stretch, ...said(blocks)])).toEqual([[0, "ab"], [0, "cde"], [0, "fg"], [1]]);
});

test("pages are counted as the file says", () => {
  expect([1, 4, 19].map((number) => pageNumber(number, "lowerRoman"))).toEqual(["i", "iv", "xix"]);
  expect([1, 27].map((number) => pageNumber(number, "upperLetter"))).toEqual(["A", "AA"]);
  expect(pageNumber(12, "decimal")).toBe("12");
});
