import { expect, test } from "vitest";
import { indexed, placesOf, type Piece } from "./find";

const line = (text: string): Piece => ({ text, before: "\n" });
/** The places as the letters of their pieces. */
const found = (pieces: Piece[], wanted: string) => {
  const index = indexed(pieces);
  return placesOf(index, wanted).map(([first, last]) => [index.pieces[first], index.places[first], index.pieces[last], index.places[last]]);
};

test("words are found across marks, but not across paragraphs", () => {
  const pieces: Piece[] = [line("Bệnh nhân "), { text: "đổi", before: "" }, { text: "  lịch", before: "" }, line("Đổi"), line("lịch"), { text: "khám", before: " " }];
  expect(found(pieces, " doi  lich ")).toEqual([[1, 0, 2, 5]]);
  expect(found(pieces, "lich kham")).toEqual([[4, 0, 5, 3]]);
  expect(found(pieces, "LICH")).toHaveLength(2);
  expect(found(pieces, "")).toEqual([]);
  expect(found(pieces, "hủy")).toEqual([]);
});

test("accents count when they are given, unless nothing has them", () => {
  const pieces = [line("Bản nháp của bạn. Bàn 3."), line("hòa giải")];
  expect(found(pieces, "ban")).toHaveLength(3);
  expect(found(pieces, "bạn")).toEqual([[0, 13, 0, 15]]);
  expect(found(pieces, "BẠN")).toHaveLength(1);
  // There are two ways to write this word.
  expect(found(pieces, "hoà")).toHaveLength(1);
  // The accent can be a letter of its own.
  expect(found([line("ba\u0323n"), line("bản")], "bạn")).toEqual([[0, 0, 0, 3]]);
});

test("a long text is searched at once", () => {
  const pieces = Array.from({ length: 4000 }, () => line("Hệ thống phải lưu lịch sử thay đổi của từng hồ sơ bệnh án trong 10 năm."));
  const start = performance.now();
  expect(found(pieces, "hồ sơ")).toHaveLength(2000);
  expect(performance.now() - start).toBeLessThan(1500);
});
