import { expect, test } from "vitest";
import { indexed, placesOf, placeWith, spelled, type Piece } from "./find";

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

test("what was copied is found by its letters", () => {
  const index = indexed([line("BR01"), line("Hủy trước "), { text: "24 giờ", before: "" }, { text: "a.txt · 12", before: "" }, line("Hủy trước 24 giờ!")]);
  const letters = spelled(index);
  const at = (words: string, from = 0) => {
    const place = placeWith(letters, words, from);
    return place && place.map((letter) => index.pieces[letters.places[letter]!]);
  };
  expect(at("BR01 | Hủy trước **24 giờ**")).toEqual([0, 2]);
  expect(at("hủy trước 24 giờ")).toEqual([1, 2]);
  expect(at("Hủy trước 24 giờ", 10)).toEqual([4, 4]);
  expect(at("Hu\u0309y tru\u031bo\u031b\u0301c")).toEqual([1, 1]);
  // Accents make another word, and signs alone are none.
  expect(at("huy truoc")).toBeNull();
  expect(at(" | ")).toBeNull();
});
