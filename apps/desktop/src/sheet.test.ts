import { expect, test } from "vitest";
import type { BookCell, BookSheet, CellLook } from "./api";
import { axisOf, columnName, filling, itemsIn, linesOf, planOf, type Ruler } from "./sheet";

const look = (own: Partial<CellLook> = {}): CellLook => ({
  number: false,
  font: null,
  size: 11,
  color: null,
  bold: false,
  italic: false,
  underline: false,
  strike: false,
  fill: null,
  lines: [null, null, null, null],
  align: "left",
  stands: "bottom",
  wraps: false,
  indent: 0,
  turn: 0,
  ...own,
});
const sheet = (rows: [row: number, ...cells: BookCell[]][], own: Partial<BookSheet> = {}): BookSheet => ({
  name: "Sheet1",
  hidden: false,
  color: null,
  ruled: true,
  usual: 15,
  widths: [50, 50, 50, 50],
  frozen: [0, 0],
  rows: rows.map(([row, ...cells]) => ({ row, height: 15, cells })),
  joined: [],
  things: [],
  notes: [],
  more: 0,
  ...own,
});
/** Each letter is five points wide. */
const ruler: Ruler = (text) => text.length * 5;
const everything = { left: 0, top: 0, right: 1000, bottom: 1000 };

test("columns have names", () => {
  expect([1, 26, 27, 52, 703].map(columnName)).toEqual(["A", "Z", "AA", "AZ", "AAA"]);
});

test("columns of their own width move those behind them", () => {
  const axis = axisOf(10, 48, [
    [2, 100],
    [3, 0],
  ]);
  expect([1, 2, 3, 4, 11].map(axis.start)).toEqual([0, 48, 148, 148, 484]);
  // A hidden column is not found.
  expect([0, 47, 48, 147, 148, 9999].map(axis.at)).toEqual([1, 1, 2, 2, 4, 10]);
});

test("the grid goes on until the room is full", () => {
  const axis = filling(axisOf(3, 50, []), 420);
  expect([axis.count, axis.at(9999)]).toEqual([9, 9]);
  expect(filling(axisOf(3, 50, []), 100).count).toBe(3);
});

test("texts are divided into lines between their words", () => {
  const width = (text: string) => text.length * 5;
  expect(linesOf("mot hai ba", 100, width)).toBe(1);
  expect(linesOf("mot hai ba", 40, width)).toBe(2);
  expect(linesOf("mot\nhai\nba", 100, width)).toBe(3);
  // A word can be longer than a line.
  expect(linesOf("x".repeat(25), 50, width)).toBe(3);
});

test("rows are as high as their texts, unless the file says so", () => {
  const plan = planOf(
    {
      ...sheet([
        [1, [1, 0, "x".repeat(25), []]],
        [2, [1, 1, "x".repeat(25), []]],
      ]),
      rows: [
        { row: 1, height: null, cells: [[1, 0, "x".repeat(25), []]] },
        { row: 2, height: null, cells: [[1, 1, "x".repeat(25), []]] },
        { row: 4, height: 40, cells: [] },
      ],
    },
    [look(), look({ wraps: true })],
    ruler,
  );
  const heights = [1, 2, 3, 4].map((row) => plan.rows.start(row + 1) - plan.rows.start(row));
  expect(heights.map(Math.round)).toEqual([15, 45, 15, 40]);
});

test("text goes on over empty cells up to the next text", () => {
  const cells: BookCell[] = [
    [1, 0, "x".repeat(30), []],
    [2, 0, "", []],
    [4, 0, "end", []],
  ];
  const [item] = itemsIn(planOf(sheet([[1, ...cells]]), [look()], ruler), everything);
  expect(item).toMatchObject({ column: 1, left: 0, right: 50, marks: null, over: { left: 0, right: 150, from: 0 } });
});

test("numbers that do not fit are not shown in parts", () => {
  const cells: BookCell[] = [
    [1, 0, "123456789012", []],
    [2, 0, "12", []],
  ];
  const items = itemsIn(planOf(sheet([[1, ...cells]]), [look({ number: true, align: "right" })], ruler), everything);
  expect(items.map(({ marks, over }) => [marks, over])).toEqual([
    ["#########", null],
    [null, null],
  ]);
});

test("a joined cell has the lines at its edges and covers the cells below it", () => {
  const line = "0.75pt solid #000";
  const looks = [look(), look({ lines: [null, line, null, null] }), look({ lines: [null, null, line, null] })];
  const joined = sheet(
    [
      [1, [1, 0, "Tiêu đề", []], [2, 1, "", []], [3, 0, "bên cạnh", []]],
      [2, [1, 2, "", []]],
    ],
    { joined: [[1, 1, 2, 2]] },
  );
  const items = itemsIn(planOf(joined, looks, ruler), everything);
  expect(items.map(({ column, row, joined }) => [column, row, joined])).toEqual([
    [1, 1, true],
    [3, 1, false],
  ]);
  expect(items[0]).toMatchObject({ right: 100, bottom: 30, lines: [null, line, line, null] });
});

test("only cells in sight are drawn, and those whose text reaches there", () => {
  const rows = Array.from({ length: 100 }, (_, at): [number, ...BookCell[]] => [at + 1, [1, 0, at === 50 ? "x".repeat(40) : "x", []]]);
  const plan = planOf(sheet(rows), [look()], ruler);
  const inSight = (area: Partial<typeof everything>) => itemsIn(plan, { ...everything, ...area }).map(({ row }) => row);
  expect(inSight({ top: 740, bottom: 780 })).toEqual([50, 51, 52]);
  expect(inSight({ left: 120, right: 180, top: 740, bottom: 780 })).toEqual([51]);
});
