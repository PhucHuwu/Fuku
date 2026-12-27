import { expect, test } from "vitest";
import { compare } from "../changes";
import { read, toldText } from "./text";

const told = (text: string) => read(text, "lines").doc.children.map((node) => [node.type.name, node.children.map((row) => row.children.map((cell) => cell.textContent))]);

test("a row alone stands from top to bottom, with the names of its columns", () => {
  const text = toldText({ names: ["Mã", "Các bước", "Ghi chú", "Kết quả"], text: "TC01 | 1. Mở\u20282. Bấm |  | Có mã" });
  const table = read(text, "lines").doc.firstChild!;
  expect(table.children.map((row) => row.children.map((cell) => cell.textContent.replace("\n", " / ")))).toEqual([
    ["Mã", "TC01"],
    ["Các bước", "1. Mở / 2. Bấm"],
    ["Kết quả", "Có mã"],
  ]);
  expect(table.child(1).lastChild!.children.map(({ type }) => type.name)).toEqual(["text", "line_break", "text"]);
});

test("rows below each other are a table, and other lines are paragraphs", () => {
  expect(told("UC01 Đặt lịch\n1 | Mở\n2 | Bấm\nHết")).toEqual([
    ["paragraph", [[]]],
    [
      "table",
      [
        ["1", "Mở"],
        ["2", "Bấm"],
      ],
    ],
    ["paragraph", [[]]],
  ]);
  expect(told("")).toEqual([["paragraph", []]]);
});

test("a new column is something new in the row", () => {
  const before = toldText({ names: ["Mã", "Kết quả"], text: "TC01 | Có mã" });
  const now = toldText({ names: ["Mã", "Tên", "Kết quả"], text: "TC01 | Đặt lịch | Có mã" });
  const { doc, units } = compare(before, now, "lines");
  expect(units).toBe(1);
  expect(doc.firstChild!.children.map((row) => [row.attrs.change?.mark ?? null, row.textContent])).toEqual([
    [null, "MãTC01"],
    ["added", "TênĐặt lịch"],
    [null, "Kết quảCó mã"],
  ]);
});
